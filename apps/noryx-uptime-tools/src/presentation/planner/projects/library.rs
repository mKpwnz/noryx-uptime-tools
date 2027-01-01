use super::*;

#[derive(Clone, Copy)]
pub(in crate::presentation::planner) enum LibraryDialog {
    Copy(usize, usize, Option<usize>),
    Delete(usize),
    Purge(usize, i64),
    RemoveTemplate(usize),
}

impl Manager {
    pub(in crate::presentation::planner) fn duplicate_design(
        &mut self,
        i: usize,
        cx: &mut Context<Self>,
    ) {
        let s = &mut self.planner;
        s.reset_pick();
        let Some(d) = s.book.plans.get(i) else {
            return;
        };
        let name = format!("{} · Copy", d.name.chars().take(57).collect::<String>());
        s.folder_name
            .update(cx, |field, cx| field.set_value(&name, cx));
        s.library_dialog = Some(LibraryDialog::Copy(i, d.project, d.group));
        s.scroll[5].scroll_to_start();
        cx.notify();
    }
    pub(in crate::presentation::planner) fn delete_design(
        &mut self,
        i: usize,
        cx: &mut Context<Self>,
    ) {
        self.planner.reset_pick();
        self.planner.library_dialog = Some(LibraryDialog::Delete(i));
        cx.notify();
    }
    fn finish_library_change(&mut self, cx: &mut Context<Self>) {
        let s = &self.planner;
        if s.error.is_some() {
            return;
        }
        let d = s.book.current();
        let (p, f, index) = (d.project, d.group, s.book.active);
        if s.stage == Stage::Projects {
            self.browse(Some(p), f, cx);
            self.select_design(index, cx);
        } else {
            self.planner.project = Some(p);
            self.planner.folder = f;
        }
    }
    fn remove_saved(&mut self, action: LibraryDialog, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        let result = (|| -> Result<()> {
            anyhow::ensure!(
                s.original.is_none() && s.locked.is_none(),
                "Save the design first."
            );
            let mut next = s.book.clone();
            match action {
                LibraryDialog::Delete(i) => next.recycle(i, chrono::Utc::now().timestamp())?,
                LibraryDialog::Purge(i, stamp) => {
                    anyhow::ensure!(
                        matches!(s.library_dialog, Some(LibraryDialog::Purge(j,t)) if (j,t)==(i,stamp))
                            && s.library_page == LibraryPage::Trash
                            && s.stage == Stage::Projects
                            && next
                                .trash
                                .get(i)
                                .is_some_and(|entry| entry.deleted_at == stamp),
                        "Trash changed. Select the rack again."
                    );
                    next.trash.remove(i);
                }
                _ => anyhow::bail!("Choose a rack to remove."),
            }
            let path = s
                .path
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("No local design folder"))?;
            next.store(path, &s.book)?;
            s.book = next;
            s.previous = None;
            Ok(())
        })();
        if let Err(e) = result {
            s.error = Some(e.to_string());
            cx.notify();
            return;
        }
        if matches!(action, LibraryDialog::Purge(..)) {
            s.reset_pick();
            cx.notify();
        } else {
            self.rack_stage(Stage::Projects, cx);
        }
    }
    fn copy_locations(
        &self,
        source: usize,
        project: usize,
        group: Option<usize>,
        cx: &Context<Self>,
    ) -> Div {
        let s = &self.planner;
        let ui = self.ui;
        let mut rows = div()
            .id("copy-targets")
            .w_full()
            .h_full()
            .overflow_y_scroll();
        for (p, entry) in s.book.projects.iter().enumerate() {
            for f in std::iter::once(None).chain((0..entry.folders.len()).map(Some)) {
                let id = format!("copy-target-{p}-{}", f.map_or(0, |i| i + 1));
                rows = rows.child(
                    ui.select_option(
                        SharedString::from(id.clone()),
                        path_label(&s.book, p, f),
                        project == p && group == f,
                        false,
                    )
                    .debug_selector(move || id.clone())
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.planner.library_dialog = Some(LibraryDialog::Copy(source, p, f));
                        v.planner.error = None;
                        cx.notify();
                    })),
                );
            }
        }
        div()
            .h(px(208.))
            .child(s.scroll[5].view(ui.0, scrollbars::Area::Components, rows))
    }
    pub(super) fn library_link(
        &self,
        page: LibraryPage,
        id: &'static str,
        name: &'static str,
        icon: &'static str,
        count: usize,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = self.ui;
        ui.navigation_item(id, name, icon, self.planner.library_page == page)
            .w_full()
            .child(div().flex_1())
            .child(ui.badge(count.to_string(), false))
            .debug_selector(move || id.into())
            .on_click(cx.listener(move |v, _, _, cx| {
                v.browse(None, None, cx);
                v.planner.library_page = page;
                v.planner.scroll[5].scroll_to_start();
                cx.notify();
            }))
    }

    pub(super) fn trash_page(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let now = chrono::Utc::now().timestamp();
        let mut rows = div().id("trash-list").w_full().h_full().overflow_y_scroll();
        for (i, entry) in s.book.trash.iter().enumerate().rev() {
            let d = &entry.design;
            let stamp = entry.deleted_at;
            let days = (entry.remaining(now) + 86399) / 86400;
            let detail = format!(
                "{}  ·  {days} days left",
                path_label(&s.book, d.project, d.group)
            );
            rows = rows.child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .p_2()
                    .mb_1()
                    .rounded_md()
                    .bg(ui.rgb(SURFACE))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(ui.label(d.name.clone(), TEXT, FONT_BODY).truncate())
                            .child(ui.meta(detail).truncate()),
                    )
                    .child(
                        ui.button(("restore-rack", i), "Restore", true, days > 0)
                            .debug_selector(move || format!("restore-rack-{i}"))
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.design_change(cx, |b| {
                                    b.restore(i, chrono::Utc::now().timestamp())
                                });
                                v.finish_library_change(cx);
                            })),
                    )
                    .child(
                        ui.button_variant(
                            ("purge-rack", i),
                            "Delete permanently…",
                            noryx_ui::ButtonVariant::Danger,
                            noryx_ui::ControlSize::Default,
                            s.locked.is_none(),
                        )
                        .debug_selector(move || format!("purge-rack-{i}"))
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.planner.reset_pick();
                            v.planner.library_dialog = Some(LibraryDialog::Purge(i, stamp));
                            cx.notify();
                        })),
                    ),
            );
        }
        div().flex_1().flex().flex_col().min_h_0().min_w_0().gap_2().debug_selector(||"trash-page".into())
            .child(self.project_header("trash-heading").child(self.pm_icon(IconName::Trash))
                .child(ui.label("Trash",TEXT,FONT_HEADING))
                .child(ui.badge(s.book.trash.len().to_string(),false)))
            .child(ui.island().flex().flex_col().flex_1().min_h_0().p_3().gap_3()
                .child(ui.meta("Deleted racks stay here for 30 days. Restore returns them to their original folder."))
                .when(s.book.trash.is_empty(),|r|r.child(ui.label("Trash is empty",TEXT,FONT_TITLE)))
                .child(s.scroll[5].view(ui.0,scrollbars::Area::Components,rows)))
    }
    pub(in crate::presentation::planner) fn library_dialog(
        &self,
        action: LibraryDialog,
        cx: &Context<Self>,
    ) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let mut body = ui.island().flex().flex_col().p_4().gap_3();
        let mut footer = div().flex().justify_end().gap_2().child(
            ui.button("cancel-library", "Cancel", false, true)
                .debug_selector(|| "cancel-library".into())
                .on_click(cx.listener(|v, _, _, cx| {
                    v.planner.reset_pick();
                    cx.notify();
                })),
        );
        match action {
            LibraryDialog::Copy(i, p, f) => {
                body = body
                    .child(ui.label("Duplicate rack", TEXT, FONT_HEADING))
                    .child(ui.meta("Name of the copy"))
                    .child(s.folder_name.clone())
                    .child(ui.meta("Destination project or folder"))
                    .child(self.copy_locations(i, p, f, cx))
                    .child(ui.label(path_label(&s.book, p, f), ACCENT_TEXT, FONT_BODY));
                footer = footer.child(
                    ui.button("copy-rack", "Duplicate", true, true)
                        .debug_selector(|| "copy-rack".into())
                        .on_click(cx.listener(move |v, _, _, cx| {
                            let name = v.planner.folder_name.read(cx).value().trim().to_owned();
                            v.design_change(cx, |b| b.duplicate(i, p, f, name));
                            v.finish_library_change(cx);
                        })),
                );
            }
            LibraryDialog::Delete(i) => {
                let name = s.book.plans.get(i).map_or("", |d| d.name.as_str());
                body=body.child(ui.label("Move rack to Trash?",TEXT,FONT_HEADING))
                    .child(ui.label(name.to_string(),TEXT,FONT_BODY))
                    .child(ui.meta("Restore this design from Projects for 30 days. Saved games are unaffected."));
                footer = footer.child(
                    ui.button_variant(
                        "trash-confirm",
                        "Move to Trash",
                        noryx_ui::ButtonVariant::Danger,
                        noryx_ui::ControlSize::Default,
                        true,
                    )
                    .debug_selector(|| "trash-confirm".into())
                    .on_click(cx.listener(move |v, _, _, cx| v.remove_saved(action, cx))),
                );
            }
            LibraryDialog::Purge(i, stamp) => {
                let Some(entry) = s
                    .book
                    .trash
                    .get(i)
                    .filter(|entry| entry.deleted_at == stamp)
                else {
                    return body
                        .child(ui.meta("Trash changed. Select the rack again."))
                        .child(footer);
                };
                let d = &entry.design;
                body=body.child(ui.label("Permanently delete this rack?", TEXT,FONT_HEADING))
                    .child(ui.label(d.name.clone(),TEXT,FONT_TITLE))
                    .child(ui.meta(path_label(&s.book,d.project,d.group)))
                    .child(ui.meta(format!("{}U · {} devices",d.size,d.devices.len())))
                    .child(ui.meta("This design will be removed from Trash immediately and cannot be restored. Savegames are unaffected."));
                footer = footer.child(
                    ui.button_variant(
                        "purge-confirm",
                        "Delete permanently",
                        noryx_ui::ButtonVariant::Danger,
                        noryx_ui::ControlSize::Default,
                        true,
                    )
                    .debug_selector(|| "purge-confirm".into())
                    .on_click(cx.listener(move |v, _, _, cx| v.remove_saved(action, cx))),
                );
            }
            LibraryDialog::RemoveTemplate(i) => {
                let Some(t) = s.book.templates.get(i) else {
                    return body.child(footer);
                };
                body=body.child(ui.label("Delete template?",TEXT,FONT_HEADING))
                    .child(ui.label(t.name.clone(),TEXT,FONT_BODY))
                    .child(ui.meta("Existing racks keep their copies. This removes the shared template permanently."));
                footer = footer.child(
                    ui.button_variant(
                        "delete-template",
                        "Delete",
                        noryx_ui::ButtonVariant::Danger,
                        noryx_ui::ControlSize::Default,
                        true,
                    )
                    .debug_selector(|| "delete-template".into())
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.design_change(cx, |b| {
                            anyhow::ensure!(i < b.templates.len(), "Template no longer available.");
                            b.templates.remove(i);
                            Ok(())
                        });
                    })),
                );
            }
        }
        body.when_some(s.error.clone(), |v, e| {
            v.child(ui.label(e, ACCENT_TEXT, FONT_BODY))
        })
        .child(footer)
    }
}
