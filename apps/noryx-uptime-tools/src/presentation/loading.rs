use super::*;

mod timing;
pub(super) use timing::{MINIMUM_DISPLAY, present_activity};

#[derive(Clone, Copy)]
pub(super) enum Operation {
    Discover,
    Options,
    RefreshMods,
    RefreshSaves,
    RackInspect,
    RackReview,
    RackSave,
    StartRun,
    Create,
    Read,
    Review,
    Save,
    Upgrade,
    Update,
}

impl Operation {
    fn steps(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::RackInspect => &[
                ("read", "Read the selected snapshot"),
                ("targets", "Check installed racks and occupied units"),
                ("validate", "Match required mods and validate hashes"),
            ],
            Self::RackReview => &[
                ("read", "Verify snapshot and balance"),
                ("validate", "Recheck selected packages"),
                ("load", "Start Uptime with a private copy"),
                ("catalog", "Verify hardware and store prices"),
                ("mount", "Simulate installation in the test copy"),
                ("reload", "Check the simulated layout and cost"),
            ],
            Self::Upgrade => &[
                ("copy", "Create an isolated source copy"),
                ("load", "Upgrade through the native Uptime loader"),
                ("verify", "Verify format and preserved world values"),
                ("write", "Write the new compatible snapshot and backup"),
            ],
            Self::Update => &[
                ("download", "Download the new version"),
                ("verify", "Verify the download"),
                ("install", "Install and restart"),
            ],
            Self::Discover => &[
                ("discover", "Detect Uptime, mod locations and savegames"),
                ("library", "Read snapshots and group the library"),
            ],
            Self::Read => &[
                ("read", "Read the snapshot and saved registrations"),
                ("scan", "Match installed mods"),
                (
                    "references",
                    "Check equipment references and removal safety",
                ),
            ],
            Self::Review => &[
                ("read", "Read source save and metadata"),
                ("removals", "Check selected removals"),
                ("validate", "Validate package versions and hashes"),
                ("dependencies", "Check dependencies"),
                ("prepare", "Prepare changes and verify preserved save bytes"),
            ],
            Self::Save | Self::RackSave => &[
                ("integrity", "Check source and destination"),
                ("revalidate", "Revalidate selected packages"),
                ("backup", "Create and verify the original backup"),
                ("write", "Write the new variant"),
                ("metadata", "Write title, metadata and receipt"),
                ("verify", "Verify the original remains unchanged"),
            ],
            Self::RefreshSaves => &[
                ("library", "Read savegames and snapshots"),
                ("verify", "Verify the open snapshot"),
            ],
            Self::RefreshMods => &[
                ("scan", "Read installed packs"),
                ("verify", "Check snapshot references"),
            ],
            Self::StartRun => &[
                ("scan", "Read installed packs"),
                ("validate", "Verify versions, hashes and dependencies"),
                ("new", "Create a private world"),
                ("reload", "Reload and verify the snapshot"),
                ("write", "Write a new snapshot and receipt"),
                ("register", "Register the run with an index backup"),
            ],
            Self::Options => &[
                ("catalog", "Read maps and available line upgrades"),
                ("templates", "Read native starting equipment"),
                ("extra", "Read additional native EDD profiles"),
            ],
            Self::Create => &[
                ("create", "Create a fresh native sandbox"),
                ("configure", "Apply map, cash and EDD profile"),
                ("reload", "Reload and verify through the native game engine"),
                ("publish", "Write the new sandbox and metadata"),
                ("register", "Register the new savegame with an index backup"),
            ],
        }
    }

    pub(super) fn title(self) -> &'static str {
        match self {
            Self::RackInspect => "Checking rack compatibility",
            Self::RackReview => "Checking fit and cost",
            Self::RackSave => "Creating your new snapshot",
            Self::Discover => "Refreshing library",
            Self::RefreshSaves => "Refreshing savegames",
            Self::RefreshMods => "Refreshing mod list",
            Self::StartRun => "Creating savegame",
            Self::Options => "Reading sandbox options",
            Self::Create => "Creating empty sandbox",
            Self::Read => "Reading snapshot",
            Self::Review => "Reviewing changes",
            Self::Save => "Saving snapshot",
            Self::Update => "Updating Uptime Tools",
            Self::Upgrade => "Creating compatible snapshot",
        }
    }
}

impl Manager {
    pub(super) fn begin_activity(
        &mut self,
        operation: Operation,
        cx: &mut Context<Self>,
    ) -> async_channel::Sender<String> {
        self.sources_open = false;
        self.select.dismiss = true;
        if !matches!(operation, Operation::Read) {
            self.pending_save = None;
        }
        self.scroll_to_start(scrollbars::Area::Summary);
        self.scroll_to_start(scrollbars::Area::Tasks);
        self.operation = Some(operation);
        self.activity_id = self.activity_id.wrapping_add(1);
        self.activity = crate::progress::Checklist::new(operation.steps());
        let serial = self.activity_id;
        let (sender, receiver) = async_channel::bounded::<String>(4096);
        cx.spawn(async move |this, cx| {
            for _ in 0..8192 {
                let Ok(message) = receiver.recv().await else {
                    break;
                };
                let result = this.update(cx, |this, cx| {
                    if this.activity_id != serial || this.operation.is_none() {
                        return false;
                    }
                    let previous = this.activity.current;
                    this.activity.accept(&message);
                    if this.activity.current != previous {
                        let scroll = &this.scrolls[scrollbars::Area::Tasks as usize];
                        if scroll.has_vertical_overflow() {
                            scroll.scroll_to_end();
                        }
                    }
                    cx.notify();
                    true
                });
                if !matches!(result, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
        sender
    }

    pub(super) fn load_avatars(&mut self, cx: &mut Context<Self>) {
        if !self.avatars_enabled {
            return;
        }
        let Some(cache) = crate::avatars::cache_directory() else {
            return;
        };
        let installed = self.installed.clone();
        let index = self.mod_index.clone();
        let task = cx.background_spawn(async move { crate::avatars::resolve(&installed, &cache) });
        cx.spawn(async move |this, cx| {
            if let Ok(avatars) = task.await {
                drop(this.update(cx, |this, cx| {
                    if !std::sync::Arc::ptr_eq(&index, &this.mod_index) || !this.avatars_enabled {
                        return;
                    }
                    this.avatars.extend(avatars);
                    cx.notify();
                }));
            }
        })
        .detach();
    }

    fn planned_changes(&self) -> Div {
        let ui = self.ui;
        let mut changes = div().bg(ui.rgb(SURFACE)).rounded(px(4.)).p_3();
        for change in self.editor_change_labels() {
            changes = changes.child(ui.label(change, TEXT, noryx_ui::FONT_SMALL).py_1());
        }
        for id in &self.additions {
            changes = changes.child(
                ui.label(
                    format!("+ {}", pretty_id(id)),
                    0x5BEBA3,
                    noryx_ui::FONT_SMALL,
                )
                .py_1(),
            );
        }
        for id in &self.removals {
            changes = changes.child(
                ui.label(
                    format!("− {}", pretty_id(id)),
                    0xF59290,
                    noryx_ui::FONT_SMALL,
                )
                .py_1(),
            );
        }

        changes
    }

    fn activity_summary(&self, operation: Operation) -> Div {
        let ui = self.ui;
        let description = match operation {
            Operation::Upgrade => {
                "Upgrade an isolated copy with the installed Uptime loader. Preserve the original and publish a new compatible snapshot."
            }
            Operation::Update => {
                "Download the latest verified executable, replace this app and restart. Your savegames are preserved."
            }
            Operation::RackInspect => {
                "Find matching racks and check the required packages without starting scripts."
            }
            Operation::RackReview => {
                "Simulation only. Your balance and saves stay unchanged. You decide whether to create a snapshot after the check."
            }
            Operation::RackSave => {
                "Saving the verified layout and charging the hardware cost only in the new snapshot. The original stays unchanged."
            }
            Operation::Discover => "Find Uptime, installed mod locations and saved snapshots.",
            Operation::RefreshSaves => {
                "Refresh stable and beta saves and check the current selection."
            }
            Operation::RefreshMods => "Read mod locations and update available packages.",
            Operation::StartRun => "Create a separate savegame and verify it with Uptime.",
            Operation::Options => "Read maps, native EDD profiles and compatible line upgrades.",
            Operation::Create => {
                "Create an empty native sandbox with your selected map, EDD and starting cash."
            }
            Operation::Read => {
                "Read the selected snapshot and check installed mods and equipment references."
            }
            Operation::Review => "Validate the planned changes before creating a new variant.",
            Operation::Save => "Create a separate variant, verified backup and migration receipt.",
        };
        let mut summary = div().flex().flex_col().gap_1();
        let rack = matches!(
            operation,
            Operation::RackInspect | Operation::RackReview | Operation::RackSave
        ) || (matches!(operation, Operation::Upgrade) && self.page == Page::Rack);
        if rack {
            summary = summary.child(self.placement_summary_header());
            if let Some(snapshot) = self.planner.placement_entry(&self.discovery.saves) {
                summary = summary.child(
                    ui.meta(format!(
                        "{} / {}",
                        snapshot.thread_name.trim_start_matches("[BETA] "),
                        save_name(snapshot)
                    ))
                    .truncate(),
                );
            }
        }
        summary = summary.child(ui.meta(description));
        if !rack
            && matches!(
                operation,
                Operation::Read | Operation::Review | Operation::Save | Operation::Upgrade
            )
            && let Some(entry) = self.discovery.saves.iter().find(|entry| {
                Some(&entry.path)
                    == self
                        .pending_save
                        .as_ref()
                        .or(self.selected_save.as_ref())
                        .or(self.legacy_source.as_ref())
            })
        {
            summary = summary
                .child(
                    ui.label(save_name(entry), TEXT, noryx_ui::FONT_BODY)
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(ui.meta(format!("{} · {}", entry.thread_name, entry.site)));
        }
        if matches!(operation, Operation::Review | Operation::Save) {
            summary = summary
                .child(ui.label(
                    format!(
                        "{} fields · {} additions · {} removals",
                        self.editor_change_labels().len(),
                        self.additions.len(),
                        self.removals.len()
                    ),
                    TEXT,
                    noryx_ui::FONT_META,
                ))
                .child(self.planned_changes());
        }
        if matches!(operation, Operation::Update)
            && let Some(release) = &self.updater.available
        {
            summary = summary.child(ui.label(
                format!(
                    "Version {} → {}",
                    env!("CARGO_PKG_VERSION"),
                    release.version
                ),
                TEXT,
                noryx_ui::FONT_BODY,
            ));
        }
        summary
    }

    const ACTIVITY_TITLE_HEIGHT: f32 = 28.;
    pub(super) fn activity_height(
        operation: Option<Operation>,
        steps: usize,
        viewport: Size<Pixels>,
    ) -> f32 {
        let rows = steps as f32 * 32.;
        let summary = match operation {
            Some(Operation::Save | Operation::Review) => 192.,
            Some(
                Operation::Read | Operation::Upgrade | Operation::RackSave | Operation::RackReview,
            ) => 102.,
            Some(Operation::RackInspect) => 78.,
            Some(Operation::Update) => 80.,
            _ => 44.,
        };
        (Self::ACTIVITY_TITLE_HEIGHT + summary + rows + 72.)
            .min(616.)
            .min((f32::from(viewport.height) - 112.).max(156.))
    }

    pub(super) fn activity_body(
        &self,
        viewport: Size<Pixels>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let Some(operation) = self.operation else {
            return div().id("loading-overlay");
        };
        let ui = self.ui;
        let plan = &self.activity;
        let count = plan.steps.len();
        let height = Self::activity_height(Some(operation), count, viewport);
        let summary = div()
            .id("activity-summary-scroll")
            .overflow_y_scroll()
            .debug_selector(|| "activity-summary-content".into())
            .child(self.activity_summary(operation));
        let mut tasks = div()
            .id("activity-tasks-scroll")
            .overflow_y_scroll()
            .debug_selector(|| "activity-tasks-content".into());
        let row_height = if height < 360. && count > 4 { 28. } else { 32. };
        for (i, (_, title)) in plan.steps.iter().enumerate() {
            let active = i == plan.current;
            let done = i < plan.current;
            let line = div()
                .flex()
                .items_center()
                .gap_2()
                .h(px(row_height))
                .when(done, |row| {
                    row.child(
                        svg()
                            .path(noryx_ui::icons::IconName::Check.path())
                            .size(px(16.))
                            .text_color(rgb(0x2ccc88)),
                    )
                })
                .when(active, |row| row.child(ui.spinner()))
                .when(!done && !active, |row| {
                    row.child(
                        div()
                            .size(px(12.))
                            .mx(px(2.))
                            .rounded_full()
                            .border_1()
                            .border_color(ui.rgb(MUTED)),
                    )
                })
                .child(ui.label(*title, if active || done { TEXT } else { MUTED }, FONT_BODY));
            tasks = tasks.child(div().rounded(px(4.)).px_2().child(line).when(active, |v| {
                v.bg(ui.rgb(ACCENT_BG)).child(
                    div()
                        .id("step-detail")
                        .ml(px(24.))
                        .h(px(40.))
                        .overflow_y_scroll()
                        .child(
                            ui.label(plan.detail.clone(), TEXT, 13.)
                                .line_height(px(18.)),
                        ),
                )
            }));
        }
        if count == 0 {
            tasks = tasks.child(ui.meta(plan.detail.clone()));
        }
        let task_height = (count as f32 * row_height + 64.).min(height - 88.);
        div()
            .id("loading-overlay")
            .debug_selector(|| "loading-overlay".into())
            .h(px(height))
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(Self::ACTIVITY_TITLE_HEIGHT))
                    .debug_selector(|| "activity-title".into())
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(count == 0, |v| v.child(ui.spinner()))
                    .child(
                        ui.label(operation.title(), TEXT, 18.)
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_1()
                            .truncate(),
                    )
                    .when(count > 0, |v| {
                        v.child(ui.meta(format!("{} of {} complete", plan.current, count)))
                    }),
            )
            .child(div().flex().flex_1().min_h_0().pb_2().child(self.scroller(
                scrollbars::Area::Summary,
                summary,
                cx,
            )))
            .child(
                ui.island()
                    .flex()
                    .h(px(task_height))
                    .flex_none()
                    .p_3()
                    .child(self.scroller(scrollbars::Area::Tasks, tasks, cx)),
            )
    }
}
