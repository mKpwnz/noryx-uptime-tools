//! In-memory GPUI integration; does not open a native window or discover player saves.
use super::{Manager, input, theme};
use crate::discovery::SaveEntry;
use gpui::{Focusable, IntoElement, TestAppContext, WindowAppearance, point, px, size};

#[gpui::test]
fn typing_filters_the_real_sidebar_immediately_and_clearing_restores_entries(
    cx: &mut TestAppContext,
) {
    cx.update(input::bind);
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut manager = Manager::with_preferences(
            window,
            cx,
            WindowAppearance::Dark,
            theme::Preferences::default(),
        );
        manager.applied_caption = Some(manager.preferences.appearance.dark(window.appearance()));
        manager
    });
    view.update(cx, |this, _| {
        this.page = super::Page::ModManager;
        this.library_search_open = true;
        for (index, name) in ["Campus Build", "Garage Lab"].into_iter().enumerate() {
            this.discovery.saves.push(SaveEntry {
                path: format!("synthetic-{index}.save").into(),
                label: name.into(),
                modified_secs: 0,
                name: name.into(),
                thread_id: name.into(),
                thread_name: name.into(),
                scenario: "Sandbox".into(),
                site: if index == 0 { "Campus" } else { "Garage" }.into(),
                cash: Some(1000.),
                day: Some(1),
                modded: Some(false),
                customer_count: None,
            });
        }
    });
    cx.draw(point(px(0.), px(0.)), size(px(1440.), px(900.)), |_, _| {
        view.clone().into_any_element()
    });
    cx.update(|window, cx| view.read(cx).library_search.focus_handle(cx).focus(window));
    for (query, expected) in [
        ("campus", "Campus Build"),
        ("GARAGE", "Garage Lab"),
        ("missing", "No matching savegames."),
    ] {
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input(query);
        cx.update(|_, cx| noryx_ui::text::TextAudit::enable(cx));
        cx.update(|_, cx| noryx_ui::text::TextAudit::clear(cx));
        cx.draw(point(px(0.), px(0.)), size(px(1440.), px(900.)), |_, _| {
            view.clone().into_any_element()
        });
        let records = cx.update(|_, cx| noryx_ui::text::TextAudit::take(cx));
        assert!(
            records.iter().any(|label| label.text == expected),
            "Sidebar did not update for {query}"
        );
        view.read_with(cx, |this, _| {
            assert!(this.selected_run.is_none() && this.selected_save.is_none());
        });
    }
    cx.simulate_keystrokes("ctrl-a backspace");
    view.read_with(cx, |this, _| assert!(this.library_query.is_empty()));
    cx.update(|_, cx| noryx_ui::text::TextAudit::clear(cx));
    cx.draw(point(px(0.), px(0.)), size(px(1440.), px(900.)), |_, _| {
        view.clone().into_any_element()
    });
    let records = cx.update(|_, cx| noryx_ui::text::TextAudit::take(cx));
    assert!(records.iter().any(|label| label.text == "Campus Build"));
    assert!(records.iter().any(|label| label.text == "Garage Lab"));
}
