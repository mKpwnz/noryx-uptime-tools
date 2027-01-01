//! Shared select renderer; Theme convenience API is unchanged.
use crate::*;
use gpui::{prelude::*, *};

impl Theme {
    pub fn select_option(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        selected: bool,
        highlighted: bool,
    ) -> Control {
        let base = if selected || highlighted {
            self.rgb(HOVER)
        } else {
            self.rgb(HOVER).opacity(0.)
        };
        motion::background(
            div()
                .id(id)
                .h(px(32.))
                .w_full()
                .px_2()
                .rounded(px(CONTROL_RADIUS))
                .flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .bg(base)
                .child(
                    div()
                        .size(px(16.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(selected, |slot| {
                            slot.child(
                                svg()
                                    .path("check.svg")
                                    .size(px(16.))
                                    .text_color(self.rgb(TEXT))
                                    .debug_selector(|| "noryx-select-selected".into()),
                            )
                        }),
                )
                .child(
                    self.label(label, TEXT, FONT_BODY)
                        .line_height(px(20.))
                        .min_h(px(20.))
                        .justify_center(),
                ),
            base,
            self.rgb(HOVER),
            0.,
        )
        .hover_duration(crate::motion::OPTION_HOVER_DURATION)
    }
    pub fn select_trigger(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        open: bool,
    ) -> Control {
        self.select_trigger_state(id, label, open, true)
    }
    pub fn select_trigger_state(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        open: bool,
        enabled: bool,
    ) -> Control {
        self.select_trigger_sized(id, label, open, enabled, ControlSize::Default)
    }
    pub fn select_trigger_sized(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        open: bool,
        enabled: bool,
        size: ControlSize,
    ) -> Control {
        motion::border(
            div()
                .id(id)
                .relative()
                .w(px(180.))
                .h(px(size.height()))
                .rounded(px(CONTROL_RADIUS))
                .px_3()
                .border_1()
                .border_color(self.rgb(if open { ACCENT } else { BORDER }))
                .bg(self.rgb(SURFACE))
                .flex()
                .items_center()
                .justify_between()
                .opacity(if enabled { 1. } else { 0.65 })
                .when(enabled, |element| element.cursor_pointer())
                .gap_2()
                .child(self.label(label, TEXT, 14.).flex_1().min_w_0().truncate())
                .child(
                    svg()
                        .path("chevron-down.svg")
                        .size(px(14.))
                        .text_color(self.rgb(MUTED)),
                ),
            self.rgb(if open { ACCENT } else { BORDER }),
            self.rgb(if open {
                ACCENT
            } else if enabled {
                0x535566
            } else {
                BORDER
            }),
        )
        .enabled(enabled)
    }
}
