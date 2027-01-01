//! Headless TestPlatform coverage; never discovers saves, downloads or installs an update.
use super::{Manager, Page, theme};
use gpui::{IntoElement, Modifiers, TestAppContext, WindowAppearance, point, px, size};
fn release() -> crate::update::Release {
    let notes = "# Changes\n\n## Compatibility\n\n- Read **new saves**.\n- Visit [GitHub](https://github.com/mKpwnz/noryx-uptime-tools).\n".repeat(16);
    crate::update::parse_release(&serde_json::json!({
        "tag_name": "v0.1.4", "draft": false, "prerelease": false, "body": notes,
        "assets": [{"name": "noryx-uptime-tools-linux-x64.AppImage", "state": "uploaded",
            "browser_download_url": "https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.4/noryx-uptime-tools-linux-x64.AppImage",
            "digest": format!("sha256:{}", "0".repeat(64)), "size": 1024}]
    }), "0.1.3").unwrap().unwrap()
}
#[gpui::test]
fn direct_update_navigation_preserves_caption_space_and_opens_the_update_page(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        Manager::with_preferences(
            window,
            cx,
            WindowAppearance::Dark,
            theme::Preferences::default(),
        )
    });
    view.update(cx, |this, _| {
        this.page = Page::ModManager;
        this.updater.available = Some(release());
    });
    for width in [
        900., 1050., 1120., 1280., 1440., 1552., 1600., 1660., 1728., 1800., 1920.,
    ] {
        cx.simulate_resize(size(px(width), px(900.)));
        cx.draw(point(px(0.), px(0.)), size(px(width), px(900.)), |_, _| {
            view.clone().into_any_element()
        });
        let update = cx.debug_bounds("menu-updates").expect("Updates tab");
        if width >= 1600. {
            assert!(cx.debug_bounds("menu-mods").unwrap().size.width > px(95.));
        }
        let settings = cx.debug_bounds("menu-settings").expect("Settings tab");
        let caption = cx
            .debug_bounds("tools-window-controls")
            .expect("Caption controls");
        let bar = cx
            .debug_bounds("tools-status-bar")
            .expect("Global status bar");
        let source = cx.debug_bounds("source-update").unwrap();
        assert!(
            source.right() <= settings.left()
                && settings.right() <= caption.left()
                && update.top() >= bar.top()
                && update.bottom() <= bar.bottom()
                && update.right() <= px(width)
        );
        assert!(
            caption.right() <= px(width),
            "Caption overflow: width={width}, caption={caption:?}"
        );
        assert_eq!(bar.size.height, px(noryx_ui::STATUS_BAR_HEIGHT));
        assert!(cx.debug_bounds("menu-file").is_none());
        assert!(cx.debug_bounds("tools-update-action").is_none());
        assert!(cx.debug_bounds("tools-update-badge").is_none());
    }
    let button = cx.debug_bounds("menu-updates").unwrap();
    cx.simulate_click(button.center(), Modifiers::default());
    view.read_with(cx, |this, _| {
        assert!(this.page == Page::Updates);
        assert!(!this.is_busy());
    });
    cx.simulate_resize(size(px(1440.), px(900.)));
    cx.draw(point(px(0.), px(0.)), size(px(1440.), px(900.)), |_, _| {
        view.clone().into_any_element()
    });
    let page = cx
        .debug_bounds("tools-update-page")
        .expect("Normal update page");
    let confirm = cx
        .debug_bounds("tools-update-confirm")
        .expect("Explicit confirmation");
    assert!(page.size.width > px(1000.) && confirm.bottom() <= page.bottom());
    let heading = cx
        .debug_bounds("markdown-block-0")
        .expect("Rendered Markdown heading");
    assert!(heading.size.height < px(60.) && heading.size.width > px(700.));
}
#[gpui::test]
fn update_review_keeps_target_frozen_and_back_preserves_snapshot_selection(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        Manager::with_preferences(
            window,
            cx,
            WindowAppearance::Dark,
            theme::Preferences::default(),
        )
    });
    view.update(cx, |this, _| {
        this.page = Page::Settings;
        this.selected_save = Some("synthetic.save".into());
        this.updater.available = Some(release());
    });
    cx.update(|window, cx| view.update(cx, |this, cx| this.request_update(window, cx)));
    view.update(cx, |this, _| {
        this.updater.available.as_mut().unwrap().version = "0.1.5".into();
        assert_eq!(
            this.updater.review.as_ref().unwrap().release.version,
            "0.1.4"
        );
        assert!(!this.updater.review.as_ref().unwrap().document.is_empty());
    });
    view.update(cx, |this, cx| this.cancel_update(cx));
    view.update(cx, |this, cx| {
        assert!(this.page == Page::Settings);
        assert_eq!(
            this.selected_save.as_deref(),
            Some(std::path::Path::new("synthetic.save"))
        );
        this.confirm_update(cx);
        assert!(this.operation.is_none());
    });
}
