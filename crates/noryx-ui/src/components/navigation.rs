//! Shared navigation renderer; Theme convenience API is unchanged.
use crate::*;
use gpui::{prelude::*, *};

impl Theme {
    pub fn segment_track(&self) -> Div {
        div()
            .flex_none()
            .flex()
            .items_center()
            .p(px(3.))
            .gap(px(2.))
            .rounded(px(6.))
            .bg(self.rgb(SIDEBAR))
    }

    pub fn segment(
        &self,
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        selected: bool,
        enabled: bool,
    ) -> Control {
        let base = self.rgb(if selected { HOVER } else { SIDEBAR });
        motion::background(
            div()
                .id(id)
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .h(px(if self.islands { 32. } else { 28. }))
                .px(px(if self.islands { 12. } else { 11. }))
                .rounded(px(4.))
                .opacity(if enabled { 1. } else { 0.5 })
                .when(enabled, |v| v.cursor_pointer())
                .child(
                    self.navigation_label(title, if selected { TEXT } else { MUTED }, 13.)
                        .font_weight(FontWeight(550.)),
                ),
            base,
            if enabled && !selected {
                self.rgb(0x30313B)
            } else {
                base
            },
            0.,
        )
        .enabled(enabled)
    }

    /// A compact accent action; unlike a selection row, it never fills its parent.
    pub fn navigation_action(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        icon: &'static str,
    ) -> Control {
        let base = self.rgb(ACCENT_BG).opacity(0.78);
        motion::background(
            div()
                .id(id)
                .w_auto()
                .flex_shrink_0()
                .h(px(34.))
                .px_3()
                .rounded(px(CONTROL_RADIUS))
                .flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .whitespace_nowrap()
                .child(
                    svg()
                        .path(icon)
                        .size(px(14.))
                        .flex_shrink_0()
                        .text_color(self.rgb(ACCENT_TEXT)),
                )
                .child(
                    self.navigation_label(label, ACCENT_TEXT, FONT_META)
                        .font_weight(FontWeight::MEDIUM),
                ),
            base,
            self.rgb(ACCENT_BG),
            0.,
        )
    }
    pub fn navigation_item(
        &self,
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        icon: &'static str,
        selected: bool,
    ) -> Control {
        self.navigation_surface(id, name, icon, selected, SIDEBAR)
    }

    pub fn navigation_surface(
        &self,
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        icon: &'static str,
        selected: bool,
        surface: u32,
    ) -> Control {
        let name = name.into();
        let base = self.rgb(if selected { HOVER } else { surface });
        motion::background(
            div()
                .id(id)
                .h(px(34.))
                .px_3()
                .rounded(px(CONTROL_RADIUS))
                .flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .when(!icon.is_empty(), |tab| {
                    tab.child(
                        svg()
                            .path(icon)
                            .size(px(if surface == BG { 17. } else { 16. }))
                            .text_color(self.rgb(if selected { ACCENT_TEXT } else { MUTED })),
                    )
                })
                .when(!name.is_empty(), |element| {
                    element.child(
                        self.navigation_label(
                            name,
                            if selected {
                                TEXT
                            } else if self.dark && surface == BG {
                                0xc2cbd8
                            } else {
                                MUTED
                            },
                            if surface == BG { 14. } else { 13. },
                        )
                        .font_weight(if selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight(490.)
                        }),
                    )
                }),
            base,
            if selected { base } else { self.rgb(0x30313B) },
            0.,
        )
    }
    /// A fixed icon-only destination using the same navigation style and hover behavior.
    pub fn navigation_icon(
        &self,
        id: impl Into<ElementId>,
        icon: &'static str,
        selected: bool,
    ) -> Control {
        self.navigation_item(id, "", icon, selected)
            .w(px(34.))
            .px_0()
            .gap_0()
            .flex_shrink_0()
            .justify_center()
    }
    /// One-line navigation box. Optical correction belongs to fonts::FontProfile.
    pub fn navigation_label(&self, text: impl Into<SharedString>, color: u32, size: f32) -> Div {
        self.label(text, color, size)
            .line_height(px(20.))
            .min_h(px(20.))
            .justify_center()
    }
}
