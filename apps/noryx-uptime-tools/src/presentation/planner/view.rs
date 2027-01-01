use super::*;
mod catalog;
mod group_window;
#[path = "view/batch.rs"]
mod groups;
pub(super) use group_window::GroupWindow;
mod templates;
use super::batch::Dialog;
use data::SIZES;
use noryx_ui::{ButtonVariant, ControlSize};

mod drag;
mod profiles;
mod shortcuts;
mod spatial;
pub(super) use profiles::Views;
pub(super) use shortcuts::Prompt;
pub(super) use spatial::Spatial;
mod settings;
use drag::{Drag, PITCH, RAIL};
impl Planner {
    pub(super) fn stack_front(
        &self,
        stack: Option<data::Stack<'_>>,
        device: &data::Placement,
        ui: Ui,
    ) -> Div {
        let Some(g) = stack else {
            return self.front_image(&device.item, self.find(&device.item).is_some(), ui);
        };
        let top = g.base.start + g.height;
        div()
            .relative()
            .rounded(px(4.))
            .overflow_hidden()
            .bg(rgb(0x121214))
            .children(g.parts().map(|p| {
                let offset = top - p.start - p.item.height;
                let start = p.start;
                self.front_image(&p.item, self.find(&p.item).is_some(), ui)
                    .absolute()
                    .left_0()
                    .right_0()
                    .rounded_none()
                    .top(px(PITCH * f32::from(offset)))
                    .h(px(PITCH * f32::from(p.item.height)
                        - if start == g.base.start { 3. } else { 0. }))
                    .debug_selector(move || format!("stack-part-{start}"))
                    .when(
                        self.group_menu().is_some()
                            && self.batch.picked.len() == 1
                            && self.batch.picked.contains(&start),
                        |v| {
                            v.child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .bg(rgba(0x0792f13d))
                                    .border_1()
                                    .border_color(ui.rgb(ACCENT)),
                            )
                        },
                    )
            }))
    }
}

impl Manager {
    fn select_component(&mut self, start: u8, menu: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        let picked = std::mem::take(&mut s.batch.picked);
        s.reset_pick();
        if let Some(device) = s.book.current().at(start) {
            s.batch.picked = if device.link != 0 {
                s.scroll[6].scroll_to_start();
                s.book.current().members(start)
            } else if menu.is_some() && picked.contains(&start) {
                picked
            } else {
                [start].into()
            };
            if let Some(at) = menu {
                s.local_name
                    .update(cx, |field, cx| field.set_value(&device.local_name, cx));
                s.menu = Some((start, at));
            }
        }
        cx.notify();
    }
    pub(in crate::presentation) fn rack_page(&self, window: &Window, cx: &Context<Self>) -> Div {
        let s = &self.planner;
        let ui = self.ui;
        let mut main = div().flex().flex_col().size_full().relative().gap_2();
        if !s.ready || s.fronts.len() < s.preload_total {
            return self.rack_loading();
        }
        if s.stage == Stage::Designer {
            main = main.child(self.rack_toolbar(cx));
        }
        if s.stage == Stage::Placement {
            let d = s.book.current();
            main = main.child(
                ui.island()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(56.))
                    .px_3()
                    .gap_3()
                    .child(self.studio_back(Stage::Projects, "‹ Projects", cx))
                    .child(
                        ui.label("Place in Save", TEXT, 19.)
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_none(),
                    )
                    .child(
                        ui.meta(format!(
                            "{}   ·   {}U   ·   {} devices",
                            d.name,
                            d.size,
                            d.devices.len()
                        ))
                        .flex_1()
                        .min_w_0()
                        .truncate(),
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
            if s.placement.source.is_none() {
                main = div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size_full()
                    .child(main.max_w(px(1440.)).max_h(px(860.)));
            }
        } else {
            let width = f32::from(window.viewport_size().width);

            let mut work = div().flex().flex_1().min_h_0().gap_2();

            let spatial = s.editing_3d();
            let scene_only = s.scene && !s.live && !spatial;
            if spatial {
                work = work.child(self.spatial_panel(cx));
            } else if s.scene {
                work = work.child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .when(scene_only, |v| v.flex_1())
                        .when(!scene_only, |v| {
                            v.w(relative(if width < 1550. { 0.27 } else { 0.30 }))
                                .flex_none()
                        })
                        .child(self.rack_viewport(cx)),
                );
            }
            if !scene_only && !spatial {
                work = work.child(self.rack_front_view(width, cx));
            }
            if !scene_only {
                work = work.child(self.rack_catalog(width, cx));
            }
            main = main.child(work);
            if s.template_edit.is_none() {
                main = main.child(self.rack_commit_bar(cx));
            }
        }
        let mut dialog = if s.importing.is_some() {
            Some(self.import_review(cx))
        } else if let Some(prompt) = &s.batch.prompt {
            Some(self.component_prompt(prompt, cx))
        } else if let Some(mode) = s.batch.dialog {
            Some(self.batch_dialog(mode, cx))
        } else if s.stage == Stage::Designer && s.views.setup.is_some() {
            Some(self.rack_defaults_dialog(cx))
        } else if let Some(action) = s.library_dialog {
            Some(self.library_dialog(action, cx))
        } else if s.export_dialog {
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
        let inline = if s.group_menu().is_some()
            && (matches!(s.batch.dialog, Some(Dialog::NameTemplate))
                || matches!(s.batch.prompt, Some(Prompt::Rename(_))))
        {
            // Keep the rack visible while the right-hand pane owns the input.
            main = main.child(
                div()
                    .absolute()
                    .inset_0()
                    .id("group-edit-shield")
                    .occlude()
                    .bg(rgba(0x00000044)),
            );
            dialog.take()
        } else {
            None
        };
        main.children(self.device_menu(window, inline, cx))
            .when_some(dialog, |main, panel| {
                let viewport = window.viewport_size();
                let panel = if matches!(s.batch.dialog, Some(Dialog::Replace)) {
                    panel
                        .w((viewport.width - px(48.)).min(px(920.)))
                        .h((viewport.height - px(96.)).min(px(780.)))
                } else {
                    panel.w(px(580.))
                };
                main.child(Self::rack_modal(window, panel.shadow_lg()))
            })
    }
    pub(super) fn rack_modal(window: &Window, panel: Div) -> Deferred {
        let viewport = window.viewport_size();
        deferred(
            anchored().position(point(px(0.), px(0.))).child(
                div()
                    .w(viewport.width)
                    .h(viewport.height)
                    .id("rack-dialog")
                    .occlude()
                    .bg(rgba(0x00000088))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(panel),
            ),
        )
        .with_priority(20)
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
            .icon_button(
                "preset-picker",
                noryx_ui::icons::IconName::Layers01,
                "Presets",
                false,
                self.planner.ready,
            )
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
                ui.smooth_toggle(("mpo-bay", i), label, on, ControlSize::Small, true)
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
    fn device_menu(
        &self,
        window: &Window,
        inline: Option<Div>,
        cx: &Context<Self>,
    ) -> Option<Deferred> {
        let s = &self.planner;
        if matches!(s.batch.prompt, Some(Prompt::Delete(_)))
            || matches!(s.batch.dialog, Some(Dialog::Replace))
        {
            // Suspend the group controls until the deletion is confirmed or cancelled.
            return None;
        }
        let (u, mut position) = s.menu?;
        let device = s.book.current().at(u)?;
        let item = &device.item;
        let ui = self.ui;
        let u_label = if s.template_edit.is_some() {
            50 - u - item.height
        } else {
            u
        };
        let span = if item.height == 1 {
            format!("U{u_label:02}")
        } else {
            format!("U{u_label:02}–U{:02}", u_label + item.height - 1)
        };
        let linked = device.link != 0;

        let whole = linked && s.batch.picked == s.book.current().members(u);
        let title = if whole {
            "Group actions".to_owned()
        } else {
            device.label().to_owned()
        };
        let mut menu = ui
            .island()
            .id("rack-device-menu")
            .debug_selector(|| "device-actions".into())
            .w(px(if linked {
                440.
            } else if item.tray() {
                410.
            } else if item.family().is_some() {
                384.
            } else {
                306.
            }))
            .flex()
            .flex_col()
            .p_3()
            .gap_2()
            .when(!linked, |m| m.shadow_lg())
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        ui.label(title, TEXT, FONT_TITLE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .when(!linked, |v| v.child(self.close_device_menu(cx))),
            )
            .when(!whole, |m| {
                m.child(ui.meta(format!("{}   ·   {}U   ·   {span}", item.kind, item.height)))
            })
            .when(!whole && !device.fixed && item.tray(), |menu| {
                menu.child(self.cassette_picker(u, item, cx))
            })
            .child(self.batch_actions(u, cx))
            .when(!whole && !device.fixed && s.batch.picked.len() == 1, |v| {
                v.child(
                    self.context_action("move-device", noryx_ui::icons::IconName::Move, "Move", "")
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.planner.reset_pick();
                            v.place_rack(u, cx);
                        })),
                )
            })
            .when(s.owner.is_none() && !whole, |v| {
                let Some(model) = s.find(item) else { return v };
                let Some((pack, idx)) =
                    self.explorer
                        .catalog
                        .packages
                        .iter()
                        .enumerate()
                        .find_map(|(i, p)| {
                            if p.pack.manifest.id != item.source || p.workshop != item.workshop {
                                return None;
                            }
                            p.models
                                .iter()
                                .position(|m| m.id == model.id && m.category == model.category)
                                .map(|j| (i, j))
                        })
                else {
                    return v;
                };
                v.child(
                    self.context_action(
                        "inspect-explorer",
                        noryx_ui::icons::IconName::Package,
                        "Open in Mod Explorer",
                        "",
                    )
                    .on_click(cx.listener(move |v, _, window, cx| {
                        v.planner.menu = None;
                        v.navigate(Page::Explorer, window, cx);
                        v.choose_model(pack, idx, cx);
                    })),
                )
            });
        if device.fixed {
            menu = menu.child(ui.meta("Fixed by preset"));
        }
        let editing = inline.is_some();
        let mut panes = div()
            .id("device-popover")
            .occlude()
            .on_mouse_down_out(cx.listener(move |this, _, _, cx| {
                if !editing {
                    this.planner.menu = None;
                    this.planner.batch.styles_open = false;
                    cx.notify();
                }
            }));
        if linked {
            let viewport = window.viewport_size();
            let left = px(360.).min(viewport.width - px(464.)).max(px(248.));
            // Reserve room for the replacement form before the first drag.
            position = s.group_window.get().position.unwrap_or_else(|| {
                point(
                    (position.x - left - px(8.)).max(px(8.)),
                    position.y.min(viewport.height - px(600.)).max(px(8.)),
                )
            });
            let body = div()
                .flex()
                .child(self.group_rack(u, whole, cx).w(left))
                .child(div().w(px(1.)).bg(ui.rgb(BORDER)))
                .when_some(inline, |row, panel| {
                    row.child(panel.w(px(440.)).debug_selector(|| "group-edit".into()))
                })
                .when(!editing, |row| row.child(menu));
            panes = panes.child(self.group_window(u, body, cx));
        } else {
            panes = panes.child(menu);
        }
        Some(
            deferred(
                anchored()
                    .position(position)
                    .snap_to_window_with_margin(px(8.))
                    .child(panes),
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
            .button_variant(
                "rack-undo",
                "Undo",
                ButtonVariant::Ghost,
                ControlSize::Default,
                s.previous.is_some(),
            )
            .flex_row_reverse()
            .gap_2()
            .child(noryx_ui::icons::Icon::new(noryx_ui::icons::IconName::Undo02).size(16.))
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
        let group = || ui.island().flex().gap_2().items_center().px_3().h(px(56.));
        if s.template_edit.is_some() {
            return group()
                .flex_none()
                .debug_selector(|| "template-editor".into())
                .child(div().child(self.studio_back(Stage::Projects, "‹ Templates", cx)))
                .child(
                    ui.label(plan.name.clone(), TEXT, FONT_TITLE)
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                )
                .child(
                    ui.meta(plan.template_summary())
                        .debug_selector(|| "template-summary".into()),
                )
                .child(self.rack_view_controls(cx))
                .child(div().child(undo))
                .child(
                    div().child(
                        ui.icon_button(
                            "save-template",
                            noryx_ui::icons::IconName::FloppyDisk,
                            "Save template",
                            true,
                            s.original.is_some() && !plan.devices.is_empty(),
                        )
                        .debug_selector(|| "save-template".into())
                        .on_click(cx.listener(|v, _, _, cx| {
                            if v.save_design(cx) {
                                v.rack_stage(Stage::Projects, cx);
                            }
                        })),
                    ),
                );
        }
        let tools = group().flex_1().min_w_0().py_3();

        div()
            .flex()
            .items_center()
            .gap_2()
            .flex_none()
            .debug_selector(|| "rack-toolbar".into())
            .child(
                group()
                    .w(px(self.nav_width()))
                    .flex_none()
                    .px_2()
                    .gap_3()
                    .when(s.owner.is_none(), |v| {
                        v.child(noryx_ui::tooltip::text(
                            "design-back-tip",
                            "Back to projects",
                            ui.glyph_action(
                                "stage-0",
                                noryx_ui::icons::IconName::ArrowLeft01,
                                true,
                            )
                            .size(px(36.))
                            .bg(ui.rgb(SURFACE))
                            .debug_selector(|| "stage-0".into())
                            .on_click(cx.listener(|v, _, _, cx| v.rack_stage(Stage::Projects, cx))),
                        ))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                ui.label(plan.name.clone(), TEXT, 15.)
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                ui.label(s.book.project().name.clone(), MUTED, 13.)
                                    .truncate(),
                            ),
                    ),
            )
            .child(
                tools
                    .child(undo)
                    .child(self.rack_view_controls(cx))
                    .child(div().flex_1())
                    .child(
                        ui.button_variant(
                            "rack-settings",
                            "Rack settings",
                            ButtonVariant::Ghost,
                            ControlSize::Default,
                            true,
                        )
                        .flex_row_reverse()
                        .gap_2()
                        .text_color(ui.rgb(MUTED))
                        .font_weight(FontWeight::MEDIUM)
                        .child(
                            noryx_ui::icons::Icon::new(noryx_ui::icons::IconName::Settings02)
                                .size(16.),
                        )
                        .debug_selector(|| "rack-settings".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            let s = &mut this.planner;
                            s.reset_pick();
                            s.settings = Some(s.book.current().size);
                            s.title
                                .update(cx, |t, cx| t.set_value(&s.book.current().name, cx));
                            cx.notify();
                        })),
                    )
                    .child(
                        ui.button_variant(
                            "rack-png",
                            if s.exporting {
                                "Rendering…"
                            } else {
                                "Export PNG"
                            },
                            ButtonVariant::Ghost,
                            ControlSize::Default,
                            !s.exporting && s.ready,
                        )
                        .flex_row_reverse()
                        .gap_2()
                        .text_color(ui.rgb(MUTED))
                        .font_weight(FontWeight::MEDIUM)
                        .child(
                            noryx_ui::icons::Icon::new(noryx_ui::icons::IconName::FileExport)
                                .size(16.),
                        )
                        .debug_selector(|| "rack-png".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.planner.reset_pick();
                            this.planner.export_dialog = true;
                            cx.notify();
                        })),
                    )
                    .when(s.owner.is_none(), |v| {
                        v.child(noryx_ui::tooltip::text(
                            "detached-tip",
                            "Open in new window",
                            ui.glyph_action(
                                "design-window",
                                noryx_ui::icons::IconName::ArrowUpRight01,
                                true,
                            )
                            .debug_selector(|| "design-window".into())
                            .on_click(cx.listener(|v, _, _, cx| {
                                if v.confirm_rack_exit(session::Exit::Detach, cx) {
                                    v.open_detached(v.planner.book.active, cx)
                                }
                            })),
                        ))
                    }),
            )
    }

    fn rack_commit_bar(&self, cx: &Context<Self>) -> Div {
        let s = &self.planner;
        let ui = self.ui;
        let plan = s.book.current();
        ui.island()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .px_3()
            .h(px(48.))
            .debug_selector(|| "rack-commit".into())
            .child(noryx_ui::icons::Icon::new(noryx_ui::icons::IconName::ServerStack01).size(16.))
            .child(ui.label(device_count(plan.devices.len()), TEXT, 14.))
            .child(div().w(px(1.)).h(px(16.)).bg(ui.rgb(BORDER)))
            .child(ui.label(format!("{} / {}U", plan.used(), plan.size), TEXT, 14.))
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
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
                    .child(ui.label(
                        format!(
                            "{} estimated",
                            s.estimate().split(" · ").next().unwrap_or("—")
                        ),
                        MUTED,
                        14.,
                    ))
                    .child(
                        noryx_ui::icons::Icon::new(noryx_ui::icons::IconName::ChevronRight)
                            .size(14.),
                    ),
            )
            .child(div().flex_1())
            .when(s.original.is_some(), |row| row.child(ui.meta("Unsaved")))
            .child(
                div().child(
                    ui.icon_button(
                        "rack-save",
                        noryx_ui::icons::IconName::FloppyDisk,
                        "Save design",
                        true,
                        s.original.is_some(),
                    )
                    .debug_selector(|| "rack-save".into())
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.save_design(cx);
                    })),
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
                    .child(if self.planner.template_edit.is_some() {
                        format!("{:02}", 49 - n)
                    } else {
                        format!("{n:02}")
                    })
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
                if let Some((_, u)) = drag.snap.get() {
                    drag.drop_at(this, u, cx);
                }
            }));
        for u in (1..=plan.size).rev() {
            let stack = plan.stack(u);
            let slot = stack.map(|g| g.base).or_else(|| plan.at(u));
            if slot.is_some_and(|p| p.start + stack.map_or(p.item.height, |g| g.height) - 1 != u) {
                continue;
            }
            let start = slot.map_or(u, |d| d.start);
            let active =
                stack.map_or_else(|| s.marked(start), |g| g.parts().any(|p| s.marked(p.start)));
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
                .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                    this.focus.focus(window);
                    if ev.modifiers().control {
                        this.toggle_pick(start, cx);
                    } else if this.planner.book.current().at(start).is_some() {
                        this.select_component(start, None, cx);
                    } else if this.planner.selected.is_some()
                        || this.planner.batch.template.is_some()
                    {
                        this.place_rack(start, cx);
                    } else {
                        this.planner.reset_pick();
                        cx.notify();
                    }
                }))
                .child(self.rack_scale(start, u, active, "left"));
            if let Some(d) = slot {
                let item = &d.item;
                let drag = Drag::new(s, item, Some(start));
                let available = s.find(item).is_some();
                let center = PITCH * f32::from(u - start) * 0.5 + 16.5;
                row = row
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.focus.focus(window);
                            this.select_component(start, Some(ev.position), cx);
                        }),
                    )
                    .when(!fixed, |row| {
                        row.group("rack-device").on_drag(drag, Drag::begin)
                    })
                    .child(s.stack_front(stack, d, ui).flex_1().min_w_0().h_full());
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
                                    move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.focus.focus(window);
                                        if this
                                            .planner
                                            .book
                                            .current()
                                            .at(start)
                                            .is_some_and(|p| p.link != 0)
                                        {
                                            this.confirm_removal(&[start].into(), cx);
                                        } else {
                                            this.design_change(cx, |b| b.edit().remove(start));
                                        }
                                    },
                                )),
                            ),
                    );
                }
                if s.labels
                    && (stack.is_some()
                        || !d.local_name.is_empty()
                        || (available && s.face(item).is_some_and(Option::is_some)))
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
                            .child(stack.map_or_else(|| d.designer_label(), |g| g.label())),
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
            if s.template_edit.is_some() {
                row = self.flat_limits(row, start, u);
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
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        ui.label("Mounting plan", TEXT, 15.)
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_1(),
                    )
                    .child(ui.badge(
                        format!("{}U available", plan.size.saturating_sub(plan.used())),
                        true,
                    )),
            )
            .children(self.template_scale())
            .child(
                s.scroll[1]
                    .view(ui.0, scrollbars::Area::RecordFields, rows)
                    .w_full(),
            )
            .when(s.template_edit.is_none(), |v| v.child(fill))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        ui.meta(if let Some(i) = s.batch.template {
                            format!("Place · {}", s.book.templates[i].name)
                        } else if !s.batch.picked.is_empty() {
                            format!(
                                "{} selected · Right-click for actions",
                                s.batch.picked.len()
                            )
                        } else if let Some(pick) = &s.selected {
                            format!(
                                "{} · {}",
                                if s.moving.is_some() { "Move" } else { "Place" },
                                pick.name
                            )
                        } else if s.template_edit.is_some() {
                            format!(
                                "{} devices   ·   {}U occupied",
                                plan.devices.len(),
                                plan.used()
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
                    .child(self.rack_label_toggle(false, cx))
                    .when(
                        s.selected.is_some()
                            || s.batch.template.is_some()
                            || !s.batch.picked.is_empty(),
                        |v| {
                            v.child(
                                ui.button_variant(
                                    "end-placement",
                                    "Done",
                                    ButtonVariant::Secondary,
                                    ControlSize::XSmall,
                                    true,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.planner.reset_pick();
                                        cx.notify();
                                    },
                                )),
                            )
                        },
                    ),
            )
    }
}
