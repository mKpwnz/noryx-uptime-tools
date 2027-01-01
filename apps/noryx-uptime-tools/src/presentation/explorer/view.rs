use super::*;
use noryx_ui::{BadgeVariant, ButtonVariant, ControlSize};
impl Manager {
    pub(super) fn package_info(&self, p: &Package, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let m = &p.pack.manifest;
        if p.vanilla {
            return ui
                .island()
                .p_4()
                .flex()
                .flex_col()
                .gap_1()
                .child(ui.label(format!("Vanilla  ·  Uptime {}", m.version), TEXT, FONT_BODY))
                .child(
                    ui.meta("Base game catalog. Availability depends on your site and scenario."),
                )
                .when(
                    self.explorer
                        .selected()
                        .is_some_and(|m| m.chassis.is_some()),
                    |panel| {
                        panel.child(
                            div()
                                .flex()
                                .gap_2()
                                .items_center()
                                .flex_wrap()
                                .child(
                                    ui.icon_button(
                                        "vanilla-models",
                                        noryx_ui::icons::IconName::FolderOpen,
                                        "Choose model folder",
                                        false,
                                        true,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, window, cx| this.choose_references(window, cx),
                                    )),
                                )
                                .when_some(self.explorer.references.as_ref(), |row, path| {
                                    row.child(
                                        ui.button("clear-models", "Clear", false, true).on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.set_references(None, cx)
                                            }),
                                        ),
                                    )
                                    .child(ui.meta(format!(
                                        "{} matched · {}",
                                        p.models.iter().filter(|m| m.path.is_some()).count(),
                                        crate::platform::display_path(path)
                                    )))
                                }),
                        )
                    },
                )
                .children(p.warnings.iter().take(6).map(|w| ui.meta(w.clone())));
        }
        let mut header = div()
            .flex()
            .gap_2()
            .items_center()
            .flex_wrap()
            .child(
                ui.label(pretty_id(&m.id), TEXT, FONT_SECTION)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(ui.badge(format!("v{}", m.version), false))
            .child(ui.badge("INSTALLED", false));
        if let Some(active) = self
            .loaded
            .as_ref()
            .and_then(|save| save.active.iter().find(|p| p.id == m.id))
        {
            header = header.child(ui.badge(format!("IN SNAPSHOT · v{}", active.version), true));
        }
        if let Some(save) = self.loaded.as_ref() {
            let required = save
                .active
                .iter()
                .filter(|a| {
                    self.explorer.catalog.packages.iter().any(|other| {
                        let local = &other.pack.manifest;
                        local.id == a.id
                            && local.version == a.version
                            && local.dependencies.contains_key(&m.id)
                    })
                })
                .map(|a| pretty_id(&a.id))
                .take(8)
                .collect::<Vec<_>>();
            if !required.is_empty() {
                header = header.child(ui.meta(format!("Required by {}", required.join(", "))));
            }
            if save
                .active
                .iter()
                .any(|a| a.id == m.id && a.version != m.version)
            {
                header = header.child(
                    ui.badge("VERSION MISMATCH", false)
                        .variant(BadgeVariant::Warning),
                );
            }
        }
        if let Some(id) = p.workshop {
            header = header.child(div().flex_1()).child(
                ui.icon_button(
                    "item-link",
                    noryx_ui::icons::IconName::ExternalLink,
                    "Steam Workshop",
                    false,
                    true,
                )
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.open_url(&format!(
                        "https://steamcommunity.com/sharedfiles/filedetails/?id={id}"
                    ))
                })),
            );
        }
        let mut panel = ui
            .island()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(header)
            .child(ui.meta(format!("{}   ·   {}", m.id, m.content.join(" / "))))
            .child(ui.meta(crate::platform::display_path(&p.pack.path)));
        for msg in p.warnings.iter().take(12) {
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(ui.badge("CHECK", false).variant(BadgeVariant::Warning))
                    .child(ui.meta(msg.clone())),
            );
        }
        if !m.dependencies.is_empty() {
            panel = panel.child(
                ui.label("Dependencies", TEXT, FONT_BODY)
                    .mt_2()
                    .font_weight(FontWeight::SEMIBOLD),
            );
            for (id, range) in m.dependencies.iter().take(64) {
                panel = panel.child(ui.meta(format!("{}  ·  {range}", pretty_id(id))));
            }
        }
        panel
    }
    pub(super) fn product_header(&self, model: &Model) -> Div {
        let ui = self.ui;
        let s = &self.explorer;
        let mut context = format!(
            "{} · {}",
            model.category,
            s.catalog
                .packages
                .get(s.pack)
                .map(filters::source_name)
                .unwrap_or_else(|| model.id.clone())
        );
        if model.chassis.is_some() && model.path.is_some() {
            context.push_str(" · External reference, may differ from the installed model");
        } else if model.path.is_none() {
            let source = if s.original {
                model.preview().map_or("Uptime model", |p| p.caption())
            } else if s.mesh.is_some() {
                "SDK sketch"
            } else {
                "Loading preview…"
            };
            context.push_str(" · ");
            context.push_str(source);
        }
        ui.page_title(model.name.clone(), context)
            .debug_selector(|| "model-title".into())
    }
    fn camera_controls(&self, rack: bool, cx: &Context<Self>) -> Div {
        let s = &self.explorer;
        let ui = self.ui;
        use noryx_ui::icons::{Icon, IconName};
        let bar = || {
            ui.segment_track()
                .p(px(3.))
                .gap(px(3.))
                .bg(ui.rgb(BG))
                .occlude()
                .border_1()
                .border_color(ui.rgb(BORDER))
                .rounded(px(8.))
        };
        let mut top = Vec::new();

        for (i, title, icon, active) in [
            (1usize, "Front", None, false),
            (2, "Rear", None, false),
            (0, "Studio", None, false),
            (5, "Fit", None, false),
            (3, "Zoom out", Some(IconName::ZoomOut), false),
            (4, "Zoom in", Some(IconName::ZoomIn), false),
            (7, "Top", Some(IconName::Cube), false),
            (11, "High quality", Some(IconName::Image02), s.hq),
        ] {
            if rack && i == 11 {
                continue;
            }
            let enabled = s.mesh.is_some();
            let with_label = icon.is_none();
            let id = ("studio-control", i);
            let label = if with_label { title } else { "" };
            let button = if i >= 8 {
                ui.smooth_toggle(id, label, active, ControlSize::XSmall, enabled)
            } else {
                ui.button_variant(
                    id,
                    label,
                    ButtonVariant::Ghost,
                    ControlSize::XSmall,
                    enabled,
                )
            }
            .px(px(if with_label { 6. } else { 0. }))
            .h(px(26.))
            .gap_1()
            .when(!with_label, |b| b.w(px(26.)))
            .when_some(icon, |b, g| {
                b.flex_row_reverse().child(Icon::new(g).size(14.))
            })
            .on_click(cx.listener(move |v, _, window, cx| {
                let s = &mut v.explorer;
                s.focus.focus(window);
                let c = &mut s.camera;
                match i {
                    0 | 1 | 2 | 7 => {
                        *c = Camera {
                            markers: c.markers,
                            ..Default::default()
                        };
                        if rack {
                            c.zoom = 0.76;
                        }
                        if i != 0 {
                            c.yaw = if i == 2 { std::f32::consts::PI } else { 0. };
                            c.pitch = if i == 7 {
                                std::f32::consts::FRAC_PI_2
                            } else {
                                0.
                            };
                        }
                    }
                    3 => c.zoom = (c.zoom / 1.2).max(0.25),
                    4 => c.zoom = (c.zoom * 1.2).min(8.),
                    5 => c.fit(),

                    _ => s.hq = !s.hq,
                }
                v.render_model(cx);
            }));
            let control =
                noryx_ui::tooltip::text(SharedString::from(format!("camera-{i}")), title, button);
            let group = &mut top;
            if i == 3 {
                group.extend([div()
                    .mx_1()
                    .w(px(1.))
                    .h(px(16.))
                    .bg(ui.rgb(BORDER))
                    .into_any_element()]);
            }
            group.extend([control.into_any_element()]);
        }
        bar()
            .max_w(relative(1.))
            .flex_wrap()
            .justify_center()
            .children(top)
    }
    pub(super) fn product_view(&self, model: &Model, cx: &Context<Self>) -> Div {
        let s = &self.explorer;
        let ui = self.ui;
        use noryx_ui::icons::{Icon, IconName};
        let panel = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .relative()
            .overflow_hidden();
        if let Some(error) = &s.message {
            return panel.child(ui.island().flex_1().p_4().child(ui.meta(error.clone())));
        }
        let top = self.camera_controls(false, cx);
        let center = || div().absolute().left_0().right_0().flex().justify_center();

        panel
            .child(self.studio_viewport(cx))
            .when(self.viewport_width >= 1360. || s.fullscreen, |p| {
                p.child(
                    div()
                        .absolute()
                        .top_4()
                        .left_4()
                        .flex()
                        .items_center()
                        .gap_2()
                        .max_w(relative(0.21))
                        .overflow_hidden()
                        .text_color(ui.rgb(MUTED))
                        .child(Icon::new(IconName::Cube).size(14.))
                        .child(ui.label(model.name.clone(), MUTED, 12.).truncate().flex_1()),
                )
            })
            .child(center().top_3().child(top))
            .child(
                div().absolute().right_3().top_3().child(
                    ui.glyph_action(
                        "model-expand",
                        if s.fullscreen {
                            IconName::Minimize
                        } else {
                            IconName::FullScreen
                        },
                        true,
                    )
                    .on_click(cx.listener(|v, _, window, cx| {
                        v.explorer.fullscreen = !v.explorer.fullscreen;
                        v.explorer.focus.focus(window);
                        cx.notify();
                    })),
                ),
            )
    }
    fn studio_viewport(&self, cx: &Context<Self>) -> Stateful<Div> {
        let s = &self.explorer;
        let owner = cx.entity().downgrade();
        let current = s.viewport;
        let measure = gpui::canvas(
            move |bounds, window, cx| {
                let scale = window.scale_factor();
                let next = (
                    (f32::from(bounds.size.width) * scale).round() as u32,
                    (f32::from(bounds.size.height) * scale).round() as u32,
                );
                if next != current && next.0 > 0 && next.1 > 0 {
                    cx.defer(move |cx| {
                        let _ = owner.update(cx, |this, cx| {
                            if this.explorer.viewport != next {
                                this.explorer.viewport = next;
                                this.explorer.scale_factor = scale;
                                this.render_model(cx);
                            }
                        });
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();
        let mut viewport = div()
            .id("hardware-studio")
            .debug_selector(|| "model-viewport".into())
            .w_full()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(8.))
            .bg(self.ui.rgb(BG))
            .track_focus(&s.focus)
            .on_key_down(cx.listener(|v, event: &KeyDownEvent, _, cx| {
                let key = &event.keystroke;
                if key.key == "escape" && v.explorer.fullscreen {
                    v.explorer.fullscreen = false;
                    cx.notify();
                } else {
                    return;
                }
                cx.stop_propagation();
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    |bounds, _, window, _| {
                        let columns = (bounds.size.width / px(18.)) as i32;
                        let rows = (bounds.size.height / px(18.)) as i32;
                        for x in 0..columns {
                            for y in 0..rows {
                                let origin = bounds.origin
                                    + point(px(8. + x as f32 * 18.), px(8. + y as f32 * 18.));
                                window.paint_quad(
                                    fill(
                                        Bounds::new(origin, size(px(2.), px(2.))),
                                        rgba(0x84b9ee26),
                                    )
                                    .corner_radii(px(1.)),
                                );
                            }
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .flex()
            .items_center()
            .justify_center()
            .child(measure);
        if let Some(image) = &s.image {
            viewport = viewport
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, cx.listener(Self::start_orbit))
                .on_mouse_down(MouseButton::Middle, cx.listener(Self::start_orbit))
                .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                    let s = &mut this.explorer;
                    if let Some((prev, button)) = s.drag {
                        if e.pressed_button != Some(button) {
                            s.drag = None;
                        } else {
                            let dx = (e.position.x - prev.x) / px(1.);
                            let dy = (e.position.y - prev.y) / px(1.);
                            if e.modifiers.shift {
                                s.camera.pan[0] += dx * s.scale_factor / s.viewport.0.max(1) as f32;
                                s.camera.pan[1] += dy * s.scale_factor / s.viewport.1.max(1) as f32;
                            } else if e.modifiers.control {
                                s.camera.zoom =
                                    (s.camera.zoom * (-dy * 0.012).exp()).clamp(0.25, 8.);
                            } else {
                                s.camera.orbit(dx, dy);
                            }
                            s.drag = Some((e.position, button));
                        }
                        this.render_model(cx);
                    }
                }))
                .on_mouse_up(MouseButton::Middle, cx.listener(Self::finish_orbit))
                .on_mouse_up_out(MouseButton::Middle, cx.listener(Self::finish_orbit))
                .on_mouse_up(MouseButton::Left, cx.listener(Self::finish_orbit))
                .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish_orbit))
                .on_scroll_wheel(cx.listener(|this, e: &ScrollWheelEvent, _, cx| {
                    let s = &mut this.explorer;
                    s.camera.zoom = (s.camera.zoom
                        * (e.delta.pixel_delta(px(16.)).y / px(340.)).exp())
                    .clamp(0.25, 8.);
                    this.render_model(cx);
                    cx.stop_propagation();
                }))
                .child(
                    img(image.clone())
                        .rounded(px(8.))
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                );
        } else {
            viewport = viewport.child(div().text_color(rgb(0xbcc9da)).child("Preparing model…"));
        }
        viewport
    }
    pub(in crate::presentation) fn rack_viewport(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let panel = ui
            .island()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .debug_selector(|| "rack-viewer".into());
        if let Some(reason) = self.explorer.viewer_problem() {
            return panel.child(ui.meta(reason.to_owned()).p_3());
        }
        let mut controls = self.camera_controls(true, cx);
        if !self.planner.template_stack() {
            controls = controls.child(
                ui.smooth_toggle(
                    "rack-sides",
                    "Sides",
                    !self.planner.open_sides,
                    ControlSize::XSmall,
                    true,
                )
                .h(px(26.))
                .px_2()
                .debug_selector(|| "rack-sides".into())
                .on_click(cx.listener(|v, _, _, cx| v.toggle_sides(cx))),
            );
        }
        controls = controls.child(self.rack_label_toggle(true, cx));
        let float = || div().absolute().left_2().right_2().flex().justify_center();
        panel.child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(
                    self.studio_viewport(cx)
                        .children(self.hologram_layer())
                        .children(self.device_labels(self.explorer.scale_factor))
                        .children(self.template_limits_3d(self.explorer.scale_factor))
                        .when(self.planner.editing_3d(), |v| {
                            v.child(self.spatial_layer(cx))
                        })
                        .debug_selector(|| "rack-full-image".into()),
                )
                .child(
                    float()
                        .top_3()
                        .child(controls.debug_selector(|| "rack-angle-controls".into())),
                )
                .when(!self.planner.live_template_preview(), |panel| {
                    panel.when_some(self.template_scale(), |panel, scale| {
                        panel.child(
                            float().bottom_3().child(
                                div()
                                    .w(px(332.))
                                    .max_w(relative(1.))
                                    .bg(ui.rgb(BG).opacity(0.88))
                                    .rounded_md()
                                    .p_2()
                                    .child(scale),
                            ),
                        )
                    })
                }),
        )
    }
    fn start_orbit(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.explorer.focus.focus(window);
        if e.click_count == 2 {
            self.explorer.camera = Camera {
                markers: self.explorer.camera.markers,
                ..Default::default()
            };
            self.explorer.drag = None;
            self.render_model(cx);
        } else {
            self.explorer.drag = Some((e.position, e.button));
        }
        cx.stop_propagation();
    }
    fn finish_orbit(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.explorer.drag.take().is_some() {
            self.render_model(cx);
        }
    }
}
