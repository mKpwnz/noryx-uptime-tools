//! Shared launchpad, menu and compact status-bar surfaces. No application commands.
use crate::*;
use gpui::{prelude::*, *};

pub const STATUS_ITEM_HEIGHT: f32 = 24.;
pub const STATUS_BAR_HEIGHT: f32 = STATUS_ITEM_HEIGHT + 16.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StatusTone {
    Green,
    Red,
    Blue,
    Yellow,
}
impl StatusTone {
    pub fn colors(self) -> (u32, u32) {
        match self {
            Self::Green => (0x1B6B42, 0xFFFFFF),
            Self::Red => (0xA8323E, 0xFFFFFF),
            Self::Blue => (0x096FAA, 0xFFFFFF),
            Self::Yellow => (0xE2B747, 0x191A1E),
        }
    }
}
impl Theme {
    pub fn status_text(&self, title: impl Into<SharedString>) -> Div {
        div()
            .flex()
            .items_center()
            .h(px(STATUS_ITEM_HEIGHT))
            .line_height(px(16.2))
            .font_weight(FontWeight::NORMAL)
            .child(self.label(title, MUTED, FONT_SMALL))
    }
    pub fn status_bar(&self) -> Div {
        div()
            .h(px(STATUS_BAR_HEIGHT))
            .w_full()
            .flex_shrink_0()
            .px_3()
            .flex()
            .items_center()
            .gap_4()
    }
    pub fn status_group(&self) -> Div {
        div()
            .h(px(STATUS_ITEM_HEIGHT))
            .min_w_0()
            .flex()
            .items_center()
            .gap_4()
    }
    fn status_colors(&self, tone: Option<StatusTone>) -> (Hsla, Hsla) {
        tone.map_or((self.rgb(BG), self.color(MUTED)), |tone| {
            let (background, foreground) = tone.colors();
            (rgb(background).into(), rgb(foreground).into())
        })
    }
    /// A naturally sized field. Without an explicit tone it uses the standard island surface.
    pub fn status_badge(&self, label: impl Into<SharedString>, tone: Option<StatusTone>) -> Div {
        let (background, foreground) = self.status_colors(tone);
        div()
            .h(px(STATUS_ITEM_HEIGHT))
            .min_w_0()
            .px_2()
            .rounded(px(8.))
            .bg(background)
            .flex()
            .items_center()
            .overflow_hidden()
            .child(
                self.label(label, MUTED, FONT_SMALL)
                    .text_color(foreground)
                    .whitespace_nowrap()
                    .overflow_hidden(),
            )
    }
    /// The empty island takes the remaining width and yields it to occupied fields.
    pub fn status_spacer(&self) -> Div {
        div()
            .h(px(STATUS_ITEM_HEIGHT))
            .w(px(0.))
            .flex_1()
            .min_w_0()
            .rounded(px(8.))
            .bg(self.rgb(BG))
    }
}
#[cfg(test)]
mod tests {
    use super::StatusTone;
    use crate::{Accent, BG, Theme};
    #[test]
    fn unspecified_status_tone_uses_the_container_surface_in_both_themes() {
        for dark in [true, false] {
            let ui = Theme::new(dark, Accent::Blue);
            let (neutral, _) = ui.status_colors(None);
            let (colored, _) = ui.status_colors(Some(StatusTone::Green));
            assert_eq!(neutral, ui.rgb(BG));
            assert_ne!(colored, neutral);
        }
    }
    #[test]
    fn status_colors_keep_semantic_roles_and_readable_foregrounds() {
        assert_eq!(StatusTone::Yellow.colors().1, 0x191A1E);
        assert_eq!(StatusTone::Green.colors().1, 0xFFFFFF);
        assert_ne!(StatusTone::Red.colors().0, StatusTone::Green.colors().0);
        assert_ne!(StatusTone::Blue.colors().0, StatusTone::Yellow.colors().0);
    }
}
