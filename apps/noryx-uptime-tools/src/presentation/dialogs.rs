//! Bind operation/folder state to the existing shared Dialog and app-owned blur layer.
use super::*;
use noryx_ui::catalog::{Root, controls::WindowExt};
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Key {
    Activity(u64),
    Folder,
}
struct Body {
    manager: WeakEntity<Manager>,
    key: Key,
}
impl Render for Body {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.manager
            .update(cx, |this, cx| match self.key {
                Key::Activity(_) => this
                    .activity_body(window.viewport_size(), cx)
                    .into_any_element(),
                Key::Folder => this
                    .folder_body(cx)
                    .map(IntoElement::into_any_element)
                    .unwrap_or_else(|| div().into_any_element()),
            })
            .unwrap_or_else(|_| div().into_any_element())
    }
}
impl Manager {
    fn requested_dialog(&self) -> Option<Key> {
        if self.folder_picker.is_some() {
            Some(Key::Folder)
        } else {
            self.operation.map(|_| Key::Activity(self.activity_id))
        }
    }
    pub(super) fn sync_dialogs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Unit-level view fixtures may deliberately omit the native root; full integration tests use Root.
        if window.root::<Root>().flatten().is_none() {
            return;
        }
        let requested = self.requested_dialog();
        if requested == self.dialog_key {
            return;
        }
        let previous = self.dialog_key.take();
        self.dialog_key = requested;
        let manager = cx.entity().downgrade();
        window.defer(cx, move |window, cx| {
            if previous.is_some() && window.has_active_dialog(cx) {
                window.close_dialog(cx);
            }
            let Some(key) = requested else {
                return;
            };
            let Ok((valid, immediate, title)) = manager.read_with(cx, |this, _| {
                (
                    this.requested_dialog() == Some(key),
                    matches!(
                        this.operation,
                        Some(
                            loading::Operation::RackInspect
                                | loading::Operation::RackReview
                                | loading::Operation::RackSave
                        )
                    ),
                    match key {
                        Key::Activity(_) => this
                            .operation
                            .map(|op| op.title())
                            .unwrap_or("Working")
                            .to_owned(),
                        Key::Folder
                            if this.folder_picker.as_ref().is_some_and(|p| p.references) =>
                        {
                            "Choose Vanilla reference models".to_owned()
                        }
                        Key::Folder => {
                            if this
                                .folder_picker
                                .as_ref()
                                .is_some_and(|picker| picker.game)
                            {
                                "Choose Uptime installation".to_owned()
                            } else {
                                "Choose mod location".to_owned()
                            }
                        }
                    },
                )
            }) else {
                return;
            };
            if !valid {
                return;
            }
            let body = cx.new(|cx| {
                if let Some(owner) = manager.upgrade() {
                    cx.observe(&owner, |_, _, cx| cx.notify()).detach();
                }
                Body {
                    manager: manager.clone(),
                    key,
                }
            });
            let allowed = manager.clone();
            let close = manager.clone();
            let build = move |dialog: noryx_ui::catalog::controls::dialog::Dialog,
                              window: &mut Window,
                              cx: &mut App| {
                let width =
                    (window.viewport_size().width * 0.94).min(px(if matches!(key, Key::Folder) {
                        760.
                    } else {
                        1360.
                    }));
                dialog
                    .title(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .when(matches!(key, Key::Activity(_)), |row| {
                                row.child(noryx_ui::Theme::get(cx).spinner())
                            })
                            .child(title.clone()),
                    )
                    .width(width)
                    .margin_top(px(72.))
                    .p_4()
                    .bg(noryx_ui::Theme::get(cx).rgb(SIDEBAR))
                    .content_scrollable(matches!(key, Key::Folder))
                    .close_button(!matches!(key, Key::Activity(_)))
                    .keyboard(!matches!(key, Key::Activity(_)))
                    .overlay_closable(false)
                    .on_close({
                        let close = close.clone();
                        move |_, _, cx| {
                            let _ = close.update(cx, |this, cx| {
                                if matches!(key, Key::Folder) {
                                    this.folder_picker = None;
                                    cx.notify();
                                }
                            });
                        }
                    })
                    .child(body.clone())
            };
            // A placement may start another runner immediately. Show its blocking
            // progress before any asynchronous backdrop work can delay the dialog.
            if immediate {
                window.open_dialog(cx, build);
            } else {
                noryx_ui::catalog::dialog::open_if(
                    window,
                    cx,
                    move |_, cx| {
                        allowed
                            .read_with(cx, |this, _| this.requested_dialog() == Some(key))
                            .unwrap_or(false)
                    },
                    build,
                );
            }
        });
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod regression {
    use crate::presentation::{Manager, loading, theme};
    use gpui::{AppContext, IntoElement, TestAppContext, WindowAppearance, point, px, size};
    #[cfg(target_os = "linux")]
    #[gpui::test]
    fn shared_root_opens_and_closes_the_operation_dialog_without_losing_the_header(
        cx: &mut TestAppContext,
    ) {
        check_activity(cx, loading::Operation::Save);
    }
    #[gpui::test]
    fn rack_review_modal(cx: &mut TestAppContext) {
        check_activity(cx, loading::Operation::RackReview);
    }
    fn check_activity(cx: &mut TestAppContext, operation: loading::Operation) {
        let executor = cx.executor();
        executor.allow_parking();
        let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let target = slot.clone();
        let (_root, cx) = cx.add_window_view(|window, cx| {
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
            if matches!(operation, loading::Operation::RackReview) {
                this.page = crate::presentation::Page::Rack;
            }
            let progress = this.begin_activity(operation, cx);
            progress.try_send("Test progress".into()).unwrap();
            cx.notify();
        });
        for _ in 0..3 {
            cx.draw(point(px(0.), px(0.)), size(px(1600.), px(900.)), |_, _| {
                manager.clone().into_any_element()
            });
            executor.run_until_parked();
        }
        cx.update(|window, cx| {
            use noryx_ui::catalog::controls::WindowExt;
            assert!(window.has_active_dialog(cx));
        });
        assert!(manager.read_with(cx, |v, _| v.activity.detail == "Test progress"));
        let body = cx
            .debug_bounds("loading-overlay")
            .expect("The actual shared operation dialog body");
        assert!(body.top() >= px(64.) && body.bottom() < px(900.));
        assert!(
            !manager.read_with(cx, |this, _| this.scrolls
                [crate::presentation::scrollbars::Area::Tasks as usize]
                .has_vertical_overflow()),
            "Six real steps fit without an early task scrollbar"
        );
        manager.update(cx, |this, cx| {
            this.operation = None;
            cx.notify();
        });
        for _ in 0..2 {
            cx.draw(point(px(0.), px(0.)), size(px(1600.), px(900.)), |_, _| {
                manager.clone().into_any_element()
            });
            executor.run_until_parked();
        }
        cx.update(|window, cx| {
            use noryx_ui::catalog::controls::WindowExt;
            assert!(!window.has_active_dialog(cx));
        });
    }
}
