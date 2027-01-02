//! Review the staged values before starting the existing asynchronous validation.
use super::*;
use noryx_ui::icons::IconName;

impl Manager {
    pub(super) fn request_review(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::ModManager
            || self.is_busy()
            || !self.editor_ready()
            || self.dialog_key.is_some()
            || self.folder_picker.is_some()
        {
            return;
        }
        self.sources_open = false;
        self.select.dismiss = true;
        self.review_open = true;
        cx.notify();
    }

    fn review_scripts(&self) -> BTreeSet<String> {
        if !self
            .installed
            .iter()
            .any(|p| self.additions.contains(&p.manifest.id) && p.manifest.uses_lua())
        {
            return BTreeSet::new();
        }
        let mut scripts: BTreeSet<_> = self
            .installed
            .iter()
            .filter(|p| self.additions.contains(&p.manifest.id) && p.manifest.uses_lua())
            .map(|p| format!("{} v{}", p.manifest.id, p.manifest.version))
            .collect();
        if let Some(save) = &self.loaded {
            scripts.extend(
                save.active
                    .iter()
                    .filter(|p| p.kinds.iter().any(|k| k == "script"))
                    .map(|p| format!("{} v{}", p.id, p.version)),
            );
        }
        scripts
    }

    fn review_lines(&self) -> Vec<String> {
        let mut lines = self.editor_change_labels();
        for id in &self.additions {
            let version = self
                .installed
                .iter()
                .find(|pack| pack.manifest.id == *id)
                .map(|pack| format!(" v{}", pack.manifest.version))
                .unwrap_or_default();
            lines.push(format!("Add · {id}{version}"));
        }
        for id in &self.removals {
            let version = self
                .loaded
                .as_ref()
                .and_then(|save| save.active.iter().find(|pack| pack.id == *id))
                .map(|pack| format!(" v{}", pack.version))
                .unwrap_or_default();
            lines.push(format!("Remove · {id}{version}"));
        }
        lines
    }

    pub(super) fn review_body(&self, height: Pixels, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let original = self
            .selected_save
            .as_deref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let draft = self.editor_draft();
        let valid = draft.is_ok() && !self.is_busy();
        let target = draft
            .map(|(title, _)| title)
            .unwrap_or_else(|error| error.to_string());
        let scripts = self.review_scripts();
        let mut lines = self.review_lines();
        let count = lines.len();
        let (button, hint) = if scripts.is_empty() {
            (
                "Confirm review",
                "Review checks these changes. Saving later creates a new copy and backs up the unchanged original.",
            )
        } else {
            lines.extend(scripts.iter().map(|s| format!("Run Lua · {s}")));
            (
                "Allow Lua & review",
                "Uptime will run all listed scripts on a private copy. Only allow trusted mods. New scripts initialize in game. Modded runs lose achievements.",
            )
        };
        let mut summary = div()
            .id("review-staged-values")
            .flex()
            .flex_col()
            .gap_1()
            .max_h((height - px(390.)).clamp(px(84.), px(420.)))
            .overflow_y_scroll();
        for line in &lines {
            summary = summary.child(
                div()
                    .flex_none()
                    .rounded(px(4.))
                    .px_3()
                    .py_2()
                    .bg(ui.rgb(SURFACE))
                    .child(ui.label(line.clone(), TEXT, 14.)),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_3()
            .debug_selector(|| "snapshot-review-summary".into())
            .child(
                div()
                    .rounded(px(6.))
                    .bg(ui.rgb(ACCENT_BG))
                    .p_3()
                    .child(
                        ui.label("Combined snapshot plan", ACCENT_TEXT, 14.)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(ui.label(hint, TEXT, 13.).mt_1()),
            )
            .child(ui.meta(format!("Original · {original}")))
            .child(ui.label(format!("New snapshot · {target}"), TEXT, 14.))
            .child(ui.meta(format!("Staged changes · {}", count)))
            .child(summary)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        ui.button("cancel-snapshot-review", "Cancel", false, true)
                            .debug_selector(|| "cancel-snapshot-review".into())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.review_open = false;
                                cx.notify();
                            })),
                    )
                    .child(
                        ui.icon_button(
                            "confirm-snapshot-review",
                            IconName::CheckList,
                            button,
                            true,
                            valid,
                        )
                        .debug_selector(|| "confirm-snapshot-review".into())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.review_open
                                && this.page == Page::ModManager
                                && scripts == this.review_scripts()
                            {
                                this.review_open = false;
                                this.preview(scripts.clone(), cx);
                                cx.notify();
                            }
                        })),
                    ),
            )
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    use super::{Manager, Page, save, theme};
    use gpui::{
        AppContext, IntoElement, Modifiers, TestAppContext, VisualTestContext, WindowAppearance,
        point, px, size,
    };
    #[gpui::test]
    fn staged_snapshot_review_cancels_without_validation_or_writes(cx: &mut TestAppContext) {
        use noryx_ui::catalog::{Root, controls::WindowExt};
        let executor = cx.executor();
        executor.allow_parking();
        let mut handle = None;
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let manager = cx.new(|cx| {
                let mut v = Manager::with_preferences(
                    window,
                    cx,
                    WindowAppearance::Dark,
                    theme::Preferences::default(),
                );
                v.applied_caption = Some(v.preferences.appearance.dark(window.appearance()));
                v.page = Page::ModManager;
                v.selected_save = Some("synthetic.save".into());
                v.loaded = Some(save::decode(crate::editor::tests::fixture(b"CSIMD")).unwrap());
                v.sync_editor(cx);
                v.additions.insert("test.package".into());
                v
            });
            handle = Some(manager.clone());
            Root::new(manager, window, cx)
        });
        let manager = handle.unwrap();
        for (width, height) in [(1366., 768.), (1920., 1080.), (2560., 1440.)] {
            let size = size(px(width), px(height));
            cx.simulate_resize(size);
            let draw = |cx: &mut VisualTestContext| {
                for _ in 0..3 {
                    cx.draw(point(px(0.), px(0.)), size, |_, _| {
                        manager.clone().into_any_element()
                    });
                    executor.run_until_parked();
                }
            };
            draw(cx);
            let review = cx.debug_bounds("review-changes").unwrap();
            cx.simulate_click(review.center(), Modifiers::default());
            draw(cx);
            cx.update(|window, cx| assert!(window.has_active_dialog(cx)));
            let confirm = cx.debug_bounds("confirm-snapshot-review").unwrap();
            assert!(confirm.top() >= px(64.) && confirm.bottom() <= px(height));
            let cancel = cx.debug_bounds("cancel-snapshot-review").unwrap();
            cx.simulate_click(cancel.center(), Modifiers::default());
            draw(cx);
            cx.update(|window, cx| assert!(!window.has_active_dialog(cx)));
            manager.read_with(cx, |v, _| {
                assert_eq!(v.review_lines(), ["Add · test.package"]);
                assert!(v.operation.is_none() && v.plan.is_none() && !v.review_open);
            });
        }
    }
}
