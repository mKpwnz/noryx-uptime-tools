//! Templates use a private, relative layout. Only a normalized group is
//! committed to the library. Never persist the editor's working canvas.
use super::*;

pub(in crate::presentation::planner) struct TemplateEdit {
    pub(super) library: Book,
    index: Option<usize>,
}

fn check_name(book: &Book, index: Option<usize>, name: &str) -> Result<()> {
    anyhow::ensure!(
        data::valid_name(name)
            && !book
                .templates
                .iter()
                .enumerate()
                .any(|(i, t)| Some(i) != index && t.name.eq_ignore_ascii_case(name)),
        "Enter a unique template name (1–64 characters)."
    );
    Ok(())
}

impl TemplateEdit {
    pub(in crate::presentation::planner) fn save(
        &mut self,
        layout: &Design,
        path: &std::path::Path,
    ) -> Result<()> {
        let latest = Book::load(path)?;
        anyhow::ensure!(
            latest.templates == self.library.templates,
            "The template library changed in another window. Your draft is still open."
        );
        check_name(&latest, self.index, &layout.name)?;
        let mut next = latest.clone();
        let mut template = layout.clone();
        let first = template
            .devices
            .iter()
            .map(|p| p.start)
            .min()
            .ok_or_else(|| {
                anyhow::anyhow!("Add at least one device before saving the template.")
            })?;
        for p in &mut template.devices {
            p.start -= first - 1;
            p.link = 0;
        }
        let index = self.index.unwrap_or(next.templates.len());
        if let Some(i) = self.index {
            next.templates[i] = template;
        } else {
            next.templates.push(template);
        }
        next.store(path, &latest)?;
        self.library = next;
        self.index = Some(index);
        Ok(())
    }
}

impl Manager {
    pub(super) fn name_template(
        &mut self,
        index: Option<usize>,
        name: String,
        cx: &mut Context<Self>,
    ) {
        if let Err(e) = check_name(&self.planner.book, index, &name) {
            self.planner.error = Some(e.to_string());
            cx.notify();
            return;
        }
        if let Some(i) = index {
            self.design_change(cx, |b| {
                b.templates[i].name = name;
                Ok(())
            });
        } else {
            let mut layout = Design::empty(1);
            layout.name = name;
            self.edit_template(None, layout, cx);
        }
    }

    fn edit_template(&mut self, index: Option<usize>, mut layout: Design, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        if s.stage != Stage::Projects
            || s.original.is_some()
            || s.locked.is_some()
            || s.library_page != LibraryPage::Templates
        {
            return;
        }
        // Keep the first device visible on entry. The 48-slot bound belongs
        // to the library format, independently of any destination rack.
        layout.size = 48;
        layout.project = 0;
        layout.group = None;
        let offset = layout.size - layout.span();
        for p in &mut layout.devices {
            p.start += offset;
        }
        s.reset_pick();
        let library = std::mem::take(&mut s.book);
        s.template_edit = Some(TemplateEdit { library, index });
        *s.book.edit() = layout;
        s.stage = Stage::Designer;
        s.preview = None;
        s.previous = None;
        s.resume = None;
        s.views.setup = None;
        s.spatial.enabled = false;
        s.labels = self.preferences.rack_labels.unwrap_or(true);
        s.labels_3d = self.preferences.labels_3d();
        s.template_catalog = false;
        s.views.open(false, &self.preferences);
        s.scroll[1].scroll_to_start();
        s.scroll[2].scroll_to_start();
        self.start_default_view(cx);
    }

    pub(super) fn templates_page(&self, cx: &Context<Self>) -> Div {
        let s = &self.planner;
        let ui = self.ui;
        let heading = self
            .project_header("templates-heading")
            .child(self.pm_icon(IconName::Boxes))
            .child(ui.label("Templates", TEXT, FONT_HEADING))
            .child(ui.badge(s.book.templates.len().to_string(), false))
            .child(div().flex_1())
            .child(
                ui.button("new-template", "+ New template", true, s.locked.is_none())
                    .debug_selector(|| "new-template".into())
                    .on_click(
                        cx.listener(|v, _, w, cx| v.begin_create(Create::Template(None), w, cx)),
                    ),
            );
        let mut list = div().id("template-list").overflow_y_scroll().size_full();
        if s.book.templates.is_empty() {
            list = list.child(ui.label(
                "Create your first template to reuse a group of devices in any project.",
                TEXT,
                FONT_BODY,
            ));
        }
        for (i, t) in s.book.templates.iter().enumerate() {
            let row = div()
                .id(("template", i))
                .debug_selector(move || format!("library-template-{i}"))
                .max_h(px(188.))
                .overflow_hidden()
                .flex()
                .items_center()
                .p_3()
                .gap_2()
                .rounded_md()
                .mb_2()
                .bg(ui.rgb(SURFACE))
                .child(s.template_details(t, i, ui, None))
                .child(
                    ui.button("export", "Export…", false, true)
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.portable(
                                Some(files::Document::device(&v.planner.book.templates[i], true)),
                                cx,
                            )
                        })),
                )
                .child(
                    ui.button("edit", "Edit", true, true)
                        .debug_selector(move || format!("edit-template-{i}"))
                        .on_click(cx.listener(move |v, _, _, cx| {
                            let layout = v.planner.book.templates[i].clone();
                            v.edit_template(Some(i), layout, cx);
                        })),
                )
                .child(
                    ui.button("rename", "Rename", false, true)
                        .debug_selector(move || format!("rename-template-{i}"))
                        .on_click(cx.listener(move |v, _, w, cx| {
                            v.begin_create(Create::Template(Some(i)), w, cx)
                        })),
                )
                .child(
                    ui.button("remove", "Delete…", false, true)
                        .debug_selector(move || format!("remove-template-{i}"))
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.planner.library_dialog = Some(LibraryDialog::RemoveTemplate(i));
                            cx.notify();
                        })),
                );
            list = list.child(row);
        }
        div().flex().flex_col().flex_1().gap_2().min_h_0().min_w_0()
            .debug_selector(||"templates-page".into()).child(heading)
            .child(ui.island().flex().flex_col().min_h_0().flex_1().p_3().gap_3()
                .child(ui.meta("Shared across all projects. Editing a template leaves existing racks unchanged."))
                .child(s.scroll[5].view(ui.0,scrollbars::Area::Components,list)))
    }
}

#[cfg(test)]
mod tests {
    use super::{Book, Design, Item, Result, TemplateEdit};
    #[test]
    fn rack_template_commits_preserve_parallel_design_edits_and_reject_stale_templates()
    -> Result<()> {
        let dir = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
        let path = dir.path().join("parallel.json");
        let base = Book::default();
        let mut editor = TemplateEdit {
            library: base.clone(),
            index: None,
        };
        let mut parallel = base.clone();
        parallel.edit().name = "Other window".into();
        parallel.store(&path, &base)?;
        let mut layout = Design::empty(1);
        layout.size = 48;
        layout.name = "Shared".into();
        assert!(editor.save(&layout, &path).is_err());
        let part = Item {
            source: "Vanilla".into(),
            workshop: None,
            version: String::new(),
            id: "fixture".into(),
            name: "Unit".into(),
            kind: "Server".into(),
            height: 2,
            cassettes: 0,
        };
        layout.place(47, part, None)?;
        editor.save(&layout, &path)?;
        let saved = Book::load(&path)?;
        assert_eq!(saved.plans, parallel.plans);
        assert_eq!(saved.templates[0].span(), 2);
        let mut renamed = saved.clone();
        renamed.templates[0].name = "Edited elsewhere".into();
        renamed.store(&path, &saved)?;
        assert!(editor.save(&layout, &path).is_err());
        assert!(Book::load(&path)? == renamed);
        Ok(())
    }
}
