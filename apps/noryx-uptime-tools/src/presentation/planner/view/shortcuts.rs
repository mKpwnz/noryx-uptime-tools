use super::*;

pub(in crate::presentation::planner) enum Prompt {
    Rename(u8),
    Delete(BTreeSet<u8>),
}

impl Manager {
    pub(super) fn begin_rename(&mut self, u: u8, window: &mut Window, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        s.flash = None;
        s.selected = None;
        s.last_placed = None;
        s.batch.picked = [u].into();
        s.error = None;
        let Some(device) = s.book.current().at(u) else {
            return;
        };
        s.local_name
            .update(cx, |field, cx| field.set_value(&device.local_name, cx));
        s.menu = s.group_menu().filter(|(unit, _)| *unit == u);
        s.batch.prompt = Some(Prompt::Rename(device.start));
        let focus = s.local_name.read(cx).focus_handle(cx);
        focus.focus(window);
        window.on_next_frame(move |window, cx| {
            if focus.is_focused(window) {
                window.dispatch_action(Box::new(input::SelectAll), cx);
            }
        });
        cx.notify();
    }

    pub(super) fn confirm_removal(&mut self, starts: &BTreeSet<u8>, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        let d = s.book.current();
        let all = starts
            .iter()
            .flat_map(|u| d.members(*u))
            .collect::<BTreeSet<_>>();
        if all.is_empty() || all.iter().any(|u| d.at(*u).is_none_or(|p| p.fixed)) {
            s.error = Some("Preset hardware cannot be removed.".into());
            cx.notify();
            return;
        }
        s.menu = s.group_menu().filter(|(u, _)| d.members(*u) == all);
        s.flash = None;
        s.selected = None;
        s.last_placed = None;
        s.batch.picked = starts.clone();
        s.error = None;
        s.batch.prompt = Some(Prompt::Delete(all));
        cx.notify();
    }

    pub(super) fn finish_prompt(
        &mut self,
        accept: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus.focus(window);
        let s = &mut self.planner;
        let Some(prompt) = s.batch.prompt.take() else {
            return;
        };
        if !accept {
            s.error = None;
            cx.notify();
            return;
        }
        match &prompt {
            Prompt::Rename(u) => {
                let name = s.local_name.read(cx).value().to_owned();
                self.edit_component(cx, |b| b.edit().rename_device(*u, &name));
            }
            Prompt::Delete(units) => {
                self.design_change(cx, |b| {
                    let d = b.edit();
                    for &u in units {
                        anyhow::ensure!(
                            d.at(u).is_some_and(|p| p.start == u && !p.fixed)
                                && d.members(u).is_subset(units),
                            "The selection changed. Select the devices again."
                        );
                    }
                    d.devices.retain(|p| !units.contains(&p.start));
                    Ok(())
                });
            }
        }
        if self.planner.error.is_some() {
            self.planner.batch.prompt = Some(prompt);
        }
    }

    pub(in crate::presentation) fn rack_shortcut(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let s = &self.planner;
        if self.page != Page::Rack
            || s.stage != Stage::Designer
            || !s.ready
            || s.confirming()
            || self.operation.is_some()
            || self.folder_picker.is_some()
            || self.dialog_key.is_some()
            || s.views.setup.is_some()
            || s.views.menu
            || (s.batch.dialog.is_some() && s.group_menu().is_none())
            || s.export_dialog
            || s.issues
            || s.settings.is_some()
            || s.sources_open
            || s.creating.is_some()
            || s.presets
            || s.library_dialog.is_some()
            || cx.has_active_drag()
            || event.is_held
            || event.keystroke.modifiers != gpui::Modifiers::default()
        {
            return;
        }
        let key = event.keystroke.key.as_str();
        if s.batch.dialog.is_some() {
            if key != "escape" {
                return;
            }
            self.cancel_batch(window, cx);
        } else if s.batch.prompt.is_some() {
            if !matches!(key, "enter" | "escape") {
                return;
            }
            if !self.focus.is_focused(window)
                && !s.local_name.read(cx).focus_handle(cx).is_focused(window)
            {
                return;
            }
            self.finish_prompt(key == "enter", window, cx);
        } else {
            if !self.focus.is_focused(window) {
                return;
            }
            let mut selected = s.batch.picked.clone();
            if selected.is_empty()
                && let Some(u) = s.menu.map(|m| m.0).or(s.last_placed)
            {
                selected.insert(u);
            }
            match key {
                "escape" if s.menu.is_some() || !selected.is_empty() => {
                    self.planner.reset_pick();
                    cx.notify();
                }
                "delete"
                    if s.menu.is_some()
                        && selected.len() == 1
                        && selected
                            .iter()
                            .any(|u| s.book.current().at(*u).is_some_and(|p| p.link != 0)) =>
                {
                    // Individual edits must never delete the surrounding group.
                }
                "delete" if !selected.is_empty() => self.confirm_removal(&selected, cx),
                "f2" if selected.len() == 1 => {
                    self.begin_rename(*selected.first().expect("single selection"), window, cx)
                }
                _ => return,
            }
        }
        cx.stop_propagation();
        window.prevent_default();
    }

    pub(super) fn component_prompt(&self, prompt: &Prompt, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let mut panel = ui.island().flex().flex_col().p_4().gap_3();
        let (label, variant) = match prompt {
            Prompt::Rename(u) => {
                if let Some(device) = s.book.current().at(*u) {
                    panel = panel
                        .child(ui.label("Rename device", TEXT, FONT_SECTION))
                        .child(ui.meta(format!("U{u:02} · {}", device.item.name)))
                        .child(s.local_name.clone())
                        .child(ui.meta("Clear the local name to restore the catalog name."));
                }
                ("Save", ButtonVariant::Primary)
            }
            Prompt::Delete(units) => {
                let title = if units.len() == 1 {
                    "Remove device?".into()
                } else {
                    format!("Remove {} devices?", units.len())
                };
                let grouped = units
                    .iter()
                    .any(|u| s.book.current().at(*u).is_some_and(|p| p.link != 0));
                panel = panel
                    .child(ui.label(title, TEXT, FONT_SECTION))
                    .child(ui.meta(if grouped {
                        "All linked group members listed below will be removed from this design."
                    } else {
                        "This only changes the rack design."
                    }));
                let mut list = div().id("remove-list").overflow_y_scroll().max_h(px(216.));
                for u in units.iter().rev() {
                    if let Some(p) = s.book.current().at(*u) {
                        list = list.child(
                            ui.label(format!("U{u:02} · {}", p.label()), TEXT, FONT_BODY)
                                .truncate()
                                .py_1(),
                        );
                    }
                }
                panel = panel.child(list);
                ("Remove", ButtonVariant::Danger)
            }
        };
        if let Some(message) = &s.error {
            panel = panel.child(ui.meta(message.clone()));
        }
        panel.child(
            div()
                .flex()
                .gap_2()
                .items_center()
                .child(ui.meta("Esc to cancel · Enter to confirm").flex_1())
                .child(
                    ui.button("cancel-device-action", "Cancel", false, true)
                        .on_click(
                            cx.listener(|v, _, window, cx| v.finish_prompt(false, window, cx)),
                        ),
                )
                .child(
                    ui.button_variant(
                        "confirm-device-action",
                        label,
                        variant,
                        ControlSize::Default,
                        true,
                    )
                    .debug_selector(|| "confirm-device-action".into())
                    .on_click(cx.listener(|v, _, window, cx| v.finish_prompt(true, window, cx))),
                ),
        )
    }
}
