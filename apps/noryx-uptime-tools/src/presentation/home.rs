//! Local navigation history. Targets are revalidated before opening.
use super::*;
use noryx_ui::icons::IconName;
mod dashboard;
mod shell;

#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) enum Target {
    Snapshot {
        path: PathBuf,
        run: String,
        hash: String,
    },
    Rack {
        library: Option<PathBuf>,
        index: usize,
        project: usize,
        epoch: u64,
        name: String,
        project_name: String,
    },
    Model {
        source: PathBuf,
        package: String,
        version: String,
        id: String,
        category: String,
    },
}
impl Target {
    fn page(&self) -> Page {
        match self {
            Self::Snapshot { .. } => Page::ModManager,
            Self::Rack { .. } => Page::Rack,
            Self::Model { .. } => Page::Explorer,
        }
    }
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Entry {
    target: Target,
    name: String,
    context: String,
    opened: i64,
    pinned: bool,
}
impl Entry {
    fn matches(&self, filter: Option<Page>, query: &str) -> bool {
        filter.is_none_or(|p| self.target.page() == p)
            && [
                &self.name[..],
                &self.context[..],
                self.target.page().navigation().1,
            ]
            .iter()
            .any(|s| s.to_lowercase().contains(query))
    }
    fn time(&self) -> String {
        chrono::DateTime::from_timestamp_millis(self.opened)
            .map(|t| {
                t.with_timezone(&chrono::Local)
                    .format("%d %b · %H:%M")
                    .to_string()
            })
            .unwrap_or_default()
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Overlay {
    Find,
}
const MAX_RECENT: usize = 64;
const HISTORY_LIMIT: u64 = 512 * 1024;
#[derive(serde::Serialize, serde::Deserialize)]
struct History {
    filter: String,
    recent: Vec<Entry>,
}

pub(super) fn relocated_history(
    bytes: &[u8],
    old: &std::path::Path,
    next: &std::path::Path,
) -> anyhow::Result<Vec<u8>> {
    let mut history: History = serde_json::from_slice(bytes)?;
    for item in &mut history.recent {
        if let Target::Rack {
            library: Some(path),
            ..
        } = &mut item.target
            && path == old
        {
            *path = next.to_owned();
        }
    }
    Ok(serde_json::to_vec(&history)?)
}

pub(super) struct Home {
    history_path: Option<PathBuf>,
    pins: scrollbars::ScrollState,
    recent: Vec<Entry>,
    filter: Option<Page>,
    search: Entity<input::TextInput>,
    command: Entity<input::TextInput>,
    command_query: String,
    command_index: usize,
    command_scroll: gpui::ScrollHandle,
    overlay: Option<Overlay>,
    pub(super) pending_model: Option<Target>,
}
impl Home {
    pub(super) fn new(cx: &mut Context<Manager>) -> Self {
        let search =
            cx.new(|cx| input::TextInput::new(cx, "").with_placeholder("Search recent work"));
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        let command = cx.new(|cx| input::TextInput::new(cx, "").with_placeholder("Find command…"));
        cx.observe(&command, |this, input, cx| {
            let query = input.read(cx).value();
            let home = &mut this.home;
            if query != home.command_query {
                query.clone_into(&mut home.command_query);
                home.command_index = 0;
                home.command_scroll.scroll_to_item(0);
                cx.notify();
            }
        })
        .detach();
        Self {
            pins: scrollbars::ScrollState::new(),
            history_path: None,
            recent: Vec::new(),
            filter: None,
            search,
            command,
            command_query: String::new(),
            command_index: 0,
            command_scroll: gpui::ScrollHandle::new(),
            overlay: None,
            pending_model: None,
        }
    }
    pub(super) fn restore(&mut self, path: PathBuf) {
        self.history_path = Some(path.clone());
        let Ok(bytes) = crate::save::bounded_read(&path, HISTORY_LIMIT) else {
            return;
        };
        let Ok(history) = serde_json::from_slice::<History>(&bytes) else {
            return;
        };
        self.filter = match history.filter.as_str() {
            "saves" => Some(Page::ModManager),
            "models" => Some(Page::Explorer),
            "racks" => Some(Page::Rack),
            _ => None,
        };
        self.recent = history.recent.into_iter().take(MAX_RECENT).collect();
    }
    fn persist(&self) {
        if let Some(path) = &self.history_path
            && let Err(err) = self.write_history(path)
        {
            eprintln!("Could not save dashboard history: {err}");
        }
    }
    fn write_history(&self, path: &std::path::Path) -> anyhow::Result<()> {
        use std::io::Write;
        let dir = path
            .parent()
            .ok_or_else(|| anyhow::anyhow!("Home directory missing"))?;
        std::fs::create_dir_all(dir)?;
        crate::save::regular_path(dir)?;
        let filter = match self.filter {
            Some(Page::ModManager) => "saves",
            Some(Page::Explorer) => "models",
            Some(Page::Rack) => "racks",
            _ => "all",
        };
        let bytes = serde_json::to_vec(&History {
            filter: filter.into(),
            recent: self.recent.clone(),
        })?;
        anyhow::ensure!(
            bytes.len() as u64 <= HISTORY_LIMIT,
            "Home history exceeds limit"
        );
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(&bytes)?;
        file.flush()?;
        file.persist(path)?;
        Ok(())
    }
    fn set_filter(&mut self, page: Option<Page>) {
        self.filter = page;
        self.persist();
    }
    pub(super) fn record(&mut self, target: Target, name: String, context: String) {
        let pinned = self
            .recent
            .iter()
            .position(|e| e.target == target)
            .is_some_and(|i| self.recent.remove(i).pinned);
        self.recent.insert(
            0,
            Entry {
                target,
                name,
                context,
                opened: chrono::Utc::now().timestamp_millis(),
                pinned,
            },
        );
        if self.recent.len() > MAX_RECENT {
            let last = self
                .recent
                .iter()
                .rposition(|e| !e.pinned && e.target != self.recent[0].target)
                .unwrap_or(MAX_RECENT);
            self.recent.remove(last);
        }
        self.persist();
    }
    fn pin(&mut self, target: &Target) {
        if let Some(item) = self.recent.iter_mut().find(|e| &e.target == target) {
            item.pinned = !item.pinned;
            self.persist();
        }
    }
}
impl Manager {
    pub(super) fn remember_snapshot(&mut self) {
        let (Some(path), Some(save), Some(run)) =
            (&self.selected_save, &self.loaded, &self.selected_run)
        else {
            return;
        };
        let Some(entry) = self
            .discovery
            .saves
            .iter()
            .find(|e| &e.path == path && e.run_key() == *run)
        else {
            return;
        };
        self.home.record(
            Target::Snapshot {
                path: path.clone(),
                run: run.clone(),
                hash: save.source_hash.clone(),
            },
            if entry.thread_name.is_empty() {
                save_name(entry)
            } else {
                entry.thread_name.clone()
            },
            format!(
                "{}  ·  {}  ·  {}",
                entry.scenario,
                save_name(entry),
                money(entry.cash)
            ),
        );
    }
    pub(super) fn home_notice(&mut self, message: &str, cx: &mut Context<Self>) {
        self.error = true;
        self.status = message.into();
        cx.notify();
    }
    fn resume_work(&mut self, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() || self.header.dragged || self.page != Page::Home {
            return;
        }
        self.navigate(target.page(), window, cx);
        match target {
            Target::Snapshot { path, run, hash } => {
                if self.selected_save.as_ref() == Some(&path)
                    && self.selected_run.as_ref() == Some(&run)
                    && self.loaded.as_ref().is_some_and(|s| s.source_hash == hash)
                {
                    self.remember_snapshot();
                } else if self.has_editor_changes() {
                    self.home_notice("Your current snapshot has unsaved changes. Save or discard them before opening another snapshot.",cx);
                } else if self
                    .discovery
                    .saves
                    .iter()
                    .any(|e| e.path == path && e.run_key() == run)
                    && path.is_file()
                {
                    self.select_exact(path, Some(hash), cx);
                } else {
                    self.home_notice(
                        "Snapshot no longer available. Refresh Savegames and choose a snapshot.",
                        cx,
                    );
                }
            }
            Target::Rack { .. } => self.home_rack(Some(target), false, cx),
            Target::Model { .. } => {
                self.home.pending_model = Some(target);
                self.resume_model(cx);
            }
        }
    }
    fn launch_rack(&mut self, create: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() || self.header.dragged {
            return;
        }
        self.navigate(Page::Rack, window, cx);
        self.home_rack(None, create, cx);
    }
    fn drafts(&self) -> Vec<(Page, String)> {
        let mut items = Vec::new();
        if self.has_editor_changes() {
            let name = self
                .discovery
                .saves
                .iter()
                .find(|e| Some(&e.path) == self.selected_save.as_ref())
                .map(save_name)
                .unwrap_or_else(|| "Current snapshot".into());
            items.push((Page::ModManager, name));
        }
        if let Some(name) = self.planner.draft_name() {
            items.push((Page::Rack, name.to_owned()));
        }
        items
    }
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    use super::{Overlay, editor_regression};
    use super::{Page, Target};
    use gpui::TestAppContext;
    #[cfg(windows)]
    use gpui::{IntoElement, Modifiers, point, px, size};
    fn rack(index: usize) -> Target {
        Target::Rack {
            library: None,
            index,
            project: 0,
            epoch: 0,
            name: format!("Rack {index}"),
            project_name: "Studio".into(),
        }
    }

    #[cfg(windows)]
    #[gpui::test]
    fn resume_snapshot_panel_uses_matching_metadata_and_pin_keeps_time(cx: &mut TestAppContext) {
        let (view, cx) = editor_regression::fixture(cx);
        let opened = view.update(cx, |v, _| {
            v.page = Page::Home;
            let name = "Synthetic";
            v.discovery.saves.push(crate::discovery::SaveEntry {
                path: v.selected_save.clone().unwrap(),
                label: name.into(),
                modified_secs: 0,
                name: name.into(),
                thread_id: v.selected_run.clone().unwrap(),
                thread_name: name.into(),
                scenario: name.into(),
                site: "Campus".into(),
                cash: Some(1000.),
                day: Some(3),
                modded: Some(false),
                customer_count: None,
            });
            v.remember_snapshot();
            v.home.recent[0].opened
        });
        for (width, height) in [(1366., 768.), (1920., 1080.), (2560., 1440.)] {
            let bounds = size(px(width), px(height));
            cx.simulate_resize(bounds);
            cx.draw(point(px(0.), px(0.)), bounds, |_, _| {
                view.clone().into_any_element()
            });
            let pin = cx.debug_bounds("resume-pin").unwrap();
            let facts = cx.debug_bounds("resume-facts").unwrap();
            assert!(facts.bottom() <= pin.top());
            assert!(pin.bottom() <= cx.debug_bounds("home-resume").unwrap().bottom());
        }
        let pin = cx.debug_bounds("resume-pin").unwrap();
        cx.simulate_click(pin.center(), Modifiers::default());
        view.read_with(cx, |v, _| {
            assert!(v.home.recent[0].pinned);
            assert_eq!(v.home.recent[0].opened, opened);
            assert!(v.page == Page::Home);
        });
    }

    #[cfg(windows)]
    #[gpui::test]
    fn home_recent_pins_filters_and_snapshot_survive_navigation(cx: &mut TestAppContext) {
        let (view, cx) = editor_regression::fixture(cx);
        view.update(cx, |v, _| {
            v.home.record(rack(0), "Rack A".into(), "Studio".into());
            v.home.record(rack(1), "Rack B".into(), "Elsewhere".into());
            v.home.pin(&rack(0));
            assert!(v.home.recent[0].target == rack(1));
            let a = &v.home.recent[1];
            assert!(
                a.matches(Some(Page::Rack), "studio") && !a.matches(Some(Page::Explorer), "rack")
            );
            assert!(a.pinned);
            v.home.record(rack(0), "Rack A".into(), "Studio".into());
            assert!(v.home.recent.len() == 2 && v.home.recent[0].pinned);
            v.home.pin(&rack(0));
            assert!(!v.home.recent[0].pinned);
        });
        let home = cx.debug_bounds("menu-home").unwrap();
        cx.simulate_click(home.center(), Modifiers::default());
        editor_regression::draw(&view, cx);
        view.read_with(cx, |v, _| {
            assert!(v.page == Page::Home);
            assert!(v.has_editor_changes());
            assert!(v.drafts().iter().any(|(p, _)| *p == Page::ModManager));
        });
        let mods = cx.debug_bounds("menu-mods").unwrap();
        cx.simulate_click(mods.center(), Modifiers::default());
        view.read_with(cx, |v, _| {
            assert!(v.page == Page::ModManager);
            assert!(v.loaded.is_some() && v.additions.contains("synthetic.pending"));
        });
    }

    #[cfg(windows)]
    #[gpui::test]
    fn home_stale_targets_preserve_unfinished_work(cx: &mut TestAppContext) {
        let (view, cx) = editor_regression::fixture(cx);
        cx.update(|window, cx| {
            view.update(cx, |v, cx| {
                let stale = Target::Snapshot {
                    path: "missing.save".into(),
                    run: "run".into(),
                    hash: "different".into(),
                };
                v.page = Page::Home;
                v.resume_work(stale.clone(), window, cx);
                assert!(v.error && v.status.contains("unsaved") && v.loaded.is_some());
                v.additions.clear();
                v.page = Page::Home;
                v.resume_work(stale, window, cx);
                assert!(v.error && v.status.contains("no longer") && v.home.recent.is_empty());
                v.page = Page::Explorer;
                v.home.pending_model = Some(Target::Model {
                    source: "missing".into(),
                    package: "absent".into(),
                    version: "0".into(),
                    id: "sku".into(),
                    category: "Server".into(),
                });
                v.resume_model(cx);
                assert!(
                    v.home.pending_model.is_none()
                        && v.error
                        && v.status.contains("Model unavailable")
                );
            })
        });
    }

    #[cfg(windows)]
    #[gpui::test]
    fn home_islands_and_controls_fit_window(cx: &mut TestAppContext) {
        cx.update(super::input::bind);
        let (view, cx) = editor_regression::fixture(cx);
        view.update(cx, |v, _| {
            v.page = Page::Home;
            v.additions.clear();
            v.selected_save = None;
            v.loaded = None;
            assert!(v.home.recent.is_empty());
        });
        for (width, height) in [
            (900., 700.),
            (1120., 720.),
            (1366., 768.),
            (1440., 900.),
            (1600., 900.),
            (1920., 1080.),
            (2560., 1440.),
        ] {
            let bounds = size(px(width), px(height));
            cx.simulate_resize(bounds);
            cx.draw(point(px(0.), px(0.)), bounds, |_, _| {
                view.clone().into_any_element()
            });
            let resume = cx.debug_bounds("home-resume").unwrap();
            let start = cx.debug_bounds("home-start-panel").unwrap();
            assert!((resume.right() + px(8.) - start.left()).abs() < px(1.));
            assert_eq!(resume.size.height, px(322.));
            assert_eq!(resume.top(), start.top());
            assert_eq!(resume.top(), px(64.));
            assert_eq!(
                cx.debug_bounds("home-primary").unwrap().size.height,
                px(32.)
            );
            assert_eq!(
                cx.debug_bounds("home-projects").unwrap().size.height,
                px(32.)
            );
            assert_eq!(
                cx.debug_bounds("home-activity-icon").unwrap().size,
                size(px(32.), px(32.))
            );
            for id in [
                "home-shortcut-menu-mods",
                "home-shortcut-menu-scenarios",
                "home-shortcut-menu-sandbox",
                "home-shortcut-menu-planner",
                "home-shortcut-menu-explorer",
            ] {
                let shortcut = cx.debug_bounds(id).unwrap();
                assert_eq!(shortcut.size.height, px(52.));
                assert!(shortcut.bottom() <= start.bottom());
            }
            assert_eq!(
                cx.debug_bounds("menu-updates").unwrap().top(),
                px(height - 32.)
            );
            assert_eq!(
                cx.debug_bounds("tools-status-bar").unwrap().top(),
                px(height - 40.)
            );
            assert!((start.size.width - px((width * 0.27).clamp(350., 540.))).abs() < px(1.));
            let controls = cx.debug_bounds("tools-window-controls").unwrap();
            let search = cx.debug_bounds("find-command").unwrap();
            assert!(search.right() < controls.left() && controls.right() <= px(width));
            assert!(cx.debug_bounds("menu-updates").unwrap().top() > resume.bottom());
        }
        let find = cx.debug_bounds("find-command").unwrap();
        cx.simulate_keystrokes("ctrl-k");
        editor_regression::draw(&view, cx);
        let initial = cx.debug_bounds("command-panel").unwrap();
        cx.simulate_keystrokes("up");
        view.read_with(cx, |v, cx| {
            assert_eq!(v.home.command_index + 1, v.commands(cx).len())
        });
        cx.simulate_keystrokes("down down");
        view.read_with(cx, |v, _| assert_eq!(v.home.command_index, 1));
        cx.simulate_keystrokes("r a c k");
        editor_regression::draw(&view, cx);
        assert_eq!(cx.debug_bounds("command-panel").unwrap(), initial);
        view.read_with(cx, |v, _| assert_eq!(v.home.command_index, 0));
        view.read_with(cx, |v, cx| {
            assert_eq!(v.home.command.read(cx).value(), "rack")
        });
        view.read_with(cx, |v, _| assert!(v.home.overlay == Some(Overlay::Find)));
        editor_regression::draw(&view, cx);
        cx.simulate_keystrokes("escape");
        view.read_with(cx, |v, _| assert!(v.home.overlay.is_none()));
        cx.simulate_click(find.center(), Modifiers::default());
        editor_regression::draw(&view, cx);
        cx.simulate_keystrokes("s e t t i n g s x up down enter");
        view.read_with(cx, |v, cx| {
            assert!(v.commands(cx).is_empty() && v.home.overlay.is_some())
        });
        cx.simulate_keystrokes("backspace");
        view.update(cx, |v, cx| {
            assert!(v.home.overlay == Some(Overlay::Find));
            assert_eq!(v.home.command.read(cx).value(), "settings");
            assert_eq!(v.commands(cx).len(), 1);
        });
        editor_regression::draw(&view, cx);
        cx.simulate_keystrokes("ctrl-a s");
        let index = view.read_with(cx, |v, cx| {
            v.commands(cx)
                .iter()
                .position(|(page, _)| *page == Page::Settings)
                .unwrap()
        });
        assert!(index > 0);
        for _ in 0..index {
            cx.simulate_keystrokes("down");
        }
        view.read_with(cx, |v, cx| {
            assert!(v.commands(cx)[v.home.command_index].0 == Page::Settings);
        });
        cx.simulate_keystrokes("enter");
        view.read_with(cx, |v, _| {
            assert!(v.page == Page::Settings && v.home.overlay.is_none())
        });
    }

    #[gpui::test]
    fn history_survives_restart_and_handles_bad_data(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("home.json");
        let (first, cx) = cx.add_window_view(super::Manager::test_window);
        first.update(cx, |v, _| {
            v.home.restore(path.clone());
            v.home.record(rack(0), "First".into(), "Studio".into());
            v.home.pin(&rack(0));
            for i in 1..70 {
                v.home.record(rack(i), format!("Rack {i}"), "Studio".into());
            }
            v.home.set_filter(Some(Page::Rack));
        });
        first.update(cx, |v, cx| {
            let mut next = super::Home::new(cx);
            next.restore(path.clone());
            assert!(next.filter == Some(Page::Rack));
            assert_eq!(next.recent.len(), super::MAX_RECENT);
            assert!(next.recent[0].target == rack(69));
            assert!(
                next.recent
                    .last()
                    .is_some_and(|e| e.pinned && e.target == rack(0))
            );
            assert_eq!(next.recent[0].opened, v.home.recent[0].opened);
            std::fs::write(&path, b"{").unwrap();
            let mut clean = super::Home::new(cx);
            clean.restore(path);
            assert!(clean.recent.is_empty());
        });
    }
    #[test]
    fn home_target_identity_rejects_reused_positions_and_other_snapshots() {
        let mut changed = rack(2);
        if let Target::Rack { epoch, .. } = &mut changed {
            *epoch += 1;
        }
        assert!(changed != rack(2));
        let snapshot = |hash: &str| Target::Snapshot {
            path: "a.save".into(),
            run: "run".into(),
            hash: hash.into(),
        };
        assert!(snapshot("first") != snapshot("second"));
    }
}
