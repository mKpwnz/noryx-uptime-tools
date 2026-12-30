use super::*;
impl Manager {
    pub(super) fn rack_settings(&self, size: u8, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let d = s.book.current();
        let rename = ui
            .button("rack-rename", "Save settings", true, true)
            .debug_selector(|| "save-settings".into())
            .on_click(cx.listener(move |this, _, _, cx| {
                let title = this.planner.title.read(cx).value().trim().to_owned();
                this.design_change(cx, |b| {
                    anyhow::ensure!(
                        !title.is_empty()
                            && title.chars().count() <= 64
                            && !title.chars().any(char::is_control),
                        "Use a name with 1–64 characters."
                    );
                    if size != b.current().size {
                        b.edit().resize(size)?;
                    }
                    b.edit().name = title;
                    Ok(())
                });
            }));
        let copy = ui
            .button("rack-copy", "Duplicate", false, true)
            .on_click(cx.listener(|this, _, _, cx| {
                this.design_change(cx, |b| {
                    let mut next = b.current().clone();
                    next.name =
                        format!("{} · Copy", next.name.chars().take(57).collect::<String>());
                    b.active = b.plans.len();
                    b.plans.push(next);
                    Ok(())
                })
            }));
        let delete = ui
            .button_variant(
                "rack-delete",
                if s.confirm {
                    "Confirm delete"
                } else {
                    "Delete"
                },
                if s.confirm {
                    ButtonVariant::Danger
                } else {
                    ButtonVariant::Ghost
                },
                ControlSize::Small,
                true,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                if !this.planner.confirm {
                    this.planner.confirm = true;
                    cx.notify();
                    return;
                }
                this.design_change(cx, |b| {
                    b.delete_current();
                    Ok(())
                })
            }));

        let mut sizes = div().flex().gap_2();
        for height in SIZES {
            sizes = sizes.child(
                ui.button_variant(
                    ("rack-size", height as usize),
                    format!("{height}U"),
                    if height == size {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    },
                    ControlSize::Small,
                    !d.devices
                        .iter()
                        .any(|d| d.fixed || d.start + d.item.height - 1 > height),
                )
                .debug_selector(move || format!("rack-size-{height}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.planner.settings = Some(height);
                    cx.notify();
                })),
            );
        }
        let highest = d
            .devices
            .iter()
            .map(|p| p.start + p.item.height - 1)
            .max()
            .unwrap_or(0);
        ui.island()
            .debug_selector(|| "rack-settings-panel".into())
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        ui.label("Rack settings", TEXT, FONT_HEADING)
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_1(),
                    )
                    .child(ui.badge(format!("{} / {}U", d.used(), size), false)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .rounded_md()
                    .p_3()
                    .bg(ui.rgb(BG))
                    .child(ui.label("Rack name", TEXT, FONT_BODY))
                    .child(s.title.clone())
                    .child(ui.label("Height", TEXT, FONT_BODY).mt_1())
                    .child(sizes)
                    .child(ui.meta(if d.devices.iter().any(|d| d.fixed) {
                        "Height locked by preset".into()
                    } else {
                        format!("Highest occupied position   ·   U{highest:02}")
                    })),
            )
            .when_some(s.error.clone(), |v, e| {
                v.child(ui.label(e, ACCENT_TEXT, FONT_BODY))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(s.owner.is_none(), |v| v.child(copy).child(delete))
                    .child(div().flex_1())
                    .child(
                        ui.button("cancel-settings", "Cancel", false, true)
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.planner.reset_pick();
                                cx.notify();
                            })),
                    )
                    .child(rename),
            )
    }

    pub(super) fn preset_picker(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let mut picker = ui
            .island()
            .flex()
            .flex_col()
            .p_3()
            .gap_2()
            .child(
                ui.label("New from preset", TEXT, FONT_TITLE)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(ui.meta("Includes a fixed device at the top."));
        for (i, preset) in data::PRESETS.into_iter().enumerate() {
            let item = self
                .planner
                .list
                .iter()
                .find(|p| p.item.source == "Vanilla" && p.item.id == preset.id)
                .map(|p| p.item.clone());
            let label = item.as_ref().map_or_else(
                || "Unavailable".to_owned(),
                |p| {
                    if p.id == "mpo_plate_tray_1u6" {
                        "MPO-P6 · 36 MPO".into()
                    } else {
                        p.name.clone()
                    }
                },
            );
            picker = picker.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        ui.button(
                            ("rack-preset", i),
                            format!("{}  ·  {}U", preset.title, preset.size),
                            false,
                            item.is_some(),
                        )
                        .debug_selector(move || format!("rack-preset-{i}"))
                        .w_full()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(item) = item.clone() {
                                let project = this
                                    .planner
                                    .project
                                    .unwrap_or(this.planner.book.current().project);
                                let folder = this.planner.folder;
                                this.design_change(cx, |b| b.preset(project, folder, preset, item));
                                if this.planner.error.is_none() {
                                    this.rack_stage(Stage::Designer, cx);
                                }
                            }
                        })),
                    )
                    .child(ui.meta(label)),
            );
        }
        picker.child(
            ui.button("cancel-preset", "Cancel", false, true)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.planner.presets = false;
                    cx.notify();
                })),
        )
    }
}
