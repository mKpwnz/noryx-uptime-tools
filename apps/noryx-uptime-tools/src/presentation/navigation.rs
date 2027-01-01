//! Direct tool tabs. Page actions remain on their respective tool surfaces.
use super::*;
impl Page {
    pub(super) fn tabs() -> &'static [Page] {
        &[
            Self::Home,
            Self::ModManager,
            Self::Scenarios,
            Self::Explorer,
            Self::Rack,
        ]
    }
    pub(super) fn navigation(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Home => ("menu-home", "Home", "noryx-icons/home-01.svg"),
            Self::ModManager => ("menu-mods", "Savegame editor", "noryx-icons/database.svg"),
            Self::Scenarios => ("menu-scenarios", "New run", "noryx-icons/play.svg"),
            Self::Sandbox => (
                "menu-sandbox",
                "Sandbox",
                "noryx-icons/maps-location-01.svg",
            ),
            Self::Rack => ("menu-planner", "Rack Studio", "noryx-icons/cube.svg"),
            Self::Explorer => ("menu-explorer", "Mod Explorer", "noryx-icons/package.svg"),
            Self::Settings => ("menu-settings", "Settings", "noryx-icons/settings-01.svg"),
            Self::Diagnostics => (
                "menu-diagnostics",
                "Diagnostics",
                "noryx-icons/shield-01.svg",
            ),
            Self::Updates => ("menu-updates", "Updates", "noryx-icons/download-01.svg"),
        }
    }
}
impl Manager {
    pub(super) fn navigate(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() || self.header.dragged || !page.visible() {
            return;
        }
        self.sources_open = false;
        if self.page == Page::Rack && page != Page::Rack {
            self.pause_racks(cx);
        }
        if page != Page::Explorer {
            self.home.pending_model = None;
        }
        if page != Page::Explorer && self.explorer.selected().is_some() {
            self.choose_model(usize::MAX, 0, cx);
        }
        if page == Page::Settings {
            self.sync_designer_select(window, cx);
        }
        self.select.dismiss = true;
        self.editor.beta.clear_detail();
        self.focus.focus(window);
        if page == Page::Updates {
            self.show_updates(window, cx);
            return;
        }
        self.open_page(page);
        if page == Page::Scenarios {
            self.load_scenarios(cx);
        }
        if page == Page::Rack {
            self.open_racks(cx);
        }
        if page == Page::ModManager {
            self.open_editor_assets(cx);
        }
        if page == Page::Explorer {
            self.scan_explorer(cx);
        }
        if page == Page::Sandbox && !self.creator.is_loaded() {
            self.load_sandbox_options(cx);
        }
        cx.notify();
    }
}
#[cfg(test)]
mod tests {
    use super::Page;
    #[test]
    fn home_leads_tools_and_settings_and_updates_are_separate() {
        let visible: Vec<_> = Page::tabs()
            .iter()
            .copied()
            .filter(|page| page.visible())
            .collect();
        assert_eq!(visible.len(), 5);
        assert!(!visible.contains(&Page::Diagnostics));
        assert!(!visible.contains(&Page::Sandbox));
        assert!(visible.first() == Some(&Page::Home));
        assert!(!visible.contains(&Page::Settings));
        assert!(visible.contains(&Page::ModManager) && !visible.contains(&Page::Updates));
        assert_eq!(Page::Updates.navigation().0, "menu-updates");
    }
}
