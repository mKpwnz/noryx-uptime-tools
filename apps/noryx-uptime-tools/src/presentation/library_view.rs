use super::*;
use crate::library;

impl Manager {
    fn select_group(&mut self, id: String, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        if self.selected_run.as_ref() == Some(&id) {
            self.browse_library(layout::LibraryPage::Snapshots, cx);
            cx.notify();
            return;
        }
        self.selected_run = Some(id);
        self.browse_library(layout::LibraryPage::Snapshots, cx);
        self.selected_save = None;
        self.pending_save = None;
        self.inspection = None;
        self.legacy_source = None;
        self.loaded = None;
        self.installed.clear();
        self.additions.clear();
        self.removals.clear();
        self.removal_blocks.clear();
        self.dependency_blocks.clear();
        self.plan = None;
        self.status = "Choose a snapshot from this savegame.".into();
        self.error = false;
        self.inspect_snapshot_status(cx);
        cx.notify();
    }

    pub(super) fn inspect_snapshot_status(&mut self, cx: &mut Context<Self>) {
        let mut latest: BTreeMap<String, &SaveEntry> = BTreeMap::new();
        if self.selected_run.is_none() {
            for entry in self.discovery.saves.iter().take(4096) {
                let slot = latest.entry(entry.run_key()).or_insert(entry);
                if entry.modified_secs > slot.modified_secs {
                    *slot = entry;
                }
            }
        }
        let overview: BTreeSet<_> = latest
            .values()
            .take(128)
            .map(|entry| entry.path.clone())
            .collect();
        let paths: Vec<_> = self
            .discovery
            .saves
            .iter()
            .take(4096)
            .filter(|entry| {
                (Some(&entry.run_key()) == self.selected_run.as_ref()
                    || self.selected_run.is_none() && overview.contains(&entry.path))
                    && (entry.modded.is_none() || entry.customer_count.is_none())
                    && !self.mod_status_pending.contains(&entry.path)
            })
            .map(|entry| (entry.path.clone(), entry.modified_secs))
            .collect();
        if paths.is_empty() {
            return;
        }
        self.mod_status_pending
            .extend(paths.iter().map(|(path, _)| path.clone()));
        let generation = self.mod_status_generation;
        let task = cx.background_spawn(async move {
            paths
                .into_iter()
                .map(|(path, modified)| {
                    let status = library::saved_details(&path);
                    (path, modified, status)
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let results = task.await;
            drop(this.update(cx, |this, cx| {
                if this.mod_status_generation != generation {
                    return;
                }
                for (path, modified, status) in results.into_iter().take(4096) {
                    this.mod_status_pending.remove(&path);
                    if let Some(entry) = this
                        .discovery
                        .saves
                        .iter_mut()
                        .find(|entry| entry.path == path && entry.modified_secs == modified)
                    {
                        entry.modded = status.0;
                        if status.1.is_some() {
                            entry.customer_count = status.1;
                        }
                    }
                }
                cx.notify();
            }));
        })
        .detach();
    }

    pub(super) fn branch_buttons(&self, placement: bool, cx: &Context<Self>) -> Div {
        let selected = if placement {
            self.planner.placement_beta
        } else {
            self.library_beta
        };
        let mut row = div().flex().gap_1().flex_none();
        for (label, branch) in [("All", None), ("Stable", Some(false)), ("Beta", Some(true))] {
            row = row.child(
                self.ui
                    .button(
                        SharedString::from(format!("branch-{placement}-{label}")),
                        label,
                        selected == branch,
                        !self.is_busy(),
                    )
                    .debug_selector(move || format!("branch-{placement}-{label}"))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if placement {
                            v.planner.filter_placements(branch);
                        } else {
                            v.library_beta = branch;
                            v.scrolls[scrollbars::Area::Groups as usize].scroll_to_start();
                        }
                        cx.notify();
                    })),
            );
        }
        row
    }
    pub(super) fn groups_panel(&self, cx: &Context<Self>) -> Stateful<Div> {
        let ui = self.ui;
        let mut groups =
            library::filter_groups(library::groups(&self.discovery.saves), &self.library_query);
        groups.retain(|g| {
            self.library_beta
                .is_none_or(|b| g.id.starts_with("beta:") == b)
        });
        let mut list = div()
            .id("groups-scroll")
            .flex_none()
            .flex()
            .flex_col()
            .gap_2();
        for group in &groups {
            let id = group.id.clone();
            let selected = self.selected_run.as_ref() == Some(&id);
            list = list.child(
                ui.entry_card(
                    SharedString::from(format!("group-{id}")),
                    &run_entry(group),
                    selected,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.select_group(id.clone(), cx))),
            );
        }
        if groups.is_empty() {
            list = list.child(
                ui.meta(if self.library_query.is_empty() {
                    "No savegames found."
                } else {
                    "No matching savegames."
                })
                .p_3(),
            );
        }
        let refresh = ui
            .refresh_button("refresh-library", !self.is_busy())
            .on_click(cx.listener(|this, _, _, cx| this.refresh_savegames(cx)));
        div()
            .id("groups-panel")
            .w(px(layout::SIDEBAR_WIDTH))
            .h_full()
            .min_h_0()
            .child(
                noryx_ui::sidebar::Sidebar::new(
                    "savegames-sidebar",
                    &self.scrolls[scrollbars::Area::Groups as usize],
                )
                .area(scrollbars::Area::Groups)
                .header(ui.section_title("Savegames", groups.len(), Some(refresh)))
                .toolbar(
                    ui.island()
                        .p_2()
                        .flex_shrink_0()
                        .child(self.library_search.clone())
                        .child(self.branch_buttons(false, cx).mt_2()),
                )
                .content(list),
            )
    }

    pub(super) fn snapshot_card(&self, entry: &SaveEntry) -> noryx_uptime_ui::EntryCard {
        noryx_uptime_ui::EntryCard {
            kind: noryx_uptime_ui::EntryKind::Snapshot,
            corner_badge: Some(format!("Day {}", entry.day.unwrap_or(1)).into()),
            title: save_name(entry).into(),
            subtitle: entry.scenario.clone().into(),
            detail: Some(entry_metadata(entry.modified_secs, entry.customer_count).into()),
            balance: money(entry.cash).into(),
            badge: library::snapshot_status(
                library::snapshot_kind(entry),
                entry.modded,
                self.mod_status_pending.contains(&entry.path),
            )
            .into(),
            badge_accent: entry.modded == Some(true),
        }
    }
    pub(super) fn snapshots_panel(&self, cx: &Context<Self>) -> Stateful<Div> {
        let ui = self.ui;
        let entries: Vec<_> = self
            .discovery
            .saves
            .iter()
            .enumerate()
            .take(4096)
            .filter(|(_, entry)| self.selected_run.as_ref() == Some(&entry.run_key()))
            .collect();
        let mut list = div()
            .id("snapshots-scroll")
            .flex_none()
            .flex()
            .flex_col()
            .gap_2();
        for (index, entry) in &entries {
            let selected = self.selected_save.as_ref() == Some(&entry.path);
            let path = entry.path.clone();
            let card = self.snapshot_card(entry);
            list = list.child(
                ui.entry_card(
                    SharedString::from(format!("snapshot-{index}")),
                    &card,
                    selected,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.select(path.clone(), cx))),
            );
        }
        div()
            .id("snapshots-panel")
            .w(px(layout::SIDEBAR_WIDTH))
            .h_full()
            .min_h_0()
            .child(
                noryx_ui::sidebar::Sidebar::new(
                    "snapshots-sidebar",
                    &self.scrolls[scrollbars::Area::Snapshots as usize],
                )
                .area(scrollbars::Area::Snapshots)
                .header(self.snapshot_group_summary())
                .toolbar(self.library_back_button(cx))
                .content(list),
            )
    }
}

impl Manager {
    fn snapshot_group_summary(&self) -> Div {
        let ui = self.ui;
        let group = library::groups(&self.discovery.saves)
            .into_iter()
            .find(|group| Some(&group.id) == self.selected_run.as_ref());
        ui.island()
            .flex()
            .flex_col()
            .p_3()
            .flex_shrink_0()
            .child(match group {
                Some(group) => ui.run_summary(&group, false),
                None => ui.meta("Savegame details unavailable."),
            })
    }

    fn library_back_button(&self, cx: &Context<Self>) -> Control {
        let ui = self.ui;
        ui.button(
            "library-back-to-savegames",
            "Back to savegames",
            false,
            !self.is_busy(),
        )
        .w_full()
        .justify_start()
        .child(noryx_ui::icons::Icon::new(noryx_ui::icons::IconName::ArrowLeft01).size(16.))
        .on_click(cx.listener(|this, _, _, cx| this.leave_savegame(cx)))
    }
}

pub(super) fn run_entry(group: &library::RunGroup) -> noryx_uptime_ui::EntryCard {
    noryx_uptime_ui::EntryCard {
        kind: noryx_uptime_ui::EntryKind::Savegame,
        corner_badge: None,
        title: group.name.clone().into(),
        subtitle: entry_metadata(group.modified_secs, group.customer_count).into(),
        detail: Some(group.site.clone().into()),
        balance: money(group.cash).into(),
        badge: group.count.to_string().into(),
        badge_accent: false,
    }
}
impl Ui {
    fn run_summary(&self, group: &library::RunGroup, selected: bool) -> Div {
        self.entry_summary(&run_entry(group), selected)
    }
}

impl Manager {
    pub(super) fn leave_savegame(&mut self, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        self.selected_run = None;
        self.selected_save = None;
        self.pending_save = None;
        self.legacy_source = None;
        self.loaded = None;
        self.installed.clear();
        self.additions.clear();
        self.removals.clear();
        self.removal_blocks.clear();
        self.dependency_blocks.clear();
        self.plan = None;
        self.mod_status_generation = self.mod_status_generation.wrapping_add(1);
        self.mod_status_pending.clear();
        self.library_page = layout::LibraryPage::Savegames;
        self.previous_library = None;
        self.library_started = None;
        self.inspect_snapshot_status(cx);
        self.status = "Choose a savegame to view its snapshots.".into();
        self.error = false;
        cx.notify();
    }
}

impl Manager {
    pub(super) fn save_date_label(&self, seconds: Option<u64>) -> String {
        seconds
            .filter(|value| *value > 0)
            .and_then(|value| i64::try_from(value).ok())
            .and_then(|value| chrono::DateTime::from_timestamp(value, 0))
            .map(|date| {
                format!(
                    "Last saved: {}",
                    date.with_timezone(&chrono::Local).format("%d.%m.%Y %H:%M")
                )
            })
            .unwrap_or_else(|| "Save date unavailable".into())
    }
}

fn entry_metadata(seconds: u64, customers: Option<u64>) -> String {
    let date = i64::try_from(seconds)
        .ok()
        .filter(|value| *value > 0)
        .and_then(|value| chrono::DateTime::from_timestamp(value, 0))
        .map(|date| {
            date.with_timezone(&chrono::Local)
                .format("%d.%m.%Y %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "Date unavailable".into());
    let customers = customers
        .map(|count| format!("{count} customers"))
        .unwrap_or_else(|| "Customers: —".into());
    format!("{date} · {customers}")
}
