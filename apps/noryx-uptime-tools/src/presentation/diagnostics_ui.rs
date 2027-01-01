//! Native diagnostics UI; all expensive work runs off the GPUI thread.
use super::*;
use crate::diagnostics as diag;
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Overview,
    ModLogs,
    GameLog,
    Mods,
    Save,
}
pub(super) struct State {
    tab: Tab,
    processes: Vec<diag::process::Identity>,
    connection: Option<diag::Connection>,
    snapshot: Option<diag::Snapshot>,
    report: Option<diag::SavedReport>,
    metadata: Vec<Value>,
    port: Entity<input::TextInput>,
    search: Entity<input::TextInput>,
    level: &'static str,
    source: &'static str,
    paused: bool,
    follow: bool,
    scanning: bool,
    reading: bool,
    exporting: bool,
    message: String,
    generation: u64,
}
impl State {
    pub fn new(cx: &mut Context<Manager>) -> Self {
        Self { generation: 0, tab: Tab::Overview, processes: Vec::new(), connection: None, snapshot: None, report: None, metadata: Vec::new(), port: cx.new(|cx| input::TextInput::new(cx, "9875")), search: cx.new(|cx| input::TextInput::new(cx, "")), level: "all", source: "all", paused: false, follow: true, scanning: false, reading: false, exporting: false, message: "Read-only diagnostics. Select a game process to connect; Developer Mode is required for script logs.".into() }
    }
}

impl Manager {
    pub(super) fn watch_diagnostics_inputs(&self, cx: &mut Context<Self>) {
        cx.observe(&self.diagnostics.search, |_, _, cx| cx.notify())
            .detach();
    }

    pub(super) fn diagnostics_timer(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            for _ in 0..345600 {
                gpui::Timer::after(std::time::Duration::from_millis(500)).await;
                let request = this.update(cx, |this, cx| {
                    if this.diagnostics.paused {
                        return None;
                    }
                    let reader = this.diagnostics.connection.as_ref()?.snapshot_reader();
                    Some((
                        this.diagnostics.generation,
                        cx.background_spawn(async move { reader() }),
                    ))
                });
                let Ok(request) = request else {
                    break;
                };
                let Some((generation, task)) = request else {
                    continue;
                };
                let snapshot = task.await;
                if this
                    .update(cx, |this, cx| {
                        if this.diagnostics.generation != generation || this.diagnostics.paused {
                            return;
                        }
                        this.diagnostics.snapshot = snapshot;
                        if this.page == Page::Diagnostics {
                            if this.diagnostics.follow
                                && matches!(this.diagnostics.tab, Tab::ModLogs | Tab::GameLog)
                            {
                                this.scroll_to_end(scrollbars::Area::Diagnostics);
                            }
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn scan_diagnostics(&mut self, cx: &mut Context<Self>) {
        if self.diagnostics.scanning {
            return;
        }
        let Some(game) = self.discovery.game.clone() else {
            self.diagnostics.message = "Select the Uptime installation in Settings first.".into();
            return;
        };
        self.diagnostics.scanning = true;
        self.diagnostics.message =
            "Finding game processes and reading local package metadata…".into();
        let roots = self.discovery.mods.clone();
        let task = cx.background_spawn(async move {
            let processes = diag::process::discover(&game);
            let metadata = mod_metadata(&roots);
            (processes, metadata)
        });
        cx.spawn(async move |this, cx| {
            let (processes, metadata) = task.await;
            drop(this.update(cx, |this, cx| {
                this.diagnostics.scanning = false;
                this.diagnostics.metadata = metadata;
                match processes {
                    Ok(processes) => { this.diagnostics.message = format!("{} game process(es). Toolbox creator/test runners are excluded. API port is separate and its PID association is unconfirmed.", processes.len()); this.diagnostics.processes = processes; }
                    Err(error) => this.diagnostics.message = format!("Process discovery: {error:#}"),
                }
                cx.notify();
            }));
        }).detach();
        cx.notify();
    }

    fn connect_diagnostics(&mut self, identity: diag::process::Identity, cx: &mut Context<Self>) {
        let port = self
            .diagnostics
            .port
            .read(cx)
            .value()
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|v| *v > 0);
        let Some(port) = port else {
            self.diagnostics.message = "Enter a valid API port (1–65535).".into();
            cx.notify();
            return;
        };
        let Some(appdata) = std::env::var_os("APPDATA") else {
            self.diagnostics.message = "APPDATA unavailable.".into();
            return;
        };
        // Starting only bounded source workers, never a game or an IPC client.
        match diag::Connection::start(
            identity,
            port,
            PathBuf::from(appdata).join("Uptime/logs/uptime.log"),
        ) {
            Ok(connection) => {
                this_connect(&mut self.diagnostics, connection);
            }
            Err(error) => self.diagnostics.message = format!("Connect failed: {error:#}"),
        }
        cx.notify();
    }

    fn read_diagnostic_save(&mut self, cx: &mut Context<Self>) {
        if self.diagnostics.reading {
            return;
        }
        let Some(path) = self.selected_save.clone() else {
            self.diagnostics.message = "Select a snapshot in Mod manager first.".into();
            return;
        };
        self.diagnostics.reading = true;
        let selected = path.clone();
        let task = cx.background_spawn(async move { diag::saved_report(&path) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            drop(this.update(cx, |this, cx| {
                this.diagnostics.reading = false;
                if this.selected_save != Some(selected) {
                    this.diagnostics.message =
                        "Snapshot selection changed; discarded old report.".into();
                    cx.notify();
                    return;
                }
                match result {
                    Ok(report) => {
                        this.diagnostics.report = Some(report);
                        this.diagnostics.message =
                            "Selected snapshot analyzed without loading or modifying the world."
                                .into();
                    }
                    Err(error) => this.diagnostics.message = format!("Save diagnostics: {error:#}"),
                }
                cx.notify();
            }));
        })
        .detach();
        cx.notify();
    }

    fn export_diagnostics(&mut self, cx: &mut Context<Self>) {
        if self.diagnostics.exporting {
            return;
        }
        let Some(directory) =
            crate::avatars::cache_directory().map(|p| p.with_file_name("diagnostics-exports"))
        else {
            return;
        };
        let snapshot = self.diagnostics.snapshot.clone();
        let saved = self
            .diagnostics
            .report
            .clone()
            .filter(|r| self.selected_save.as_ref() == Some(&r.path));
        let scope = match self.diagnostics.tab {
            Tab::ModLogs => "mod-logs",
            Tab::GameLog => "game-log",
            Tab::Save => "save",
            _ => "all",
        };
        let metadata = self.diagnostics.metadata.clone();
        self.diagnostics.exporting = true;
        let task = cx.background_spawn(async move {
            diag::export(
                &directory,
                snapshot.as_ref(),
                saved.as_ref(),
                scope,
                &metadata,
            )
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            drop(this.update(cx, |this, cx| {
                this.diagnostics.exporting = false;
                this.diagnostics.message = match result {
                    Ok(path) => {
                        format!("Exported locally: {}", crate::platform::display_path(&path))
                    }
                    Err(error) => format!("Export failed: {error:#}"),
                };
                cx.notify();
            }));
        })
        .detach();
        cx.notify();
    }

    pub(super) fn diagnostics_page(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let state = &self.diagnostics;
        let mut navigation =
            noryx_ui::sidebar::SidebarGroup::new("diagnostic-sources", "Data sources");
        for (index, tab, name) in [
            (0, Tab::Overview, "Overview"),
            (1, Tab::ModLogs, "Mod logs"),
            (2, Tab::GameLog, "Game log"),
            (3, Tab::Mods, "Mods"),
            (4, Tab::Save, "Save diagnostics"),
        ] {
            navigation = navigation.item(
                noryx_ui::sidebar::SidebarItem::new(
                    SharedString::from(format!("diag-tab-{index}")),
                    name,
                )
                .icon({
                    use noryx_ui::icons::IconName;
                    [
                        IconName::DashboardSquare01,
                        IconName::File01,
                        IconName::Activity01,
                        IconName::Package,
                        IconName::Database,
                    ][index]
                })
                .selected(state.tab == tab)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.diagnostics.tab = tab;
                    this.scroll_to_start(scrollbars::Area::Diagnostics);
                    cx.notify();
                })),
            );
        }
        let mut header = div()
            .flex()
            .flex_col()
            .gap_2()
            .flex_none()
            .child(ui.page_title(
                "Live Save Diagnostics",
                "Live session and selected save are independent. Sources are read-only.",
            ));
        if matches!(state.tab, Tab::ModLogs | Tab::GameLog) {
            header = header.child(ui.island().p_2().child(self.diagnostic_log_controls(cx)));
        }
        let content = match state.tab {
            Tab::Overview => self.diagnostics_overview(cx),
            Tab::ModLogs | Tab::GameLog => self.diagnostic_logs(cx),
            Tab::Mods => self.diagnostic_mods(),
            Tab::Save => self.diagnostic_saved(cx),
        };
        let content = div()
            .id("diagnostics-scroll")
            .p_3()
            .overflow_y_scroll()
            .child(content);
        let footer = ui.island().px_4().py_2().flex().gap_3().items_center()
            .child(ui.label(state.message.clone(), MUTED, 11.).flex_1().min_w_0())
            .child(ui.button("diag-pause", if state.paused { "Resume display" } else { "Pause display" }, false, state.connection.is_some()).on_click(cx.listener(|this, _, _, cx| {
                if this.diagnostics.connection.is_some() { this.diagnostics.paused = !this.diagnostics.paused; this.diagnostics.message = if this.diagnostics.paused { "Display paused. Reception continues in a bounded 10,000-line history; the game keeps running." } else { "Display resumed." }.into(); cx.notify(); }
            })))
            .child(ui.icon_button("diag-export", noryx_ui::icons::IconName::FileExport, if state.exporting { "Exporting…" } else { match state.tab { Tab::ModLogs => "Export all mod logs", Tab::GameLog => "Export game log", Tab::Save => "Export save report", _ => "Export diagnostics" } }, false, !state.exporting && (state.snapshot.is_some() || state.report.is_some())).on_click(cx.listener(|this, _, _, cx| this.export_diagnostics(cx))));
        div()
            .flex()
            .size_full()
            .gap_2()
            .child(self.settings_sidebar(cx).group(navigation))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(header)
                    .child(
                        ui.island()
                            .p_2()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .child(self.scroller(scrollbars::Area::Diagnostics, content, cx)),
                    )
                    .child(footer),
            )
    }

    fn diagnostics_overview(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let state = &self.diagnostics;
        let mut content = div().child(
            div()
                .flex()
                .items_end()
                .gap_3()
                .child(
                    div()
                        .w(px(110.))
                        .child(ui.meta("REST API port").mb_2())
                        .child(state.port.clone()),
                )
                .child(
                    ui.button(
                        "diag-scan",
                        if state.scanning {
                            "Discovering…"
                        } else {
                            "Find game sessions"
                        },
                        true,
                        !state.scanning,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.scan_diagnostics(cx))),
                )
                .child(
                    ui.button(
                        "diag-disconnect",
                        "Disconnect",
                        false,
                        state.connection.is_some(),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.diagnostics.connection = None;
                        this.diagnostics.generation = this.diagnostics.generation.wrapping_add(1);
                        this.diagnostics.message =
                            "Disconnected. Displayed data is historical.".into();
                        cx.notify();
                    })),
                ),
        );
        for identity in &state.processes {
            let identity = identity.clone();
            content = content.child(
                ui.row(
                    &format!("Uptime session · PID {}", identity.pid),
                    format!(
                        "Started {} · {}",
                        identity.started,
                        if identity.hash == diag::memory::PROFILE_HASH {
                            "RAM profile 0.1.87 matches"
                        } else {
                            "RAM unsupported; REST/file available"
                        }
                    ),
                    ui.button(
                        SharedString::from(format!("connect-{}", identity.pid)),
                        "Connect",
                        false,
                        true,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.connect_diagnostics(identity.clone(), cx)
                    })),
                ),
            );
        }
        if let Some(snapshot) = &state.snapshot {
            content = content.child(
                ui.label(
                    if state.connection.is_none() {
                        "HISTORICAL SESSION"
                    } else if state.paused {
                        "DISPLAY PAUSED · RECEPTION CONTINUES"
                    } else {
                        "SOURCE STATUS"
                    },
                    MUTED,
                    11.,
                )
                .mt_5()
                .mb_2(),
            );
            for (name, source) in [
                "Developer ModLogs · RAM",
                "Live diagnostics · REST",
                "Game/frontend log · file",
            ]
            .iter()
            .zip(&snapshot.sources)
            {
                content = content.child(ui.info_row(
                    name,
                    format!(
                            "{} · last source update {}",
                            source.detail,
                            source
                                .updated
                                .map_or_else(|| "unknown".into(), |n| n.to_string())
                        ),
                    source.state.clone(),
                ));
            }
            content = content.child(
                ui.label(
                    format!(
                        "History: {} lines · {} evicted by history limits",
                        snapshot.lines.len(),
                        snapshot.evicted
                    ),
                    MUTED,
                    12.,
                )
                .mt_3(),
            );
            content = content.child(
                ui.label(
                    "REST findings · raw evidence included in local export",
                    TEXT,
                    14.,
                )
                .mt_5()
                .mb_2(),
            );
            content = findings(ui, content, &snapshot.findings);
            content = content.child(
                ui.label(
                    "Engine log tail · current REST snapshot, including repeated messages",
                    TEXT,
                    13.,
                )
                .mt_5(),
            );
            for row in snapshot.rest["log_tail"]
                .as_array()
                .into_iter()
                .flatten()
                .take(512)
            {
                content = content.child(ui.label(row.to_string(), MUTED, 12.).py_1());
            }
            for notice in snapshot.notices.iter().rev().take(16) {
                content = content.child(ui.label(notice.clone(), 0xFFDB7E, 11.).mt_2());
            }
        }
        content
    }

    fn diagnostic_log_controls(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let state = &self.diagnostics;
        let game = state.tab == Tab::GameLog;
        let mut content = div().child(ui.meta(if game { "File lines are unclassified; buffered game stdout can arrive later." } else { "Developer Mode required. Rows appear only after live ownership is confirmed. Unchanged rings stay waiting." }).mb_3())
            .child(div().flex().gap_2().child(div().flex_1().child(ui.meta("Search text, mod ID or source").mb_2()).child(state.search.clone())).child(ui.button("diag-follow", if state.follow { "Following" } else { "Follow latest" }, state.follow, true).on_click(cx.listener(|this, _, _, cx| { this.diagnostics.follow = !this.diagnostics.follow; cx.notify(); }))));
        if !game {
            let mut filters = div().flex().flex_wrap().gap_2().mt_3();
            for level in ["all", "debug", "info", "warn", "error"] {
                filters = filters.child(
                    ui.button(
                        SharedString::from(format!("diag-level-{level}")),
                        level,
                        state.level == level,
                        true,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.diagnostics.level = level;
                        cx.notify();
                    })),
                );
            }
            for source in ["all", "host", "guest"] {
                filters = filters.child(
                    ui.button(
                        SharedString::from(format!("diag-source-{source}")),
                        format!("Source: {source}"),
                        state.source == source,
                        true,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.diagnostics.source = source;
                        cx.notify();
                    })),
                );
            }
            content = content.child(filters);
        }
        content
    }

    fn diagnostic_logs(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let state = &self.diagnostics;
        let game = state.tab == Tab::GameLog;
        let query = state.search.read(cx).value().to_lowercase();
        let mut content = div();
        let rows: Vec<_> = state
            .snapshot
            .iter()
            .flat_map(|s| s.lines.iter())
            .filter(|row| {
                (row.record.source == "game-file") == game
                    && (game || state.level == "all" || row.record.level == state.level)
                    && (game || state.source == "all" || row.record.source == state.source)
                    && (query.is_empty()
                        || format!(
                            "{} {} {}",
                            row.record.text, row.record.mod_id, row.record.source
                        )
                        .to_lowercase()
                        .contains(&query))
            })
            .collect();
        content = content.child(ui.meta(format!("{} matching lines · rendering the latest 500; export includes retained source history", rows.len())).mt_3().mb_3());
        for row in rows.iter().skip(rows.len().saturating_sub(500)) {
            let color = match row.record.level.as_str() {
                "error" => 0xF59290,
                "warn" => 0xFFDB7E,
                _ => MUTED,
            };
            content = content.child(
                div()
                    .p_3()
                    .mb_2()
                    .rounded(px(4.))
                    .bg(ui.rgb(SURFACE))
                    .child(ui.label(
                        format!(
                            "{} · {} · {} · seq {} · quantum {} · received {}",
                            row.record.mod_id,
                            row.record.source,
                            row.record.level,
                            row.record.seq,
                            row.record.quantum,
                            row.received
                        ),
                        color,
                        11.,
                    ))
                    .child(ui.label(row.record.text.clone(), TEXT, 13.).mt_1()),
            );
        }
        content
    }

    fn diagnostic_saved(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let mut content = div()
            .child(
                ui.meta("SELECTED SAVE · OFFLINE · NOT THE LIVE SESSION")
                    .mb_3(),
            )
            .child(ui.label(
                self.selected_save.as_ref().map_or_else(
                    || "Choose a snapshot in Mod manager first.".into(),
                    |p| crate::platform::display_path(p),
                ),
                TEXT,
                13.,
            ))
            .child(
                ui.button(
                    "diag-read-save",
                    if self.diagnostics.reading {
                        "Analyzing…"
                    } else {
                        "Analyze selected snapshot"
                    },
                    true,
                    !self.diagnostics.reading && self.selected_save.is_some(),
                )
                .mt_3()
                .on_click(cx.listener(|this, _, _, cx| this.read_diagnostic_save(cx))),
            );
        if let Some(report) = self
            .diagnostics
            .report
            .as_ref()
            .filter(|r| self.selected_save.as_ref() == Some(&r.path))
        {
            content = content.child(
                ui.meta(format!(
                    "Read {} · saved {} · {}",
                    report.read_at,
                    report
                        .modified_at
                        .map_or_else(|| "unknown".into(), |v| v.to_string()),
                    report.sha256
                ))
                .mt_3(),
            );
            content = findings(ui, content, &report.findings);
            if let Some(metrics) = report.metrics.as_object() {
                for (key, value) in metrics {
                    content = content.child(ui.info_row(
                        &key.replace('_', " "),
                        "Saved state · missing fields remain unavailable",
                        if value.is_null() {
                            "Unavailable".into()
                        } else {
                            value.to_string()
                        },
                    ));
                }
            }
        }
        content
    }

    fn diagnostic_mods(&self) -> Div {
        let ui = self.ui;
        let mut content = div().child(ui.meta("Installation, activation selection, saved registration and runtime observation are independent. Content mods do not need script logs.").mb_3());
        for metadata in &self.diagnostics.metadata {
            let manifest = &metadata["manifest"];
            let id = manifest["id"].as_str().unwrap_or("Unknown ID");
            let saved = self
                .loaded
                .as_ref()
                .map(|s| s.active.iter().any(|m| m.id == id));
            let observed = self
                .diagnostics
                .snapshot
                .as_ref()
                .and_then(|s| s.lines.iter().rev().find(|l| l.record.mod_id == id));
            let selected = match metadata["selected"].as_bool() {
                Some(true) => "Selected in activation file",
                Some(false) => "Not selected",
                None => "Selection unknown",
            };
            let saved = match saved {
                Some(true) => "Referenced by selected save",
                Some(false) => "Absent from selected save",
                None => "No snapshot selected",
            };
            let badges = div()
                .flex()
                .flex_wrap()
                .gap_2()
                .mt_3()
                .child(ui.badge("Installed", false))
                .child(ui.badge(selected, metadata["selected"].as_bool() == Some(true)))
                .child(ui.badge(saved, false))
                .child(ui.badge(
                    if observed.is_some() {
                        "Runtime log observed"
                    } else {
                        "Runtime not observed"
                    },
                    observed.is_some(),
                ));
            let dependencies = manifest["dependencies"]
                .as_object()
                .map(|d| {
                    d.iter()
                        .map(|(id, v)| format!("{id} {}", v.as_str().unwrap_or("unknown")))
                        .collect::<Vec<_>>()
                        .join(" · ")
                })
                .unwrap_or_else(|| "Not declared".into());
            let version = manifest["version"].as_str().unwrap_or("Unknown");
            let api = manifest["api_version"].as_str().unwrap_or("Not declared");
            let runtime = manifest["script"]["runtime"]
                .as_str()
                .unwrap_or("Content only / not declared");
            content = content.child(div().p_4().mb_2().bg(ui.rgb(SURFACE)).rounded(px(4.))
                .child(ui.label(manifest["name"].as_str().unwrap_or(id).to_owned(), TEXT, 14.))
                .child(ui.meta(format!("{id} · Version {version} · API {api} · Runtime {runtime}")).mt_2())
                .child(badges)
                .child(ui.meta(format!("Dependencies: {dependencies}")).mt_2())
                .child(ui.meta(format!("Manifest SHA-256: {}", metadata["manifest_sha256"].as_str().unwrap_or("unavailable"))).mt_2())
                .child(ui.meta(observed.map_or_else(|| "No observed log is not evidence that a mod failed.".into(), |l| format!("Last retained log: {} · {} · sequence {}. Historical observation does not prove it is still running.", l.received, l.record.level, l.record.seq))).mt_2()));
        }
        if let Some(saved) = &self.loaded {
            for pack in &saved.active {
                if !self
                    .diagnostics
                    .metadata
                    .iter()
                    .any(|m| m["manifest"]["id"].as_str() == Some(&pack.id))
                {
                    content = content.child(ui.info_row(
                        &pack.id,
                        format!(
                            "Selected save references version {} · {}",
                            pack.version, pack.hash
                        ),
                        "Installation not found / metadata unavailable",
                    ));
                }
            }
        }
        content
    }
}

fn this_connect(state: &mut State, connection: diag::Connection) {
    state.snapshot = None;
    state.generation = state.generation.wrapping_add(1);
    state.connection = Some(connection);
    state.paused = false;
    state.message = "Connected readers. RAM needs new natural logs to confirm ownership; REST port and file are separately identified sources.".into();
}
fn findings(ui: Ui, mut content: Div, findings: &[diag::Finding]) -> Div {
    if findings.is_empty() {
        return content.child(
            ui.meta("No findings from available fields. This is not a complete health guarantee.")
                .mt_3(),
        );
    }
    for finding in findings.iter().take(512) {
        content = content.child(
            div()
                .p_3()
                .mt_2()
                .rounded(px(4.))
                .bg(ui.rgb(SURFACE))
                .child(ui.label(
                    format!("{} · {}", finding.level.to_uppercase(), finding.title),
                    if finding.level == "error" {
                        0xF59290
                    } else {
                        0xFFDB7E
                    },
                    13.,
                ))
                .child(
                    ui.meta(
                        finding
                            .evidence
                            .to_string()
                            .chars()
                            .take(1800)
                            .collect::<String>(),
                    )
                    .mt_2(),
                ),
        );
    }
    content
}
fn mod_metadata(roots: &[PathBuf]) -> Vec<Value> {
    let enabled = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .and_then(|p| {
            crate::save::bounded_read(&p.join("Uptime/mods/enabled.json"), 1024 * 1024).ok()
        })
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    let mut result = Vec::new();
    let mut total_bytes = 0usize;
    for root in roots.iter().take(16) {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.take(1024).flatten() {
            let path = entry.path().join("manifest.json");
            let Ok(bytes) = crate::save::bounded_read(&path, 65536) else {
                continue;
            };
            total_bytes += bytes.len();
            if total_bytes > 8 * 1024 * 1024 || result.len() >= 512 {
                return result;
            }
            let Ok(manifest) = serde_json::from_slice::<Value>(&bytes) else {
                continue;
            };
            let selected = enabled
                .as_ref()
                .and_then(|e| e["enabled"].as_array())
                .map(|ids| ids.iter().any(|id| id == &manifest["id"]));
            result.push(json!({"manifest":manifest,"selected":selected,"source":root,"manifest_sha256":crate::save::hash(&bytes)}));
        }
    }
    result
}
