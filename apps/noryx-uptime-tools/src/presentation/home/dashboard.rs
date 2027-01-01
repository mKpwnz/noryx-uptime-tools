use super::*;
use noryx_ui::icons::Icon;
use scrollbars::Area;

fn activity_icon(ui: Ui, path: &'static str, shortcut: bool) -> Div {
    div()
        .size(px(32.))
        .flex_none()
        .rounded(px(5.))
        .flex()
        .items_center()
        .justify_center()
        .debug_selector(|| "home-activity-icon".into())
        .bg(ui.rgb(if ui.dark { 0x20242c } else { SURFACE }))
        .child(
            svg()
                .path(path)
                .size(px(18.))
                .text_color(ui.rgb(if shortcut { ACCENT_TEXT } else { MUTED })),
        )
}

impl Manager {
    fn home_heading(&self, title: &'static str) -> Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(54.))
            .px_5()
            .gap_4()
            .child(
                self.ui
                    .label(title, TEXT, FONT_TITLE)
                    .font_weight(FontWeight::SEMIBOLD),
            )
    }
    fn welcome(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let latest = self.home.recent.first();
        let target = latest.map(|e| e.target.clone());
        let snapshot = target.as_ref().and_then(|item| match item {
            Target::Snapshot { path, run, hash }
                if self.selected_save.as_ref() == Some(path)
                    && self.loaded.as_ref().is_some_and(|s| &s.source_hash == hash) =>
            {
                self.discovery
                    .saves
                    .iter()
                    .find(|e| &e.path == path && &e.run_key() == run)
            }
            _ => None,
        });
        let page = latest.map_or(Page::Home, |e| e.target.page());
        let action = match page {
            Page::Rack => "Open rack",
            Page::Explorer => "Inspect model",
            Page::ModManager => "Resume editing",
            _ => "Open savegame",
        };
        let (_, title, icon) = page.navigation();
        let preview = target.as_ref().and_then(|t| self.home_preview(t));
        ui.island()
            .flex()
            .items_center()
            .px_5()
            .pb_5()
            .pt_4()
            .gap_4()
            .h(px(322.))
            .debug_selector(|| "home-resume".into())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .h_full()
                    .flex_col()
                    .items_start()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                svg()
                                    .path(icon)
                                    .size(px(16.))
                                    .text_color(ui.color(ACCENT_TEXT)),
                            )
                            .child(ui.label(
                                if latest.is_some() {
                                    title
                                } else {
                                    "Uptime Tools"
                                },
                                ACCENT_TEXT,
                                FONT_META,
                            ))
                            .when_some(latest, |row, e| {
                                row.child(ui.label(e.time(), MUTED, FONT_SMALL))
                            }),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px((self.viewport_width * 0.02).clamp(28., 36.)))
                                    .child(
                                        latest.map_or_else(|| "Welcome".into(), |e| e.name.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(FONT_BODY))
                                    .text_color(ui.color(MUTED))
                                    .child(latest.map_or_else(
                                        || "Your latest work will appear here.".into(),
                                        |e| e.context.clone(),
                                    )),
                            )
                            .when_some(latest, |block, e| {
                                if let Some(entry) = snapshot
                                    && self.viewport_width >= 1120.
                                {
                                    use crate::save::analysis::Area;
                                    use editor_ui::Section;
                                    let section = match self.editor.section {
                                        Section::General => "General",
                                        Section::Mods => "Mods",
                                        Section::Service(service) => service.label(),
                                        Section::Beta(area) => match area {
                                            Area::Overview => "Overview",
                                            Area::Hardware => "Hardware & parts",
                                            Area::Services => "Services",
                                            Area::Network => "Network",
                                            Area::Customers => "Customers",
                                            Area::Workloads => "Workloads",
                                            Area::Diagnostics => "Snapshot diagnostics",
                                        },
                                    };
                                    let facts = [
                                        (
                                            "Branch",
                                            if entry.run_key().starts_with("beta:") {
                                                "Beta"
                                            } else {
                                                "Stable"
                                            }
                                            .to_owned(),
                                        ),
                                        (
                                            "Progress",
                                            entry.day.map_or_else(
                                                || "Unknown".into(),
                                                |d| format!("Day {d}"),
                                            ),
                                        ),
                                        ("Page", section.to_owned()),
                                        ("Map", entry.site.clone()),
                                    ];
                                    return block.child(
                                        div()
                                            .flex()
                                            .gap_4()
                                            .mt_3()
                                            .debug_selector(|| "resume-facts".into())
                                            .children(facts.into_iter().map(|(key, value)| {
                                                div()
                                                    .min_w_0()
                                                    .child(ui.label(key, MUTED, 12.))
                                                    .child(
                                                        ui.label(value, TEXT, 14.)
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .truncate(),
                                                    )
                                            })),
                                    );
                                }
                                let fact = match &e.target {
                                    Target::Rack { project_name, .. } => {
                                        format!("Project  ·  {project_name}")
                                    }
                                    Target::Model { id, .. } => format!("SKU  ·  {id}"),
                                    Target::Snapshot { hash, .. } => format!(
                                        "Snapshot  ·  {}",
                                        hash.trim_start_matches("sha256:")
                                            .chars()
                                            .take(12)
                                            .collect::<String>()
                                    ),
                                };
                                block.child(div().truncate().text_size(px(FONT_META)).child(fact))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(
                                ui.button("resume-home", action, true, !self.is_busy())
                                    .px(px(16.))
                                    .gap_4()
                                    .debug_selector(|| "home-primary".into())
                                    .child(Icon::new(IconName::ArrowRight01).size(16.))
                                    .on_click(cx.listener(move |v, _, w, cx| {
                                        if let Some(t) = target.clone() {
                                            v.resume_work(t, w, cx)
                                        } else {
                                            v.navigate(Page::ModManager, w, cx)
                                        }
                                    })),
                            )
                            .when_some(latest, |row, e| {
                                let pin = e.target.clone();
                                row.child(noryx_ui::tooltip::text(
                                    "resume-pin-tip",
                                    if e.pinned { "Unpin" } else { "Pin" },
                                    ui.glyph_action(
                                        "resume-pin",
                                        if e.pinned {
                                            IconName::PinOff
                                        } else {
                                            IconName::Pin
                                        },
                                        true,
                                    )
                                    .debug_selector(|| "resume-pin".into())
                                    .on_click(cx.listener(
                                        move |v, _, _, cx| {
                                            v.home.pin(&pin);
                                            cx.notify();
                                        },
                                    )),
                                ))
                            }),
                    ),
            )
            .child(
                div()
                    .w(relative(0.40))
                    .relative()
                    .h_full()
                    .child(islands::detail_grid().w_full())
                    .flex()
                    .justify_center()
                    .items_center()
                    .child(if let Some(frame) = preview {
                        img(frame)
                            .w_full()
                            .h_full()
                            .object_fit(ObjectFit::Contain)
                            .into_any_element()
                    } else if let Some(entry) = snapshot {
                        site_art::illustration(
                            &entry.site,
                            (self.viewport_width * 0.22).clamp(168., 406.),
                        )
                        .into_any_element()
                    } else {
                        svg()
                            .path(icon)
                            .size(px(126.))
                            .text_color(ui.color(ACCENT_TEXT).opacity(0.38))
                            .into_any_element()
                    }),
            )
    }
    fn start_panel(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let mut panel = ui
            .island()
            .debug_selector(|| "home-start-panel".into())
            .flex()
            .flex_col()
            .h(px(322.))
            .px_2()
            .child(
                self.home_heading("Start").px_3().justify_between().child(
                    noryx_ui::motion::background(
                        div()
                            .id("home-projects")
                            .h(px(32.))
                            .px(px(6.))
                            .gap(px(7.))
                            .debug_selector(|| "home-projects".into())
                            .flex()
                            .items_center()
                            .rounded(px(4.))
                            .cursor_pointer()
                            .child(
                                Icon::new(IconName::Folder01)
                                    .size(16.)
                                    .color(ui.rgb(ACCENT_TEXT)),
                            )
                            .child(
                                ui.label("Rack projects", ACCENT_TEXT, 13.)
                                    .font_weight(FontWeight(550.)),
                            ),
                        ui.rgb(BG),
                        ui.rgb(0x30313B),
                        0.,
                    )
                    .on_click(cx.listener(|v, _, w, cx| v.launch_rack(false, w, cx))),
                ),
            );
        for (page, name, description) in [
            (
                Page::ModManager,
                "Open savegame",
                "Choose a save and snapshot",
            ),
            (Page::Scenarios, "New run", "Select a scenario and its mods"),
            (
                Page::Sandbox,
                "New sandbox",
                "Set the map and starting conditions",
            ),
            (Page::Rack, "Design a rack", "Choose a name and rack height"),
            (
                Page::Explorer,
                "Explore hardware",
                "Inspect models, ports and specifications",
            ),
        ] {
            panel = panel.child(
                noryx_ui::motion::background(
                    div()
                        .id(("home-start", page as usize))
                        .flex_none()
                        .flex()
                        .items_center()
                        .rounded_md()
                        .h(px(52.))
                        .px_3()
                        .cursor_pointer()
                        .gap(px(14.))
                        .debug_selector(move || format!("home-shortcut-{}", page.navigation().0))
                        .child(activity_icon(
                            ui,
                            if page == Page::ModManager {
                                "noryx-icons/folder-open.svg"
                            } else {
                                page.navigation().2
                            },
                            true,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .child(
                                    ui.label(name, TEXT, FONT_META)
                                        .font_weight(FontWeight::SEMIBOLD),
                                )
                                .min_w_0()
                                .child(ui.label(description, MUTED, 12.5).truncate()),
                        )
                        .child(
                            svg()
                                .path(IconName::ChevronRight.path())
                                .size(px(14.))
                                .text_color(ui.color(MUTED)),
                        ),
                    ui.rgb(BG),
                    ui.rgb(SURFACE),
                    0.,
                )
                .on_click(cx.listener(move |v, _, w, cx| {
                    if page == Page::Rack {
                        v.launch_rack(true, w, cx)
                    } else {
                        v.navigate(page, w, cx)
                    }
                })),
            );
        }
        panel
    }

    fn recent_row(&self, i: usize, entry: &Entry, pins: bool, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let (_, label, icon) = entry.target.page().navigation();
        let open = entry.target.clone();
        let pin = open.clone();
        let detail = entry.context.clone();
        let button = if entry.pinned {
            IconName::PinOff
        } else {
            IconName::Pin
        };
        let key = 2 * i + usize::from(pins);
        div()
            .flex()
            .items_center()
            .flex_none()
            .h(px(52.))
            .gap_1()
            .child(
                noryx_ui::motion::background(
                    div()
                        .id(("work", key))
                        .flex()
                        .items_center()
                        .h_full()
                        .flex_1()
                        .min_w_0()
                        .px_3()
                        .gap(px(14.))
                        .rounded_md()
                        .cursor_pointer()
                        .child(activity_icon(ui, icon, false))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(FONT_META))
                                .child(
                                    div()
                                        .truncate()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(entry.name.clone()),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(FONT_SMALL))
                                        .text_color(ui.color(MUTED))
                                        .child(detail),
                                ),
                        )
                        .when(!pins, |row| {
                            row.when(self.viewport_width > 1120., |r| {
                                r.child(ui.label(label, MUTED, 13.).w(relative(0.25)).truncate())
                            })
                            .child(
                                ui.label(entry.time(), MUTED, FONT_SMALL)
                                    .w(px(86.))
                                    .flex_none()
                                    .text_right()
                                    .truncate(),
                            )
                        }),
                    ui.rgb(BG),
                    ui.rgb(SURFACE),
                    0.,
                )
                .on_click(cx.listener(move |v, _, w, cx| v.resume_work(open.clone(), w, cx))),
            )
            .child(noryx_ui::tooltip::text(
                ("work-pin-tip", key),
                if entry.pinned { "Unpin" } else { "Pin" },
                noryx_ui::motion::background(
                    div()
                        .id(("pin", key))
                        .size(px(32.))
                        .rounded_md()
                        .flex()
                        .justify_center()
                        .items_center()
                        .cursor_pointer()
                        .child(
                            svg().path(button.path()).size(px(16.)).text_color(
                                ui.color(if entry.pinned { ACCENT_TEXT } else { MUTED }),
                            ),
                        ),
                    ui.rgb(BG),
                    ui.rgb(HOVER),
                    0.,
                )
                .on_click(cx.listener(move |v, _, _, cx| {
                    v.home.pin(&pin);
                    cx.notify();
                })),
            ))
    }

    fn work_list(&self, pins: bool, wide: bool, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let mut head = self.home_heading(if pins { "Pinned" } else { "Recent work" });
        let mut panel = ui.island().min_h_0().flex_1().flex().flex_col();
        if !pins {
            let mut filters = ui.segment_track();
            for (i, (label, page)) in [
                ("All", None),
                ("Saves", Some(Page::ModManager)),
                ("Racks", Some(Page::Rack)),
                ("Models", Some(Page::Explorer)),
            ]
            .into_iter()
            .enumerate()
            {
                filters = filters.child(
                    ui.segment(("home-filter", i), label, self.home.filter == page, true)
                        .h(px(28.))
                        .min_w(px(if wide { 56. } else { 42. }))
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.home.set_filter(page);
                            v.scroll_to_start(Area::Dashboard);
                            cx.notify();
                        })),
                );
            }
            let search = div()
                .flex_1()
                .min_w_0()
                .max_w(px((self.viewport_width * 0.18).clamp(180., 328.)))
                .child(self.home.search.clone());
            if wide {
                head = head.child(filters).child(div().flex_1()).child(search);
            } else {
                panel = panel.child(head);
                head = div()
                    .flex()
                    .items_center()
                    .px_3()
                    .pb_2()
                    .gap_2()
                    .child(filters)
                    .child(search);
            }
        }
        if pins {
            head = head
                .justify_between()
                .child(Icon::new(IconName::Pin).size(16.).color(ui.rgb(MUTED)));
        }
        let query = self.home.search.read(cx).value().trim().to_lowercase();
        let mut rows = div()
            .id(if pins { "home-pins" } else { "home-recent" })
            .flex()
            .flex_col()
            .px_2()
            .pb_2()
            .overflow_y_scroll();
        let mut empty = true;
        for (i, e) in self.home.recent.iter().enumerate() {
            if if pins {
                e.pinned
            } else {
                e.matches(self.home.filter, &query)
            } {
                rows = rows.child(self.recent_row(i, e, pins, cx));
                empty = false;
            }
        }
        if empty {
            let filtered = !pins && !self.home.recent.is_empty();
            rows = rows.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .py_6()
                    .gap_3()
                    .child(ui.meta(if pins {
                        "Pin recent work to keep it here."
                    } else if filtered {
                        "No matching activity"
                    } else {
                        "No recent work yet"
                    }))
                    .when(filtered, |r| {
                        r.child(
                            ui.button("reset-recent", "Clear filters", false, true)
                                .on_click(cx.listener(|v, _, _, cx| {
                                    v.home.set_filter(None);
                                    v.home
                                        .search
                                        .update(cx, |field, cx| field.set_value("", cx));
                                    cx.notify();
                                })),
                        )
                    }),
            );
        }
        panel.child(head).child(
            div()
                .id(if pins { "pins-scroll" } else { "recent-scroll" })
                .min_h_0()
                .flex_1()
                .flex()
                .child(if pins {
                    self.home.pins.view(ui.0, Area::Dashboard, rows)
                } else {
                    self.scroller(Area::Dashboard, rows, cx)
                }),
        )
    }
    pub(in crate::presentation) fn dashboard(&self, window: &Window, cx: &Context<Self>) -> Div {
        let width = f32::from(window.viewport_size().width);
        let mut right = div()
            .flex_none()
            .w(px((width * 0.27).clamp(350., 540.).round()))
            .flex()
            .flex_col()
            .gap_2()
            .child(self.start_panel(cx));
        let drafts = self.drafts();
        if !drafts.is_empty() {
            let mut unfinished = self
                .ui
                .island()
                .flex()
                .flex_col()
                .pb_2()
                .child(self.home_heading("Unfinished work"));
            for (p, name) in drafts {
                unfinished = unfinished.child(
                    self.ui
                        .navigation_surface(
                            ("draft", p as usize),
                            name,
                            p.navigation().2,
                            false,
                            BG,
                        )
                        .mx_2()
                        .overflow_hidden()
                        .child(div().flex_1())
                        .child(
                            div()
                                .size(px(7.))
                                .flex_none()
                                .rounded_full()
                                .bg(rgb(0xe2b747)),
                        )
                        .on_click(cx.listener(move |v, _, w, cx| v.navigate(p, w, cx))),
                );
            }
            right = right.child(unfinished);
        }
        div()
            .size_full()
            .flex()
            .gap_2()
            .debug_selector(|| "home-page".into())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.welcome(cx))
                    .child(self.work_list(false, width >= 1190., cx)),
            )
            .child(right.child(self.work_list(true, true, cx)))
    }
}
