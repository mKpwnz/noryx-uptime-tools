//! Shared button renderer; Theme convenience API is unchanged.
use crate::*;
use gpui::{prelude::*, *};

impl Theme {
    pub fn icon_button(
        &self,
        id: impl Into<ElementId>,
        glyph: crate::icons::IconName,
        title: impl Into<SharedString>,
        primary: bool,
        enabled: bool,
    ) -> Control {
        self.button(id, title, primary, enabled)
            .flex_row_reverse()
            .child(crate::icons::Icon::new(glyph).size(16.))
    }
    pub fn glyph_action(
        &self,
        id: impl Into<ElementId>,
        icon: crate::icons::IconName,
        enabled: bool,
    ) -> Control {
        self.button_variant(id, "", ButtonVariant::Ghost, ControlSize::Default, enabled)
            .w(px(32.))
            .px_0()
            .gap_0()
            .child(crate::icons::Icon::new(icon).size(16.))
    }
    pub fn refresh_button(&self, id: &'static str, enabled: bool) -> Control {
        div()
            .id(id)
            .size(px(32.))
            .rounded(px(4.))
            .flex()
            .items_center()
            .justify_center()
            .bg(self.rgb(SURFACE))
            .opacity(if enabled { 1. } else { 0.45 })
            .when(enabled, |button| button.cursor_pointer())
            .map(|element| {
                motion::background(
                    element,
                    self.rgb(SURFACE),
                    self.rgb(if enabled { 0x26272F } else { SURFACE }),
                    0.,
                )
            })
            .child(
                svg()
                    .path("refresh.svg")
                    .size(px(16.))
                    .text_color(self.rgb(TEXT)),
            )
            .enabled(enabled)
    }
    pub fn action(&self, id: String, text: &str, tone: Tone, enabled: bool) -> Control {
        let ui = *self;
        let soft = self.islands && self.dark && matches!(tone, Tone::Primary);
        let (background, foreground) = if soft {
            (0x173F5C, 0x8ED4FF)
        } else {
            tone.colors()
        };
        div()
            .id(SharedString::from(id))
            .h(px(CONTROL_HEIGHT))
            .px_3()
            .rounded(px(4.))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(if self.islands { 14. } else { FONT_BODY }))
            .font_weight(FontWeight::SEMIBOLD)
            .bg(ui.rgb(background))
            .when(soft && enabled, |b| {
                b.hover(|h| h.text_color(rgb(0xecf8ff)))
                    .active(|a| a.bg(rgb(0x134267)))
            })
            .when(!enabled, |b| b.opacity(0.65))
            .text_color(
                ui.color(if !soft && matches!(tone, Tone::Primary) && ui.dark {
                    SIDEBAR
                } else {
                    foreground
                }),
            )
            .when(enabled, |button| button.cursor_pointer())
            .map(|element| {
                let base = ui.rgb(background);
                motion::background(
                    element,
                    base,
                    if enabled && soft {
                        ui.rgb(0x205b83)
                    } else if enabled {
                        base.blend(ui.rgb(TEXT).opacity(0.08))
                    } else {
                        base
                    },
                    0.,
                )
            })
            .enabled(enabled)
            .child(SharedString::from(text.to_owned()))
    }
    pub fn button(
        &self,
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        primary: bool,
        enabled: bool,
    ) -> Control {
        self.button_variant(
            id,
            text,
            if primary {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            ControlSize::Default,
            enabled,
        )
    }
    pub fn catalog_filter(
        &self,
        id: impl Into<ElementId>,
        title: &'static str,
        count: usize,
        active: bool,
    ) -> Control {
        let base = self.rgb(if active { ACCENT_BG } else { SURFACE });
        let hover = if active && self.dark {
            rgb(0x245071).into()
        } else {
            self.rgb(HOVER)
        };
        let chip = div()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .px_1()
            .min_w(px(18.))
            .h(px(17.))
            .bg(self.rgb(BG))
            .text_size(px(11.))
            .text_color(self.rgb(if active { ACCENT_TEXT } else { MUTED }))
            .child(count.to_string());
        motion::background(
            div()
                .id(id)
                .flex_none()
                .flex()
                .items_center()
                .gap_1()
                .h(px(26.))
                .px(px(7.))
                .rounded(px(CONTROL_RADIUS))
                .text_size(px(12.5))
                .font_weight(FontWeight(550.))
                .text_color(self.rgb(if active { ACCENT_TEXT } else { TEXT }))
                .whitespace_nowrap()
                .cursor_pointer()
                .child(title)
                .child(chip),
            base,
            hover,
            0.,
        )
        .hover_duration(std::time::Duration::from_millis(100))
        .enabled(true)
    }
    pub fn smooth_toggle(
        &self,
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        selected: bool,
        size: ControlSize,
        enabled: bool,
    ) -> Control {
        let (base, hover, fg) = match (self.dark, selected && enabled) {
            (true, true) => (0x1d3b53, 0x245071, 0x8ed4ff),
            (true, false) => (0x353e4c, 0x465468, TEXT),
            (false, true) => (0xd5ecfc, 0xc0e1fc, 0x00568d),
            (false, false) => (0xe6eaf0, 0xd7dfea, 0x202534),
        };
        motion::background(
            div()
                .id(id)
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .h(px(size.height()))
                .px(px(size.horizontal_padding()))
                .rounded(px(CONTROL_RADIUS))
                .gap(px(8.))
                .text_size(px(size.font()))
                .font_weight(FontWeight(550.))
                .text_color(rgb(fg))
                .whitespace_nowrap()
                .opacity(if enabled { 1. } else { 0.52 })
                .when(enabled, |v| v.cursor_pointer().active(|a| a.bg(rgb(base))))
                .child(title.into()),
            rgb(base).into(),
            rgb(if enabled { hover } else { base }).into(),
            0.,
        )
        .hover_duration(std::time::Duration::from_millis(100))
        .enabled(enabled)
    }

    pub fn button_variant(
        &self,
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        variant: ButtonVariant,
        size: ControlSize,
        enabled: bool,
    ) -> Control {
        let entry = self.semantic(variant);
        let (palette_fill, palette_foreground) = entry.filled_colors(self.dark);
        let neutral = matches!(variant, ButtonVariant::Secondary | ButtonVariant::Ghost);
        let ghost = matches!(variant, ButtonVariant::Ghost);
        let fill = if ghost {
            self.rgb(BG).opacity(0.)
        } else if !enabled || neutral {
            self.rgb(SURFACE)
        } else {
            palette_fill
        };
        let text_color = if !enabled {
            self.color(MUTED).opacity(0.75)
        } else if neutral {
            self.rgb(TEXT)
        } else {
            palette_foreground
        };
        let hover = if enabled {
            if neutral {
                self.rgb(0x30313B)
            } else {
                self.hover_fill(fill)
            }
        } else {
            fill
        };
        let islands = self.dark && self.islands;
        let secondary = islands && variant == ButtonVariant::Secondary;
        let primary = islands && variant == ButtonVariant::Primary && self.accent == Accent::Blue;
        let (fill, hover, text_color) = if islands && !enabled && !ghost {
            (
                self.rgb(HOVER).opacity(0.82),
                self.rgb(HOVER).opacity(0.82),
                self.rgb(MUTED).opacity(0.82),
            )
        } else if secondary {
            (self.rgb(0x353e4c), self.rgb(0x465468), self.rgb(TEXT))
        } else if primary {
            (self.rgb(ACCENT), self.rgb(0x3dadf9), self.rgb(0x061523))
        } else {
            (fill, hover, text_color)
        };
        motion::background(
            div()
                .id(id)
                .flex_none()
                .h(px(size.height()))
                .when(secondary && enabled, |b| b.active(|a| a.bg(rgb(0x2b3441))))
                .when(primary && enabled, |b| {
                    b.active(|a| a.bg(rgb(0x007ecf)).text_color(rgb(0xffffff)))
                })
                .px(px(size.horizontal_padding()))
                .rounded(px(CONTROL_RADIUS))
                .gap(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(size.font()))
                .font_weight(if islands && neutral {
                    FontWeight(550.)
                } else if neutral {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::SEMIBOLD
                })
                .text_color(text_color)
                .whitespace_nowrap()
                .when(enabled, |view| view.cursor_pointer())
                .map(|button| {
                    let text = text.into();
                    button.when(!text.is_empty(), |button| button.child(text))
                }),
            fill,
            hover,
            0.,
        )
        .hover_duration(std::time::Duration::from_millis(100))
        .enabled(enabled)
    }
}
