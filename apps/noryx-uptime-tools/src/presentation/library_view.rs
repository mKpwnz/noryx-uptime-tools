use super::*;
use crate::library;
use noryx_ui::{
    icons::{Icon, IconName},
    sidebar::{Sidebar, SidebarGroup, SidebarItem},
    tooltip::text as tip,
};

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
                    && !self
                        .snapshot_formats
                        .contains_key(&(entry.path.clone(), entry.modified_secs))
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
                        this.snapshot_formats.insert((path, modified), status.2);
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
        let mut row = self.ui.segment_track().w_full();
        for (label, branch) in [("All", None), ("Stable", Some(false)), ("Beta", Some(true))] {
            row = row.child(
                self.ui
                    .segment(
                        SharedString::from(format!("branch-{placement}-{label}")),
                        label,
                        selected == branch,
                        !self.is_busy(),
                    )
                    .flex_1()
                    .debug_selector(move || format!("branch-{placement}-{label}"))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if placement {
                            v.planner.filter_placements(branch);
                            v.filter_placement_search(cx);
                        } else {
                            v.library_beta = branch;
                            if v.selected_run.as_ref().is_some_and(|id| {
                                branch.is_some_and(|b| id.starts_with("beta:") != b)
                            }) {
                                v.leave_savegame(cx);
                            }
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
        let mut library = SidebarGroup::new("save-library", "Library");
        for group in &groups {
            let id = group.id.clone();
            let selected = self.selected_run.as_ref() == Some(&id);
            let branch = if id.starts_with("beta:") {
                "Beta"
            } else {
                "Stable"
            };
            let details = format!(
                "{} · {} · {} · {} snapshots · {} · {}",
                group.display_name(),
                branch,
                group.site,
                group.count,
                money(group.cash),
                entry_metadata(group.modified_secs, group.customer_count)
            );
            library = library.content(tip(
                SharedString::from(format!("save-info-{id}")),
                details,
                SidebarItem::new(
                    SharedString::from(format!("group-{id}")),
                    group.display_name().to_owned(),
                )
                .icon(IconName::Folder01)
                .description(format!(
                    "{} · {}",
                    group
                        .day
                        .map_or_else(|| "Day —".into(), |day| format!("Day {day}")),
                    if branch == "Beta" {
                        entry_metadata(group.modified_secs, group.customer_count)
                            .replace(" · ", "\n")
                    } else {
                        entry_metadata(group.modified_secs, group.customer_count)
                    }
                ))
                .badges((branch == "Beta").then(|| ui.badge("Beta", true)))
                .selected(selected)
                .disabled(self.is_busy())
                .on_click(cx.listener(move |this, _, _, cx| this.select_group(id.clone(), cx))),
            ));
        }
        if groups.is_empty() {
            library = library.content(
                ui.meta(if self.library_query.is_empty() {
                    "No savegames found."
                } else {
                    "No matching savegames."
                })
                .p_3(),
            );
        }
        let searching = self.library_search_open || !self.library_query.is_empty();
        let toggle = ui
            .glyph_action(
                "find-savegame",
                if searching {
                    IconName::Cancel01
                } else {
                    IconName::Search01
                },
                true,
            )
            .debug_selector(|| "save-search-toggle".into())
            .on_click(cx.listener(move |v, _, window, cx| {
                v.library_search_open = !searching;
                if searching {
                    v.library_search
                        .update(cx, |input, cx| input.set_value("", cx));
                    v.focus.focus(window);
                } else {
                    v.library_search.focus_handle(cx).focus(window);
                }
                cx.notify();
            }));
        div()
            .id("groups-panel")
            .w(px(self.nav_width()))
            .h_full()
            .min_h_0()
            .child(
                Sidebar::new(
                    "savegames-sidebar",
                    &self.scrolls[scrollbars::Area::Groups as usize],
                )
                .width(self.nav_width())
                .area(scrollbars::Area::Groups)
                .header(
                    ui.workspace_title(
                        IconName::Database,
                        "Savegames",
                        format!("{} local saves", groups.len()),
                    )
                    .child(tip(
                        "save-search-tip",
                        if searching {
                            "Clear and close search"
                        } else {
                            "Search savegames"
                        },
                        toggle,
                    )),
                )
                .toolbar(
                    div()
                        .px_3()
                        .py_2()
                        .flex_none()
                        .child(self.branch_buttons(false, cx))
                        .when(searching, |row| {
                            row.child(div().mt_2().child(self.library_search.clone()))
                        }),
                )
                .group(library),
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
        let mut list = div().id("snapshots-scroll").flex().flex_col().gap(px(3.));
        for (index, entry) in &entries {
            let path = entry.path.clone();
            let card = self.snapshot_card(entry);
            if self.error {
                list = list.child(
                    ui.entry_card(
                        SharedString::from(format!("snapshot-{index}")),
                        &card,
                        self.selected_save.as_ref() == Some(&entry.path),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.select(path.clone(), cx))),
                );
                continue;
            }
            let format = self
                .snapshot_formats
                .get(&(path.clone(), entry.modified_secs))
                .cloned()
                .unwrap_or_else(|| {
                    if self.mod_status_pending.contains(&path) {
                        "Checking…"
                    } else {
                        "—"
                    }
                    .into()
                });
            let day = entry
                .day
                .map_or_else(|| "Unknown day".to_owned(), |d| format!("Day {d}"));
            let detail = format!(
                "{day} · {}",
                entry_metadata(entry.modified_secs, entry.customer_count)
            );
            let info = format!(
                "{} · {} · {} · {} · {} · {}",
                card.title, detail, entry.scenario, card.balance, card.badge, format
            );
            let target = path.clone();
            let row = div()
                .id(("snapshot", *index))
                .debug_selector(|| "library-snapshot".into())
                .flex()
                .items_center()
                .flex_none()
                .w_full()
                .h(px(54.))
                .gap_4()
                .px_3()
                .rounded(px(4.))
                .bg(ui.rgb(if ui.dark { 0x20242C } else { SURFACE }))
                .when(!self.is_busy(), |row| {
                    row.cursor_pointer().hover(|h| h.bg(ui.rgb(0x30313B)))
                })
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            ui.label(card.title, TEXT, 14.)
                                .font_weight(FontWeight(570.))
                                .line_height(px(19.))
                                .truncate()
                                .debug_selector(|| "library-snapshot-name".into()),
                        )
                        .child(
                            ui.label(detail, MUTED, 13.)
                                .line_height(px(18.))
                                .truncate()
                                .debug_selector(|| "library-snapshot-info".into()),
                        ),
                )
                .child(
                    ui.label(format, MUTED, 12.)
                        .flex_none()
                        .debug_selector(|| "library-format".into()),
                )
                .child(
                    ui.icon_button(
                        ("open-snapshot", *index),
                        IconName::ArrowRight01,
                        "Open",
                        false,
                        !self.is_busy(),
                    )
                    .debug_selector(|| "library-open".into())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.select(target.clone(), cx);
                    })),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.select(path.clone(), cx)));
            list = list.child(tip(("snapshot-info", *index), info, row));
        }
        let latest = entries
            .iter()
            .map(|(_, e)| *e)
            .max_by_key(|e| e.modified_secs);
        let mut panel = div()
            .id("snapshots-panel")
            .h_full()
            .min_h_0()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2();
        if self.error {
            return panel
                .child(self.library_back_button(cx))
                .child(self.scroller(
                    scrollbars::Area::Snapshots,
                    list.overflow_y_scroll().flex_1().min_h_0(),
                    cx,
                ));
        }
        let title = library::groups(&self.discovery.saves)
            .into_iter()
            .find(|g| Some(&g.id) == self.selected_run.as_ref())
            .map_or_else(|| "Snapshots".to_owned(), |g| g.display_name().to_owned());
        panel = panel.child(
            ui.page_title(title, "Savegame library")
                .debug_selector(|| "library-title".into())
                .child(self.library_back_button(cx)),
        );
        let mut content = ui
            .island()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .px_5()
            .py_4()
            .debug_selector(|| "library-body".into());
        if let Some(entry) = latest {
            content = content.child(
                ui.site_summary(
                    &entry.site,
                    self.viewport_width,
                    [
                        ("Map", entry.site.clone()),
                        (
                            "Progress",
                            entry
                                .day
                                .map_or_else(|| "Unknown".into(), |d| format!("Day {d}")),
                        ),
                        ("Snapshots", entries.len().to_string()),
                        (
                            "Branch",
                            if entry.run_key().starts_with("beta:") {
                                "Beta"
                            } else {
                                "Stable"
                            }
                            .into(),
                        ),
                    ],
                ),
            );
        }
        panel.child(
            content
                .child(
                    ui.label("Snapshots", TEXT, FONT_TITLE)
                        .mt_5()
                        .mb_3()
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(self.scroller(
                    scrollbars::Area::Snapshots,
                    list.overflow_y_scroll().flex_1().min_h_0(),
                    cx,
                )),
        )
    }

    fn library_back_button(&self, cx: &Context<Self>) -> Control {
        let ui = self.ui;
        ui.button_variant(
            "library-back-to-savegames",
            "Clear selection",
            noryx_ui::ButtonVariant::Ghost,
            noryx_ui::ControlSize::Default,
            !self.is_busy(),
        )
        .flex_row_reverse()
        .child(Icon::new(IconName::Cancel01).size(16.))
        .flex_shrink_0()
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
        .map(|count| {
            if count == 1 {
                "1\u{a0}customer".into()
            } else {
                format!("{count}\u{a0}customers")
            }
        })
        .unwrap_or_else(|| "Customers: —".into());
    format!("{date} · {customers}")
}
