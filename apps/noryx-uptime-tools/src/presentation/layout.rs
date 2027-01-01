use super::*;

pub(super) const NAV_WIDTH: f32 = 256.;
pub(super) const SIDEBAR_WIDTH: f32 = noryx_ui::SIDEBAR_WIDTH;
pub(super) fn compact_navigation(window: &Window) -> bool {
    window.viewport_size().width < px(1130.)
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
        }
        // Window-local control style. Detached designers keep their original controls.
        self.ui.0.islands = true;
        // Shared RenderOnce controls and nested inputs resolve the active
        // window's theme during layout, including switches to detached racks.
        if noryx_ui::Theme::get(cx) != self.ui.0 {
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
        let content = if self.error
            && self.library_page == LibraryPage::Snapshots
            && self.selected_run.is_some()
        {
            self.snapshots_panel(cx)
        } else {
            self.groups_panel(cx)
        };
        div()
            .w(px(self.nav_width()))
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
    fn synthetic_update() -> crate::update::Release {
        let name = "noryx-uptime-tools-v0.1.4-windows-x64.exe";
        crate::update::parse_release(&serde_json::json!({
                    "tag_name":"v0.1.4", "draft":false,"prerelease":false,
                    "assets":[{"name":name,"state":"uploaded","size":1024,
                    "browser_download_url":format!("https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.4/{name}"),
                    "digest":format!("sha256:{}","0".repeat(64))}]
                }),"0.1.3").unwrap().unwrap()
    }
    #[cfg(windows)]
    #[gpui::test]
    fn tools_startup_labels_fit_with_and_without_update(cx: &mut gpui::TestAppContext) {
        use gpui::{IntoElement, size};
        let (view, cx) = crate::presentation::editor_regression::fixture(cx);
        for update in [false, true] {
            if update {
                let release = synthetic_update();
                view.update(cx, |v, _| v.updater.available = Some(release));
            }
            for width in [
                900., 990., 1090., 1120., 1320., 1366., 1440., 1552., 1600., 1660., 1728., 1800.,
                1920., 2560.,
            ] {
                let height = match width as i32 {
                    1366 => 768.,
                    1920 => 1080.,
                    2560 => 1440.,
                    _ => 900.,
                };
                let bounds = size(px(width), px(height));
                cx.simulate_resize(bounds);
                cx.draw(point(px(0.), px(0.)), bounds, |_, _| {
                    view.clone().into_any_element()
                });
                if width >= 1600. || (!update && width >= 1440.) {
                    assert!(cx.debug_bounds("menu-mods").unwrap().size.width > px(95.));
                }
                let last = "menu-planner";
                assert!(cx.debug_bounds("menu-diagnostics").is_none());
                let settings = cx.debug_bounds("menu-settings").unwrap();
                let source = cx.debug_bounds("source-update").unwrap();
                let caption = cx.debug_bounds("tools-window-controls").unwrap();
                let version = cx.debug_bounds("menu-updates").unwrap();
                assert_eq!(version.top(), px(height - 32.));
                assert_eq!(version.bottom(), px(height - 8.));
                assert_eq!(version.right(), px(width - 12.));
                assert_eq!(source.top(), px(15.));
                assert_eq!(caption.right(), px(width - 10.));
                assert!(
                    version.right() <= px(width),
                    "version={version:?} width={width}"
                );
                assert!(cx.debug_bounds("snapshot-hash-badge").unwrap().right() <= version.left());
                assert!(
                    cx.debug_bounds(last).unwrap().right() <= source.left()
                        && source.right() <= settings.left()
                        && settings.right() <= caption.left()
                        && caption.right() <= px(width),
                    "width={width}, update={update}, caption={caption:?}"
                );
            }
        }
    }
    #[cfg(windows)]
    #[gpui::test]
    fn home_footer_update_review_is_reversible(cx: &mut gpui::TestAppContext) {
        let (view, cx) = crate::presentation::editor_regression::fixture(cx);
        view.update(cx, |v, _| {
            let release = synthetic_update();
            v.updater.available = Some(release);
        });
        crate::presentation::editor_regression::draw(&view, cx);
        let update = cx.debug_bounds("menu-updates").unwrap();
        cx.simulate_click(update.center(), gpui::Modifiers::default());
        view.update(cx, |v, cx| {
            assert!(v.page == super::Page::Updates && !v.is_busy());
            v.cancel_update(cx);
            assert!(
                v.page == super::Page::ModManager && v.loaded.is_some() && v.has_editor_changes()
            );
        });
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
            (20., 57.),
        ] {
            assert!(header_drag_point(point(px(x), px(y)), 1120.));
        }
        for (x, y) in [(1109., 18.), (1006., 45.), (10., 64.), (-1., 10.)] {
            assert!(!header_drag_point(point(px(x), px(y)), 1120.));
        }
    }
}
