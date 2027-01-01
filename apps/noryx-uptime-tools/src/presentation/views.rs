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
        let mut header = ui.page_title(
            "Mods",
            entry
                .map(|e| format!("Snapshot · {} · {}", e.thread_name, save_name(e)))
                .unwrap_or_else(|| "Selected snapshot".to_owned()),
        );
        if let Some(entry) = entry {
            let cash = self
                .loaded
                .as_ref()
                .and_then(|s| s.summary["cash"].as_str())
                .and_then(|value| value.parse::<f64>().ok())
                .map(|value| value / 100_000_000.)
                .or(entry.cash);
            header = header
                .when(self.viewport_width >= 1360., |row| {
                    row.child(
                        ui.meta(format!("{} · {}", entry.scenario, entry.site))
                            .truncate(),
                    )
                })
                .child(
                    ui.meta(
                        entry
                            .day
                            .map(|day| format!("Day {day}"))
                            .unwrap_or_default(),
                    ),
                )
                .child(ui.label(money(cash), TEXT, noryx_ui::FONT_META))
                .child(
                    ui.snapshot_badge(
                        library::snapshot_kind(entry),
                        self.loaded
                            .as_ref()
                            .and_then(library::modded_marker)
                            .or(entry.modded),
                        self.mod_status_pending.contains(&entry.path),
                    ),
                );
        }
        header
    }

    fn changes_footer(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let changed = self.editor_ready();
        ui.island()
            .debug_selector(|| "editor-shared-footer".into())
            .px_4()
            .py_2()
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
                        svg()
                            .path("shield.svg")
                            .size(px(16.))
                            .text_color(ui.rgb(ACCENT_TEXT)),
                    )
                    .child(
                        ui.label(
                            if self.has_pending_fields() {
                                "Confirm or reset open field edits before reviewing".to_string()
                            } else if self.plan.is_some() {
                                "Changes reviewed · Save a new snapshot with backup".to_string()
                            } else if changed {
                                format!(
                                    "{} fields · {} additions · {} removals · Original protected",
                                    self.editor_change_labels().len(),
                                    self.additions.len(),
                                    self.removals.len()
                                )
                            } else {
                                "No changes · Original protected".to_string()
                            },
                            TEXT,
                            13.,
                        )
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                    )
                    .when(self.plan.is_none(), |row| {
                        row.child(
                            ui.icon_button(
                                "review-changes",
                                noryx_ui::icons::IconName::CheckList,
                                if self.is_busy() {
                                    "Working…"
                                } else {
                                    "Review changes"
                                },
                                true,
                                !self.is_busy() && changed,
                            )
                            .debug_selector(|| "review-changes".into())
                            .on_click(cx.listener(|this, _, _, cx| this.request_review(cx))),
                        )
                    })
                    .when(self.plan.is_some(), |row| {
                        row.child(
                            ui.icon_button(
                                "create-variant",
                                noryx_ui::icons::IconName::FloppyDisk,
                                "Save snapshot",
                                true,
                                !self.is_busy() && changed,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.save_variant(cx))),
                        )
                    }),
            )
    }
}
impl Manager {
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
                    .path("noryx-icons/folder-open.svg")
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
                "Select a save on the left to browse snapshots."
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
            if self.library_page == layout::LibraryPage::Snapshots
                && self.selected_run.is_some()
                && !self.error
            {
                return workspace.child(self.snapshots_panel(cx));
            }
            return workspace.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(ui.page_title("Snapshots", "Savegame library"))
                    .child(self.selection_placeholder(cx)),
            );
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
                .child(self.snapshot_header())
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .flex_1()
                        .min_h_0()
                        .child(
                            ui.island()
                                .flex_1()
                                .flex()
                                .min_w_0()
                                .px_5()
                                .py_4()
                                .child(self.installed_cards(cx)),
                        )
                        .child(
                            ui.island()
                                .flex_1()
                                .flex()
                                .min_w_0()
                                .px_5()
                                .py_4()
                                .child(self.registered_cards(cx)),
                        ),
                )
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_2()
            .child(workspace.min_h_0().child(content))
            .child(self.changes_footer(cx))
    }
}

impl Manager {
    pub(super) fn workspace_page(&self, page: Page, window: &Window, cx: &Context<Self>) -> Div {
        match page {
            Page::Home => self.dashboard(window, cx),
            Page::ModManager if self.planner.editor_loading => self.rack_loading(),
            Page::ModManager => self.mod_manager_page(cx),
            Page::Explorer => self.explorer_page(window, cx),
            Page::Rack => self.rack_page(window, cx),
            Page::Settings => self.settings_page(cx),
            Page::Sandbox => self.creator_page(cx),
            Page::Scenarios => self.scenario_page(cx),
            Page::Diagnostics => self.diagnostics_page(cx),
            Page::Updates => div()
                .flex()
                .size_full()
                .gap_2()
                .child(self.settings_sidebar(cx))
                .child(self.update_page(cx)),
        }
    }
}
