//! A persistent starting view and a reversible per-window working view.
use super::*;
use theme::RackView;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::presentation::planner) struct Profile {
    mode: RackView,
    labels: bool,
    labels_3d: bool,
}
impl Profile {
    fn saved(p: &theme::Preferences) -> Self {
        Self {
            mode: p.designer_view(),
            labels: p.rack_labels.unwrap_or(true),
            labels_3d: p.labels_3d(),
        }
    }
}

#[derive(Default)]
pub(in crate::presentation::planner) struct Views {
    pub(in crate::presentation::planner) menu: bool,
    pub(in crate::presentation::planner) setup: Option<Profile>,
    using_custom: bool,
    asked: bool,
    error: Option<String>,
    #[cfg(test)]
    pub(in crate::presentation::planner) test_settings: Option<PathBuf>,
}
impl Views {
    pub(in crate::presentation::planner) fn open(
        &mut self,
        designer: bool,
        p: &theme::Preferences,
    ) {
        self.menu = false;
        self.using_custom = false;
        self.error = None;
        self.setup =
            (designer && !self.asked && p.rack_labels.is_none()).then(|| Profile::saved(p));
    }
}

impl Planner {
    fn profile(&self) -> Profile {
        let mode = if self.editing_3d() {
            RackView::Design
        } else if self.live {
            RackView::Live
        } else if self.scene {
            RackView::Scene
        } else {
            RackView::Layout
        };
        Profile {
            mode,
            labels: self.labels,
            labels_3d: self.labels_3d,
        }
    }
}

impl Manager {
    pub(in crate::presentation) fn update_rack_defaults(&mut self) {
        let s = &mut self.planner;
        let profile = Profile::saved(&self.preferences);
        s.preview_labels = profile.labels;
        if s.stage != Stage::Designer || !s.views.using_custom {
            s.labels_3d = profile.labels_3d;
        }
        if s.stage == Stage::Designer && !s.views.using_custom && s.resume.is_some() {
            s.resume = Some(profile.mode);
            s.labels = profile.labels;
            if s.views.setup.is_some() {
                s.views.setup = Some(profile);
            }
        }
    }

    fn use_profile(&mut self, profile: Profile, custom: bool, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        s.views.using_custom = custom;
        s.labels_3d = profile.labels_3d;
        s.labels = profile.labels;
        self.apply_rack_view(profile.mode, cx);
    }

    fn store_profile(&mut self, profile: Profile) -> Result<()> {
        let mut next = self.preferences.clone();
        next.set_designer_view(profile.mode);
        next.rack_labels = Some(profile.labels);
        next.rack_labels_3d = Some(profile.labels_3d);
        next.avatars = self.avatars_enabled;
        #[cfg(not(test))]
        next.save()?;
        #[cfg(test)]
        next.save_to(
            self.planner
                .views
                .test_settings
                .clone()
                .ok_or_else(|| anyhow::anyhow!("Missing isolated settings path"))?,
        )?;
        self.preferences = next;
        self.update_rack_defaults();
        Ok(())
    }

    fn confirm_profile(&mut self, profile: Profile, cx: &mut Context<Self>) {
        let result = if let Some(owner) = self.planner.owner.clone() {
            owner
                .update(cx, |main, cx| {
                    main.store_profile(profile)?;
                    cx.notify();
                    Ok(main.preferences.clone())
                })
                .and_then(|prefs: Result<theme::Preferences>| prefs)
                .map(|p| self.preferences = p)
        } else {
            self.store_profile(profile)
        };
        if let Err(e) = result {
            self.planner.views.error = Some(format!("Could not save your defaults. {e}"));
            cx.notify();
            return;
        }
        self.planner.views.setup = None;
        self.use_profile(profile, false, cx);
    }

    pub(super) fn rack_view_controls(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let current = s.profile();
        let name = RackView::OPTIONS
            .iter()
            .find(|(_, m)| *m == current.mode)
            .map_or("View", |v| v.0);
        let open = !s.views.menu;
        div()
            .relative()
            .child(
                ui.select_trigger("designer-view", name, !open)
                    .w(px(166.))
                    .debug_selector(|| "designer-view".into())
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.planner.views.menu = open;
                        v.planner.sources_open = false;
                        v.planner.menu = None;
                        cx.notify();
                    })),
            )
            .when(!open, |el| {
                el.child(deferred(self.view_options(current, cx)).with_priority(10))
            })
    }

    pub(in crate::presentation) fn rack_label_toggle(
        &self,
        spatial: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = if spatial {
            "rack-labels-3d"
        } else {
            "rack-labels-2d"
        };
        let enabled = if spatial {
            self.planner.labels_3d
        } else {
            self.planner.labels
        };
        self.ui
            .smooth_toggle(id, "Labels", enabled, ControlSize::XSmall, true)
            .h(px(26.))
            .px_2()
            .debug_selector(move || id.into())
            .on_click(cx.listener(move |v, _, _, cx| {
                let s = &mut v.planner;
                if spatial {
                    s.labels_3d = !s.labels_3d;
                } else {
                    s.labels = !s.labels;
                }
                if s.stage == Stage::Designer {
                    s.views.using_custom = true;
                }
                cx.notify();
            }))
    }

    fn view_options(&self, current: Profile, cx: &Context<Self>) -> Stateful<Div> {
        let ui = self.ui;
        let mut list = div()
            .absolute()
            .left_0()
            .top(px(38.))
            .w(px(326.))
            .id("view-options")
            .occlude()
            .bg(ui.rgb(SURFACE))
            .border_1()
            .border_color(ui.rgb(BORDER))
            .rounded_md()
            .p_1()
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(2.))
            .on_mouse_down_out(cx.listener(|v, _, _, cx| {
                v.planner.views.menu = false;
                cx.notify();
            }));
        for i in [0, 1, 3, 2] {
            let (_, mode) = RackView::OPTIONS[i];
            let label = match mode {
                RackView::Layout => "Layout  ·  2D editor and catalog",
                RackView::Live => "Live 3D  ·  2D editor with 3D preview",
                RackView::Design => "3D Design  ·  Place devices directly in 3D",
                RackView::Scene => "3D only  ·  Inspect in full width",
            };
            list = list.child(
                ui.select_option(("rack-mode", i), label, current.mode == mode, false)
                    .debug_selector(move || format!("rack-mode-{i}"))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if current.mode == mode {
                            v.planner.views.menu = false;
                            cx.notify();
                        } else {
                            v.use_profile(Profile { mode, ..current }, true, cx);
                        }
                    })),
            );
        }
        list.child(div().h(px(1.)).bg(ui.rgb(BORDER)).my_1()).child(
            ui.select_option("edit-defaults", "Edit defaults…", false, false)
                .debug_selector(|| "edit-defaults".into())
                .on_click(cx.listener(|v, _, _, cx| {
                    v.planner.views.menu = false;
                    v.planner.views.error = None;
                    v.planner.views.setup = Some(Profile::saved(&v.preferences));
                    cx.notify();
                })),
        )
    }

    pub(super) fn rack_defaults_dialog(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let draft = s
            .views
            .setup
            .unwrap_or_else(|| Profile::saved(&self.preferences));
        let first = self.preferences.rack_labels.is_none();
        let mut panel = ui
            .island()
            .flex()
            .flex_col()
            .p_5()
            .gap_3()
            .debug_selector(|| "rack-view-setup".into())
            .child(
                ui.label(
                    if first {
                        "How do you like to design?"
                    } else {
                        "Designer defaults"
                    },
                    TEXT,
                    FONT_HEADING,
                )
                .font_weight(FontWeight::SEMIBOLD),
            )
            .child(ui.meta(
                "Choose a starting view. Changes in the designer apply only to that window.",
            ));
        for row in [[0, 1], [3, 2]] {
            let mut cards = div().flex().gap_2();
            for i in row {
                let (title, mode) = RackView::OPTIONS[i];
                let selected = draft.mode == mode;
                let (widths, desc): (&[f32], _) = match mode {
                    RackView::Layout => (&[0.4, 0.6], "Edit the layout beside the catalog."),
                    RackView::Live => (&[0.3, 0.3, 0.4], "Edit the layout with a 3D preview."),
                    RackView::Design => (&[0.65, 0.35], "Mount devices directly in 3D."),
                    RackView::Scene => (&[1.], "Inspect the rack in full width."),
                };
                let mut diagram = div().w(px(64.)).h(px(30.)).flex().gap(px(3.));
                for (col, width) in widths.iter().enumerate() {
                    diagram = diagram.child(
                        div().w(relative(*width)).h_full().rounded_sm().bg(ui
                            .rgb(if col == 0 && mode != RackView::Layout {
                                ACCENT
                            } else {
                                MUTED
                            })
                            .opacity(if col == 0 { 0.92 } else { 0.45 })),
                    );
                }
                cards = cards.child(
                    div()
                        .id(("default-view", i))
                        .flex_1()
                        .min_w_0()
                        .p_3()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .debug_selector(move || format!("default-view-{i}"))
                        .rounded_md()
                        .cursor_pointer()
                        .bg(if selected {
                            ui.rgb(ACCENT).opacity(0.17)
                        } else {
                            ui.rgb(SURFACE)
                        })
                        .hover(move |v| {
                            v.bg(ui
                                .rgb(if selected { ACCENT } else { HOVER })
                                .opacity(if selected { 0.25 } else { 1. }))
                        })
                        .child(
                            div().flex().items_center().gap_3().child(diagram).child(
                                ui.label(
                                    title,
                                    if selected { ACCENT_TEXT } else { TEXT },
                                    FONT_BODY,
                                )
                                .font_weight(FontWeight::SEMIBOLD),
                            ),
                        )
                        .child(ui.label(desc, MUTED, FONT_SMALL))
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.planner.views.setup = Some(Profile { mode, ..draft });
                            cx.notify();
                        })),
                );
            }
            panel = panel.child(cards);
        }
        panel
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(ui.label("2D layout labels", TEXT, FONT_BODY).flex_1())
                    .child(
                        ui.switch("default-labels", draft.labels, true)
                            .debug_selector(|| "default-labels".into())
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.planner.views.setup = Some(Profile {
                                    labels: !draft.labels,
                                    ..draft
                                });
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(ui.label("3D labels", TEXT, FONT_BODY).flex_1())
                    .child(
                        ui.switch("default-labels-3d", draft.labels_3d, true)
                            .debug_selector(|| "default-labels-3d".into())
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.planner.views.setup = Some(Profile {
                                    labels_3d: !draft.labels_3d,
                                    ..draft
                                });
                                cx.notify();
                            })),
                    ),
            )
            .when_some(s.views.error.clone(), |v, msg| {
                v.child(ui.label(msg, TEXT, FONT_BODY))
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        ui.button(
                            "cancel-profile",
                            if first { "Later" } else { "Cancel" },
                            false,
                            true,
                        )
                        .debug_selector(|| "cancel-profile".into())
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.planner.views.setup = None;
                            v.planner.views.asked = true;
                            cx.notify();
                        })),
                    )
                    .child(
                        ui.button("confirm-profile", "Save defaults", true, true)
                            .debug_selector(|| "confirm-profile".into())
                            .on_click(cx.listener(move |v, _, _, cx| v.confirm_profile(draft, cx))),
                    ),
            )
    }
}
