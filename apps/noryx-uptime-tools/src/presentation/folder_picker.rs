//! A portable folder chooser, independent of the Linux desktop portal service.
use super::*;
use anyhow::{Context as _, ensure};

pub(super) struct Picker {
    pub(super) game: bool,
    pub(super) references: bool,
    path: PathBuf,
    input: Entity<input::TextInput>,
    pub(super) folders: Vec<PathBuf>,
    pub(super) error: Option<String>,
    pub(super) busy: bool,
    pub(super) sequence: u64,
    focus: FocusHandle,
}

fn read_directory(path: &std::path::Path) -> Result<(PathBuf, Vec<PathBuf>)> {
    ensure!(path.is_absolute(), "Enter an absolute folder path");
    let path = path.canonicalize().context("Folder is unavailable")?;
    ensure!(path.is_dir(), "Select a folder, not a file");
    let mut folders = Vec::new();
    for entry in std::fs::read_dir(&path)?.take(4096) {
        let entry = entry?;
        if entry.path().is_dir() {
            folders.push(entry.path());
        }
    }
    folders.sort_by_cached_key(|path| {
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    });
    folders.truncate(256);
    Ok((path, folders))
}

impl Manager {
    pub(super) fn open_folder_picker(
        &mut self,
        game: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = if game {
            self.discovery.game.clone()
        } else {
            self.discovery.mods.first().cloned()
        }
        .or_else(|| {
            std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(PathBuf::from)
        })
        .unwrap_or_else(|| PathBuf::from("/"));
        let focus = cx.focus_handle();
        focus.focus(window);
        self.folder_picker = Some(Picker {
            game,
            references: false,
            path: path.clone(),
            input: cx.new(|cx| input::TextInput::new(cx, &crate::platform::display_path(&path))),
            folders: Vec::new(),
            error: None,
            busy: false,
            sequence: 0,
            focus,
        });
        self.error = false;
        self.load_picker_path(path, cx);
    }

    fn load_picker_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some(picker) = &mut self.folder_picker else {
            return;
        };
        self.folder_sequence = self.folder_sequence.wrapping_add(1);
        let sequence = self.folder_sequence;
        picker.sequence = sequence;
        picker.busy = true;
        picker.error = None;
        let task = cx.background_spawn(async move { read_directory(&path) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            drop(this.update(cx, |this, cx| {
                let Some(picker) = this
                    .folder_picker
                    .as_mut()
                    .filter(|picker| picker.sequence == sequence)
                else {
                    return;
                };
                picker.busy = false;
                match result {
                    Ok((path, folders)) => {
                        picker.input.update(cx, |input, cx| {
                            input.set_value(&crate::platform::display_path(&path), cx)
                        });
                        picker.path = path;
                        picker.folders = folders;
                        this.scroll_to_start(scrollbars::Area::FolderPicker);
                    }
                    Err(error) => picker.error = Some(format!("{error:#}")),
                }
                cx.notify();
            }));
        })
        .detach();
        cx.notify();
    }

    fn browse_picker_input(&mut self, cx: &mut Context<Self>) {
        let Some(picker) = self.folder_picker.as_ref().filter(|picker| !picker.busy) else {
            return;
        };
        let path = PathBuf::from(picker.input.read(cx).value());
        self.load_picker_path(path, cx);
    }

    fn confirm_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picker) = self.folder_picker.as_ref().filter(|picker| !picker.busy) else {
            return;
        };
        let path = PathBuf::from(picker.input.read(cx).value());
        if picker.references {
            if path.is_absolute() && path.is_dir() {
                self.folder_picker = None;
                self.focus.focus(window);
                self.set_references(Some(path), cx);
            } else if let Some(picker) = &mut self.folder_picker {
                picker.error = Some("Choose an existing model folder".into());
            }
            cx.notify();
            return;
        }
        let game = picker.game;
        match self.apply_folder(path, game, cx) {
            Ok(()) => {
                self.folder_picker = None;
                self.focus.focus(window);
                if let Some(path) = self.selected_save.clone() {
                    self.select(path, cx);
                }
            }
            Err(error) => {
                if let Some(picker) = &mut self.folder_picker {
                    picker.error = Some(format!("{error:#}"));
                }
            }
        }
        cx.notify();
    }

    pub(super) fn apply_folder(
        &mut self,
        path: PathBuf,
        game: bool,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        ensure!(
            path.is_absolute() && path.is_dir(),
            "Choose an existing folder"
        );
        let path = path.canonicalize()?;
        ensure!(
            !self.has_editor_changes(),
            "Save or undo pending editor changes before changing folders."
        );
        if game {
            let mut selected = crate::discovery::Discovery::default();
            ensure!(
                selected.select_game(&path),
                "Choose the Uptime installation containing the game and native SDK validator"
            );
            let mut next = self.preferences.clone();
            next.game_folder = selected.game.clone();
            next.save()?;
            self.preferences = next;
            self.creator.invalidate();
            self.discovery.game = selected.game;
            self.discovery.sdk = selected.sdk;
        } else {
            ensure!(
                !self.known_root(&path),
                "This mod location is already listed."
            );
            let mut next = self.preferences.clone();
            ensure!(
                self.discovery.mods.len() < 16,
                "At most 16 mod locations can be scanned."
            );
            next.custom_mod_locations.push(path.clone());
            next.save()?;
            self.preferences = next;
            self.discovery.mods.push(path);
        }
        self.locations_changed(cx);
        Ok(())
    }

    fn known_root(&self, path: &std::path::Path) -> bool {
        self.discovery
            .mods
            .iter()
            .any(|root| root == path || root.canonicalize().is_ok_and(|resolved| resolved == path))
    }

    pub(super) fn restore_custom_roots(&mut self) {
        for path in self.preferences.custom_mod_locations.iter().take(16) {
            if path.is_absolute() && !self.known_root(path) {
                self.discovery.mods.push(path.clone());
            }
        }
    }

    pub(super) fn remove_mod_location(
        &mut self,
        path: &std::path::Path,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        ensure!(
            !self.is_busy() && !self.has_editor_changes(),
            "Save or undo pending changes before changing folders."
        );
        let mut next = self.preferences.clone();
        ensure!(
            next.custom_mod_locations.iter().any(|p| p == path),
            "This location is detected automatically."
        );
        next.custom_mod_locations.retain(|p| p != path);
        next.save()?;
        self.preferences = next;
        if !self.discovery.mod_candidates.iter().any(|p| p == path) {
            self.discovery.mods.retain(|p| p != path);
        }
        self.locations_changed(cx);
        Ok(())
    }

    fn locations_changed(&mut self, cx: &mut Context<Self>) {
        self.start_index(cx);
        self.plan = None;
        self.status = "Folder selection updated.".into();
        self.error = false;
        // Reload only after the chooser has stopped blocking normal operations.
        if self.folder_picker.is_none()
            && let Some(path) = self.selected_save.clone()
        {
            self.select(path, cx);
        }
        cx.notify();
    }

    fn picker_rows(&self, cx: &Context<Self>) -> Stateful<Div> {
        let picker = self.folder_picker.as_ref().expect("Open chooser");
        let mut rows = div()
            .id("folder-entries")
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1();
        if picker.busy {
            return rows.child(self.ui.meta("Reading folders…"));
        }
        if picker.folders.is_empty() {
            rows = rows.child(self.ui.meta("No subfolders. You can select this folder."));
        }
        for (index, path) in picker.folders.iter().enumerate().take(256) {
            let target = path.clone();
            let title = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            rows =
                rows.child(
                    self.ui
                        .button(("folder-entry", index), format!("›  {title}"), false, true)
                        .w_full()
                        .justify_start()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.load_picker_path(target.clone(), cx)
                        })),
                );
        }
        rows
    }

    pub(super) fn folder_body(&self, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let picker = self.folder_picker.as_ref()?;
        let ui = self.ui;
        let parent = picker.path.parent().map(std::path::Path::to_path_buf);
        let mut body = div()
            .id("noryx-folder-dialog")
            .debug_selector(|| "noryx-folder-dialog".into())
            .h(px(400.))
            .max_h(relative(0.6))
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        ui.button(
                            "folder-parent",
                            "↑ Parent",
                            false,
                            parent.is_some() && !picker.busy,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(path) = &parent {
                                this.load_picker_path(path.clone(), cx);
                            }
                        })),
                    )
                    .child(div().flex_1().min_w_0().child(picker.input.clone()))
                    .child(
                        ui.icon_button(
                            "folder-go",
                            noryx_ui::icons::IconName::FolderOpen,
                            "Open",
                            false,
                            !picker.busy,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.browse_picker_input(cx))),
                    ),
            )
            .child(
                self.scroller(scrollbars::Area::FolderPicker, self.picker_rows(cx), cx)
                    .flex_1()
                    .min_h_0(),
            );
        if let Some(error) = &picker.error {
            body = body.child(ui.label(error.clone(), 0xF59290, noryx_ui::FONT_META));
        }
        body = body
            .child(ui.meta(
                "Select the current folder, or open a subfolder. Up to 256 subfolders are shown.",
            ))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        ui.button("folder-cancel", "Cancel", false, true)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.folder_picker = None;
                                this.focus.focus(window);
                                cx.notify();
                            })),
                    )
                    .child(
                        ui.icon_button(
                            "folder-confirm",
                            noryx_ui::icons::IconName::Folder01,
                            "Use this folder",
                            true,
                            !picker.busy,
                        )
                        .on_click(
                            cx.listener(|this, _, window, cx| this.confirm_picker(window, cx)),
                        ),
                    ),
            );
        Some(
            body.key_context("FolderPicker")
                .track_focus(&picker.focus)
                .on_action(cx.listener(|this, _: &CancelFolder, window, cx| {
                    this.folder_picker = None;
                    this.focus.focus(window);
                    cx.notify();
                }))
                .on_action(
                    cx.listener(|this, _: &BrowseFolder, _, cx| this.browse_picker_input(cx)),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::read_directory;
    #[test]
    fn chooser_lists_only_folders_and_reports_invalid_paths() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(root.join("A folder")).unwrap();
        std::fs::write(root.join("plain-file.txt"), b"fixture").unwrap();
        let (path, folders) = read_directory(&root).unwrap();
        assert_eq!(path, root.canonicalize().unwrap());
        assert_eq!(folders, vec![path.join("A folder")]);
        assert!(read_directory(&root.join("plain-file.txt")).is_err());
        assert!(read_directory(std::path::Path::new("relative")).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
