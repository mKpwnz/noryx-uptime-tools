use super::*;

impl Manager {
    pub(super) fn rack_loading(&self) -> Div {
        let ui = self.ui;
        let (detail, progress) = self
            .planner
            .preview_progress()
            .unwrap_or_else(|| self.explorer.index_progress());
        let (detail, progress) = if self.operation.is_some() {
            ("Finding Uptime and local sources…".to_string(), 0.05)
        } else {
            (detail, progress)
        };
        ui.island()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(424.))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .debug_selector(|| "front-progress".into())
                    .child(ui.workspace_title(
                        noryx_ui::icons::IconName::Server,
                        if self.page == Page::ModManager {
                            "Savegame editor"
                        } else {
                            "Rack Studio"
                        },
                        "Preparing local hardware",
                    ))
                    .child(
                        div()
                            .h(px(4.))
                            .rounded_full()
                            .overflow_hidden()
                            .bg(ui.rgb(BORDER))
                            .child(div().h_full().w(relative(progress)).bg(ui.rgb(ACCENT))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(ui.meta(detail))
                            .child(ui.label(
                                format!("{:.0}%", progress * 100.),
                                ACCENT_TEXT,
                                FONT_META,
                            )),
                    ),
            )
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    use crate::presentation::{
        Page,
        editor_regression::{draw, fixture},
    };
    #[gpui::test]
    fn home_does_not_wait_for_fronts(cx: &mut gpui::TestAppContext) {
        let (view, cx) = fixture(cx);
        view.update(cx, |v, cx| {
            v.page = Page::Home;
            cx.notify();
        });
        draw(&view, cx);
        assert!(cx.debug_bounds("front-progress").is_none());
        view.update(cx, |v, cx| {
            v.page = Page::ModManager;
            v.planner.editor_loading = true;
            cx.notify();
        });
        draw(&view, cx);
        assert!(cx.debug_bounds("front-progress").is_some());
        view.update(cx, |v, cx| {
            v.page = Page::Rack;
            cx.notify();
        });
        draw(&view, cx);
        assert!(cx.debug_bounds("front-progress").is_some());
        assert!(cx.debug_bounds("tools-window-controls").is_some());
    }
}
