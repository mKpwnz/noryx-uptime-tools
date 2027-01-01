use super::*;
use crate::scenario::{Choices, Request, Selection};
use noryx_ui::Tone;
use noryx_ui::sidebar::{Sidebar, SidebarItem};

#[cfg(test)]
mod tests;

#[derive(Default)]
struct Plan {
    selection: Selection,
    catalog: Choices,
    extras: BTreeSet<usize>,
    selected: Option<usize>,
    available: Vec<usize>,
    included: Vec<usize>,
    problem: Option<String>,
    required: BTreeSet<String>,
    scripts: String,
}

pub(super) struct Runs {
    plan: Plan,
    title: Entity<input::TextInput>,
    warning: Option<String>,
    loading: bool,
    ready: bool,
    filter: usize,
    available: card_window::CardWindow,
    included: card_window::CardWindow,
    left: scrollbars::ScrollState,
    right: scrollbars::ScrollState,
    choices: scrollbars::ScrollState,
    sidebar: scrollbars::ScrollState,
}
impl Runs {
    pub(super) fn new(cx: &mut Context<Manager>) -> Self {
        Self {
            plan: Plan::default(),
            title: cx
                .new(|cx| input::TextInput::new(cx, "").with_placeholder("Use scenario title")),
            warning: None,
            loading: false,
            ready: false,
            filter: 0,
            available: Default::default(),
            included: Default::default(),
            left: scrollbars::ScrollState::new(),
            right: scrollbars::ScrollState::new(),
            choices: scrollbars::ScrollState::new(),
            sidebar: scrollbars::ScrollState::new(),
        }
    }
    pub(super) fn invalidate(&mut self, cx: &mut Context<Manager>) {
        self.plan = Plan::default();
        self.title.update(cx, |field, cx| field.set_value("", cx));
        self.loading = false;
        self.ready = false;
        self.filter = 0;
        self.warning = None;
        self.choices.scroll_to_start();
    }
    fn choose(&mut self, i: Option<usize>, cx: &mut Context<Manager>) {
        self.plan.choose(i);
        self.title.update(cx, |field, cx| field.set_value("", cx));
        self.left.scroll_to_start();
        self.right.scroll_to_start();
        self.sidebar.scroll_to_start();
        cx.notify();
    }
}
impl Plan {
    fn owner(&self) -> Option<usize> {
        self.selected.and_then(|i| self.catalog.owners[i])
    }
    fn choose(&mut self, i: Option<usize>) {
        self.selected = i;
        self.extras.clear();
        self.resolve(false);
    }
    fn resolve(&mut self, consent: bool) {
        let owner = self.owner();
        self.problem = self
            .selection
            .resolve(owner, &self.extras)
            .and_then(|_| {
                self.selection.lua_allowed = consent;
                self.selection.check()
            })
            .err()
            .map(|e| e.to_string());

        self.available.clear();
        self.included.clear();
        for (i, p) in self.selection.packs.iter().enumerate() {
            if self.selection.selected(p) {
                self.included.push(i);
            } else if owner.is_none_or(|o| self.selection.packs[o].manifest.id != p.manifest.id) {
                self.available.push(i);
            }
        }
        self.scripts = self
            .included
            .iter()
            .filter_map(|&i| {
                let m = &self.selection.packs[i].manifest;
                let source = if self.source(Some(i)) == 3 {
                    self.catalog.origins[i].as_str()
                } else {
                    "Local"
                };
                m.uses_lua()
                    .then(|| format!("{} v{} · {source}", m.id, m.version))
            })
            .collect::<Vec<_>>()
            .join("\n");
        self.required.clear();
        if let Some(i) = owner {
            self.required
                .insert(self.selection.packs[i].manifest.id.clone());
        }
        for &i in &self.included {
            self.required.extend(
                self.selection.packs[i]
                    .manifest
                    .dependencies
                    .keys()
                    .cloned(),
            );
        }
        self.included.sort_by_key(|i| {
            (
                Some(*i) != owner,
                !self
                    .required
                    .contains(&self.selection.packs[*i].manifest.id),
            )
        });
    }
    fn required_count(&self) -> usize {
        self.required.intersection(&self.selection.enabled).count()
    }
    fn toggle(&mut self, i: usize) {
        let packs = &self.selection.packs;
        let Some(p) = packs.get(i) else { return };
        if self.selected.is_none()
            || !p.manifest.run_supported()
            || self
                .owner()
                .is_some_and(|o| packs[o].manifest.id == p.manifest.id)
        {
            return;
        }
        if !self.extras.remove(&i) {
            if self.selection.selected(p) {
                return;
            }
            self.extras
                .retain(|other| packs[*other].manifest.id != p.manifest.id);
            self.extras.insert(i);
        }
        self.resolve(false);
    }
    fn source(&self, owner: Option<usize>) -> usize {
        match owner {
            None => 1,
            Some(i) if self.catalog.origins[i].starts_with("Workshop") => 3,
            _ => 2,
        }
    }
}

impl Manager {
    pub(super) fn load_scenarios(&mut self, cx: &mut Context<Self>) {
        let index = self.ensure_index(cx);
        if self.runs.loading || self.runs.ready {
            return;
        }
        let Some(game) = self.discovery.game.clone() else {
            self.runs.warning = Some("Choose your Uptime installation in Settings.".into());
            return;
        };
        let Some(cache) = crate::avatars::cache_directory().map(|p| p.with_file_name("runs"))
        else {
            self.runs.warning = Some("No local cache available.".into());
            return;
        };
        self.runs.loading = true;
        let scan = index.clone();
        let task = cx.background_spawn(async move {
            let data = scan.read();
            let packs = data.packs();
            let origins = packs.iter().map(|p| scan.origin(p)).collect();
            let catalog = Choices::with_origins(&game, &cache, &packs, origins)?;
            let mut notes = data.catalog.warnings.clone();
            if catalog.skipped > 0 {
                notes.push(format!(
                    "Skipped {} unsupported scenario files.",
                    catalog.skipped
                ));
            }
            let warning = (!notes.is_empty()).then(|| notes.join(" · "));
            Ok::<_, anyhow::Error>((
                Plan {
                    selection: Selection {
                        packs,
                        ..Default::default()
                    },
                    catalog,
                    ..Default::default()
                },
                warning,
            ))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if !std::sync::Arc::ptr_eq(&this.mod_index, &index) {
                    return;
                }
                this.runs.loading = false;
                match result {
                    Ok((plan, warning)) => {
                        this.runs.plan = plan;
                        this.runs.warning = warning;
                        this.runs.ready = true;
                    }
                    Err(e) => this.runs.warning = Some(format!("{e:#}")),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn create_run(&mut self, cx: &mut Context<Self>) {
        let plan = &self.runs.plan;
        if self.is_busy() || !self.runs.ready || plan.problem.is_some() {
            return;
        }
        let Some(scenario) = plan
            .selected
            .and_then(|i| plan.catalog.items.get(i))
            .cloned()
        else {
            return;
        };
        let Some(game) = self.discovery.game.clone() else {
            return;
        };
        let Some(cache) = crate::avatars::cache_directory().map(|p| p.with_file_name("runs"))
        else {
            return;
        };
        let mut title = self.runs.title.read(cx).value().trim().to_owned();
        if title.is_empty() {
            title = scenario.title.clone();
        }
        let saves = self.discovery.saves_dir.clone();
        let selection = plan.selection.clone();
        let sender = self.begin_activity(loading::Operation::StartRun, cx);
        self.error = false;
        let id = self.activity_id;
        let timer = cx.background_executor().timer(loading::MINIMUM_DISPLAY);
        let task = cx.background_spawn(async move {
            let progress = |s: &str| drop(sender.try_send(s.to_owned()));
            crate::progress::phase(&progress, "scan", "Checking selected mods");
            crate::progress::phase(&progress, "validate", "Validating selected packages");
            let catalog = selection.list(&game, &cache)?;
            anyhow::ensure!(
                catalog.items.contains(&scenario),
                "Scenario unavailable. Refresh the mod list."
            );
            let output = selection.create(
                &game,
                &cache,
                &Request {
                    scenario,
                    title,
                    catalog,
                    saves,
                },
                &progress,
            )?;
            let saved = save::read(&output)?;
            let mut entry = discovery::external_save(output);
            entry.modded = crate::library::modded_marker(&saved);
            Ok::<_, anyhow::Error>(entry)
        });
        cx.spawn(async move |this, cx| {
            let result = loading::present_activity(task, timer).await;
            let _ = this.update(cx, |this, cx| {
                if this.activity_id != id {
                    return;
                }
                this.operation = None;
                match result {
                    Ok(entry) => {
                        this.status = format!(
                            "Created and verified {}. Open Savegame editor to view it.",
                            entry.name
                        );
                        this.discovery.saves.insert(0, entry);
                        this.runs.choose(None, cx);
                    }
                    Err(e) => this.fail(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn scenario_page(&self, cx: &Context<Self>) -> Div {
        let r = &self.runs;
        let p = &r.plan;
        let ui = self.ui;
        let idle = !self.is_busy();
        let sidebar = Sidebar::new("run-sidebar", &r.sidebar)
            .width(self.nav_width())
            .area(scrollbars::Area::Maps)
            .header(
                self.run_modes(
                    false,
                    if p.selected.is_some() {
                        "Step 2 of 2 · Mods"
                    } else {
                        "Step 1 of 2 · Scenario"
                    }
                    .into(),
                    cx,
                ),
            );
        let page = div().flex().gap_2().size_full();
        let main = div().flex_1().min_w_0().min_h_0().flex().flex_col().gap_2();
        let Some(i) = p.selected else {
            let mut sources = noryx_ui::sidebar::SidebarGroup::new("run-source-types", "Sources");
            for (filter, label) in ["All scenarios", "Vanilla", "Local", "Workshop"]
                .into_iter()
                .enumerate()
            {
                let n = p
                    .catalog
                    .owners
                    .iter()
                    .filter(|o| filter == 0 || p.source(**o) == filter)
                    .count();
                sources = sources.item(
                    SidebarItem::new(("run-filter", filter), label)
                        .icon(
                            [
                                noryx_ui::icons::IconName::GridView,
                                noryx_ui::icons::IconName::Package,
                                noryx_ui::icons::IconName::Folder01,
                                noryx_ui::icons::IconName::Store01,
                            ][filter],
                        )
                        .selected(r.filter == filter)
                        .badge(ui.label(n.to_string(), MUTED, 12.))
                        .disabled(!idle)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.runs.filter = filter;
                            this.runs.choices.scroll_to_start();
                            cx.notify();
                        })),
                );
            }
            let mut list = div()
                .id("run-groups")
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_2();
            if let Some(warning) = &r.warning {
                list = list.child(ui.island().p_4().child(ui.meta(warning.clone())));
            }
            let mut start = 0;
            let mut visible = 0;
            for group in p.catalog.owners.chunk_by(|a, b| a == b) {
                let first = start;
                start += group.len();
                let owner = group[0];
                let kind = p.source(owner);
                if r.filter != 0 && r.filter != kind {
                    continue;
                }
                visible += group.len();
                let (title, source) = owner.map_or_else(
                    || ("Uptime".into(), "Vanilla".into()),
                    |j| {
                        let m = &p.selection.packs[j].manifest;
                        (
                            format!("{} · v{}", pretty_id(&m.id), m.version),
                            p.catalog.origins[j].clone(),
                        )
                    },
                );
                let mut section = div().flex_none().flex().flex_col().gap_1().mt_3().child(
                    div()
                        .flex()
                        .gap_3()
                        .items_center()
                        .mb_2()
                        .child(
                            ui.label(
                                if owner.is_none() {
                                    "Vanilla".to_string()
                                } else {
                                    title.clone()
                                },
                                TEXT,
                                FONT_TITLE,
                            )
                            .font_weight(FontWeight::SEMIBOLD),
                        )
                        .when(owner.is_some(), |row| {
                            row.child(ui.label(source.clone(), MUTED, 13.).flex_1().truncate())
                        }),
                );
                for j in first..start {
                    let scenario = &p.catalog.items[j];
                    let index = self.mod_index.clone();
                    section = section.child(
                        noryx_ui::motion::background(
                            div()
                                .id(("pick-scenario", j))
                                .w_full()
                                .min_h(px(72.))
                                .rounded_md()
                                .flex()
                                .items_center()
                                .gap_4()
                                .px_4()
                                .py_2()
                                .when(idle, |v| v.cursor_pointer())
                                .child(site_art::illustration(&scenario.title, 80.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            ui.label(scenario.title.clone(), TEXT, 14.)
                                                .font_weight(FontWeight::SEMIBOLD),
                                        )
                                        .child(
                                            ui.label(scenario.id.clone(), MUTED, 13.).truncate(),
                                        ),
                                )
                                .child(ui.label(
                                    ["", "Vanilla", "Local", "Workshop"][kind],
                                    MUTED,
                                    12.,
                                ))
                                .child(ui.label("Choose mods", ACCENT_TEXT, 13.))
                                .child(
                                    svg()
                                        .path("chevron-right.svg")
                                        .size(px(14.))
                                        .text_color(ui.rgb(ACCENT_TEXT)),
                                ),
                            ui.rgb(if ui.dark { 0x20242c } else { SURFACE }),
                            ui.rgb(0x30313B),
                            0.,
                        )
                        .enabled(idle)
                        .debug_selector(move || format!("pick-scenario-{j}"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.is_busy() || !std::sync::Arc::ptr_eq(&this.mod_index, &index) {
                                return;
                            }
                            this.runs.choose(Some(j), cx);
                            this.status =
                                "Check required packs and add any extras for this run.".into();
                            this.error = false;
                        })),
                    );
                }
                list = list.child(section);
            }
            if visible == 0 {
                list = list.child(ui.island().p_4().child(ui.meta(if r.loading {
                    "Reading scenarios…"
                } else {
                    "No scenarios found for this source."
                })));
            }
            return page.child(sidebar.group(sources)).child(
                main.child(ui.page_title(
                    "Choose a scenario",
                    format!(
                        "Step 1 of 2 · {}",
                        ["All scenarios", "Vanilla", "Local", "Workshop"][r.filter]
                    ),
                ))
                .child(
                    ui.island()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .p_4()
                        .child(r.choices.view(ui.0, scrollbars::Area::Creator, list)),
                ),
            );
        };
        let scenario = &p.catalog.items[i];
        let back = ui
            .icon_button(
                "runs-back",
                noryx_ui::icons::IconName::ArrowLeft01,
                "Back to scenarios",
                false,
                idle,
            )
            .debug_selector(|| "runs-back".into())
            .w_full()
            .on_click(cx.listener(|this, _, _, cx| {
                if !this.is_busy() {
                    this.runs.choose(None, cx);
                    this.error = false;
                    this.status = "Choose a scenario.".into();
                }
            }));
        let owner = p.owner();
        let source = owner.map_or_else(
            || "Vanilla".into(),
            |j| {
                let base = &p.selection.packs[j].manifest;
                format!(
                    "{} · v{} · {}",
                    pretty_id(&base.id),
                    base.version,
                    p.catalog.origins[j]
                )
            },
        );
        let required = p.required_count();
        let optional = p.included.len() - required;
        let explanation =
            "Only this new save uses the selected mods. Refreshing resets the run selection.";
        let summary = div()
            .p_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                ui.label(scenario.title.clone(), TEXT, FONT_TITLE)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(ui.meta(source))
            .child(ui.meta(format!("{required} required · {optional} optional")))
            .child(ui.meta(explanation));
        let title = ui.input_field(
            "Savegame name",
            "Leave blank to use the scenario title.",
            r.title.clone(),
        );
        let reset = ui
            .button(
                "clear-packs",
                "Reset extras",
                false,
                idle && !p.extras.is_empty(),
            )
            .w_full()
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.is_busy() {
                    this.runs.plan.choose(Some(i));
                    this.error = false;
                    cx.notify();
                }
            }));
        let mut sidebar = sidebar
            .toolbar(back)
            .content(summary)
            .content(div().p_2().child(title))
            .content(reset);
        if !p.scripts.is_empty() {
            let label = if p.selection.lua_allowed {
                "Revoke Lua permission"
            } else {
                "Allow Lua for this run"
            };
            let confirmation = ui
                .button("confirm-lua", label, false, idle)
                .debug_selector(|| "confirm-lua".into())
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.is_busy() {
                        return;
                    }
                    let p = &mut this.runs.plan;
                    p.resolve(!p.selection.lua_allowed);
                    this.error = false;
                    cx.notify();
                }));
            let note = "Only allow trusted packs. Uptime runs their scripts when creating and verifying this run.";
            sidebar = sidebar.content(
                div()
                    .p_2()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(ui.label(format!("Lua · {}", p.scripts), 0xe6b84a, FONT_META))
                    .child(ui.meta(note))
                    .child(confirmation),
            );
        }
        let problem = p.problem.as_deref();
        let footer = ui
            .island()
            .debug_selector(|| "run-actions".into())
            .px_4()
            .py_2()
            .h(px(48.))
            .flex_none()
            .flex()
            .gap_3()
            .items_center()
            .child(
                ui.label(
                    if self.error {
                        self.status.clone()
                    } else {
                        problem
                            .unwrap_or("Ready to create a separate, verified savegame.")
                            .to_owned()
                    },
                    if self.error || problem.is_some() {
                        0xf59290
                    } else {
                        MUTED
                    },
                    FONT_SMALL,
                )
                .flex_1()
                .min_w_0()
                .truncate(),
            )
            .child(
                ui.button(
                    "start-run",
                    "Create savegame",
                    true,
                    idle && problem.is_none(),
                )
                .on_click(cx.listener(|this, _, _, cx| this.create_run(cx))),
            );
        page.child(sidebar).child(
            main.child(ui.page_title(
                "Choose mods",
                "Required packages stay in this run. Add only the extras you want.",
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .flex_1()
                    .min_h_0()
                    .child(
                        ui.island()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .p_4()
                            .child(self.run_column(false, cx)),
                    )
                    .child(
                        ui.island()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .p_4()
                            .child(self.run_column(true, cx)),
                    ),
            )
            .child(footer),
        )
    }

    fn run_column(&self, included: bool, cx: &Context<Self>) -> Div {
        let r = &self.runs;
        let p = &r.plan;
        let ui = self.ui;
        let (title, subtitle, rows, window, scroll, area, id) = if included {
            (
                "In this run",
                "Required packages and selected extras",
                &p.included,
                &r.included,
                &r.right,
                scrollbars::Area::Registered,
                "run-included",
            )
        } else {
            (
                "Installed mods",
                "Available content on this computer",
                &p.available,
                &r.available,
                &r.left,
                scrollbars::Area::Installed,
                "run-available",
            )
        };
        let mut list = window.render(id, scroll, rows.len(), |j| {
            let i = rows[j];
            let pack = &p.selection.packs[i];
            let m = &pack.manifest;
            let base = Some(i) == p.owner();
            let fixed = included && !p.extras.contains(&i);
            let supported = m.run_supported();
            let enabled = !self.is_busy() && supported && !fixed;
            let (action, tone) = if base {
                ("Scenario", Tone::Neutral)
            } else if fixed {
                ("Required", Tone::Neutral)
            } else if !supported {
                ("Unsupported", Tone::Warning)
            } else if included && p.required.contains(&m.id) {
                ("Reset source", Tone::Neutral)
            } else if included {
                ("Remove", Tone::Removal)
            } else if p.selection.enabled.contains(&m.id) {
                ("Use copy", Tone::Primary)
            } else {
                ("+ Add", Tone::Primary)
            };
            let mut button = ui
                .action(format!("run-pack-{i}"), action, tone, enabled)
                .debug_selector(move || format!("run-pack-{i}"));
            if enabled {
                let index = self.mod_index.clone();
                button = button.on_click(cx.listener(move |this, _, _, cx| {
                    if !this.is_busy() && std::sync::Arc::ptr_eq(&this.mod_index, &index) {
                        this.runs.plan.toggle(i);
                        this.error = false;
                        this.runs.right.scroll_to_start();
                        cx.notify();
                    }
                }));
            }
            let mut note = p.catalog.origins[i].clone();
            if included && p.required.contains(&m.id) && !base {
                note.push_str(" · Required");
            }
            if m.uses_lua() {
                note.push_str(if m.kind == ["script"] {
                    " · Lua script"
                } else {
                    " · Content + Lua"
                });
            }
            for (id, range) in &m.dependencies {
                note.push_str(&format!(" · Requires {id} {range}"));
            }
            self.mod_card(&m.id, &m.version, note, Tone::Neutral, button)
        });
        if rows.is_empty() {
            list = list.child(
                ui.meta(if included {
                    "Vanilla · No mods selected"
                } else {
                    "No additional mods available."
                })
                .p_2(),
            );
        }
        ui.panel(title, rows.len(), subtitle, scroll.view(ui.0, area, list))
    }
}
