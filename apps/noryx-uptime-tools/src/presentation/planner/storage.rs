use super::*;
use files::Document;

#[cfg(windows)]
fn pick_design(owner: isize) -> anyhow::Result<Option<Vec<PathBuf>>> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let filter:Vec<_>="NORYX Studio (*.nxp;*.nxr;*.nxt)\0*.nxp;*.nxr;*.nxt\0Projects (*.nxp)\0*.nxp\0Racks (*.nxr)\0*.nxr\0Templates (*.nxt)\0*.nxt\0\0".encode_utf16().collect();
    let mut file = vec![0u16; 32768];
    // All buffers stay alive through the synchronous native call. No hooks or templates.
    let mut options = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner as _,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_FILEMUSTEXIST
            | OFN_DONTADDTORECENT,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut options) } == 0 {
        let code = unsafe { CommDlgExtendedError() };
        anyhow::ensure!(code == 0, "File dialog failed ({code})");
        return Ok(None);
    }
    let end = file.iter().position(|&x| x == 0).unwrap_or(file.len());
    Ok(Some(vec![PathBuf::from(OsString::from_wide(&file[..end]))]))
}

#[derive(Default)]
pub(super) struct Setup {
    visible: bool,
    destination: Option<PathBuf>,
    pending: bool,
    legacy: Option<PathBuf>,
    copy: bool,
    error: Option<String>,
}
fn location() -> PathBuf {
    crate::platform::data_home().join("NORYX/UptimeTools/application-library.json")
}
pub(in crate::presentation) fn application_folder() -> Option<PathBuf> {
    let path = location();
    if path.try_exists().unwrap_or(true) {
        let root: PathBuf =
            serde_json::from_slice(&crate::save::bounded_read(&path, 32768).ok()?).ok()?;
        return root.parent().map(ToOwned::to_owned);
    }
    crate::avatars::cache_directory()?
        .parent()
        .map(ToOwned::to_owned)
}

impl Manager {
    pub(in crate::presentation) fn library_pending(&self) -> bool {
        self.planner.setup.pending
    }

    pub(in crate::presentation) fn connect_library(&mut self, cx: &mut Context<Self>) {
        let mut config = location();
        if !config.try_exists().unwrap_or(true) {
            config = config.with_file_name("studio-location.json");
        }
        let result = (|| -> Result<_> {
            if !config.try_exists()? {
                return Ok(None);
            }
            let root: PathBuf =
                serde_json::from_slice(&crate::save::bounded_read(&config, 32768)?)?;
            let path = root.join(files::INDEX);
            let book = Book::open_projects(&path, chrono::Utc::now().timestamp())?;
            Ok(Some((path, book)))
        })();
        match result {
            Ok(Some(pair)) => self.use_library(pair, cx),
            other => {
                let legacy = [
                    "rack-designs-studio.json",
                    "rack-designs-3d-test.json",
                    "rack-designs.json",
                ]
                .into_iter()
                .map(|name| config.with_file_name(name))
                .find(|p| p.try_exists().unwrap_or(true));
                self.planner.setup = Setup {
                    visible: true,
                    destination: None,
                    pending: false,
                    copy: legacy.is_some(),
                    legacy,
                    error: other
                        .err()
                        .map(|e| format!("Cannot reopen the library. Reconnect its folder. {e:#}")),
                };
            }
        }
        cx.notify();
    }
    fn use_library(&mut self, (path, book): (PathBuf, Book), cx: &mut Context<Self>) {
        let s = &mut self.planner;
        if let Some(dir) = application_folder() {
            self.home.restore(dir.join("home-v1.json"));
            s.preview_cache = Some(dir.join("Hardware previews"));
        }
        self.preferences = theme::Preferences::load();
        self.avatars_enabled = self.preferences.avatars;
        s.setup = Setup::default();
        s.project = None;
        s.folder = None;
        s.expanded.clear();
        s.preview = None;
        s.creating = None;
        s.project_menu = None;
        s.path = Some(path);
        s.book = book;
        s.preview_labels = self.preferences.rack_labels.unwrap_or(true);
        s.labels_3d = self.preferences.labels_3d();
        s.title
            .update(cx, |v, cx| v.set_value(&s.book.current().name, cx));
    }
    pub(in crate::presentation) fn setup_card(&self, cx: &Context<Self>) -> Option<Div> {
        let s = &self.planner.setup;
        if !s.visible {
            return None;
        }
        let ui = self.ui;
        let mut panel=ui.island().w(px(560.)).p_6().flex().flex_col().gap_3()
            .child(div().h(px(48.)).child(ui.brand(190.,None)))
            .child(ui.label("Choose your application folder",TEXT,FONT_HEADING))
            .child(ui.meta("Uptime Tools keeps settings, recent work and hardware previews here. Projects and templates live inside NORYX Rack Studio. Choose an empty folder or reopen your application folder."))
            .child(ui.label("Projects   .nxp      /      Racks   .nxr      /      Templates   .nxt",ACCENT_TEXT,FONT_META));
        if let Some(path) = &s.legacy {
            let toggle = ui
                .switch("copy-library", s.copy, !s.pending)
                .debug_selector(|| "copy-library".into())
                .on_click(cx.listener(|v, _, _, cx| {
                    v.planner.setup.copy = !v.planner.setup.copy;
                    cx.notify();
                }));
            panel = panel
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .items_center()
                        .child(toggle)
                        .child(ui.label(
                            "Copy my previous designs into a new library",
                            TEXT,
                            FONT_META,
                        )),
                )
                .child(ui.meta(format!(
                    "{} stays unchanged. Existing libraries open as they are.",
                    path.file_name().unwrap_or_default().to_string_lossy()
                )));
        }
        let actions = div()
            .flex()
            .justify_end()
            .gap_2()
            .child(
                ui.button("exit", "Quit", false, !s.pending)
                    .on_click(cx.listener(|_, _, _, cx| cx.quit())),
            )
            .child(
                ui.button(
                    "choose-library",
                    if s.pending {
                        "Opening…"
                    } else {
                        "Choose folder…"
                    },
                    true,
                    !s.pending,
                )
                .debug_selector(|| "choose-library".into())
                .on_click(cx.listener(|v, _, _, cx| v.pick_library(cx))),
            );
        Some(
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(ui.rgb(BG))
                .child(
                    panel
                        .when_some(s.error.clone(), |card, e| {
                            card.child(ui.label(e, 0xED6575, FONT_META))
                        })
                        .child(actions),
                ),
        )
    }
    pub(in crate::presentation) fn library_settings(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let available = s.stage == Stage::Projects
            && !self.is_busy()
            && s.owner.is_none()
            && !s.exporting
            && !s.pending
            && cx.windows().len() <= 1
            && s.original.is_none();
        let path = application_folder().map_or_else(
            || "No folder selected".to_string(),
            |p| crate::platform::display_path(&p),
        );
        let mut panel=div().flex().flex_col().gap_2()
            .child(self.ui.label("Application folder",TEXT,15.).font_weight(FontWeight::SEMIBOLD))
            .child(ui.label(path,ACCENT_TEXT,FONT_META))
            .child(ui.meta(if available {
                "Moves settings, recent work, hardware previews and the entire Rack Studio library. Game saves and mods stay in place."
            } else { "Return to Projects and close other designer windows before moving your files." }));
        if !location().exists()
            && let Some(library) = s.path.as_deref().and_then(|p| p.parent())
        {
            panel = panel.child(ui.meta(format!(
                "Previous Rack Studio folder · {}",
                crate::platform::display_path(library)
            )));
        }
        if let Some(dest) = s.setup.destination.as_deref() {
            panel=panel.child(ui.label(format!("Move to {}",crate::platform::display_path(dest)),ACCENT_TEXT,FONT_BODY))
                .child(ui.meta("After verification the original managed files will be removed. Other files stay where they are."))
                .child(div().flex().gap_2()
                    .child(ui.button("cancel-move","Cancel",false,!s.setup.pending)
                        .on_click(cx.listener(|v,_,_,cx| {v.planner.setup.destination=None;cx.notify();})))
                    .child(ui.button("confirm-move",if s.setup.pending {"Moving…"}else{"Move files"},true,available)
                        .on_click(cx.listener(move |v,_,_,cx|if available {v.move_application(cx)}))));
        } else {
            panel = panel.child(
                div().flex().child(
                    ui.icon_button(
                        "choose-library",
                        noryx_ui::icons::IconName::FolderOpen,
                        "Change folder…",
                        false,
                        available,
                    )
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if available {
                            v.pick_library(cx)
                        }
                    })),
                ),
            );
        }
        panel.when_some(s.setup.error.clone(), |panel, error| {
            panel.child(ui.label(error, 0xee6570, FONT_META))
        })
    }

    fn move_application(&mut self, cx: &mut Context<Self>) {
        if self.is_busy()
            || cx.windows().len() > 1
            || self.planner.stage != Stage::Projects
            || self.planner.pending
        {
            return;
        }
        let s = &mut self.planner;
        let (Some(index), Some(source), Some(dest)) = (
            s.path.clone(),
            application_folder(),
            s.setup.destination.clone(),
        ) else {
            return;
        };
        let book = s.book.clone();
        s.setup.pending = true;
        s.setup.error = None;
        cx.notify();
        cx.spawn(async move |this,cx| {
            let result=cx.background_spawn(async move {files::relocate(&index,&source,&dest,&location(),&book)}).await;
            let _=this.update(cx,|v,cx| {
                v.planner.setup.pending=false;
                v.planner.setup.destination=None;
                match result {
                    Ok((path,book,leftovers))=>{
                        v.use_library((path,book),cx);
                        v.status="Application folder changed".into();
                        if leftovers {v.planner.setup.error=Some("Move complete. Some original files changed or were locked and were kept.".into());}
                    },
                    Err(e)=>v.planner.setup.error=Some(format!("{e:#}")),
                }
                cx.notify();
            });
        }).detach();
    }

    fn pick_library(&mut self, cx: &mut Context<Self>) {
        let s = &mut self.planner.setup;
        if s.pending {
            return;
        }
        s.pending = true;
        cx.notify();
        s.error = None;
        let copy = s.legacy.clone().filter(|_| s.copy);
        let moving = !s.visible;
        let pick = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Use folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = match pick.await {
                Ok(Ok(Some(paths))) if moving && paths.len() == 1 => {
                    let _ = this.update(cx, |v, cx| {
                        v.planner.setup.destination = paths.into_iter().next();
                        v.planner.setup.pending = false;
                        cx.notify();
                    });
                    return;
                }
                Ok(Ok(Some(paths))) if paths.len() == 1 => Some(
                    cx.background_spawn(async move {
                        let dir = &paths[0];
                        crate::save::regular_path(dir)?;
                        if !dir.join(files::FOLDER).join(files::INDEX).is_file()
                            && !dir.join(files::INDEX).is_file()
                            && std::fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some())
                        {
                            return Err(anyhow::anyhow!(
                                "Select an empty folder or your existing application folder."
                            ));
                        }
                        files::connect(dir, copy.as_deref(), &location())
                    })
                    .await,
                ),
                Ok(Err(e)) => Some(Err(e)),
                _ => None,
            };
            let _ = this.update(cx, |v, cx| {
                v.planner.setup.pending = false;
                match result {
                    Some(Ok(pair)) => v.use_library(pair, cx),
                    Some(Err(e)) => v.planner.setup.error = Some(format!("{e:#}")),
                    None => {}
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn portable(&mut self, doc: Option<Document>, cx: &mut Context<Self>) {
        let import = doc.is_none();
        let doc = doc.map(|mut d| {
            d.prepare_share(&self.planner.sources);
            d
        });
        let snapshot = self.planner.book.clone();
        let (project, folder) = (self.planner.project, self.planner.folder);
        #[cfg(windows)]
        let native = import.then(|| {
            let hwnd = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow() }
                as isize;
            cx.background_spawn(async move { pick_design(hwnd) })
        });
        #[cfg(not(windows))]
        let native: Option<Task<anyhow::Result<Option<Vec<PathBuf>>>>> = None;
        let pick = native.is_none().then(|| {
            cx.prompt_for_paths(PathPromptOptions {
                files: import,
                directories: !import,
                multiple: false,
                prompt: Some(if import { "Import copy" } else { "Export here" }.into()),
            })
        });
        cx.spawn(async move |this, cx| {
            let mut exported = None;
            let choice = if let Some(native) = native {
                native.await
            } else {
                let Some(pick) = pick else { return };
                let Ok(result) = pick.await else { return };
                result
            };
            let result = match choice {
                Ok(Some(paths)) if paths.len() == 1 => match doc {
                    Some(doc) => doc.export(&paths[0]).map(|p| {
                        exported = Some(p);
                        None
                    }),
                    None => Document::read(&paths[0]).map(Some),
                },
                Err(e) => Err(e),
                _ => return,
            };
            let _ = this.update(cx, |v, cx| {
                let s = &mut v.planner;
                s.error = None;
                match result {
                    Err(e) => s.error = Some(format!("{e:#}")),
                    Ok(Some(doc))
                        if s.stage == Stage::Projects
                            && s.book == snapshot
                            && s.project == project
                            && s.folder == folder =>
                    {
                        s.importing = Some(doc);
                    }
                    Ok(Some(_)) => {
                        s.error =
                            Some("Destination changed. Select it again before importing.".into())
                    }
                    Ok(None) => {
                        if let Some(path) = exported {
                            cx.reveal_path(&path);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    #[gpui::test]
    fn first_run_setup_precedes_rack_work(cx: &mut gpui::TestAppContext) {
        use crate::presentation::{Manager, editor_regression::draw, theme};
        let (view, cx) = cx.add_window_view(|window, cx| {
            let mut v = Manager::with_preferences(
                window,
                cx,
                gpui::WindowAppearance::Dark,
                theme::Preferences::default(),
            );
            v.applied_caption = Some(v.preferences.appearance.dark(window.appearance()));
            v.planner.setup.visible = true;
            v.planner.setup.copy = true;
            v.planner.setup.legacy = Some("previous.json".into());
            v.page = crate::presentation::Page::Home;
            v
        });
        cx.simulate_resize(gpui::size(gpui::px(1600.), gpui::px(900.)));
        draw(&view, cx);
        assert!(cx.debug_bounds("front-progress").is_none());
        assert!(cx.debug_bounds("choose-library").is_some());
        assert!(cx.debug_bounds("menu-mods").is_none());
        let target = cx.debug_bounds("copy-library").unwrap().center();
        cx.simulate_click(target, gpui::Modifiers::default());
        draw(&view, cx);
        assert!(view.read_with(cx, |v, _| !v.planner.setup.copy && v.planner.path.is_none()));
        view.update(cx, |v, _| {
            assert!(!v.is_busy());
            v.planner.setup.pending = true;
            assert!(
                v.is_busy(),
                "Do not switch tools while connecting a library"
            );
        });
    }
}
