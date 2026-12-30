use super::*;
mod catalog;
use data::SIZES;
use noryx_ui::{ButtonVariant, ControlSize};

mod drag;
mod settings;
use drag::{Drag, PITCH, RAIL};
impl Manager {
    fn open_component(&mut self, start: u8, at: Point<Pixels>, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        s.reset_pick();
        if let Some(device) = s.book.current().at(start) {
            s.local_name
                .update(cx, |field, cx| field.set_value(&device.local_name, cx));
            s.menu = Some((start, at));
            cx.notify();
        }
    }
    pub(in crate::presentation) fn rack_page(&self, window: &Window, cx: &Context<Self>) -> Div {
        let s = &self.planner;
        let ui = self.ui;
        let mut main = div().flex().flex_col().size_full().relative().gap_2();
        if !s.ready || s.fronts.len() < s.preload_total {
            let done = s.fronts.len();
            let total = s.preload_total;
            let info = if total == 0 {
                "Reading hardware sources…".to_owned()
            } else {
                format!("Preparing component images   ·   {done} / {total}")
            };
            return main.items_center().justify_center().child(
                ui.island()
                    .flex()
                    .flex_col()
                    .w(px(432.))
                    .p_5()
                    .gap_3()
                    .debug_selector(|| "front-progress".into())
                    .child(ui.label("Rack Studio", TEXT, FONT_HEADING))
                    .child(ui.meta(info))
                    .child(
                        div()
                            .h(px(4.))
                            .rounded_md()
                            .w_full()
                            .bg(ui.rgb(BORDER))
                            .child(
                                div()
                                    .h_full()
                                    .rounded_md()
                                    .bg(ui.rgb(ACCENT))
                                    .w(relative(done as f32 / total.max(1) as f32)),
                            ),
                    ),
            );
        }
        if s.stage == Stage::Designer {
            main = main.child(self.rack_toolbar(cx));
        }
        if s.stage == Stage::Placement {
            main = main.child(
                div()
                    .flex()
                    .flex_none()
                    .gap_2()
                    .child(
                        ui.island()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .p_3()
                            .gap_3()
                            .child(self.studio_back(Stage::Projects, "‹ Projects", cx))
                            .child(
                                ui.label("Placement", TEXT, FONT_HEADING)
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(ui.meta(s.book.current().name.clone()).flex_1().truncate()),
                    )
                    .child(self.placement_steps(window)),
            );
        }
        if let Some(message) = s.locked.as_ref().or(s.error.as_ref()) {
            main = main.child(self.ui.island().flex_none().p_2().child(self.ui.label(
                message.clone(),
                ACCENT_TEXT,
                FONT_META,
            )));
        }
        if s.stage == Stage::Projects {
            main = main.child(self.project_view(window, cx));
        } else if s.stage == Stage::Placement {
            main = main.child(self.placement_library(window, cx));
        } else if s.scene && !s.live {
            main = main.child(self.rack_viewport(cx));
        } else {
            let width = f32::from(window.viewport_size().width);
            let mut workspace = div().flex().flex_1().min_h_0().gap_2();
            if s.live {
                workspace = workspace.child(
                    div()
                        .flex()
                        .flex_col()
                        .w(relative(if width < 1340. { 0.25 } else { 0.29 }))
                        .min_w_0()
                        .flex_none()
                        .child(self.rack_viewport(cx)),
                );
            }
            main = main.child(
                workspace
                    .child(self.rack_front_view(width, cx))
                    .child(self.rack_catalog(width, cx)),
            );
        }
        let dialog = if s.export_dialog {
            Some(self.export_dialog(cx))
        } else if s.issues {
            Some(self.cost_dialog(cx))
        } else if let Some(kind) = s.creating {
            Some(self.create_dialog(kind, cx))
        } else if s.presets {
            Some(self.preset_picker(cx))
        } else {
            s.settings.map(|size| self.rack_settings(size, cx))
        };
        main.children(self.device_menu(cx))
            .when_some(dialog, |main, panel| {
                main.child(
                    div()
                        .absolute()
                        .inset_0()
                        .id("rack-dialog")
                        .occlude()
                        .bg(rgba(0x000000aa))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(panel.w(px(580.)).shadow_lg()),
                )
            })
    }
    fn studio_back(
        &self,
        stage: Stage,
        label: &'static str,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let id = match stage {
            Stage::Projects => "stage-0",
            Stage::Designer => "stage-1",
            Stage::Placement => "stage-2",
        };
        self.ui
            .button(
                id,
                label,
                stage == Stage::Placement,
                !self.planner.placement.busy,
            )
            .debug_selector(move || id.into())
            .on_click(cx.listener(move |this, _, _, cx| this.rack_stage(stage, cx)))
    }
    pub(super) fn preset_button(&self, cx: &Context<Self>) -> impl IntoElement {
        self.ui
            .button("preset-picker", "Presets", false, self.planner.ready)
            .debug_selector(|| "rack-presets".into())
            .on_click(cx.listener(|this, _, _, cx| {
                this.planner.reset_pick();
                this.planner.presets = true;
                cx.notify();
            }))
    }
    fn cassette_picker(&self, u: u8, item: &Item, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let mask = item.cassettes;
        let mut buttons = div().flex().flex_wrap().gap_1();
        for (i, (label, next, on)) in (0..5)
            .map(|i| {
                let bit = 1 << i;
                (format!("{}", i + 1), mask ^ bit, mask & bit != 0)
            })
            .chain([("Fill".into(), 31, false), ("Clear".into(), 0, false)])
            .enumerate()
        {
            buttons = buttons.child(
                ui.button_variant(
                    ("mpo-bay", i),
                    label,
                    if on {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    },
                    ControlSize::Small,
                    true,
                )
                .debug_selector(move || format!("mpo-bay-{i}"))
                .on_click(cx.listener(move |this, _, _, cx| this.set_cassettes(u, next, cx))),
            );
        }
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_2()
            .rounded_md()
            .p_2()
            .bg(ui.rgb(SURFACE))
            .child(
                ui.label("MPO-T6  ·  16F cassettes", TEXT, FONT_BODY)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(buttons)
            .child(ui.meta(item.ports()))
            .child(ui.meta(item.active_ports()))
    }
    fn device_menu(&self, cx: &Context<Self>) -> Option<Deferred> {
        let s = &self.planner;
        let (u, position) = s.menu?;
        let device = s.book.current().at(u)?;
        let item = &device.item;
        let ui = self.ui;
        let span = if item.height == 1 {
            format!("U{u:02}")
        } else {
            format!("U{u:02}–U{:02}", u + item.height - 1)
        };
        let mut menu = ui
            .island()
            .id("rack-device-menu")
            .w(px(426.))
            .flex()
            .flex_col()
            .p_3()
            .gap_2()
            .border_1()
            .border_color(ui.rgb(BORDER))
            .shadow_lg()
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.planner.menu = None;
                cx.notify();
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    this.planner.menu = None;
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        ui.label(item.name.clone(), TEXT, FONT_TITLE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .child(
                        ui.button_variant(
                            "close-device-menu",
                            "×",
                            ButtonVariant::Secondary,
                            ControlSize::XSmall,
                            true,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.planner.menu = None;
                            cx.notify();
                        })),
                    ),
            )
            .child(ui.meta(format!("{}   ·   {}U   ·   {span}", item.kind, item.height)))
            .child(ui.meta("Local name"))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().min_w_0().child(s.local_name.clone()))
                    .child(noryx_ui::tooltip::text(
                        "rack-name-tip",
                        "Save name",
                        ui.button_variant(
                            "rack-save-label",
                            "",
                            ButtonVariant::Primary,
                            ControlSize::Small,
                            true,
                        )
                        .w(px(28.))
                        .px_0()
                        .child(svg().path("check.svg").size(px(16.)).text_color(ui.rgb(BG)))
                        .debug_selector(|| "rack-save-label".into())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let name = this.planner.local_name.read(cx).value().to_owned();
                            this.design_change(cx, |b| b.edit().rename_device(u, &name));
                        })),
                    ))
                    .when(!device.fixed, |r| {
                        r.child(
                            ui.button_variant(
                                "rack-remove-here",
                                "Delete",
                                ButtonVariant::Danger,
                                ControlSize::Small,
                                true,
                            )
                            .debug_selector(|| "rack-menu-remove".into())
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.design_change(cx, |b| b.edit().remove(u))
                                },
                            )),
                        )
                    }),
            );
        if device.fixed {
            menu = menu.child(ui.meta("Fixed by preset"));
        } else if item.tray() {
            menu = menu.child(self.cassette_picker(u, item, cx));
        }
        Some(
            deferred(
                anchored()
                    .position(position)
                    .snap_to_window_with_margin(px(8.))
                    .child(menu),
            )
            .with_priority(10),
        )
    }

    fn cost_dialog(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let mut rows = div()
            .id("live-cost-lines")
            .overflow_y_scroll()
            .max_h(px(320.))
            .flex()
            .flex_col()
            .gap_1();
        let mut entries: Vec<_> = s.book.current().devices.iter().collect();
        entries.sort_by_key(|d| (s.unit_cost(d).is_some(), std::cmp::Reverse(d.start)));
        for d in entries {
            let value = s.unit_cost(d);
            rows = rows.child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .bg(ui.rgb(SURFACE))
                    .rounded_md()
                    .p_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(ui.badge(format!("U{:02}", d.start), false))
                            .child(
                                ui.label(d.item.name.clone(), TEXT, FONT_BODY)
                                    .flex_1()
                                    .min_w_0()
                                    .truncate(),
                            )
                            .child(ui.label(
                                value.map_or_else(|| "Check".into(), cost_text),
                                if value.is_none() { ACCENT_TEXT } else { TEXT },
                                FONT_BODY,
                            )),
                    )
                    .when_some(s.issue(d), |v, msg| v.child(ui.meta(msg))),
            );
        }
        ui.island().flex().flex_col().gap_3().p_4()
            .child(ui.label("Placement check",TEXT,FONT_HEADING).font_weight(FontWeight::SEMIBOLD))
            .child(ui.meta("Local catalog estimate. Rack space, mods and funds are verified against the selected snapshot."))
            .child(rows)
            .child(div().flex().items_center().gap_2().child(ui.label(s.estimate(),TEXT,FONT_TITLE).flex_1())
            .child(ui.button("close-cost","Done",true,true).debug_selector(||"close-cost".into()).on_click(cx.listener(|v,_,_,cx|{v.planner.issues=false;cx.notify();}))))
    }
    fn rack_toolbar(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let plan = s.book.current();
        let undo = ui
            .button("rack-undo", "Undo", false, s.previous.is_some())
            .debug_selector(|| "rack-undo".into())
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(previous) = this.planner.previous.clone() {
                    this.design_change(cx, |b| {
                        *b = previous;
                        Ok(())
                    });
                    if this.planner.error.is_none() {
                        this.planner.previous = None;
                    }
                }
            }));
        let mut modes = div()
            .flex()
            .gap_1()
            .items_center()
            .rounded_md()
            .bg(ui.rgb(SURFACE));
        for (i, (label, _)) in theme::RackView::OPTIONS.into_iter().enumerate() {
            let active = match i {
                0 => !s.scene,
                1 => s.live,
                _ => s.scene && !s.live,
            };
            modes = modes.child(
                ui.button_variant(
                    ("rack-mode", i),
                    label,
                    if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    },
                    ControlSize::Default,
                    i == 0 || s.ready,
                )
                .debug_selector(move || format!("rack-mode-{i}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if i == 0 {
                        this.close_rack_scene(cx);
                    } else {
                        this.planner.live = i == 1;
                        if !this.planner.scene {
                            this.show_rack_scene(cx);
                        }
                    }
                    this.rack_front(cx);
                })),
            );
        }

        let labels = ui
            .button("rack-labels", "Labels", s.labels, true)
            .debug_selector(|| "rack-labels".into())
            .on_click(cx.listener(|this, _, _, cx| {
                this.planner.labels = !this.planner.labels;
                cx.notify();
            }));
        let group = || ui.island().flex().gap_2().items_center().p_2().h(px(64.));
        // Toolkit buttons align themselves to the start of their container.
        let controls = || {
            group()
                .flex_none()
                .py(px((64. - ControlSize::Default.height()) * 0.5))
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .flex_none()
            .debug_selector(|| "rack-toolbar".into())
            .child(
                group()
                    .flex_1()
                    .min_w_0()
                    .when(s.owner.is_none(), |v| {
                        v.child(div().child(self.studio_back(Stage::Projects, "‹ Projects", cx)))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .px_1()
                            .child(
                                ui.label(plan.name.clone(), TEXT, FONT_TITLE)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate(),
                            )
                            .child(
                                ui.meta(format!(
                                    "{}   ·   {}U   ·   {} devices",
                                    s.book.project().name,
                                    plan.size,
                                    plan.devices.len()
                                ))
                                .truncate(),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_end()
                            .px_2()
                            .id("rack-cost-link")
                            .cursor_pointer()
                            .rounded_md()
                            .hover(move |v| v.bg(ui.rgb(HOVER)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.planner.reset_pick();
                                this.planner.issues = true;
                                cx.notify();
                            }))
                            .debug_selector(|| "rack-cost".into())
                            .child(
                                ui.label(s.estimate(), TEXT, FONT_BODY)
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                ui.label(
                                    if s.book
                                        .current()
                                        .devices
                                        .iter()
                                        .any(|d| s.unit_cost(d).is_none())
                                    {
                                        "Review issues ›"
                                    } else {
                                        "Cost details ›"
                                    },
                                    ACCENT_TEXT,
                                    FONT_SMALL,
                                ),
                            ),
                    ),
            )
            .child(
                controls()
                    .child(modes)
                    .when(!s.scene || s.live, |v| v.child(labels)),
            )
            .child(
                controls()
                    .child(undo)
                    .child(
                        ui.button(
                            "rack-save",
                            "Save",
                            s.original.is_some(),
                            s.original.is_some(),
                        )
                        .debug_selector(|| "rack-save".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save_design(cx);
                        })),
                    )
                    .child(
                        ui.button(
                            "rack-png",
                            if s.exporting {
                                "Rendering…"
                            } else {
                                "Export PNG"
                            },
                            false,
                            !s.exporting && s.ready,
                        )
                        .debug_selector(|| "rack-png".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.planner.reset_pick();
                            this.planner.export_dialog = true;
                            cx.notify();
                        })),
                    )
                    .child(
                        div().child(
                            ui.button("rack-settings", "Settings", false, true)
                                .debug_selector(|| "rack-settings".into())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let s = &mut this.planner;
                                    s.reset_pick();
                                    s.settings = Some(s.book.current().size);
                                    s.title.update(cx, |t, cx| {
                                        t.set_value(&s.book.current().name, cx)
                                    });
                                    cx.notify();
                                })),
                        ),
                    ),
            )
    }

    pub(super) fn rack_scale(&self, start: u8, top: u8, active: bool, side: &'static str) -> Div {
        div()
            .w(px(27.))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(3.))
            .text_size(px(12.))
            .text_color(self.ui.rgb(if active { ACCENT_TEXT } else { MUTED }))
            .children((start..=top).rev().map(move |n| {
                div()
                    .debug_selector(move || format!("rack-{side}-{n}"))
                    .flex_none()
                    .h(px(33.))
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(format!("{n:02}"))
            }))
    }

    fn rack_front_view(&self, viewport: f32, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let plan = s.book.current();
        let width = 456f32.min((viewport - 16.) * if s.live { 0.32 } else { 0.45 });
        let mut rows = div()
            .id("rack-slots")
            .flex()
            .flex_col()
            .w_full()
            .overflow_y_scroll()
            .on_drag_move::<Drag>(cx.listener(|this, ev: &DragMoveEvent<Drag>, _, cx| {
                let drag = ev.drag(cx);
                drag.snap
                    .set(drag.target(&this.planner, ev.bounds, ev.event.position));
            }))
            .on_drop(cx.listener(|this, drag: &Drag, _, cx| {
                if let Some((_, low)) = drag.snap.get() {
                    this.planner.selected = Some(drag.item.clone());
                    this.planner.moving = drag.from;
                    this.place_rack(low + drag.item.height - 1, cx);
                }
            }));
        for u in (1..=plan.size).rev() {
            let slot = plan.at(u);
            if slot.is_some_and(|p| p.start + p.item.height - 1 != u) {
                continue;
            }
            let start = slot.map_or(u, |d| d.start);
            let active = s.last_placed == Some(start)
                || s.moving == Some(start)
                || s.menu.is_some_and(|(n, _)| n == start);
            let fixed = slot.is_some_and(|p| p.fixed);
            let mut row = div()
                .id(("rack-u", start as usize))
                .debug_selector(move || format!("rack-u-{start}"))
                // Even an empty U must span the cabinet between both rails.
                // Reserve 24 px of island padding and at most 16 px for the scrollbar.
                .min_w(px((width - 40.).max(0.)))
                .flex_none()
                .relative()
                .w_full()
                .flex()
                .items_center()
                .cursor_pointer()
                .h(px(36. * f32::from(u - start + 1) - 3.))
                .mb(px(3.))
                .rounded(px(5.))
                .bg(ui.rgb(if active { ACCENT_BG } else { SURFACE }))
                .when(!active, |row| {
                    row.hover(move |style| style.bg(ui.rgb(HOVER)))
                })
                .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                    if this.planner.book.current().at(start).is_some() {
                        this.open_component(start, ev.position(), cx);
                    } else {
                        this.place_rack(start, cx);
                    }
                }))
                .child(self.rack_scale(start, u, active, "left"));
            if let Some(d) = slot {
                let item = &d.item;
                let drag = Drag::new(s, item, Some(start));
                let available = s.find(item).is_some();
                let center = PITCH * f32::from(item.height - 1) * 0.5 + 16.5;
                row = row
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.open_component(start, ev.position, cx);
                        }),
                    )
                    .when(!fixed, |row| {
                        row.group("rack-device").on_drag(drag, Drag::begin)
                    })
                    .child(
                        s.front_image(item, available, ui)
                            .flex_1()
                            .min_w_0()
                            .h_full(),
                    );
                if active {
                    row = row.child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(px(RAIL))
                            .right(px(RAIL))
                            .debug_selector(move || format!("selected-u-{start}"))
                            .border_2()
                            .border_color(ui.rgb(ACCENT))
                            .rounded(px(4.)),
                    );
                }
                if fixed {
                    row = row.child(
                        div()
                            .absolute()
                            .right(px(32.))
                            .top(px(center - 10.))
                            .child(ui.badge("FIXED", true)),
                    );
                } else {
                    row = row.child(
                        div()
                            .absolute()
                            .right(px(RAIL + 5.))
                            .top(px(center - 10.))
                            .invisible()
                            .group_hover("rack-device", |v| v.visible())
                            .child(
                                ui.button_variant(
                                    ("remove-slot", start as usize),
                                    "",
                                    ButtonVariant::Danger,
                                    ControlSize::XSmall,
                                    true,
                                )
                                .debug_selector(move || format!("remove-u-{start}"))
                                .size(px(20.))
                                .px_0()
                                .opacity(0.82)
                                .child(
                                    svg()
                                        .path("close.svg")
                                        .size(px(15.))
                                        .text_color(rgb(0xffffff)),
                                )
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.design_change(cx, |b| b.edit().remove(start));
                                    },
                                )),
                            ),
                    );
                }
                if (s.labels || active)
                    && (!d.local_name.is_empty()
                        || (available && s.fronts.get(item).is_some_and(Option::is_some)))
                {
                    row = row.child(
                        div()
                            .absolute()
                            .left(px(32.))
                            .top(px(center - 9.))
                            .h(px(18.))
                            .line_height(px(18.))
                            .debug_selector(move || format!("label-u-{start}"))
                            .max_w(relative(0.75))
                            .bg(rgba(0x080a10dc))
                            .rounded(px(4.))
                            .px_2()
                            .text_size(px(12.))
                            .text_color(rgb(0xfafafa))
                            .truncate()
                            .child(if !d.local_name.is_empty() {
                                d.local_name.clone()
                            } else if item.tray() {
                                format!("MPO-T6  ·  {}/10 MPO", item.cassettes.count_ones() * 2)
                            } else {
                                item.name.clone()
                            }),
                    );
                }
            } else {
                let mounting_hole = || div().size(px(5.)).rounded_sm().bg(ui.rgb(BG));
                row = row.child(
                    div()
                        .flex_1()
                        .px_1()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(mounting_hole())
                        .child(mounting_hole()),
                );
            }
            rows = rows.child(row.child(self.rack_scale(start, u, active, "right")));
        }
        let fill = div()
            .w_full()
            .h(px(4.))
            .rounded_md()
            .bg(ui.rgb(BORDER))
            .child(
                div()
                    .h_full()
                    .rounded_md()
                    .bg(ui.rgb(ACCENT))
                    .w(relative(f32::from(plan.used()) / f32::from(plan.size))),
            );
        ui.island()
            .w(px(width))
            .min_w(px(width))
            .flex_none()
            .min_h_0()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                s.scroll[1]
                    .view(ui.0, scrollbars::Area::RecordFields, rows)
                    .w_full(),
            )
            .child(fill)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        ui.meta(if let Some(pick) = &s.selected {
                            format!(
                                "{} · {}",
                                if s.moving.is_some() { "Move" } else { "Place" },
                                pick.name
                            )
                        } else {
                            format!(
                                "{} / {}U occupied   ·   U1 at bottom",
                                plan.used(),
                                plan.size
                            )
                        })
                        .min_w_0()
                        .flex_1()
                        .truncate(),
                    )
                    .when(s.selected.is_some(), |v| {
                        v.child(
                            ui.button_variant(
                                "end-placement",
                                "Done",
                                ButtonVariant::Secondary,
                                ControlSize::XSmall,
                                true,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.planner.reset_pick();
                                cx.notify();
                            })),
                        )
                    }),
            )
    }
}
