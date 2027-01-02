//! GPUI application state and asynchronous save operations. Presentation lives in ui/views.rs.
use crate::{
    discovery::{self, Discovery, SaveEntry},
    packs::{self, Pack},
    plan, save,
};
use anyhow::Result;
use gpui::{prelude::*, *};
use motion::Control;
use noryx_uptime_ui::UptimeComponents;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};
use theme::Ui;

// Tokens from the user's Immortal color map. Muted text is the font token at 65% opacity.
use noryx_ui::tokens::*;

use noryx_ui::Assets;

actions!(
    manager,
    [
        Refresh,
        Preview,
        SaveVariant,
        CaptureScreenshot,
        ConfirmUpdate,
        CancelUpdate,
        CancelFolder,
        BrowseFolder
    ]
);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    ModManager,
    Sandbox,
    Scenarios,
    Explorer,
    Rack,
    Settings,
    Diagnostics,
    Updates,
}

impl Page {
    fn visible(self) -> bool {
        self != Self::Diagnostics || cfg!(feature = "diagnostics")
    }
}

struct Manager {
    initial_discovery: bool,
    home: home::Home,
    discovery: Discovery,
    sources_open: bool,
    mod_index: std::sync::Arc<mod_index::CatalogIndex>,
    selected_save: Option<PathBuf>,
    pending_save: Option<PathBuf>,
    legacy_source: Option<PathBuf>,
    inspection: Option<save::inspection::Report>,
    loaded: Option<save::Save>,
    installed: Vec<Pack>,
    installed_window: card_window::CardWindow,
    registered_window: card_window::CardWindow,
    alternatives: Vec<Pack>,
    additions: BTreeSet<String>,
    removals: BTreeSet<String>,
    removal_blocks: BTreeMap<String, String>,
    dependency_blocks: BTreeMap<String, String>,
    selected_run: Option<String>,
    plan: Option<plan::Plan>,
    review_open: bool,
    operation: Option<loading::Operation>,
    activity_id: u64,
    folder_picker: Option<folder_picker::Picker>,
    folder_sequence: u64,
    activity: crate::progress::Checklist,
    avatars: BTreeMap<String, PathBuf>,
    avatars_enabled: bool,
    settings_section: settings::Section,
    status: String,
    error: bool,
    page: Page,
    previous_page: Option<Page>,
    page_started: Option<std::time::Instant>,
    previous_settings: Option<settings::Section>,
    settings_started: Option<std::time::Instant>,
    previous_library: Option<layout::LibraryPage>,
    library_started: Option<std::time::Instant>,
    after_load_notice: Option<String>,
    focus: FocusHandle,
    creator: creator::Creator,
    runs: runs::Runs,
    ui: Ui,
    preferences: theme::Preferences,
    applied_caption: Option<bool>,
    library_page: layout::LibraryPage,
    library_transition: u64,
    planner: planner::Planner,
    explorer: explorer::Explorer,
    library_search: Entity<input::TextInput>,
    mod_search: Entity<input::TextInput>,
    mod_query: String,
    library_query: String,
    library_search_open: bool,
    snapshot_formats: BTreeMap<(PathBuf, u64), String>,
    library_beta: Option<bool>,
    mod_status_pending: BTreeSet<PathBuf>,
    mod_status_generation: u64,
    scrolls: [scrollbars::ScrollState; 18],
    diagnostics: diagnostics_ui::State,
    select: select::State,
    dialog_key: Option<dialogs::Key>,
    header: noryx_ui::header::HeaderGesture,
    updater: updater::Updater,
    editor: editor_ui::Editor,
    notifications: Option<Entity<noryx_ui::catalog::notifications::NotificationList>>,
    catalog_theme: Option<Ui>,
    viewport_width: f32,
}

fn money(value: Option<f64>) -> String {
    let Some(value) = value.filter(|v| v.is_finite()) else {
        return "Balance unavailable".into();
    };
    let digits = format!("{:.0}", value.abs());
    let mut grouped = String::new();
    for (index, ch) in digits.chars().enumerate().take(32) {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!("{}${grouped}", if value < 0. { "−" } else { "" })
}

fn pretty_id(id: &str) -> String {
    let known = match id {
        "com.noryx.hardware.arm" => Some("NORYX ARM"),
        "com.noryx.hardware.servers" => Some("NORYX Server Collection"),
        "com.noryx.hardware.network" => Some("NORYX Networking"),
        "com.noryx.gaming" => Some("NORYX Game Hosting"),
        "com.noryx.ai" => Some("NORYX AI"),
        "com.noryx.hardware.hyperscale" => Some("NORYX Hyperscale"),
        "com.noryx.hardware.modular" => Some("NORYX Modular"),
        "com.noryx.hardware.proline" => Some("NORYX ProLine"),
        "com.noryx.hardware.powercore" => Some("NORYX PowerCore"),
        "com.noryx.hardware.internet-age" => Some("NORYX Internet Age"),
        "com.noryx.hardware.bare-metal" => Some("NORYX Bare Metal"),
        "com.noryx.rack.utilities" => Some("NORYX Rack Utilities"),
        "com.noryx.opencase" => Some("NORYX Open Case"),
        "com.noryx.ion" => Some("NORYX ION"),
        "com.noryx.fun" => Some("NORYX Fun"),
        "com.noryx.scenarios" => Some("NORYX Scenario Pack"),
        "com.noryx.operations" => Some("NORYX Operations"),
        _ => None,
    };
    if let Some(name) = known {
        return name.to_owned();
    }
    id.strip_prefix("com.noryx.")
        .map(|v| format!("NORYX {}", v.replace(['.', '-'], " ")))
        .unwrap_or_else(|| id.to_owned())
}

fn save_name(entry: &SaveEntry) -> String {
    let name = &entry.name;
    if name.starts_with("autosave-") && name.len() >= 24 {
        let digits = &name[9..];
        if digits.is_ascii() && digits.len() >= 15 {
            return format!(
                "Auto-save · {}/{}/{}  {}:{}",
                &digits[0..4],
                &digits[4..6],
                &digits[6..8],
                &digits[9..11],
                &digits[11..13]
            );
        }
    }
    name.clone()
}

impl Manager {
    fn is_busy(&self) -> bool {
        self.operation.is_some()
            || self.folder_picker.is_some()
            || self.library_pending()
            || self.planner.placing()
            || self.planner.confirming()
    }

    fn new(window: &mut Window, cx: &mut Context<Self>, appearance: WindowAppearance) -> Self {
        let mut manager =
            Self::with_preferences(window, cx, appearance, theme::Preferences::load());
        if cfg!(feature = "diagnostics") {
            manager.watch_diagnostics_inputs(cx);
            manager.diagnostics_timer(cx);
        }
        manager.schedule_updates(cx);
        manager.page = Page::Home;
        manager.connect_library(cx);
        manager.initial_discovery = true;
        manager.refresh(cx);
        manager
    }

    fn with_preferences(
        window: &mut Window,
        cx: &mut Context<Self>,
        appearance: WindowAppearance,
        preferences: theme::Preferences,
    ) -> Self {
        let ui = Ui(noryx_ui::Theme::new(
            preferences.appearance.dark(appearance),
            noryx_ui::Accent::Blue,
        ));
        ui.install(cx);
        if !cx.has_global::<noryx_ui::catalog::controls::Theme>() {
            noryx_ui::catalog::init(cx);
        }
        noryx_ui::catalog::apply_theme(ui.0, window, cx);
        let mod_search = cx.new(|cx| input::TextInput::new(cx, "").with_placeholder("Filter mods"));
        cx.observe(&mod_search, |this, search, cx| {
            let query = search.read(cx).value().trim().to_lowercase();
            if this.mod_query != query {
                this.mod_query = query;
                this.scroll_to_start(scrollbars::Area::Installed);
                cx.notify();
            }
        })
        .detach();
        let library_search =
            cx.new(|cx| input::TextInput::new(cx, "").with_placeholder("Search savegames…"));
        cx.observe(&library_search, |this, search, cx| {
            let query: String = search.read(cx).value().trim().chars().take(256).collect();
            if this.library_query != query {
                this.library_query = query;
                this.scroll_to_start(scrollbars::Area::Groups);
                cx.notify();
            }
        })
        .detach();
        let select = select::State::new(
            preferences.appearance,
            preferences.designer_view(),
            window,
            cx,
        );
        Self {
            discovery: Discovery::default(),
            sources_open: false,
            mod_index: Default::default(),
            selected_save: None,
            pending_save: None,
            legacy_source: None,
            inspection: None,
            loaded: None,
            installed: Vec::new(),
            installed_window: Default::default(),
            registered_window: Default::default(),
            alternatives: Vec::new(),
            additions: BTreeSet::new(),
            removals: BTreeSet::new(),
            removal_blocks: BTreeMap::new(),
            dependency_blocks: BTreeMap::new(),
            selected_run: None,
            plan: None,
            review_open: false,
            operation: None,
            activity_id: 0,
            folder_picker: None,
            folder_sequence: 0,
            activity: crate::progress::Checklist::default(),
            avatars: BTreeMap::new(),
            avatars_enabled: preferences.avatars,
            settings_section: settings::Section::General,
            status: "Finding Uptime and your save library…".into(),
            error: false,
            page: Page::ModManager,
            previous_page: None,
            page_started: None,
            previous_settings: None,
            settings_started: None,
            previous_library: None,
            library_started: None,
            after_load_notice: None,
            focus: {
                let focus = cx.focus_handle();
                focus.focus(window);
                focus
            },
            creator: creator::Creator::new(window, cx),
            runs: runs::Runs::new(cx),
            ui,
            preferences,
            applied_caption: None,
            library_page: layout::LibraryPage::Savegames,
            library_transition: 0,
            explorer: explorer::Explorer::new(cx),
            planner: planner::Planner::new(cx),
            library_search,
            mod_search,
            mod_query: String::new(),
            library_query: String::new(),
            library_search_open: false,
            snapshot_formats: BTreeMap::new(),
            library_beta: None,
            mod_status_pending: BTreeSet::new(),
            mod_status_generation: 0,
            scrolls: std::array::from_fn(|_| scrollbars::ScrollState::new()),
            select,
            dialog_key: None,
            initial_discovery: false,
            home: home::Home::new(cx),
            header: noryx_ui::header::HeaderGesture::default(),
            updater: updater::Updater::default(),
            editor: editor_ui::Editor::new(window, cx),
            notifications: None,
            catalog_theme: None,
            viewport_width: 1600.,
            diagnostics: diagnostics_ui::State::new(cx),
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        self.mod_status_generation = self.mod_status_generation.wrapping_add(1);
        self.mod_status_pending.clear();
        self.snapshot_formats.clear();
        let progress = self.begin_activity(loading::Operation::Discover, cx);
        self.status = "Refreshing your save library…".into();
        self.error = false;
        self.plan = None;
        let preferred = self.preferences.game_folder.clone();
        let task = cx.background_spawn(async move {
            drop(progress.try_send("Detecting Steam libraries, Uptime and saved snapshots".into()));
            let mut result = discovery::detect_with_progress(&|message| {
                drop(progress.try_send(message.to_owned()));
            });
            if let Some(path) = preferred {
                result.select_game(&path);
            }
            drop(progress.try_send(format!(
                "Found {} snapshots and {} mod locations",
                result.saves.len(),
                result.mods.len()
            )));
            result
        });
        cx.spawn(async move |this, cx| {
            let detected = task.await;
            let _ = this.update(cx, |this, cx| {
                this.discovery = detected;
                this.restore_custom_roots();
                this.start_index(cx);
                this.operation = None;
                this.loaded = None;
                this.installed.clear();
                this.additions.clear();
                this.removals.clear();
                this.removal_blocks.clear();
                this.dependency_blocks.clear();
                this.selected_save = None;
                this.pending_save = None;
                this.legacy_source = None;
                this.selected_run = None;
                this.browse_library(layout::LibraryPage::Savegames, cx);
                this.inspect_snapshot_status(cx);
                this.status = "Choose a save from the library to manage its mods.".into();
                if this.discovery.game.is_none() {
                    this.status =
                        "Uptime was not found. Open Settings to choose its folder.".into();
                }
                this.initial_discovery = false;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn select(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.select_exact(path, None, cx);
    }
    fn select_exact(&mut self, path: PathBuf, expected: Option<String>, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        self.selected_run = self
            .discovery
            .saves
            .iter()
            .find(|e| e.path == path)
            .map(|e| e.run_key());
        self.selected_save = None;
        self.inspection = None;
        self.pending_save = Some(path.clone());
        self.legacy_source = None;
        self.browse_library(layout::LibraryPage::Snapshots, cx);
        self.loaded = None;
        self.editor.source = None;
        self.editor.section = editor_ui::Section::General;
        self.additions.clear();
        self.removals.clear();
        self.removal_blocks.clear();
        self.dependency_blocks.clear();
        self.plan = None;
        self.installed.clear();
        self.alternatives.clear();
        let sdk = self.discovery.sdk.clone().unwrap_or_default();
        let progress = self.begin_activity(loading::Operation::Read, cx);
        let activity_id = self.activity_id;
        let minimum_display = cx.background_executor().timer(loading::MINIMUM_DISPLAY);
        self.error = false;
        self.status = "Reading the save and installed mods…".into();
        let completion_notice = self.after_load_notice.take();
        let game = self.discovery.game.clone();
        let index = self.ensure_index(cx);
        let task = cx.background_spawn(async move {
            drop(progress.try_send("Reading saved mod registrations and world summary".into()));
            crate::progress::phase(
                &|message| {
                    drop(progress.try_send(message.to_owned()));
                },
                "read",
                "Reading saved registrations",
            );
            let save = save::read_editor(&path, game.as_deref())?;
            anyhow::ensure!(
                expected.is_none_or(|hash| hash == save.source_hash),
                "This snapshot has changed. Choose a snapshot in the savegame editor."
            );
            crate::progress::phase(
                &|message| {
                    drop(progress.try_send(message.to_owned()));
                },
                "scan",
                "Matching installed packages",
            );
            let inventory = index.read();
            crate::progress::phase(
                &|message| {
                    drop(progress.try_send(message.to_owned()));
                },
                "references",
                "Checking saved equipment references",
            );
            let mod_index::EditorPacks {
                installed,
                alternatives,
                blocks,
            } = inventory.for_save(&save, &sdk);
            let analysis = save::analysis::Analysis::read(&save);
            Ok::<_, anyhow::Error>((path, save, installed, alternatives, blocks, analysis))
        });
        cx.spawn(async move |this, cx| {
            let result = loading::present_activity(task, minimum_display).await;
            let _ = this.update(cx, |this, cx| {
                if this.activity_id != activity_id
                    || !matches!(this.operation, Some(loading::Operation::Read))
                {
                    return;
                }
                this.operation = None;
                let attempted = this.pending_save.take();
                match result {
                    Ok((path, save, installed, alternatives, blocks, analysis)) => {
                        this.selected_save = Some(path);
                        if let Some(entry) = this
                            .discovery
                            .saves
                            .iter_mut()
                            .find(|entry| Some(&entry.path) == this.selected_save.as_ref())
                        {
                            entry.modded = crate::library::modded_marker(&save);
                        }
                        this.loaded = Some(save);
                        this.remember_snapshot();
                        this.initialize_editor(analysis, cx);
                        this.removal_blocks = blocks;
                        this.installed = installed;
                        this.alternatives = alternatives;
                        this.refresh_dependency_guards();
                        this.status = completion_notice.unwrap_or_else(|| {
                            "Snapshot loaded. Choose its settings from the sidebar.".into()
                        });
                        this.load_avatars(cx);
                    }
                    Err(error) => {
                        this.selected_save = None;
                        this.loaded = None;
                        this.inspection = error.downcast_ref::<save::inspection::Report>().cloned();
                        this.legacy_source =
                            error.downcast_ref::<save::LegacyFormat>().and(attempted);
                        this.fail(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn fail(&mut self, error: anyhow::Error) {
        self.status = format!("{error:#}");
        self.error = true;
        self.plan = None;
    }

    fn toggle(&mut self, id: String, cx: &mut Context<Self>) {
        if self.is_busy()
            || self
                .loaded
                .as_ref()
                .is_some_and(|s| s.active.iter().any(|p| p.id == id))
        {
            return;
        }
        if !self.additions.remove(&id) {
            self.additions.insert(id);
        }
        self.refresh_dependency_guards();
        self.plan = None;
        self.error = false;
        self.status = "Preview your additions before saving a new variant.".into();
        cx.notify();
    }

    fn toggle_remove(&mut self, id: String, cx: &mut Context<Self>) {
        if self.is_busy()
            || (!self.removals.contains(&id) && self.removal_reason(&id).is_some())
            || !self.installed.iter().any(|p| p.manifest.id == id)
            || !self
                .loaded
                .as_ref()
                .is_some_and(|saved| saved.active.iter().any(|pack| pack.id == id))
        {
            return;
        }
        if !self.removals.remove(&id) {
            self.removals.insert(id);
        }
        self.refresh_dependency_guards();
        self.plan = None;
        self.error = false;
        self.status = "Removal affects the new variant only. Used content and dependencies are checked before writing.".into();
        cx.notify();
    }

    fn preview(&mut self, scripts: BTreeSet<String>, cx: &mut Context<Self>) {
        if self.is_busy() || !self.editor_ready() {
            return;
        }
        let (title, cash) = match self.editor_draft() {
            Ok(draft) => draft,
            Err(error) => {
                self.fail(error);
                cx.notify();
                return;
            }
        };
        let Some(source) = self.selected_save.clone() else {
            return;
        };
        let has_mods = !self.additions.is_empty() || !self.removals.is_empty();
        if has_mods && self.discovery.sdk.is_none() {
            self.fail(anyhow::anyhow!(
                "Choose your Uptime folder in Settings first"
            ));
            cx.notify();
            return;
        }
        let sdk = self.discovery.sdk.clone().unwrap_or_default();
        let expected = self.loaded.as_ref().expect("Selected snapshot").raw.clone();
        let beta_edits = self.editor.beta.edits();
        let installed = self.installed.clone();
        let ids: Vec<_> = self.additions.iter().cloned().collect();
        let removals: Vec<_> = self.removals.iter().cloned().collect();
        let progress = self.begin_activity(loading::Operation::Review, cx);
        let serial = self.activity_id;
        let minimum = cx.background_executor().timer(loading::MINIMUM_DISPLAY);
        self.error = false;
        self.plan = None;
        self.status = "Reviewing all snapshot changes…".into();
        let task = cx.background_spawn(async move {
            let mut plan = plan::prepare_editor(
                &source,
                &sdk,
                &installed,
                &ids,
                &removals,
                cash,
                &|message| {
                    let _ = progress.try_send(message.to_owned());
                },
            )?;
            if !beta_edits.is_empty() {
                plan.apply_beta(&beta_edits)?;
            }
            anyhow::ensure!(
                plan.matches_source(&expected),
                "Source changed; select the snapshot again"
            );
            if plan.selected.iter().any(|p| p.manifest.uses_lua()) {
                let cache = crate::avatars::cache_directory()
                    .ok_or_else(|| anyhow::anyhow!("No local cache for private Lua verification"))?
                    .with_file_name("runs");
                plan.verify_scripts(&scripts, &cache, &|message| {
                    let _ = progress.try_send(message.to_owned());
                })?;
            }
            plan.report["editor_title"] = title.into();
            Ok::<_, anyhow::Error>(plan)
        });
        cx.spawn(async move |this,cx| {
            let result=loading::present_activity(task,minimum).await;
            let _=this.update(cx,|this,cx| {
                if this.activity_id!=serial || !matches!(this.operation,Some(loading::Operation::Review)) {return;}
                this.operation=None;
                match result {
                    Ok(plan)=>{this.plan=Some(plan);this.status="Review passed. Save snapshot applies all confirmed changes to one new copy.".into();}
                    Err(error)=>this.fail(error),
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    fn save_variant(&mut self, cx: &mut Context<Self>) {
        if self.is_busy() || self.plan.is_none() {
            return;
        }
        let Some(source) = self.selected_save.clone() else {
            return;
        };
        if !self.editor_ready() {
            return;
        }
        let Some(title) = self
            .plan
            .as_ref()
            .and_then(|plan| plan.report["editor_title"].as_str())
            .map(str::to_owned)
        else {
            return;
        };
        match plan::automatic_edited_output(&source, &title) {
            Ok(output) => self.write(output.path, output.title, cx),
            Err(error) => {
                self.fail(error);
                cx.notify();
            }
        }
    }

    fn write(&mut self, output: PathBuf, title: String, cx: &mut Context<Self>) {
        let Some(plan) = self.plan.take() else {
            return;
        };
        let progress = self.begin_activity(loading::Operation::Save, cx);
        let serial = self.activity_id;
        let minimum = cx.background_executor().timer(loading::MINIMUM_DISPLAY);
        self.status = "Creating your new variant and original backup…".into();
        let task = cx.background_spawn(async move {
            plan::commit_with_progress(&plan, &output, Some(&title), &|message| {
                drop(progress.try_send(message.to_owned()));
            })
            .map(|_| output)
        });
        cx.spawn(async move |this, cx| {
            let result = loading::present_activity(task,minimum).await;
            let _ = this.update(cx, |this, cx| {
                if this.activity_id!=serial || !matches!(this.operation,Some(loading::Operation::Save)) { return; }
                this.operation = None;
                match result {
                    Ok(path) => {
                        this.after_load_notice = Some("Snapshot saved with all reviewed changes and a verified original backup. Enable any added mods in Uptime before loading it.".into());
                        this.additions.clear();
                        this.removals.clear();
                        let mut entry = discovery::external_save(path.clone());
                        entry.modded = Some(true);
                        this.discovery.saves.insert(0, entry);
                        this.select(path, cx);
                    }
                    Err(error) => this.fail(error),
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    fn choose_folder(&mut self, game: bool, window: &mut Window, cx: &mut Context<Self>) {
        if cfg!(target_os = "linux") {
            self.open_folder_picker(game, window, cx);
            return;
        }
        let dialog = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = dialog.await;
            drop(this.update(cx, |this, cx| {
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.first()
                            && let Err(error) = this.apply_folder(path.clone(), game, cx)
                        {
                            this.fail(error);
                        }
                    }
                    Ok(Ok(None)) => {}
                    Ok(Err(error)) => this.fail(error.context("Could not open the folder dialog")),
                    Err(error) => {
                        this.fail(anyhow::anyhow!("Folder dialog did not complete: {error}"))
                    }
                }
                cx.notify();
            }));
        })
        .detach();
    }
}

mod beta_ui;
mod capture;
mod card_window;
mod compatibility_ui;
mod creator;
mod dependencies;
#[cfg(windows)]
mod diagnostics_ui;
#[cfg(not(windows))]
#[path = "presentation/diagnostics_unavailable.rs"]
mod diagnostics_ui;
mod editor_ui;
mod explorer;
mod folder_picker;
mod home;
mod insights;
mod inventory_ui;
mod islands;
mod mod_index;
mod navigation;
mod notices;
mod numeric;
mod planner;
mod runs;
mod site_art;
mod sources;
mod startup;
mod status_bar;
use noryx_ui::input;
mod layout;
#[cfg(windows)]
mod layout_check;
mod library_view;
mod loading;
mod mod_cards;
use noryx_ui::motion;
mod dialogs;
mod scrollbars;
mod select;
mod settings;
mod snapshot_review;
mod theme;
mod update_page;
mod updater;
#[cfg(all(test, target_os = "linux"))]
mod updater_regression;
mod views;
mod widgets;
impl Render for Manager {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.viewport_width = f32::from(window.viewport_size().width);
        self.sync_theme(window, cx);
        window.set_rem_size(px(16.));
        self.sync_editor(cx);
        self.sync_inventory_query(cx);
        self.sync_catalog_source(window, cx);
        self.sync_select_controls(cx);
        self.sync_hologram(cx);
        if !cx.has_global::<noryx_ui::catalog::controls::Theme>() {
            noryx_ui::catalog::init(cx);
        }
        if self.catalog_theme != Some(self.ui) {
            noryx_ui::catalog::apply_theme(self.ui.0, window, cx);
            self.catalog_theme = Some(self.ui);
        }

        if let Some(card) = self.setup_card(cx) {
            return card.into_any_element();
        }
        self.sync_dialogs(window, cx);
        let ui = self.ui;
        let dialog_layer = noryx_ui::catalog::Root::render_dialog_layer(window, cx);
        let surface = div()
            .id("toolbox")
            .when(self.page == Page::Updates, |root| {
                root.key_context("UpdatePage")
            })
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .gap_0()
            .bg(ui.rgb(SIDEBAR))
            .text_color(ui.rgb(TEXT))
            .font_family(self.ui.font_family())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::shell_key))
            .capture_any_mouse_down(cx.listener(Self::press_header))
            .on_mouse_move(cx.listener(Self::move_header))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    this.editor.inspector_drag = None;
                    this.header.release();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    this.editor.inspector_drag = None;
                    this.header.release();
                }),
            )
            .on_action(cx.listener(|this, _: &Refresh, _, cx| {
                if this.planner.owner.is_some() {
                    return;
                }
                if matches!(this.page, Page::Explorer | Page::Rack | Page::Scenarios)
                    || (this.page == Page::ModManager
                        && this.loaded.is_some()
                        && this.editor.section == editor_ui::Section::Mods)
                {
                    this.refresh_mods(cx)
                } else {
                    this.refresh_savegames(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &Preview, _, cx| {
                if this.page == Page::ModManager {
                    this.request_review(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &SaveVariant, _, cx| {
                if this.page == Page::ModManager && !this.review_open {
                    this.save_variant(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &CaptureScreenshot, window, cx| {
                this.capture_screenshot(window, cx)
            }))
            .on_action(cx.listener(|this, _: &ConfirmUpdate, _, cx| this.confirm_update(cx)))
            .on_action(cx.listener(|this, _: &CancelUpdate, _, cx| this.cancel_update(cx)))
            .child(self.top_menu(window, cx))
            .child(
                div()
                    .flex_1()
                    .px_2()
                    .min_h_0()
                    .min_w_0()
                    .overflow_hidden()
                    .flex()
                    .child(motion::crossfade(
                        self.previous_page
                            .filter(|_| motion::active(self.page_started))
                            .map(|page| self.workspace_page(page, window, cx).into_any_element()),
                        self.workspace_page(self.page, window, cx)
                            .into_any_element(),
                        self.page_started,
                        ui.rgb(SIDEBAR),
                        true,
                    )),
            )
            .child(self.status_bar(window, cx))
            .children(self.command_overlay(cx))
            .children(
                self.notifications
                    .as_ref()
                    .map(noryx_ui::catalog::notifications::layer),
            )
            .children(dialog_layer)
            .children(self.rack_confirmation(cx));
        noryx_ui::shell::surface(surface, window).into_any_element()
    }
}

#[cfg(windows)]
#[derive(Clone)]
pub(super) struct ManagerWindow {
    window: WindowHandle<noryx_ui::catalog::Root>,
    manager: Entity<Manager>,
}
#[cfg(windows)]
impl ManagerWindow {
    fn update<R>(
        &self,
        cx: &mut AsyncApp,
        action: impl FnOnce(&mut Manager, &mut Window, &mut Context<Manager>) -> R,
    ) -> Result<R> {
        self.window.update(cx, |_, window, cx| {
            self.manager.update(cx, |this, cx| action(this, window, cx))
        })
    }
}

#[cfg(windows)]
mod release_capture;

pub fn run() -> Result<()> {
    run_internal(None, None)
}
#[cfg(windows)]
pub fn run_layout_check(folder: PathBuf) -> Result<()> {
    anyhow::ensure!(
        folder.is_absolute() && folder.is_dir() && std::fs::read_dir(&folder)?.next().is_none(),
        "Layout audit needs an empty absolute output directory"
    );
    run_internal(Some(folder), None)
}
#[cfg(windows)]
pub fn run_release_capture(assets: PathBuf, folder: PathBuf) -> Result<()> {
    anyhow::ensure!(
        folder.is_absolute() && folder.is_dir() && std::fs::read_dir(&folder)?.next().is_none(),
        "Capture needs an empty absolute output directory"
    );
    run_internal(Some(folder), Some(assets))
}
fn run_internal(audit_folder: Option<PathBuf>, release_assets: Option<PathBuf>) -> Result<()> {
    #[cfg(windows)]
    let mut fixture = release_assets
        .as_deref()
        .map(release_capture::Fixture::load)
        .transpose()?;
    #[cfg(windows)]
    let release_mode = fixture.is_some();
    #[cfg(not(windows))]
    let _ = release_assets;
    let startup_error = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
    let error = startup_error.clone();
    Application::new()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            if let Err(failure) = noryx_ui::install_fonts(cx) {
                *error.borrow_mut() = Some(format!("Cannot load bundled font: {failure:#}"));
                cx.quit();
                return;
            }
            noryx_ui::catalog::init(cx);
            input::bind(cx);
            cx.bind_keys([
                KeyBinding::new("ctrl-r", Refresh, None),
                KeyBinding::new("escape", CancelFolder, Some("FolderPicker")),
                KeyBinding::new("enter", BrowseFolder, Some("FolderPicker")),
                KeyBinding::new("escape", CancelUpdate, Some("UpdatePage")),
                KeyBinding::new("ctrl-shift-f12", CaptureScreenshot, None),
                KeyBinding::new("ctrl-enter", Preview, None),
                KeyBinding::new("ctrl-shift-s", SaveVariant, None),
            ]);
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let display = cx.primary_display();
            let preferred = size(px(1800.), px(1000.));
            let bounds = display
                .as_ref()
                .and_then(|display| {
                    noryx_ui::placement::fit_window(
                        noryx_ui::placement::primary_work_area(display.bounds()),
                        preferred,
                    )
                })
                .unwrap_or_else(|| Bounds::centered(None, preferred, cx));
            let minimum = size(
                bounds.size.width.min(px(1120.)),
                bounds.size.height.min(px(640.)),
            );
            let manager_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
            let manager_out = manager_slot.clone();
            let opened = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    display_id: display.map(|display| display.id()),
                    show: !cfg!(windows) || audit_folder.is_some(),
                    focus: audit_folder.is_none() && !cfg!(windows),
                    window_background: noryx_ui::shell::background(),
                    window_min_size: Some(minimum),
                    titlebar: Some(TitlebarOptions {
                        title: Some("NORYX | Uptime Tools".into()),
                        appears_transparent: true,
                        ..Default::default()
                    }),
                    window_decorations: if cfg!(target_os = "linux") {
                        Some(WindowDecorations::Client)
                    } else {
                        None
                    },
                    is_movable: true,
                    is_minimizable: true,
                    is_resizable: true,
                    app_id: Some("NORYX.UptimeTools".into()),
                    ..Default::default()
                },
                |window, cx| {
                    let manager = cx.new(|cx| {
                        #[cfg(windows)]
                        let view = if let Some(fixture) = fixture.take() {
                            release_capture::manager(
                                fixture,
                                audit_folder.as_ref().expect("Capture directory"),
                                window,
                                cx,
                            )
                        } else if audit_folder.is_some() {
                            layout_check::manager(window, cx)
                        } else {
                            Manager::new(window, cx, window.appearance())
                        };
                        #[cfg(not(windows))]
                        let view = Manager::new(window, cx, window.appearance());
                        cx.observe_window_appearance(window, |this, window, cx| {
                            this.applied_caption = None;
                            this.sync_theme(window, cx);
                            cx.notify();
                        })
                        .detach();
                        view.focus.focus(window);
                        view
                    });
                    let weak = manager.downgrade();
                    window.on_window_should_close(cx, move |_, cx| {
                        weak.update(cx, |this, cx| this.allow_rack_close(cx))
                            .unwrap_or(true)
                    });
                    *manager_out.borrow_mut() = Some(manager.clone());
                    cx.new(|cx| noryx_ui::catalog::Root::new(manager, window, cx))
                },
            );
            #[cfg(windows)]
            let mut audit_handle = None;
            let configured = opened.and_then(|handle| {
                let manager = manager_slot
                    .borrow_mut()
                    .take()
                    .expect("Constructed Tools view");
                #[cfg(windows)]
                {
                    audit_handle = Some(ManagerWindow {
                        window: handle,
                        manager: manager.clone(),
                    });
                }
                handle
                    .update(cx, |_, window, cx| {
                        manager.update(cx, |this, cx| {
                            crate::native_window::configure(window)?;
                            if audit_folder.is_none() {
                                crate::update::test_mode::ui_ready()?;
                            }
                            this.applied_caption = None;
                            this.sync_theme(window, cx);
                            Ok(())
                        })
                    })
                    .and_then(|value| value)?;
                #[cfg(windows)]
                if audit_folder.is_none() {
                    handle.update(cx, |_, window, _| {
                        crate::native_window::show_prepared(window)
                    })?;
                }
                Ok(())
            });
            if let Err(failure) = configured {
                *error.borrow_mut() = Some(format!("{failure:#}"));
                cx.quit();
                return;
            }
            if let Some(folder) = audit_folder {
                #[cfg(windows)]
                if release_mode {
                    release_capture::schedule(
                        audit_handle.expect("Configured capture window"),
                        folder,
                        cx,
                    );
                } else {
                    layout_check::schedule(
                        audit_handle.expect("Configured audit window"),
                        folder,
                        cx,
                    );
                }
                #[cfg(not(windows))]
                let _ = folder;
            } else {
                cx.activate(true);
            }
        });
    if let Some(error) = startup_error.borrow_mut().take() {
        anyhow::bail!(error);
    }
    Ok(())
}

#[cfg(test)]
impl Manager {
    fn test_window(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut manager = Manager::with_preferences(
            window,
            cx,
            WindowAppearance::Dark,
            theme::Preferences {
                rack_labels: Some(true),
                ..Default::default()
            },
        );
        // The GPUI test window has no native caption or Windows handle.
        manager.applied_caption = Some(manager.preferences.appearance.dark(window.appearance()));
        manager
    }
}

#[cfg(test)]
mod public_navigation_tests {
    use super::Page;
    #[test]
    fn public_navigation_excludes_preview_pages_unless_explicitly_built() {
        for page in [Page::ModManager, Page::Settings, Page::Sandbox] {
            assert!(page.visible());
        }
        assert_eq!(Page::Diagnostics.visible(), cfg!(feature = "diagnostics"));
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod selection_regression;

#[cfg(all(test, any(windows, target_os = "linux")))]
mod search_regression;

#[cfg(all(test, any(windows, target_os = "linux")))]
mod editor_regression;
