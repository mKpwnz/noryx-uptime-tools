//! Shared placeholder renderer; Theme convenience API is unchanged.
use crate::*;
use gpui::{prelude::*, *};

impl Theme {
    pub fn fallback(&self) -> Div {
        let ui = *self;
        div()
            .size(px(if self.islands { 32. } else { 44. }))
            .rounded(px(4.))
            .bg(ui.rgb(0x2C2C32))
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path("mods.svg")
                    .size(px(21.))
                    .text_color(ui.color(MUTED)),
            )
    }
}
