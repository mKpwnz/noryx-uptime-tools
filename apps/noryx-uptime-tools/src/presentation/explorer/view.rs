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
                                .child(
                                    ui.button("vanilla-models", "Choose model folder", false, true)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.choose_references(window, cx)
                                        })),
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
                ui.button("item-link", "Steam Workshop", false, true)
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
    // Keep the studio in one viewport even on a short window. Long port lists,
    // full descriptions live in the details view.
    pub(super) fn spec_summary(&self, m: &Model) -> Div {
        let ui = self.ui;
        let mut strip = ui.island().p_3().flex_none().flex().flex_col().gap_2();
        let specs = m
            .specs
            .iter()
            .filter(|(k, v)| *k != "Ports" && v.chars().count() <= 15)
            .take(6)
            .cloned();
        strip = strip.child(ui.stat_panels(specs));
        if let Some((_, ports)) = m.specs.iter().find(|(k, _)| *k == "Ports") {
            let shown = ports
                .split("  ·  ")
                .take(3)
                .collect::<Vec<_>>()
                .join("  ·  ");
            let suffix = if shown.len() < ports.len() {
                "  ·  More in mod details"
            } else {
                ""
            };
            strip = strip.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(ui.meta("Ports"))
                    .child(
                        ui.label(format!("{shown}{suffix}"), TEXT, FONT_META)
                            .flex_1()
                            .min_w_0(),
                    ),
            );
        }
        strip
    }
    pub(super) fn specifications(&self, m: &Model) -> Div {
        let ui = self.ui;
        let mut panel = ui.island().p_3().flex().flex_col().gap_2();
        let mut facts = div().flex().flex_wrap().gap_2();
        for &(key, ref value) in &m.specs {
            let cell = div()
                .min_w(px(113.))
                .flex_1()
                .p_2()
                .bg(ui.rgb(SURFACE))
                .rounded(px(4.))
                .child(ui.meta(key))
                .child(
                    ui.label(value.clone(), TEXT, FONT_BODY)
                        .font_weight(FontWeight::SEMIBOLD),
                );
            if key == "Ports" {
                panel = panel.child(cell.flex_none().w_full());
            } else {
                facts = facts.child(cell);
            }
        }
        panel.child(facts)
    }
    pub(super) fn product_view(&self, model: &Model, cx: &Context<Self>) -> Div {
        let s = &self.explorer;
        let ui = self.ui;
        let mut actions = div().flex().gap_2().items_center().flex_wrap();
        for (i, label) in ["Studio", "Front", "Rear I/O", "−", "+", "Fit", "Markers"]
            .iter()
            .copied()
            .enumerate()
        {
            let enabled =
                s.mesh.is_some() && (i != 6 || s.mesh.as_ref().is_some_and(|m| m.has_markers()));
            let active = match i {
                0 => {
                    s.camera.yaw == Camera::default().yaw
                        && s.camera.pitch == Camera::default().pitch
                }
                1 => s.camera.yaw == 0. && s.camera.pitch == 0.,
                2 => s.camera.yaw == std::f32::consts::PI && s.camera.pitch == 0.,
                6 => s.camera.markers,
                _ => false,
            };
            let variant = if active {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            };
            actions = actions.child(
                ui.button_variant(
                    ("studio-control", i),
                    label,
                    variant,
                    ControlSize::Small,
                    enabled,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let c = &mut this.explorer.camera;
                    match i {
                        0 => *c = Camera::default(),
                        1 | 2 => {
                            c.yaw = if i == 1 { 0. } else { std::f32::consts::PI };
                            c.pitch = 0.;
                            c.fit();
                        }
                        3 => c.zoom = (c.zoom / 1.2).max(0.25),
                        4 => c.zoom = (c.zoom * 1.2).min(8.),
                        5 => c.fit(),
                        _ => c.markers = !c.markers,
                    }
                    this.render_model(cx);
                })),
            );
        }
        let header = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .flex_wrap()
            .child(
                div()
                    .flex_1()
                    .min_w(px(180.))
                    .child(
                        ui.label(model.name.clone(), TEXT, FONT_HEADING)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(ui.meta(format!("{}   /   {}", model.category, model.id))),
            )
            .child(
                ui.button("explorer-details", "Details", false, true)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.explorer.body.scroll_to_start();
                        this.explorer.details = true;
                        cx.notify();
                    })),
            );
        let panel = ui
            .island()
            .p_4()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(header);
        let panel = panel.when(model.chassis.is_some() && model.path.is_some(), |panel| {
            panel.child(
                ui.meta("External reference · Model may differ from your installed Uptime version"),
            )
        });
        if let Some(error) = &s.message {
            return panel.child(ui.meta(error.clone()));
        }
        let panel = panel.when(model.has_viewer() && model.path.is_none(), |p| {
            p.child(ui.meta(if s.original {
                model.preview().map_or("Uptime model", |p| p.caption())
            } else if s.mesh.is_some() {
                "SDK sketch"
            } else {
                "Loading preview…"
            }))
        });
        if !model.has_viewer() {
            return panel.child(ui.meta("This package has no matching local 3D model."));
        }
        let viewport = self.studio_viewport(cx);
        self.studio_panel(panel, actions, viewport, Some(model), cx)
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
            .w_full()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(8.))
            .bg(rgb(0x121214))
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
        let mut actions = div()
            .flex()
            .flex_wrap()
            .justify_center()
            .items_center()
            .p_1()
            .gap_1()
            .rounded(px(8.))
            .bg(ui.rgb(BG).opacity(0.85))
            .occlude()
            .debug_selector(|| "rack-angle-controls".into());
        for (i, label) in ["Studio", "Front", "Rear", "−", "+", "Fit"]
            .into_iter()
            .enumerate()
        {
            actions = actions.child(
                ui.button_variant(
                    ("rack-angle", i),
                    label,
                    ButtonVariant::Secondary,
                    ControlSize::Small,
                    true,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let camera = &mut this.explorer.camera;
                    match i {
                        0 => *camera = Camera::default(),
                        1 | 2 => {
                            camera.yaw = if i == 1 { 0. } else { std::f32::consts::PI };
                            camera.pitch = 0.;
                            camera.fit();
                        }
                        3 => camera.zoom = (camera.zoom / 1.2).max(0.25),
                        4 => camera.zoom = (camera.zoom * 1.2).min(8.),
                        _ => camera.fit(),
                    }
                    this.render_model(cx);
                })),
            );
        }
        let float = || div().absolute().left_2().right_2().flex().justify_center();
        let hint = if self
            .explorer
            .mesh
            .as_ref()
            .is_some_and(|m| !m.accelerated())
        {
            "Software · Drag to orbit · Wheel to zoom"
        } else {
            "Drag to orbit · Shift + drag to pan · Wheel to zoom"
        };
        panel
            .child(
                self.studio_viewport(cx)
                    .debug_selector(|| "rack-full-image".into()),
            )
            .child(float().top_2().child(actions))
            .child(
                float().bottom_2().child(
                    ui.label(hint, TEXT, FONT_SMALL)
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .bg(ui.rgb(BG).opacity(0.82)),
                ),
            )
    }
    fn studio_panel(
        &self,
        panel: Div,
        actions: Div,
        viewport: Stateful<Div>,
        model: Option<&Model>,
        _cx: &Context<Self>,
    ) -> Div {
        let ui = self.ui;
        let s = &self.explorer;
        let help = if s.mesh.as_ref().is_some_and(|m| !m.accelerated()) {
            "Software rendering   ·   Drag to orbit   ·   Shift + drag to pan"
        } else if s.camera.zoom > 1.0 {
            "Zoomed in   ·   Fit restores the full model"
        } else if s.camera.markers {
            "Marker locations only   ·   Cyan for signal   ·   Gold for power"
        } else {
            "Drag to orbit   ·   Shift + drag to pan   ·   Wheel to zoom"
        };
        panel
            .child(viewport)
            .child(
                actions
                    .flex_none()
                    .child(div().flex_1())
                    .child(ui.meta(help)),
            )
            .when_some(
                model.filter(|m| !m.description.is_empty() && m.description.chars().count() <= 145),
                |panel, m| panel.child(ui.meta(m.description.clone())),
            )
    }
    fn start_orbit(&mut self, e: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if e.click_count == 2 {
            self.explorer.camera = Camera::default();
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
