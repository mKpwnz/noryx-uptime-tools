//! Shared visual primitives used by live pages and the component catalog.
use super::*;

impl Ui {
    /// Compact metrics shared by hardware previews and snapshot details.
    pub(super) fn stat_panels(
        &self,
        values: impl IntoIterator<Item = (&'static str, String)>,
    ) -> Div {
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .children(values.into_iter().map(|(name, value)| {
                div()
                    .flex_1()
                    .min_w(px(108.))
                    .p_2()
                    .bg(self.rgb(SURFACE))
                    .rounded(px(4.))
                    .child(self.meta(name))
                    .child(
                        self.label(value, TEXT, FONT_BODY)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
            }))
    }

    pub(super) fn snapshot_badge(
        &self,
        kind: &str,
        modded: Option<bool>,
        pending: bool,
    ) -> noryx_ui::Badge {
        self.badge(
            crate::library::snapshot_status(kind, modded, pending),
            modded == Some(true),
        )
        .text_size(px(noryx_ui::FONT_SMALL))
        .flex_shrink_0()
    }
}

impl Manager {
    pub(super) fn window_controls(&self, maximized: bool, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let mut controls = div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap(px(4.))
            .px(px(8.))
            .pt(px(8.));
        for (id, icon, area) in [
            (
                "window-minimize",
                "minimize.svg",
                crate::native_window::Action::Minimize,
            ),
            (
                "window-maximize",
                if maximized {
                    "restore.svg"
                } else {
                    "maximize.svg"
                },
                crate::native_window::Action::ToggleMaximize,
            ),
            (
                "window-close",
                "close.svg",
                crate::native_window::Action::Close,
            ),
        ] {
            let close = area == crate::native_window::Action::Close;
            let label = match area {
                crate::native_window::Action::Minimize => "Minimize",
                crate::native_window::Action::ToggleMaximize => {
                    if maximized {
                        "Restore"
                    } else {
                        "Maximize"
                    }
                }
                crate::native_window::Action::Close => "Close",
            };
            controls = controls.child(noryx_ui::tooltip::text(
                SharedString::from(format!("{id}-tip")),
                label,
                ui.caption_button(id, icon, close).on_click(cx.listener(
                    move |this, _, window, cx| {
                        this.header.release();
                        cx.stop_propagation();
                        if close && !this.allow_rack_close(cx) {
                            return;
                        }
                        if let Err(error) = crate::native_window::request_action(window, area) {
                            this.fail(error);
                            cx.notify();
                        }
                    },
                )),
            ));
        }
        controls
    }
}
