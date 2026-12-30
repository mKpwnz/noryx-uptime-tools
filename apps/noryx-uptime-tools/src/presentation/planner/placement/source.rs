use super::*;
use crate::plan::rack::SnapshotCheck;

impl Manager {
    pub(super) fn check_placement_source(
        &mut self,
        path: PathBuf,
        convert: bool,
        cx: &mut Context<Self>,
    ) {
        if self.is_busy() {
            return;
        }
        let p = &mut self.planner.placement;
        let prior = p.checked.take();
        let consent = std::mem::take(&mut p.convert_lua);
        p.candidate = Some(path.clone());
        p.message.clear();
        cx.notify();
        let Some(game) = self.discovery.game.clone() else {
            p.message = "Select the installed Uptime game in Settings.".into();
            return;
        };
        #[cfg(test)]
        let cache = self.discovery.saves_dir.join("placement-work");
        #[cfg(not(test))]
        let Some(cache) = crate::avatars::cache_directory().map(|d| d.with_file_name("placement"))
        else {
            p.message = "No private work directory available.".into();
            return;
        };
        p.busy = true;
        let sender = self.begin_activity(
            if convert {
                loading::Operation::Upgrade
            } else {
                loading::Operation::RackInspect
            },
            cx,
        );
        let serial = self.activity_id;
        let index = self.mod_index.clone();
        let task = cx.background_spawn(async move {
            let progress = |msg: &str| {
                let _ = sender.try_send(msg.to_owned());
            };
            let packs = index.read().packs();
            let result = (|| -> Result<_> {
                if convert {
                    let checked = prior.context("Select the snapshot again.")?;
                    let copy = checked.convert(&game, &path, &packs, &cache, consent, &progress)?;
                    let verified = SnapshotCheck::inspect(&game, &copy, &packs, &cache, &progress)?;
                    Ok((copy, verified))
                } else {
                    progress("Reading snapshot and installed runner versions");
                    let check = SnapshotCheck::inspect(&game, &path, &packs, &cache, &progress)?;
                    Ok((path.clone(), check))
                }
            })();
            (path, result)
        });
        cx.spawn(async move |this, cx| {
            let (path, result) = task.await;
            let _ = this.update(cx, |v, cx| {
                if v.activity_id != serial {
                    return;
                }
                v.operation = None;
                let p = &mut v.planner.placement;
                p.busy = false;
                cx.notify();
                if p.candidate.as_ref() != Some(&path) {
                    return;
                }
                match result {
                    Ok((source, checked)) => {
                        if convert {
                            let entry = discovery::external_save(source.clone());
                            p.run = Some(entry.run_key());
                            v.discovery.saves.insert(0, entry);
                            v.planner.scroll[3].scroll_to_start();
                        }
                        p.candidate = Some(source);
                        p.checked = Some(checked);
                    }
                    Err(e) => p.message = format!("{e:#}"),
                }
            });
        })
        .detach();
    }

    pub(super) fn snapshot_picker(&self, window: &Window, columns: Div, cx: &Context<Self>) -> Div {
        let p = &self.planner.placement;
        let ui = self.ui;
        let mut picker = div()
            .flex()
            .flex_col()
            .gap_2()
            .w(px((f32::from(window.viewport_size().width) - 64.).min(940.)))
            .h(px(
                (f32::from(window.viewport_size().height) - 200.).min(740.)
            ))
            .child(columns);
        if !p.message.is_empty() {
            picker = picker.child(self.error_panel(
                "Snapshot unavailable",
                &p.message,
                "Select another snapshot or retry after checking Uptime and your packages.",
                cx,
            ));
        }
        let mut status = ui.island().flex().flex_col().gap_2().p_3().flex_none();
        if let Some(check) = &p.checked {
            let upgrade = check.runner > check.version;
            let scripts = check.scripts();
            if !scripts.is_empty() {
                status = status
                    .child(
                        div()
                            .id("conversion-packages")
                            .max_h(px(96.))
                            .overflow_y_scroll()
                            .children(scripts.iter().map(|s| ui.meta(s.clone()))),
                    )
                    .child(
                        noryx_ui::catalog::controls::checkbox::Checkbox::new("conversion-lua")
                            .checked(p.convert_lua)
                            .label("Allow these Lua mods for this conversion only")
                            .on_click(cx.listener(|v, on, _, cx| {
                                v.planner.placement.convert_lua = *on;
                                cx.notify();
                            })),
                    );
            }
            status=status.child(div().flex().gap_3().items_center()
                .child(div().flex_1().min_w_0().flex().flex_col().gap_1()
                    .child(ui.label(format!("Snapshot CSIM {}   ·   Uptime {}   ·   Runner CSIM {}",check.version,check.engine,check.runner),TEXT,FONT_TITLE))
                    .child(ui.meta(if upgrade {"Creates a separate upgraded snapshot and a backup. Your original stays unchanged."} else {"Compatible format. Placement will use a separate copy."})))
                .child(ui.button("use-snapshot",if upgrade {"Create compatible copy"} else {"Next · Components"},true,!p.busy && (scripts.is_empty() || p.convert_lua))
                    .debug_selector(||"use-snapshot".into())
                    .on_click(cx.listener(move |v,_,_,cx|{
                        let p=&mut v.planner.placement;
                        let Some(path)=p.candidate.clone() else{return};
                        if upgrade { v.check_placement_source(path,true,cx); }
                        else if let Some(check)=p.checked.take() && check.version==check.runner {
                            p.components(Some(path));
                            p.source_hash=Some(check.hash);
                            p.engine=check.engine;
                            v.planner.scroll[1].scroll_to_start();
                            v.show_rack_scene(cx);
                            cx.notify();
                        }
                    }))));
        } else {
            status = status.child(ui.meta(if p.busy {
                "Checking snapshot…"
            } else {
                "Choose a savegame and snapshot to check compatibility."
            }));
        }
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .justify_center()
            .items_center()
            .child(picker.child(status))
    }
}
