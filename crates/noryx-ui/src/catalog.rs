//! Optional advanced GPUI controls, themed centrally for every NORYX consumer.
//!
//! Consumers call `init` once, `apply_theme` when appearance changes, and use
//! `Root` as their window root for focus traversal, dialogs and notifications.
//! No replacement titlebar is installed. Native roots may adopt notifications independently.
use crate::{Theme, tokens::*};
use gpui::{App, Window, px};
pub use gpui_component as controls;
pub use gpui_component::Root;
/// Retained upstream Lucide/Feather notices; functional glyphs use crate::icons.
pub const ICON_NOTICES: &str = include_str!("../NOTICE-LUCIDE");

pub fn init(cx: &mut App) {
    controls::init(cx);
    controls::animation::set_popup_motion(
        cx,
        crate::motion::POPUP_FADE_DURATION,
        |surface, base, hover, enabled, highlighted| {
            use gpui::IntoElement;
            crate::motion::background(surface, base, hover, 0.)
                .hover_duration(crate::motion::OPTION_HOVER_DURATION)
                .active_hover(highlighted)
                .enabled(enabled)
                .into_any_element()
        },
    );
    controls::tooltip::set_provider(cx, crate::tooltip::attach);
}

pub fn apply_theme(ui: Theme, window: &mut Window, cx: &mut App) {
    let mode = if ui.dark {
        controls::ThemeMode::Dark
    } else {
        controls::ThemeMode::Light
    };
    controls::Theme::change(mode, Some(window), cx);
    style(ui, controls::Theme::global_mut(cx));
}

fn style(ui: Theme, target: &mut controls::Theme) {
    target.font_family = ui.font_family().into();
    // Root uses this value as the rem grid; retain the production 8 px gap scale.
    target.font_size = px(16.);
    target.radius = px(4.);
    target.radius_lg = px(8.);
    let colors = &mut target.colors;
    colors.background = ui.rgb(BG);
    colors.foreground = ui.rgb(TEXT);
    colors.border = ui.rgb(BORDER);
    colors.input = ui.rgb(BORDER);
    colors.primary = ui.rgb(ACCENT);
    colors.primary_hover = ui.hover_fill(ui.rgb(ACCENT));
    colors.primary_active = ui.rgb(0x066CB2);
    colors.primary_foreground = ui.rgb(if ui.dark { SIDEBAR } else { 0xFFFFFF });
    colors.ring = ui.rgb(ACCENT);
    colors.caret = ui.rgb(ACCENT);
    colors.accent = ui.rgb(ACCENT_BG);
    colors.accent_foreground = ui.rgb(ACCENT_TEXT);
    colors.secondary = ui.rgb(SURFACE);
    colors.secondary_hover = ui.rgb(HOVER);
    colors.secondary_active = ui.rgb(ACCENT_BG);
    colors.secondary_foreground = ui.rgb(TEXT);
    colors.muted = ui.rgb(SURFACE);
    colors.muted_foreground = ui.rgb(MUTED);
    colors.popover = ui.rgb(if ui.dark { 0x242933 } else { BG });
    colors.popover_foreground = ui.rgb(TEXT);
    colors.selection = ui.rgb(ACCENT_BG);
    colors.list = ui.rgb(BG);
    colors.list_hover = ui.rgb(HOVER);
    colors.list_active = ui.rgb(if ui.dark { 0x303845 } else { HOVER });
    colors.list_active_border = ui.rgb(HOVER);
    colors.list_even = ui.rgb(SURFACE);
    colors.list_head = ui.rgb(SURFACE);
    colors.table = ui.rgb(BG);
    colors.table_head = ui.rgb(if ui.dark { 0x2b323e } else { SURFACE });
    colors.table_head_foreground = ui.rgb(TEXT);
    colors.table_hover = ui.rgb(if ui.dark { 0x282f39 } else { HOVER });
    colors.table_active = ui.rgb(ACCENT_BG);
    colors.table_active_border = ui.rgb(ACCENT_BG);
    colors.table_even = ui.rgb(if ui.dark { 0x20242c } else { SURFACE });
    colors.table_row_border = ui.rgb(BG);
    colors.tab = ui.rgb(BG);
    colors.tab_bar = ui.rgb(BG);
    colors.tab_bar_segmented = ui.rgb(SIDEBAR);
    colors.tab_active = ui.rgb(HOVER);
    colors.tab_active_foreground = ui.rgb(TEXT);
    colors.tab_foreground = ui.rgb(MUTED);
    colors.accordion = ui.rgb(SURFACE);
    colors.accordion_hover = ui.rgb(0x2C2C32);
    colors.progress_bar = ui.rgb(ACCENT);
    colors.slider_bar = ui.rgb(ACCENT);
    colors.slider_thumb = ui.rgb(TEXT);
    colors.skeleton = ui.rgb(SURFACE);
    colors.scrollbar = ui.rgb(BG);
    colors.scrollbar_thumb = ui.rgb(0x535566);
    colors.scrollbar_thumb_hover = ui.rgb(MUTED);
    colors.description_list_label = ui.rgb(SURFACE);
    colors.description_list_label_foreground = ui.rgb(MUTED);
    colors.group_box = ui.rgb(SURFACE);
    colors.group_box_foreground = ui.rgb(TEXT);
    colors.link = ui.rgb(ACCENT_TEXT);
    colors.link_hover = ui.rgb(ACCENT);
    colors.link_active = ui.rgb(ACCENT_TEXT);
    colors.title_bar = ui.rgb(SIDEBAR);
    colors.title_bar_border = ui.rgb(BORDER);
    colors.window_border = ui.rgb(BORDER);
    colors.info = ui.rgb(if ui.dark { 0x73C7FF } else { 0x075C94 });
    colors.success = ui.rgb(if ui.dark { 0x8DE4B3 } else { 0x17643A });
    colors.warning = ui.rgb(if ui.dark { 0xFFDB7E } else { 0x775600 });
    colors.danger = ui.rgb(if ui.dark { 0xFFB4BA } else { 0xA2293A });
    let filled_foreground = ui.rgb(if ui.dark { 0x09090B } else { 0xFFFFFF });
    colors.info_foreground = filled_foreground;
    colors.success_foreground = filled_foreground;
    colors.warning_foreground = filled_foreground;
    colors.danger_foreground = filled_foreground;
}

impl From<crate::ControlSize> for controls::Size {
    fn from(size: crate::ControlSize) -> Self {
        match size {
            crate::ControlSize::XSmall => Self::XSmall,
            crate::ControlSize::Small => Self::Small,
            crate::ControlSize::Default => Self::Medium,
            crate::ControlSize::Large => Self::Large,
            crate::ControlSize::XLarge => Self::XLarge,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Accent, Typography};
    #[test]
    fn native_and_advanced_controls_share_the_same_metrics() {
        for size in crate::ControlSize::ALL {
            let advanced: controls::Size = size.into();
            assert_eq!(advanced.control_height(), px(size.height()));
            assert_eq!(advanced.control_font(), px(size.font()));
            assert_eq!(advanced.input_px(), px(size.horizontal_padding()));
        }
        assert_eq!(crate::ControlSize::Default.height(), crate::CONTROL_HEIGHT);
    }
    #[test]
    fn embedded_control_icons_are_available_without_external_files() {
        use gpui::AssetSource;
        let assets = crate::Assets;
        for path in [
            "icons/check.svg",
            "icons/user.svg",
            "icons/chevron-down.svg",
        ] {
            let bytes = assets
                .load(path)
                .expect("Embedded icon lookup")
                .expect("Embedded icon");
            assert!(
                std::str::from_utf8(&bytes)
                    .expect("SVG text")
                    .contains("<svg")
            );
        }
        let icons = assets.list("icons/").expect("Embedded icon index");
        assert!(!icons.is_empty());
        assert!(icons.iter().all(|path| path.starts_with("icons/")));
    }
    #[test]
    fn notifications_allow_reading_time_overrides_and_persistent_messages() {
        use controls::notification::Notification;
        use std::time::Duration;
        assert_eq!(
            Notification::info("Info").auto_hide_duration(),
            Some(Duration::from_secs(8))
        );
        assert_eq!(
            Notification::warning("Warning").auto_hide_duration(),
            Some(Duration::from_secs(12))
        );
        assert_eq!(
            Notification::error("Error").auto_hide_duration(),
            Some(Duration::from_secs(15))
        );
        assert_eq!(
            Notification::success("word ".repeat(256)).auto_hide_duration(),
            Some(Duration::from_secs(30))
        );
        assert_eq!(
            Notification::new()
                .duration(Duration::ZERO)
                .auto_hide_duration(),
            Some(Duration::from_secs(1))
        );
        assert_eq!(
            Notification::new()
                .duration(Duration::from_secs(900))
                .auto_hide_duration(),
            Some(Duration::from_secs(300))
        );
        assert_eq!(
            Notification::new().autohide(false).auto_hide_duration(),
            None
        );
    }

    #[test]
    fn adapter_uses_noryx_tokens_in_both_appearances() {
        for dark in [false, true] {
            for typography in [Typography::Exo2, Typography::System] {
                let ui = Theme::new(dark, Accent::Blue).with_typography(typography);
                let mut target = controls::Theme::default();
                style(ui, &mut target);
                assert_eq!(target.primary, ui.rgb(ACCENT));
                assert_eq!(target.table_active, ui.rgb(ACCENT_BG));
                assert_eq!(target.popover_foreground, ui.rgb(TEXT));
                assert_eq!(target.font_family.as_ref(), ui.font_family());
                assert_eq!(target.radius, px(4.));
                assert_eq!(target.font_size, px(16.));
            }
        }
    }
}

mod kind;
pub use kind::Kind;

pub mod color_editor;
pub mod data_table;
pub mod table_model;

pub mod color_model;

pub mod dialog;

mod backdrop;
pub mod sheet;

pub mod notifications;
