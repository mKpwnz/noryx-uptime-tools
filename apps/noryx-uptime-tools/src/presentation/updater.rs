use super::*;

pub(super) struct Updater {
    pub available: Option<crate::update::Release>,
    pub status: String,
    pub checking: bool,
    pub last_error: Option<String>,
    pub review: Option<Review>,
    return_page: Page,
}
pub(super) struct Review {
    pub release: crate::update::Release,
    pub document: noryx_ui::markdown::Document,
}
impl Default for Updater {
    fn default() -> Self {
        Self {
            available: None,
            status: "Checking for updates…".into(),
            checking: false,
            last_error: None,
            review: None,
            return_page: Page::ModManager,
        }
    }
}

impl Manager {
    pub(super) fn schedule_updates(&mut self, cx: &mut Context<Self>) {
        self.check_updates(cx);
        cx.spawn(async move |this, cx| {
            for _ in 0..96 {
                gpui::Timer::after(std::time::Duration::from_secs(1800)).await;
                if this
                    .update(cx, |this, cx| {
                        if !this.is_busy() {
                            this.check_updates(cx);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }
    pub(super) fn check_updates(&mut self, cx: &mut Context<Self>) {
        if self.updater.checking {
            return;
        }
        self.updater.checking = true;
        let task = cx.background_spawn(async { crate::update::check() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            drop(this.update(cx, |this, cx| {
                this.updater.checking = false;
                match result {
                    Ok(release) => {
                        this.updater.status = release.as_ref().map_or_else(
                            || {
                                if crate::update::test_mode::active() {
                                    "Local update test completed".into()
                                } else {
                                    "You are up to date".into()
                                }
                            },
                            |r| {
                                if crate::update::test_mode::active() {
                                    "Local update test ready — isolated app copy".into()
                                } else {
                                    format!("Version {} is available", r.version)
                                }
                            },
                        );
                        this.updater.available = release;
                    }
                    Err(error) => {
                        this.updater.status = format!("Update check unavailable: {error}")
                    }
                }
                if this.page == Page::Updates && this.updater.review.is_none() {
                    this.prepare_update_review();
                }
                cx.notify();
            }));
        })
        .detach();
    }
    fn download_update(&mut self, release: crate::update::Release, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        if !self.allow_rack_update(cx) {
            return;
        }
        self.updater.last_error = None;
        let sender = self.begin_activity(loading::Operation::Update, cx);
        let task = cx.background_spawn(async move {
            let report = |message: &str| {
                drop(sender.try_send(message.to_owned()));
            };
            let prepared = crate::update::download(release, &report)?;
            crate::update::install(prepared, &report)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            drop(this.update(cx, |this, cx| {
                this.operation = None;
                match result {
                    Ok(()) => cx.quit(),
                    Err(error) => {
                        this.updater.available = None;
                        this.updater.last_error = Some(format!("{error:#}"));
                        this.updater.status = format!("Update failed: {error:#}");
                        this.fail(error);
                        cx.notify();
                    }
                }
            }));
        })
        .detach();
        cx.notify();
    }
    pub(super) fn request_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        let Some(release) = self.updater.available.clone() else {
            return;
        };
        let document = noryx_ui::markdown::Document::parse(&release.notes);
        self.updater.review = Some(Review { release, document });
        if self.page != Page::Updates {
            self.updater.return_page = self.page;
        }
        self.open_page(Page::Updates);
        self.select.dismiss = true;
        self.scroll_to_start(scrollbars::Area::ReleaseNotes);
        self.focus.focus(window);
        cx.notify();
    }
    pub(super) fn confirm_update(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Updates || self.is_busy() {
            return;
        }
        if let Some(review) = self.updater.review.as_ref() {
            self.download_update(review.release.clone(), cx);
        }
    }
    pub(super) fn cancel_update(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Updates || self.is_busy() {
            return;
        }
        self.open_page(self.updater.return_page);
        cx.notify();
    }
    pub(super) fn header_brand(&self, window: &Window) -> Div {
        let dev = crate::build_info::DEV_BUILD;
        let local = crate::update::test_mode::active();
        let notice = (dev || local).then(|| {
            div()
                .flex()
                .flex_col()
                .items_end()
                .gap_1()
                .children(dev.then(|| {
                    self.ui
                        .badge("DEV BUILD", false)
                        .variant(noryx_ui::BadgeVariant::Warning)
                }))
                .children(local.then(|| self.ui.badge("LOCAL TEST", false)))
                .into_any_element()
        });
        self.ui.brand(
            if window.viewport_size().width < px(840.) && !crate::build_info::DEV_BUILD {
                180.
            } else {
                layout::LIBRARY_HEADER_WIDTH
            },
            notice,
        )
    }
    pub(super) fn header_update(&self, window: &Window, cx: &Context<Self>) -> Option<Control> {
        self.updater.available.as_ref()?;
        let compact = window.viewport_size().width < px(1780.);
        Some(
            self.ui
                .navigation_action(
                    "menu-review-update",
                    if compact {
                        "Update"
                    } else {
                        "Update available"
                    },
                    "refresh.svg",
                )
                .debug_selector(|| "menu-updates".into())
                .opacity(if self.is_busy() { 0.45 } else { 1. })
                .on_click(
                    cx.listener(|this, _, window, cx| this.navigate(Page::Updates, window, cx)),
                ),
        )
    }
    pub(super) fn updates_settings(&self, cx: &Context<Self>) -> Div {
        let label = if self.updater.checking {
            "Checking…"
        } else if self.updater.available.is_some() {
            "Review update"
        } else {
            "Check for updates"
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                self.ui
                    .row(
                        "App updates",
                        self.updater.status.clone(),
                        self.ui
                            .button(
                                "settings-review-update",
                                label,
                                self.updater.available.is_some(),
                                !self.is_busy() && !self.updater.checking,
                            )
                            .on_click(
                                cx.listener(|this, _, window, cx| this.show_updates(window, cx)),
                            ),
                    )
                    .rounded(px(8.)),
            )
            .children(self.update_failure(cx))
    }
    pub(super) fn update_failure(&self, cx: &Context<Self>) -> Option<Div> {
        let message = self.updater.last_error.as_ref()?;
        let details = format!(
            "NORYX Uptime Tools v{}\nUpdate failed: {message}",
            env!("CARGO_PKG_VERSION")
        );
        Some(self.ui.row(
            "Last update attempt failed",
            message.clone(),
            div().flex().items_center().gap_2()
                .child(self.ui.button("copy-update-error", "Copy details", false, !self.is_busy())
                    .on_click(cx.listener(move |_, _, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(details.clone())))))
                .child(self.ui.button("manual-update-download", "Open downloads", false, !self.is_busy())
                    .on_click(cx.listener(|_, _, _, cx| cx.open_url("https://github.com/mKpwnz/noryx-uptime-tools/releases/latest"))))
        ).rounded(px(8.)))
    }
    pub(super) fn show_updates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        if self.updater.available.is_some() {
            self.request_update(window, cx);
            return;
        }
        if self.page != Page::Updates {
            self.updater.return_page = self.page;
        }
        self.updater.review = None;
        self.open_page(Page::Updates);
        self.focus.focus(window);
        self.check_updates(cx);
        cx.notify();
    }
    fn prepare_update_review(&mut self) {
        if let Some(release) = self.updater.available.clone() {
            let document = noryx_ui::markdown::Document::parse(&release.notes);
            self.updater.review = Some(Review { release, document });
        }
    }
}
