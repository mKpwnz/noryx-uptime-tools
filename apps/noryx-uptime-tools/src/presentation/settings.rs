use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Section {
    General,
    Installation,
    Saves,
    RackStudio,
    About,
}

impl Section {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Installation => "Game & mods",
            Self::Saves => "Save protection",
            Self::RackStudio => "Rack Studio",
            Self::About => "About",
        }
    }
}

impl Manager {
    fn preferences_heading(&self, label: &'static str) -> Div {
        self.ui
            .label(label, TEXT, 15.)
            .font_weight(FontWeight::SEMIBOLD)
            .mb_3()
    }
    fn general_settings(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let appearance = self.select_button(select::Target::Appearance, cx);
        div()
            .child(self.library_settings(cx))
            .child(self.preferences_heading("Appearance").mt_6())
            .child(
                ui.row(
                    "Appearance",
                    "System follows the light or dark preference of your device.",
                    appearance,
                )
                .rounded(px(4.)),
            )
            .child(ui.info_row(
                "Application language",
                "English is currently available.",
                "English",
            ))
            .child(self.preferences_heading("Mod previews").mt_6())
            .child(
                ui.row(
                    "Workshop previews",
                    "Display cached Steam Workshop images beside mods.",
                    ui.switch("toggle-avatars", self.avatars_enabled, !self.is_busy())
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.is_busy() {
                                return;
                            }
                            this.avatars_enabled = !this.avatars_enabled;
                            this.remember_preferences();
                            if this.avatars_enabled {
                                this.load_avatars(cx);
                            }
                            cx.notify();
                        })),
                )
                .rounded(px(4.)),
            )
    }

    fn rack_preferences(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        div()
            .child(self.preferences_heading("Designer defaults"))
            .child(
                ui.row(
                    "Rack Studio default view",
                    "Start each rack in this view. Custom changes stay in the designer.",
                    self.select_button(select::Target::RackView, cx),
                )
                .rounded(px(4.)),
            )
            .child(
                ui.row(
                    "Rack Studio · 2D labels",
                    "Show device names by default in the layout.",
                    ui.switch(
                        "settings-rack-labels",
                        self.preferences.rack_labels.unwrap_or(true),
                        !self.is_busy(),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.is_busy() {
                            this.preferences.rack_labels_3d = Some(this.preferences.labels_3d());
                            this.preferences.rack_labels =
                                Some(!this.preferences.rack_labels.unwrap_or(true));
                            this.update_rack_defaults();
                            this.remember_preferences();
                            cx.notify();
                        }
                    })),
                )
                .rounded(px(4.)),
            )
            .child(
                ui.row(
                    "Rack Studio · 3D labels",
                    "Show device names by default in 3D views.",
                    ui.switch(
                        "settings-rack-labels-3d",
                        self.preferences.labels_3d(),
                        !self.is_busy(),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.is_busy() {
                            this.preferences.rack_labels_3d = Some(!this.preferences.labels_3d());
                            this.update_rack_defaults();
                            this.remember_preferences();
                            cx.notify();
                        }
                    })),
                )
                .rounded(px(4.)),
            )
    }

    fn installation_settings(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let game = self.discovery.game.as_ref().map_or_else(
            || "Not detected".into(),
            |path| crate::platform::display_path(path),
        );
        let mut content = div()
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(self.preferences_heading("Uptime installation"))
            .child(
                ui.row(
                    "Uptime installation",
                    game,
                    ui.icon_button(
                        "choose-game",
                        noryx_ui::icons::IconName::FolderOpen,
                        "Change",
                        false,
                        !self.is_busy(),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        if !this.is_busy() {
                            this.choose_folder(true, window, cx);
                        }
                    })),
                )
                .rounded(px(4.))
                .mb_0(),
            );
        if let Some(path) = &self.preferences.game_folder {
            let label = if self.discovery.game.as_ref() == Some(path) {
                "Preferred installation"
            } else {
                "Preferred installation unavailable"
            };
            content = content.child(
                ui.row(
                    label,
                    crate::platform::display_path(path),
                    ui.icon_button(
                        "auto-game",
                        noryx_ui::icons::IconName::Refresh,
                        "Use automatic detection",
                        false,
                        !self.is_busy() && !self.has_editor_changes(),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.is_busy() || this.has_editor_changes() {
                            return;
                        }
                        let mut next = this.preferences.clone();
                        next.game_folder = None;
                        if let Err(error) = next.save() {
                            this.fail(error);
                            cx.notify();
                            return;
                        }
                        this.preferences = next;
                        this.creator.invalidate();
                        this.refresh(cx);
                    })),
                )
                .rounded(px(4.))
                .mb_0(),
            );
        }
        for path in self
            .discovery
            .mods
            .iter()
            .filter(|p| !self.preferences.custom_mod_locations.contains(p))
        {
            content = content.child(
                ui.row(
                    "Mod search location",
                    crate::platform::display_path(path),
                    ui.read_only("Detected"),
                )
                .rounded(px(4.))
                .mb_0(),
            );
        }
        for (i, path) in self
            .preferences
            .custom_mod_locations
            .iter()
            .take(16)
            .enumerate()
        {
            let custom = path.clone();
            content = content.child(
                ui.row(
                    "Custom mod location",
                    crate::platform::display_path(path),
                    ui.icon_button(
                        ("remove-mod-location", i),
                        noryx_ui::icons::IconName::Trash,
                        "Remove",
                        false,
                        !self.is_busy(),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Err(error) = this.remove_mod_location(&custom, cx) {
                            this.fail(error);
                            cx.notify();
                        }
                    })),
                )
                .rounded(px(4.))
                .mb_0(),
            );
        }
        content = content.when(self.error, |content| {
            content.child(ui.label(self.status.clone(), 0xF59290, noryx_ui::FONT_META))
        });
        content.child(
            ui.island()
                .p_4()
                .flex()
                .gap_2()
                .child(
                    ui.icon_button(
                        "add-mod-root",
                        noryx_ui::icons::IconName::FolderAdd,
                        "Add mod location",
                        false,
                        !self.is_busy(),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        if !this.is_busy() {
                            this.choose_folder(false, window, cx);
                        }
                    })),
                )
                .child(
                    ui.icon_button(
                        "redetect-game",
                        noryx_ui::icons::IconName::Refresh,
                        "Detect again",
                        false,
                        !self.is_busy(),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
                ),
        )
    }

    fn save_settings(&self) -> Div {
        let ui = self.ui;
        div().child(self.preferences_heading("Information · Read only")).child(ui.row("Save library", crate::platform::display_path(&self.discovery.saves_dir), ui.read_only(format!("{} snapshots", self.discovery.saves.len()))).rounded(px(4.)))
            .child(ui.row("Original saves", "Variants are created beside the original. Existing files are never overwritten.", ui.read_only("Protected")).rounded(px(4.)))
            .child(ui.row("Verified backups", "Each variant includes a verified source backup, preserved thread metadata and migration receipt.", ui.read_only("Always on")).rounded(px(4.)))
            .child(ui.row("Removal checks", "Equipment references, scenario ownership and dependencies block unsafe removal.", ui.read_only("Always on")).rounded(px(4.)))
    }

    fn about_settings(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        div()
            .child(ui.row(
                "NORYX | Uptime Tools",
                format!(
                    "Version {} · {}",
                    env!("CARGO_PKG_VERSION"), crate::platform::platform_label()
                ),
                ui.read_only("Community utility"),
            ).rounded(px(4.)))
            .child(self.updates_settings(cx))
            .child(ui.row("Open-source licenses", "Download the complete license texts for this version from GitHub.", ui.icon_button("view-licenses", noryx_ui::icons::IconName::ExternalLink, "View licenses", false, !self.is_busy()).on_click(cx.listener(|this, _, window, cx| { cx.open_url(&crate::licensing::download_url()); this.license_download_notice(window, cx); }))).rounded(px(4.)))

            .child(ui.row(
                "Sandbox creator",
                "Create a new empty native world with map, starting cash, seed and automatic EDD/line profiles.",
                ui.read_only("Available"),
            ).rounded(px(4.)))
    }

    pub(super) fn settings_sidebar(&self, cx: &Context<Self>) -> noryx_ui::sidebar::Sidebar {
        let ui = self.ui;
        use noryx_ui::sidebar::{Sidebar, SidebarItem};
        let categories = Sidebar::new(
            "settings-navigation",
            &self.scrolls[scrollbars::Area::SettingsNav as usize],
        )
        .width(self.nav_width())
        .header(ui.workspace_title(
            noryx_ui::icons::IconName::Settings02,
            "Settings",
            "Uptime Tools",
        ));
        let mut application =
            noryx_ui::sidebar::SidebarGroup::new("application-options", "Application");

        for (index, section) in [
            Section::General,
            Section::Installation,
            Section::Saves,
            Section::RackStudio,
            Section::About,
        ]
        .into_iter()
        .enumerate()
        {
            let icon = match section {
                Section::General => "settings.svg",
                Section::Installation => "mods.svg",
                Section::Saves => "shield.svg",
                Section::RackStudio => "mods.svg",
                Section::About => "info.svg",
            };
            application = application.item(
                SidebarItem::new(
                    SharedString::from(format!("settings-{index}")),
                    section.name(),
                )
                .icon_path(if section == Section::RackStudio {
                    noryx_ui::icons::IconName::ServerStack01.path()
                } else {
                    icon.into()
                })
                .selected(self.page == Page::Settings && self.settings_section == section)
                .disabled(self.is_busy())
                .on_click(cx.listener(move |this, _, window, cx| {
                    if this.is_busy() || this.header.dragged {
                        return;
                    }
                    if this.page != Page::Settings {
                        this.previous_settings = None;
                        this.settings_started = None;
                        this.settings_section = section;
                        this.scroll_to_start(scrollbars::Area::Settings);
                        this.navigate(Page::Settings, window, cx);
                    } else if this.settings_section != section {
                        this.previous_settings = Some(this.settings_section);
                        this.settings_started = Some(std::time::Instant::now());
                        this.select.dismiss = true;
                        this.focus.focus(window);
                        this.settings_section = section;
                        this.scroll_to_start(scrollbars::Area::Settings);
                        cx.notify();
                    }
                })),
            );
        }
        categories.group(application).group({
            use noryx_ui::icons::IconName;
            noryx_ui::sidebar::SidebarGroup::new("maintenance-options", "Maintenance").item(
                SidebarItem::new("settings-updates", "Updates")
                    .icon(IconName::Download01)
                    .selected(self.page == Page::Updates)
                    .disabled(self.is_busy())
                    .on_click(cx.listener(|this, _, w, cx| this.navigate(Page::Updates, w, cx))),
            )
        })
    }

    pub(super) fn settings_page(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .gap_2()
            .child(self.settings_sidebar(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .gap_2()
                    .child(ui.page_title(self.settings_section.name(), "Application settings"))
                    .child(
                        self.scroller(
                            scrollbars::Area::Settings,
                            div()
                                .id("settings-content")
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .overflow_y_scroll()
                                .child(motion::crossfade(
                                    self.previous_settings
                                        .filter(|_| motion::active(self.settings_started))
                                        .map(|section| {
                                            self.settings_content(section, cx).into_any_element()
                                        }),
                                    self.settings_content(self.settings_section, cx)
                                        .into_any_element(),
                                    self.settings_started,
                                    ui.rgb(BG),
                                    false,
                                )),
                            cx,
                        )
                        .rounded(px(8.))
                        .bg(ui.rgb(BG))
                        .overflow_hidden(),
                    ),
            )
    }
}

impl Manager {
    fn settings_content(&self, section: Section, cx: &Context<Self>) -> Div {
        let content = match section {
            Section::General => self.general_settings(cx),
            Section::Installation => self.installation_settings(cx),
            Section::Saves => self.save_settings(),
            Section::RackStudio => self.rack_preferences(cx),
            Section::About => self.about_settings(cx),
        };
        div().w_full().px_5().py_4().child(content)
    }
}
