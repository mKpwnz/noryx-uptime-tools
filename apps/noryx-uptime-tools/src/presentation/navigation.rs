//! Direct tool tabs. Page actions remain on their respective tool surfaces.
use super::*;
impl Page {
    pub(super) fn tabs() -> &'static [Page] {
        &[
            Self::ModManager,
            Self::Sandbox,
            Self::Explorer,
            Self::Diagnostics,
            Self::Settings,
        ]
    }
    pub(super) fn navigation(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::ModManager => ("menu-mods", "Savegame editor", "mods.svg"),
            Self::Sandbox => ("menu-sandbox", "New sandbox", "map-garage.svg"),
            Self::Explorer => ("menu-explorer", "Mod Explorer", "mods.svg"),
            Self::Settings => ("menu-settings", "Settings", "settings.svg"),
            Self::Diagnostics => ("menu-diagnostics", "Diagnostics", "shield.svg"),
            Self::Updates => ("menu-updates", "Updates", "refresh.svg"),
        }
    }
}
impl Manager {
    pub(super) fn navigate(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() || self.header.dragged || !page.visible() {
            return;
        }
        self.select.dismiss = true;
        self.editor.beta.clear_detail();
        self.focus.focus(window);
        if page == Page::Updates {
            self.show_updates(window, cx);
            return;
        }
        self.open_page(page);
        if page == Page::Explorer {
            self.scan_explorer(false, cx);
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
    fn direct_navigation_keeps_settings_last_and_updates_are_conditional() {
        let visible: Vec<_> = Page::tabs()
            .iter()
            .copied()
            .filter(|page| page.visible())
            .collect();
        assert_eq!(
            visible.len(),
            if cfg!(feature = "diagnostics") { 5 } else { 4 }
        );
        assert!(visible.last() == Some(&Page::Settings));
        assert!(visible.contains(&Page::ModManager) && !visible.contains(&Page::Updates));
        assert_eq!(Page::Updates.navigation().0, "menu-updates");
    }
}
