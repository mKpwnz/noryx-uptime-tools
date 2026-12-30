//! Refresh a single source without replacing unrelated tools or drafts.
use super::*;

impl Manager {
    pub(super) fn source_updates(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = self.ui;
        let width = window.viewport_size().width;
        let compact = width < px(1060.)
            || (!layout::compact_navigation(window, self.updater.available.is_some())
                && width
                    < px(if self.updater.available.is_some() {
                        1700.
                    } else {
                        1560.
                    }));
        let toggle = if compact {
            ui.navigation_icon("source-update", "refresh.svg", self.sources_open)
        } else {
            ui.navigation_item(
                "source-update",
                "Source update",
                "refresh.svg",
                self.sources_open,
            )
        };
        let open = !self.sources_open;
        let trigger = toggle
            .debug_selector(|| "source-update".into())
            .when(!compact, |row| {
                row.child(
                    svg()
                        .path(noryx_ui::icons::IconName::ChevronDown.path())
                        .size(px(14.))
                        .text_color(ui.rgb(MUTED)),
                )
            })
            .opacity(if self.is_busy() { 0.45 } else { 1. })
            .on_click(cx.listener(move |v, _, _, cx| {
                if !v.is_busy() && !v.header.dragged {
                    v.sources_open = open;
                    cx.notify();
                }
            }));
        div()
            .id("source-menu")
            .relative()
            .flex_none()
            .child(trigger)
            .when(self.sources_open && !self.is_busy(), |row| {
                let mut menu = ui
                    .island()
                    .id("sources-popup")
                    .occlude()
                    .absolute()
                    .right_0()
                    .top(px(40.))
                    .w(px(224.))
                    .flex()
                    .flex_col()
                    .bg(ui.rgb(SURFACE))
                    .p_1()
                    .gap(px(2.))
                    .shadow_lg()
                    .border_1()
                    .border_color(ui.rgb(BORDER))
                    .on_key_down(cx.listener(|v, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.key == "escape" {
                            v.sources_open = false;
                            cx.notify();
                        }
                    }));
                for (id, name) in [
                    ("refresh-saves", "Savegames"),
                    ("refresh-packs", "Mods"),
                    ("refresh-options", "Sandbox options"),
                ] {
                    menu = menu.child(
                        ui.select_option(id, name, false, false)
                            .h(px(30.))
                            .debug_selector(move || id.into())
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.sources_open = false;
                                match id {
                                    "refresh-saves" => v.refresh_savegames(cx),
                                    "refresh-packs" => v.refresh_mods(cx),
                                    _ => v.load_sandbox_options(cx),
                                }
                                cx.notify();
                            })),
                    );
                }
                row.child(
                    deferred(menu.on_mouse_down_out(cx.listener(|v, _, _, cx| {
                        v.sources_open = false;
                        cx.notify();
                    })))
                    .with_priority(12),
                )
            })
    }

    pub(super) fn refresh_savegames(&mut self, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        let root = self.discovery.saves_dir.clone();
        let selection = self
            .selected_save
            .clone()
            .zip(self.loaded.as_ref().map(|save| save.source_hash.clone()));
        let sender = self.begin_activity(loading::Operation::RefreshSaves, cx);
        let serial = self.activity_id;
        let minimum = cx.background_executor().timer(loading::MINIMUM_DISPLAY);
        let task = cx.background_spawn(async move {
            let report = |message: &str| drop(sender.try_send(message.to_owned()));
            crate::progress::phase(&report, "library", "Reading stable and beta snapshots");
            let entries = discovery::list_saves(&root)?;
            crate::progress::phase(
                &report,
                "verify",
                "Checking the current snapshot against the new list",
            );
            let changed = selection.is_some_and(|(path, hash)| {
                !entries.iter().any(|entry| entry.path == path)
                    || !save::bounded_read(&path, save::MAX_SAVE)
                        .is_ok_and(|bytes| save::hash(&bytes) == hash)
            });
            Ok::<_, anyhow::Error>((entries, changed))
        });
        cx.spawn(async move|this,cx|{
            let result=loading::present_activity(task,minimum).await;
            let _=this.update(cx,|v,cx|{
                if v.activity_id!=serial||!matches!(v.operation,Some(loading::Operation::RefreshSaves)){return;}
                v.operation=None;
                match result{
                    Ok((entries,changed))=>{
                        v.mod_status_generation=v.mod_status_generation.wrapping_add(1);
                        v.mod_status_pending.clear();
                        v.discovery.saves=entries;
                        v.planner.invalidate_targets();
                        v.plan=None;
                        let dirty=changed && v.has_editor_changes();
                        if changed&&!dirty{v.choose_another_snapshot(cx);}
                        if !dirty&&v.selected_run.as_ref().is_some_and(|id|!v.discovery.saves.iter().any(|e|&e.run_key()==id)){
                            v.leave_savegame(cx);
                        }
                        v.inspect_snapshot_status(cx);
                        v.error=dirty;
                        v.status=if dirty{
                            "The open snapshot changed on disk. Your edits are still open. Reopen the snapshot before saving.".into()
                        }else if changed{
                            "Savegames refreshed. The open snapshot changed or was removed. Select a snapshot again.".into()
                        }else{format!("Savegames refreshed · {} snapshots",v.discovery.saves.len())};
                    },
                    Err(error)=>v.fail(error.context("Could not refresh savegames. The previous list was kept.")),
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    use super::{Page, discovery, loading};
    #[gpui::test]
    fn refresh_sources_from_rack_studio(cx: &mut gpui::TestAppContext) {
        use crate::presentation::editor_regression::{draw, fixture};
        let executor = cx.executor();
        executor.allow_parking();
        let (view, cx) = fixture(cx);
        let temp = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
        let path = temp.path().join("test.save");
        let bytes = crate::editor::tests::fixture(b"CSIMD");
        std::fs::write(&path, &bytes).unwrap();
        view.update(cx, |v, cx| {
            v.page = Page::Rack;
            v.discovery.saves_dir = temp.path().to_owned();
            v.selected_save = Some(path.clone());
            v.selected_run = Some(discovery::external_save(path.clone()).run_key());
            cx.notify();
        });
        let click = |id: &'static str, cx: &mut gpui::VisualTestContext| {
            draw(&view, cx);
            let at = cx
                .debug_bounds(id)
                .unwrap_or_else(|| panic!("missing {id}"))
                .center();
            cx.simulate_click(at, gpui::Modifiers::default());
            draw(&view, cx);
        };
        click("source-update", cx);
        click("refresh-saves", cx);
        executor.run_until_parked();
        assert!(view.read_with(cx, |v, _| matches!(
            v.operation,
            Some(loading::Operation::RefreshSaves)
        )));
        executor.advance_clock(loading::MINIMUM_DISPLAY);
        executor.run_until_parked();
        view.update(cx, |v, cx| {
            assert_eq!(v.discovery.saves.len(), 1, "{}", v.status);
            assert!(
                v.operation.is_none()
                    && v.loaded.is_some()
                    && v.additions.contains("synthetic.pending")
            );
            assert_eq!(v.selected_save.as_ref(), Some(&path));
            v.leave_savegame(cx);
            v.page = Page::Settings;
        });
        click("source-update", cx);
        click("refresh-packs", cx);
        executor.run_until_parked();
        assert!(view.read_with(cx, |v, _| matches!(
            v.operation,
            Some(loading::Operation::RefreshMods)
        )));
        executor.advance_clock(loading::MINIMUM_DISPLAY);
        executor.run_until_parked();
        assert!(!view.read_with(cx, |v, _| v.is_busy()));
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
}
