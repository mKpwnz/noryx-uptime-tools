use super::*;
use crate::library;

impl Manager {
    pub(super) fn error_panel(
        &self,
        title: &'static str,
        message: &str,
        hint: &str,
        cx: &Context<Self>,
    ) -> Div {
        let full = format!(
            "Uptime Tools v{} · {title}\n{message}",
            env!("CARGO_PKG_VERSION")
        );
        let mut detail = message.chars().take(480).collect::<String>();
        if detail.len() < message.len() {
            detail.push('…');
        }
        div()
            .flex()
            .flex_col()
            .gap_1()
            .min_w_0()
            .debug_selector(|| "error-panel".into())
            .child(
                noryx_ui::catalog::controls::alert::Alert::error("action-error", detail)
                    .title(title),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(self.ui.meta(hint.to_owned()).flex_1().min_w_0())
                    .child(
                        self.ui
                            .button("copy-error", "Copy details", false, true)
                            .flex_none()
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(full.clone()))
                            })),
                    ),
            )
    }

    fn snapshot_header(&self) -> Div {
        let ui = self.ui;
        let entry = self
            .selected_save
            .as_ref()
            .and_then(|path| self.discovery.saves.iter().find(|e| &e.path == path));
        let mut header = ui.island().px_5().py_4().flex_shrink_0();
        if let Some(entry) = entry {
            let cash = self
                .loaded
                .as_ref()
                .and_then(|s| s.summary["cash"].as_str())
                .and_then(|value| value.parse::<f64>().ok())
                .map(|value| value / 100_000_000.)
                .or(entry.cash);
            header = header
                .child(
                    ui.meta(format!("SAVEGAME MODS  /  {}", entry.thread_name))
                        .text_size(px(noryx_ui::FONT_SMALL)),
                )
                .child(
                    div()
                        .mt_2()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            ui.label(save_name(entry), TEXT, 20.)
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(
                            ui.snapshot_badge(
                                library::snapshot_kind(entry),
                                self.loaded
                                    .as_ref()
                                    .and_then(library::modded_marker)
                                    .or(entry.modded),
                                self.mod_status_pending.contains(&entry.path),
                            ),
                        ),
                )
                .child(
                    div()
                        .mt_2()
                        .flex()
                        .gap_4()
                        .items_center()
                        .child(ui.meta(entry.scenario.clone()))
                        .child(ui.meta(format!("Map: {}", entry.site)))
                        .child(ui.meta(format!("Day {}", entry.day.unwrap_or(1))))
                        .child(ui.label(money(cash), TEXT, noryx_ui::FONT_META)),
                );
        } else {
            header = header.child(ui.heading(
                "Savegame mods",
                "Choose a run and a save snapshot to manage its mod registrations.",
            ));
        }
        header
    }

    fn changes_footer(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let changed = self.editor_ready();
        ui.island()
            .debug_selector(|| "editor-shared-footer".into())
            .px_5()
            .py_3()
            .flex_shrink_0()
            .when_some(self.dependency_conflict(), |footer, reason| {
                footer.child(
                    ui.label(
                        format!(
                            "Dependency conflict: {reason}. Undo the required mod removal first."
                        ),
                        0xF59290,
                        noryx_ui::FONT_META,
                    )
                    .mb_2(),
                )
            })
            .when(self.error, |footer| {
                footer.child(
                    self.error_panel(
                        "Snapshot changes need attention",
                        &self.status,
                        "Your original snapshot is unchanged.",
                        cx,
                    )
                    .mb_2(),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                ui.label(
                                    format!(
                                        "{} fields  ·  {} additions  ·  {} removals",
                                        self.editor_change_labels().len(),
                                        self.additions.len(),
                                        self.removals.len()
                                    ),
                                    TEXT,
                                    noryx_ui::FONT_META,
                                )
                                .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                ui.meta(if self.editor.beta.pending() {
                                    "Confirm or reset open field edits before reviewing"
                                } else if self.plan.is_some() {
                                    "All changes reviewed · original preserved"
                                } else {
                                    "All editor pages · new snapshot + verified backup"
                                })
                                .mt_1()
                                .text_size(px(noryx_ui::FONT_SMALL)),
                            ),
                    )
                    .child(
                        ui.button(
                            "review-changes",
                            if self.is_busy() {
                                "Working…"
                            } else {
                                "Review changes"
                            },
                            false,
                            !self.is_busy() && changed,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.preview(cx))),
                    )
                    .child(
                        ui.button(
                            "create-variant",
                            "Save snapshot",
                            true,
                            !self.is_busy() && changed && self.plan.is_some(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.save_variant(cx))),
                    ),
            )
    }
}
impl Manager {
    pub(super) fn top_menu(&self, window: &Window, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let mut navigation = div()
            .min_w_0()
            .flex_shrink_0()
            .flex()
            .h_full()
            .items_center()
            .gap_1();
        for &page in Page::tabs() {
            if self.planner.owner.is_some() {
                navigation = navigation.child(ui.meta("Rack Studio   /   Designer"));
                break;
            }
            if !page.visible() {
                continue;
            }
            let (id, label, icon) = page.navigation();
            let item = if layout::compact_navigation(window, self.updater.available.is_some()) {
                ui.navigation_icon(id, icon, self.page == page)
            } else {
                ui.navigation_item(id, label, icon, self.page == page).when(
                    window.viewport_size().width < px(1710.)
                        || self.updater.available.is_some()
                            && window.viewport_size().width < px(1900.),
                    |tab| tab.px_1().gap_1(),
                )
            };
            navigation =
                navigation.child(item.debug_selector(move || id.into()).on_click(
                    cx.listener(move |this, _, window, cx| this.navigate(page, window, cx)),
                ));
        }
        div()
            .h(px(HEADER_HEIGHT))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_2()
            .child(self.header_brand(window))
            .child(navigation)
            .children(self.header_update(window, cx))
            .child(div().flex_1().h_full())
            .when(self.planner.owner.is_none(), |v| {
                v.child(self.source_updates(window, cx))
            })
            .child(
                div()
                    .h_full()
                    .flex_shrink_0()
                    .debug_selector(|| "tools-window-controls".into())
                    .child(self.window_controls(window.is_maximized(), cx)),
            )
    }

    fn selection_placeholder(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        if self.error
            && self.selected_run.is_some()
            && let Some(report) = &self.inspection
        {
            let mut rows = div().id("compatible-inspection").overflow_y_scroll();
            for (key, value, status) in &report.rows {
                rows = rows.child(
                    ui.island()
                        .p_3()
                        .mb_2()
                        .child(ui.label(key.clone(), TEXT, FONT_BODY))
                        .when(!value.is_empty(), |d| d.child(ui.meta(value.clone())))
                        .child(ui.meta(status.clone())),
                );
            }
            return div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .h_full()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    ui.island()
                        .p_4()
                        .child(ui.label(
                            format!("CSIM {} · Read-only inspection", report.version),
                            TEXT,
                            FONT_SECTION,
                        ))
                        .child(ui.meta(self.status.clone())),
                )
                .child(self.scroller(scrollbars::Area::Settings, rows, cx));
        }
        div()
            .rounded(px(8.))
            .bg(ui.rgb(BG))
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .child(
                svg()
                    .path("mods.svg")
                    .size(px(32.))
                    .text_color(ui.color(MUTED)),
            )
            .child(
                ui.label(
                    if self.selected_run.is_some() {
                        "Choose a snapshot"
                    } else {
                        "Choose a savegame"
                    },
                    TEXT,
                    20.,
                )
                .font_weight(FontWeight::SEMIBOLD),
            )
            .child(ui.meta(if self.selected_run.is_some() {
                "Select a snapshot to open its settings."
            } else {
                "Select a savegame to view its snapshots."
            }))
            .when(self.error, |this| {
                this.child(
                    self.error_panel(
                        "Could not open snapshot",
                        &self.status,
                        "Check the selected snapshot or refresh the savegame list.",
                        cx,
                    )
                    .max_w(px(680.))
                    .mt_3(),
                )
            })
            .when(
                self.legacy_source.is_some() && self.discovery.game.is_some(),
                |this| {
                    this.child(
                        div().w_full().flex().justify_center().child(
                            ui.button(
                                "create-compatible-copy",
                                "Create compatible copy",
                                true,
                                !self.is_busy(),
                            )
                            .on_click(
                                cx.listener(|this, _, _, cx| this.create_compatible_copy(cx)),
                            ),
                        ),
                    )
                },
            )
    }

    pub(super) fn mod_manager_page(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let workspace = div()
            .flex()
            .gap_2()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(self.savegame_sidebar(cx));
        if self.selected_save.is_none() || self.loaded.is_none() {
            return workspace.child(self.selection_placeholder(cx));
        }
        let content = if self.editor.section != editor_ui::Section::Mods {
            self.editor_content(cx)
        } else {
            div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().min_w_0().child(self.snapshot_header()))
                        .child(self.refresh_mod_button("editor-refresh-mods", cx)),
                )
                .child(
                    ui.island()
                        .p_4()
                        .flex()
                        .gap_4()
                        .flex_1()
                        .min_h_0()
                        .child(self.installed_cards(cx))
                        .child(self.registered_cards(cx)),
                )
        };
        workspace.child(
            div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .h_full()
                .flex()
                .flex_col()
                .gap_2()
                .child(content)
                .child(self.changes_footer(cx)),
        )
    }
}

impl Manager {
    pub(super) fn workspace_page(&self, page: Page, window: &Window, cx: &Context<Self>) -> Div {
        match page {
            Page::ModManager => self.mod_manager_page(cx),
            Page::Explorer => self.explorer_page(cx),
            Page::Rack => self.rack_page(window, cx),
            Page::Settings => self.settings_page(cx),
            Page::Sandbox => self.creator_page(cx),
            Page::Scenarios => self.scenario_page(cx),
            Page::Diagnostics => self.diagnostics_page(cx),
            Page::Updates => self.update_page(cx),
        }
    }
}
