use super::*;

impl Manager {
    pub(super) fn update_page(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let Some(review) = self.updater.review.as_ref() else {
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap_2()
                .child(ui.page_title(
                    "Updates",
                    format!("Installed version · {}", env!("CARGO_PKG_VERSION")),
                ))
                .child(
                    ui.island()
                        .flex_1()
                        .p_5()
                        .child(ui.label(self.updater.status.clone(), TEXT, FONT_TITLE))
                        .child(
                            ui.button(
                                "updates-check-again",
                                if self.updater.checking {
                                    "Checking…"
                                } else {
                                    "Check for updates"
                                },
                                true,
                                !self.updater.checking && !self.is_busy(),
                            )
                            .mt_5()
                            .on_click(cx.listener(|this, _, _, cx| this.check_updates(cx))),
                        )
                        .child(
                            ui.button(
                                "updates-manual-download",
                                "Open downloads",
                                false,
                                !self.is_busy(),
                            )
                            .mt_2()
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.open_url(
                                    "https://github.com/mKpwnz/noryx-uptime-tools/releases/latest",
                                )
                            })),
                        )
                        .children(self.update_failure(cx)),
                );
        };
        let notes = if review.document.is_empty() {
            div().child(ui.meta("No release notes were provided for this update."))
        } else {
            review.document.render(ui.0)
        };
        let header = ui
            .page_title(
                "Update Uptime Tools",
                "All available changes since your installed version.",
            )
            .child(ui.badge(format!("Current · v{}", env!("CARGO_PKG_VERSION")), false))
            .child(ui.label("→", MUTED, 16.))
            .child(ui.badge(format!("Target · v{}", review.release.version), true))
            .child(
                ui.button("back-from-update", "Back", false, !self.is_busy())
                    .on_click(cx.listener(|this, _, _, cx| this.cancel_update(cx))),
            );
        let body = self.scroller(
            scrollbars::Area::ReleaseNotes,
            div()
                .id("release-notes-scroll")
                .overflow_y_scroll()
                .p_5()
                .child(div().w_full().max_w(px(1040.)).min_w_0().child(notes)),
            cx,
        );
        let explanation = if crate::update::test_mode::active() {
            "Local test: only this temporary app copy will be replaced."
        } else {
            "The verified update will be installed and the app will restart. Your savegames stay unchanged."
        };
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .debug_selector(|| "tools-update-page".into())
            .child(header)
            .children(self.update_failure(cx))
            .child(
                ui.island()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(body),
            )
            .child(
                ui.island()
                    .p_4()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(div().flex_1().min_w_0().child(ui.meta(explanation)).when(
                        self.updater.status.starts_with("Update failed:"),
                        |text| {
                            text.child(ui.label(
                                self.updater.status.clone(),
                                noryx_ui::Tone::Removal.colors().1,
                                FONT_META,
                            ))
                        },
                    ))
                    .child(
                        ui.button(
                            "open-update-releases",
                            "View all releases",
                            false,
                            !self.is_busy(),
                        )
                        .on_click(cx.listener(|_, _, _, cx| {
                            cx.open_url("https://github.com/mKpwnz/noryx-uptime-tools/releases")
                        })),
                    )
                    .child(
                        ui.button(
                            "confirm-app-update",
                            "Update and restart",
                            true,
                            !self.is_busy(),
                        )
                        .debug_selector(|| "tools-update-confirm".into())
                        .on_click(cx.listener(|this, _, _, cx| this.confirm_update(cx))),
                    ),
            )
    }
}
