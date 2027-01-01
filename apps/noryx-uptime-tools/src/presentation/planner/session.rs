use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Exit {
    Projects,
    Detach,
    Window,
    Update,
}

impl Planner {
    pub(in crate::presentation) fn confirming(&self) -> bool {
        self.exit.is_some()
    }
    fn save_design(&mut self) -> Result<()> {
        if let Some(base) = &self.original {
            let path = self
                .path
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("No local design folder"))?;
            if let Some(edit) = &mut self.template_edit {
                edit.save(self.book.current(), path)?;
            } else {
                self.book.commit_edit(path, base)?;
            }
            self.previous = None;
            self.original = None;
        }
        Ok(())
    }
}

impl Manager {
    pub(in crate::presentation) fn pause_racks(&mut self, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        if s.stage == Stage::Designer && s.resume.is_none() {
            s.resume = Some(if s.default_pending {
                self.preferences.designer_view()
            } else if s.editing_3d() {
                theme::RackView::Design
            } else if s.live {
                theme::RackView::Live
            } else if s.scene {
                theme::RackView::Scene
            } else {
                theme::RackView::Layout
            });
        }
        self.close_rack_scene(cx);
        // The current catalog owns the prepared fronts until a source refresh.
        self.planner.views.menu = false;
        self.planner.project_menu = None;
        self.planner.menu = None;
        self.planner.sources_open = false;
    }
    pub(in crate::presentation) fn allow_rack_close(&mut self, cx: &mut Context<Self>) -> bool {
        !self.library_pending() && self.confirm_rack_exit(Exit::Window, cx)
    }
    pub(in crate::presentation) fn allow_rack_update(&mut self, cx: &mut Context<Self>) -> bool {
        self.confirm_rack_exit(Exit::Update, cx)
    }
    pub(super) fn confirm_rack_exit(&mut self, exit: Exit, cx: &mut Context<Self>) -> bool {
        if self.planner.original.is_none() {
            return true;
        }
        if self.planner.exit.is_none() {
            self.planner.menu = None;
            self.planner.sources_open = false;
            self.planner.exit = Some(exit);
            self.planner.save_error = None;
            cx.notify();
        }
        false
    }
    pub(super) fn save_design(&mut self, cx: &mut Context<Self>) -> bool {
        let s = &mut self.planner;
        let error = s.save_design().err().map(|e| e.to_string());
        let ok = error.is_none();
        if s.confirming() {
            s.save_error = error;
        } else {
            s.error = error;
        }
        if ok && let Some(owner) = s.owner.clone() {
            let _ = owner.update(cx, |v, cx| v.refresh_projects(cx));
        }
        cx.notify();
        ok
    }
    fn finish_design(&mut self, save: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(exit) = self.planner.exit else {
            return;
        };
        if save && !self.save_design(cx) {
            return;
        }
        let s = &mut self.planner;
        if let Some(base) = s.original.take() {
            s.book = base;
            s.previous = None;
            s.placement = Default::default();
            s.title
                .update(cx, |v, cx| v.set_value(&s.book.current().name, cx));
        }
        s.exit = None;
        cx.notify();
        match exit {
            Exit::Projects => self.rack_stage(Stage::Projects, cx),
            Exit::Update => self.confirm_update(cx),
            Exit::Window => window.remove_window(),
            Exit::Detach => self.open_detached(self.planner.book.active, cx),
        }
    }
    pub(in crate::presentation) fn rack_confirmation(
        &self,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement> {
        let exit = self.planner.exit?;
        let ui = self.ui;
        let panel = ui
            .island()
            .flex()
            .flex_col()
            .p_4()
            .gap_3()
            .w(px(456.))
            .shadow_lg()
            .child(
                ui.label(
                    if self.planner.template_edit.is_some() {
                        "Save template changes?"
                    } else {
                        "Save rack changes?"
                    },
                    TEXT,
                    FONT_HEADING,
                )
                .font_weight(FontWeight::SEMIBOLD),
            )
            .child(ui.label(self.planner.book.current().name.clone(), TEXT, FONT_BODY))
            .child(ui.meta(match exit {
                Exit::Window => "Save your design before closing Uptime Tools.",
                Exit::Detach => "Save the current changes to open this rack in a new window.",
                Exit::Projects if self.planner.template_edit.is_some() => {
                    "Save this shared template before returning to Templates."
                }
                Exit::Projects => "Save your design before returning to Projects.",
                Exit::Update => "Save your design before installing the update.",
            }))
            .when_some(self.planner.save_error.clone(), |v, e| {
                v.child(ui.label(e, ACCENT_TEXT, FONT_BODY))
            })
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        ui.button("cancel-close", "Cancel", false, true)
                            .debug_selector(|| "rack-cancel-close".into())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.planner.exit = None;
                                cx.notify();
                            })),
                    )
                    .when(exit != Exit::Detach, |row| {
                        row.child(
                            ui.button("discard-close", "Discard changes", false, true)
                                .debug_selector(|| "rack-discard-close".into())
                                .on_click(
                                    cx.listener(|this, _, w, cx| this.finish_design(false, w, cx)),
                                ),
                        )
                    })
                    .child(
                        ui.button(
                            "save-close",
                            if exit == Exit::Detach {
                                "Save & open"
                            } else {
                                "Save"
                            },
                            true,
                            true,
                        )
                        .debug_selector(|| "rack-save-close".into())
                        .on_click(cx.listener(|this, _, w, cx| this.finish_design(true, w, cx))),
                    ),
            );
        Some(
            deferred(
                div()
                    .absolute()
                    .inset_0()
                    .id("rack-close")
                    .occlude()
                    .bg(rgba(0x000000aa))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(panel),
            )
            .with_priority(100),
        )
    }
}
