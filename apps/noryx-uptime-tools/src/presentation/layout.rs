use super::*;

pub(super) const SIDEBAR_WIDTH: f32 = noryx_ui::SIDEBAR_WIDTH;
pub(super) const LIBRARY_HEADER_WIDTH: f32 = SIDEBAR_WIDTH + 8.;

// Keep full tool names when there is room. The optional update action
// uses its shorter label first, before all navigation becomes icon-only.
pub(super) fn compact_navigation(window: &Window, update: bool) -> bool {
    let extra = Page::tabs()
        .iter()
        .filter(|page| page.visible())
        .count()
        .saturating_sub(6);
    let reserved = if update { 112. } else { 0. };
    window.viewport_size().width < px(1320. + extra as f32 * 120. + reserved)
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum LibraryPage {
    #[default]
    Savegames,
    Snapshots,
}

impl LibraryPage {
    pub(super) fn available(self, has_savegame: bool) -> Self {
        if has_savegame { self } else { Self::Savegames }
    }
}

impl Manager {
    pub(super) fn remember_preferences(&mut self) {
        self.preferences.avatars = self.avatars_enabled;
        if let Err(error) = self.preferences.save() {
            self.status = format!("Could not save local preferences: {error:#}");
            self.error = true;
        }
    }

    pub(super) fn sync_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dark = self.preferences.appearance.dark(window.appearance());
        if dark != self.ui.dark || self.ui.typography != noryx_ui::Typography::Exo2 {
            self.ui = Ui(noryx_ui::Theme::new(dark, noryx_ui::Accent::Blue));
            self.ui.install(cx);
        }
        if self.applied_caption != Some(dark) {
            // Color attributes are optional on older Windows; native controls remain OS-owned.
            drop(crate::native_window::appearance(
                window,
                dark,
                self.ui.canvas(),
                self.ui.foreground(),
            ));
            self.applied_caption = Some(dark);
        }
    }

    pub(super) fn open_page(&mut self, page: Page) {
        if self.page != page {
            self.previous_page = Some(self.page);
            self.page_started = Some(std::time::Instant::now());
            self.page = page;
        }
    }

    pub(super) fn browse_library(&mut self, page: LibraryPage, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        let destination = page.available(self.selected_run.is_some());
        if self.library_page != destination {
            self.previous_library = Some(self.library_page);
            self.library_started = Some(std::time::Instant::now());
            self.library_page = destination;
            self.library_transition = self.library_transition.wrapping_add(1);
            cx.notify();
        }
    }

    pub(super) fn library_panel(&self, cx: &Context<Self>) -> Div {
        let page = self.library_page.available(self.selected_run.is_some());
        let panel = match page {
            LibraryPage::Savegames => self.groups_panel(cx),
            LibraryPage::Snapshots => self.snapshots_panel(cx),
        };
        let old = self
            .previous_library
            .filter(|_| motion::active(self.library_started))
            .map(|previous| match previous {
                LibraryPage::Savegames => self.groups_panel(cx).into_any_element(),
                LibraryPage::Snapshots => self.snapshots_panel(cx).into_any_element(),
            });
        let content = motion::crossfade(
            old,
            panel.into_any_element(),
            self.library_started,
            self.ui.rgb(SIDEBAR),
            true,
        );
        div()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_shrink_0()
            .overflow_hidden()
            .child(content)
    }
}

impl Manager {
    pub(super) fn press_header(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.header.press(event, window) {
            Ok(true) => cx.stop_propagation(),
            Ok(false) => {}
            Err(error) => self.fail(error),
        }
    }
    pub(super) fn move_header(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.header.move_pointer(event, window) {
            Ok(true) => cx.stop_propagation(),
            Ok(false) => {}
            Err(error) => self.fail(error),
        }
    }
}
#[cfg(test)]
fn header_drag_point(point: Point<Pixels>, width: f32) -> bool {
    noryx_ui::header::HeaderGesture::hit_test(point, width)
}

#[cfg(test)]
mod tests {
    use super::{LibraryPage, header_drag_point};
    #[test]
    fn snapshots_cannot_replace_the_savegame_list_without_a_selection() {
        assert_eq!(
            LibraryPage::Snapshots.available(false),
            LibraryPage::Savegames
        );
        assert_eq!(
            LibraryPage::Snapshots.available(true),
            LibraryPage::Snapshots
        );
        assert_eq!(
            LibraryPage::Savegames.available(true),
            LibraryPage::Savegames
        );
    }
    use gpui::{point, px};
    #[cfg(windows)]
    #[gpui::test]
    fn tools_startup_labels_fit_with_and_without_update(cx: &mut gpui::TestAppContext) {
        use gpui::{IntoElement, size};
        let (view, cx) = crate::presentation::editor_regression::fixture(cx);
        for update in [false, true] {
            if update {
                let name = "noryx-uptime-tools-v0.1.4-windows-x64.exe";
                let release = crate::update::parse_release(&serde_json::json!({
                    "tag_name":"v0.1.4", "draft":false,"prerelease":false,
                    "assets":[{"name":name,"state":"uploaded","size":1024,
                    "browser_download_url":format!("https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.4/{name}"),
                    "digest":format!("sha256:{}","0".repeat(64))}]
                }),"0.1.3").unwrap().unwrap();
                view.update(cx, |v, _| v.updater.available = Some(release));
            }
            for width in [1120., 1320., 1440., 1552., 1600., 1660., 1728., 1800.] {
                let bounds = size(px(width), px(900.));
                cx.simulate_resize(bounds);
                cx.draw(point(px(0.), px(0.)), bounds, |_, _| {
                    view.clone().into_any_element()
                });
                if width >= 1600. || (!update && width >= 1440.) {
                    assert!(cx.debug_bounds("menu-mods").unwrap().size.width > px(95.));
                }
                let last = if update {
                    "menu-updates"
                } else {
                    "menu-settings"
                };
                let source = cx.debug_bounds("source-update").unwrap();
                let caption = cx.debug_bounds("tools-window-controls").unwrap();
                assert!(
                    cx.debug_bounds(last).unwrap().right() <= source.left()
                        && source.right() <= caption.left()
                        && caption.right() <= px(width),
                    "width={width}, update={update}, caption={caption:?}"
                );
            }
        }
    }
    #[test]
    fn complete_header_drags_except_caption_buttons_and_content() {
        for (x, y) in [
            (0., 0.),
            (100., 16.),
            (350., 30.),
            (800., 2.),
            (1100., 50.),
            (1000., 0.),
            (1110., 36.),
            (20., 63.),
        ] {
            assert!(header_drag_point(point(px(x), px(y)), 1120.));
        }
        for (x, y) in [(1110., 16.), (1000., 8.), (10., 64.), (-1., 10.)] {
            assert!(!header_drag_point(point(px(x), px(y)), 1120.));
        }
    }
}
