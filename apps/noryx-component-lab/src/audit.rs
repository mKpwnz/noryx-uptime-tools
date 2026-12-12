//! Explicit own-window audit of synthetic component states; no desktop or global input access.
use super::*;
use noryx_ui::catalog::controls::WindowExt;
use noryx_ui::text::TextAudit;
pub(super) fn schedule(
    handle: WindowHandle<noryx_ui::catalog::Root>,
    folder: std::path::PathBuf,
    overlays_only: bool,
    cx: &mut App,
) {
    TextAudit::enable(cx);
    let tabs_only = std::env::args().any(|arg| arg == "--tabs-only");
    let badges_only = std::env::args().any(|arg| arg == "--badges-only");
    cx.spawn(async move |cx| {
        let result: anyhow::Result<()> = async {
            handle.update(cx, |_, window, _| {
                noryx_ui::capture::show_without_activation(window)?;
                window.refresh();
                Ok::<_, anyhow::Error>(())
            })??;
            for (index, (mode, section)) in [2, 1]
                .into_iter()
                .flat_map(|mode| {
                    Section::ALL
                        .into_iter()
                        .chain([Section::Settings])
                        .map(move |section| (mode, section))
                })
                .filter(|(_, section)| !tabs_only || matches!(section, Section::Advanced(noryx_ui::catalog::Kind::Tabs)))
                .filter(|(_, section)| !overlays_only && (!badges_only ||
                    matches!(section, Section::Badges | Section::Sidebars | Section::Icons)))
                .enumerate()
            {
                handle.update(cx, |root, _, cx| {
                    root.view()
                        .clone()
                        .downcast::<Lab>()
                        .expect("Lab root")
                        .update(cx, |this, cx| {
                            TextAudit::clear(cx);
                            this.appearance = mode;
                            if section == Section::Sidebars {
                                this.demo_sidebars = [1, 2];
                            }
                            this.app_specific = section.app_specific();
                            this.show_section(section, cx);
                            this.open = None;
                            this.scroll.scroll_to_start();
                            cx.notify();
                        });
                })?;
                Timer::after(std::time::Duration::from_millis(450)).await;
                let (records, hwnd) = handle.update(cx, |_, window, cx| {
                    Ok::<_, anyhow::Error>((
                        TextAudit::take(cx),
                        noryx_ui::capture::own_window(window)?,
                    ))
                })??;
                anyhow::ensure!(
                    records.iter().any(|record| record.text == section.data().0
                        && record.font_size >= FONT_HEADING),
                    "Component page heading was not rendered"
                );
                if index == 0 {
                    let metrics = handle.update(cx, |_, window, cx| {
                        let profile = Theme::get(cx).font_profile();
                        let style = TextStyle { font_family: profile.family.into(), ..Default::default() };
                        let sample: SharedString = "HgjÅÉ".into();
                        let values = [13., 14., 15., 16., 22.].map(|font_size| {
                            let line = window.text_system().shape_line(
                                sample.clone(), px(font_size), &[style.to_run(sample.len())], None,
                            );
                            serde_json::json!({"size": font_size,
                                "ascent": line.ascent / px(1.), "descent": line.descent / px(1.),
                                "baseline_in_20px_line": (px(20.) + line.ascent - line.descent) / 2. / px(1.)})
                        });
                        serde_json::json!({"family": profile.family,
                            "baseline_offset_em": profile.baseline_offset_em, "shaped_metrics": values})
                    })?;
                    std::fs::write(folder.join("font-metrics.json"), serde_json::to_vec_pretty(&metrics)?)?;
                }
                let theme = if mode == 2 { "dark" } else { "light" };
                let output = folder.join(format!("{theme}-{index:03}"));
                std::fs::create_dir(&output)?;
                std::fs::write(
                    output.join("text-layout.json"),
                    serde_json::to_vec_pretty(&records)?,
                )?;
                let top_output = output.clone();
                cx.background_spawn(async move { noryx_ui::capture::capture(hwnd, &top_output) })
                    .await?;
                let overflowing = handle.update(cx, |root, _, cx| {
                    root.view()
                        .clone()
                        .downcast::<Lab>()
                        .expect("Lab root")
                        .update(cx, |this, cx| {
                            let overflowing = this.scroll.has_vertical_overflow();
                            if overflowing {
                                this.scroll.scroll_to_end();
                                cx.notify();
                            }
                            overflowing
                        })
                })?;
                if overflowing {
                    Timer::after(std::time::Duration::from_millis(300)).await;
                    let bottom = output.join("bottom");
                    std::fs::create_dir(&bottom)?;
                    cx.background_spawn(async move { noryx_ui::capture::capture(hwnd, &bottom) })
                        .await?;
                }
            }
            if badges_only || tabs_only { return Ok(()); }
            for mode in [1, 2] {
                handle.update(cx, |root, _, cx| {
                    root.view().clone().downcast::<Lab>().expect("Lab").update(cx, |lab, cx| {
                        lab.appearance = mode;
                        lab.show_section(Section::Selects, cx);
                        lab.open = Some(Menu::Example);
                        cx.notify();
                    });
                })?;
                Timer::after(std::time::Duration::from_millis(650)).await;
                let hwnd = handle.update(cx, |_, window, _| noryx_ui::capture::own_window(window))??;
                let output = folder.join(format!("select-popup-{mode}"));
                std::fs::create_dir(&output)?;
                cx.background_spawn(async move { noryx_ui::capture::capture(hwnd, &output) }).await?;
            }
            for mode in [1, 2] {
                for kind in [
                    noryx_ui::catalog::Kind::Dialog,
                    noryx_ui::catalog::Kind::Sheet,
                    noryx_ui::catalog::Kind::Notifications,
                ] {
                    handle.update(cx, |root, _, cx| {
                        root.view()
                            .clone()
                            .downcast::<Lab>()
                            .expect("Lab root")
                            .update(cx, |lab, cx| {
                                lab.appearance = mode;
                                lab.show_section(Section::Advanced(kind), cx);
                            });
                    })?;
                    Timer::after(std::time::Duration::from_millis(400)).await;
                    AnyWindowHandle::from(handle).update(cx, |root, window, cx| {
                        let root = root
                            .downcast::<noryx_ui::catalog::Root>()
                            .expect("Lab Root");
                        let state = root
                            .read(cx)
                            .view()
                            .clone()
                            .downcast::<Lab>()
                            .expect("Lab root");
                        let catalog = state.read(cx).catalog.clone();
                        catalog::audit_overlay(kind, catalog, window, cx);
                        if kind == noryx_ui::catalog::Kind::Notifications {
                            use noryx_ui::catalog::notifications::Notification;
                            window.push_notification(Notification::info("The application is ready.").title("Information").autohide(false), cx);
                            window.push_notification(Notification::warning("Review these details before continuing.").title("Warning").autohide(false), cx);
                            window.push_notification(Notification::error("This longer example stays readable and wraps within the notification, using the same neutral surface and typography as the application.").title("Error").autohide(false), cx);
                        }
                    })?;
                    if matches!(
                        kind,
                        noryx_ui::catalog::Kind::Dialog | noryx_ui::catalog::Kind::Sheet
                    ) {
                        for _ in 0..150 {
                            let pending = handle.update(cx, |root, _, _| root.blur_pending)?;
                            if !pending {
                                break;
                            }
                            Timer::after(std::time::Duration::from_millis(100)).await;
                        }
                    }
                    Timer::after(std::time::Duration::from_millis(800)).await;
                    let hwnd = handle
                        .update(cx, |_, window, _| noryx_ui::capture::own_window(window))??;
                    if kind == noryx_ui::catalog::Kind::Dialog {
                        let blurred =
                            handle.update(cx, |root, _, _| root.dialog_backdrop.is_some())?;
                        anyhow::ensure!(blurred, "Windows dialog backdrop capture failed");
                    }
                    if kind == noryx_ui::catalog::Kind::Sheet {
                        anyhow::ensure!(
                            handle.update(cx, |root, _, _| root.sheet_backdrop.is_some())?,
                            "Windows sheet backdrop capture failed"
                        );
                    }
                    let output = folder.join(format!("overlay-{mode}-{kind:?}"));
                    std::fs::create_dir(&output)?;
                    cx.background_spawn(async move { noryx_ui::capture::capture(hwnd, &output) })
                        .await?;
                    AnyWindowHandle::from(handle).update(cx, |_, window, cx| {
                        use noryx_ui::catalog::controls::WindowExt;
                        window.close_all_dialogs(cx);
                        window.close_sheet(cx);
                        window.clear_notifications(cx);
                    })?;
                }
            }
            Ok(())
        }
        .await;
        let message = result
            .map(|_| "ok".to_owned())
            .unwrap_or_else(|error| format!("{error:#}"));
        let _ = std::fs::write(folder.join("result.txt"), message);
        let _ = cx.update(|cx| cx.quit());
    })
    .detach();
}
