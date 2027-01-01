//! Compact global status; installation detection never claims the game is running.
use super::*;
use noryx_ui::StatusTone;
fn connection(discovering: bool, found: bool, error: bool) -> (StatusTone, &'static str) {
    if discovering {
        (StatusTone::Blue, "Finding Uptime…")
    } else if !found {
        (StatusTone::Red, "Uptime not found")
    } else if error {
        (StatusTone::Yellow, "Uptime found · Attention needed")
    } else {
        (StatusTone::Green, "Uptime found")
    }
}
impl Manager {
    pub(super) fn status_bar(&self, window: &Window, cx: &Context<Self>) -> Div {
        let (tone, connection) = connection(
            matches!(self.operation, Some(loading::Operation::Discover)),
            self.discovery.game.is_some(),
            self.error,
        );
        let status = if self.error {
            self.status.clone()
        } else if self.operation.is_some() {
            self.activity.detail.clone()
        } else {
            "Ready".into()
        };
        let ui = self.ui;
        let width = f32::from(window.viewport_size().width);
        let compact = width < 1180.;
        let color = match tone {
            StatusTone::Red => 0xe95764,
            StatusTone::Green => 0x2ccc88,
            StatusTone::Yellow => 0xe2b747,
            StatusTone::Blue => ACCENT,
        };
        let activity_width = (width - if compact { 715. } else { 930. }).clamp(96., 480.);
        let available = self.updater.available.is_some();
        let version = format!(
            "{}v{}",
            if available {
                "Update available  ·  "
            } else if width >= 1500. {
                "Uptime Tools  "
            } else {
                ""
            },
            env!("CARGO_PKG_VERSION")
        );
        let activity = ui
            .status_text("")
            .max_w(px(activity_width))
            .debug_selector(|| "tools-activity-status".into())
            .child(
                ui.label(
                    status.clone(),
                    if self.error { 0xe95764 } else { MUTED },
                    FONT_SMALL,
                )
                .flex_shrink()
                .line_height(px(16.2))
                .truncate(),
            );
        ui.status_bar()
            .debug_selector(|| "tools-status-bar".into())
            .child(
                ui.status_group()
                    .flex_none()
                    .debug_selector(|| "tools-status-left".into())
                    .child(
                        ui.status_text("")
                            .gap(px(7.))
                            .debug_selector(|| "tools-connection-status".into())
                            .child(div().size(px(7.)).rounded_full().bg(rgb(color)))
                            .child(ui.label(
                                if compact && self.error && self.discovery.game.is_some() {
                                    "Uptime found"
                                } else {
                                    connection
                                },
                                TEXT,
                                FONT_SMALL,
                            )),
                    ),
            )
            .child(
                ui.status_group()
                    .flex_1()
                    .min_w_0()
                    .debug_selector(|| "tools-status-right".into())
                    .child(noryx_ui::tooltip::text("activity-detail", status, activity))
                    .child(
                        div()
                            .flex_1()
                            .debug_selector(|| "tools-status-right-space".into()),
                    )
                    .when_some(
                        self.loaded.as_ref().filter(|_| {
                            self.page == Page::ModManager && self.selected_save.is_some()
                        }),
                        |bar, saved| {
                            let hash = saved.source_hash.clone();
                            let short = hash
                                .strip_prefix("sha256:")
                                .unwrap_or(&hash)
                                .chars()
                                .take(12)
                                .collect::<String>();
                            let badge = noryx_ui::motion::background(
                                self.ui
                                    .status_text(format!("Snapshot {short}"))
                                    .id("copy-snapshot-hash")
                                    .flex_none()
                                    .cursor_pointer()
                                    .debug_selector(|| "snapshot-hash-badge".into()),
                                self.ui.rgb(SIDEBAR),
                                self.ui.rgb(HOVER),
                                0.,
                            )
                            .on_click(cx.listener(
                                move |_, _, window, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(hash.clone()));
                                    use noryx_ui::catalog::controls::WindowExt;
                                    window.push_notification(
                                        noryx_ui::catalog::notifications::Notification::success(
                                            "Snapshot SHA-256 copied",
                                        ),
                                        cx,
                                    );
                                },
                            ));
                            bar.child(noryx_ui::tooltip::text(
                                "snapshot-hash-tooltip",
                                format!(
                                    "Snapshot {} · Click to copy full SHA-256",
                                    saved.source_hash
                                ),
                                badge,
                            ))
                        },
                    )
                    .when(!compact, |bar| {
                        bar.child(
                            ui.status_text(self.page.navigation().1)
                                .flex_none()
                                .debug_selector(|| "tools-context-status".into()),
                        )
                    })
                    .when(crate::build_info::DEV_BUILD, |bar| {
                        bar.child(ui.label("DEV BUILD", 0xffbe61, FONT_SMALL).flex_none())
                    })
                    .when(crate::update::test_mode::active(), |bar| {
                        bar.child(ui.label("LOCAL TEST", 0xffbe61, FONT_SMALL).flex_none())
                    })
                    .child(if self.planner.owner.is_some() {
                        ui.status_text(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .into_any_element()
                    } else {
                        noryx_ui::motion::background(
                            ui.status_text(version)
                                .id("footer-updates")
                                .px(px(6.))
                                .font_weight(FontWeight(490.))
                                .rounded(px(4.))
                                .flex_none()
                                .gap_1()
                                .cursor_pointer()
                                .debug_selector(|| "menu-updates".into())
                                .child(
                                    svg()
                                        .path(noryx_ui::icons::IconName::Download01.path())
                                        .size(px(15.))
                                        .text_color(ui.color(if available {
                                            ACCENT_TEXT
                                        } else {
                                            MUTED
                                        })),
                                ),
                            ui.rgb(SIDEBAR),
                            ui.rgb(HOVER),
                            0.,
                        )
                        .on_click(
                            cx.listener(|v, _, window, cx| v.navigate(Page::Updates, window, cx)),
                        )
                        .into_any_element()
                    }),
            )
    }
}
#[cfg(test)]
mod tests {
    use super::{StatusTone, connection};
    #[test]
    fn installation_status_prioritizes_detection_missing_installation_and_attention() {
        assert_eq!(connection(true, false, false).0, StatusTone::Blue);
        assert_eq!(connection(false, false, false).0, StatusTone::Red);
        assert_eq!(connection(false, true, true).0, StatusTone::Yellow);
        assert_eq!(connection(false, true, false).0, StatusTone::Green);
        assert_eq!(connection(false, true, false).1, "Uptime found");
        assert_eq!(connection(true, false, false).1, "Finding Uptime…");
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod regression {
    use crate::{
        presentation::{Manager, theme},
        save,
    };
    use gpui::{
        AppContext, IntoElement, Modifiers, TestAppContext, WindowAppearance, point, px, size,
    };
    #[gpui::test]
    fn selected_snapshot_hash_copies_exact_source_and_disappears_on_deselection(
        cx: &mut TestAppContext,
    ) {
        let executor = cx.executor();
        executor.allow_parking();
        let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let target = slot.clone();
        let (root, cx) = cx.add_window_view(|window, cx| {
            let manager = cx.new(|cx| {
                let mut manager = Manager::with_preferences(
                    window,
                    cx,
                    WindowAppearance::Dark,
                    theme::Preferences::default(),
                );
                manager.applied_caption =
                    Some(manager.preferences.appearance.dark(window.appearance()));
                manager
            });
            *target.borrow_mut() = Some(manager.clone());
            noryx_ui::catalog::Root::new(manager, window, cx)
        });
        let manager = slot.borrow_mut().take().unwrap();
        manager.update(cx, |this, cx| {
            this.selected_save = Some("synthetic.save".into());
            this.loaded = Some(save::decode(crate::editor::tests::fixture(b"CSIMD")).unwrap());
            this.sync_editor(cx);
        });
        let expected =
            manager.read_with(cx, |this, _| save::hash(&this.loaded.as_ref().unwrap().raw));
        for _ in 0..3 {
            cx.draw(point(px(0.), px(0.)), size(px(1600.), px(900.)), |_, _| {
                root.clone().into_any_element()
            });
            executor.run_until_parked();
        }
        let badge = cx.debug_bounds("snapshot-hash-badge").unwrap();
        assert_eq!(badge.size.height, px(24.));
        cx.simulate_click(badge.center(), Modifiers::default());
        let copied = cx.update(|_, cx| cx.read_from_clipboard().unwrap().text().unwrap());
        assert_eq!(copied, expected);
        // The confirmation toast also starts with "Snapshot". Match the actual hash.
        let badge_text = format!(
            "Snapshot {}",
            expected
                .trim_start_matches("sha256:")
                .chars()
                .take(12)
                .collect::<String>()
        );
        for (page, visible) in [
            (crate::presentation::Page::Settings, false),
            (crate::presentation::Page::Sandbox, false),
            (crate::presentation::Page::Updates, false),
            (crate::presentation::Page::ModManager, true),
        ] {
            manager.update(cx, |this, cx| {
                this.open_page(page);
                cx.notify();
            });
            cx.update(|_, cx| noryx_ui::text::TextAudit::enable(cx));
            cx.draw(point(px(0.), px(0.)), size(px(1600.), px(900.)), |_, _| {
                root.clone().into_any_element()
            });
            let labels = cx.update(|_, cx| noryx_ui::text::TextAudit::take(cx));
            assert_eq!(labels.iter().any(|label| label.text == badge_text), visible);
            assert!(manager.read_with(cx, |this, _| this.loaded.is_some()
                && this.selected_save.is_some()));
        }
        manager.update(cx, |this, cx| this.leave_savegame(cx));
        assert!(manager.read_with(cx, |this, _| this.loaded.is_none()
            && this.selected_save.is_none()));
        // draw() retains historical debug-selector bounds. Inspect a fresh label audit
        // to prove removal instead of treating old bounds as a still-visible badge.
        cx.update(|_, cx| noryx_ui::text::TextAudit::enable(cx));
        cx.draw(point(px(0.), px(0.)), size(px(1600.), px(900.)), |_, _| {
            root.clone().into_any_element()
        });
        let labels = cx.update(|_, cx| noryx_ui::text::TextAudit::take(cx));
        assert!(labels.iter().any(|label| label.text == "Ready"));
        assert!(!labels.iter().any(|label| label.text == badge_text));
    }
}
