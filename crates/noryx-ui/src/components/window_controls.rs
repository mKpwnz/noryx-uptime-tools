//! Shared window controls renderer; Theme convenience API is unchanged.
use crate::*;
use gpui::{prelude::*, *};

impl Theme {
    pub fn caption_button(
        &self,
        id: &'static str,
        icon: &'static str,
        close: bool,
    ) -> Stateful<Div> {
        self.caption_button_state(id, icon, close, false)
    }
    pub fn caption_button_state(
        &self,
        id: &'static str,
        icon: &'static str,
        close: bool,
        hovered: bool,
    ) -> Stateful<Div> {
        let ui = *self;
        let icon = match icon {
            "minimize.svg" => "window-min.svg",
            "maximize.svg" => "window-max.svg",
            "restore.svg" => "window-restore.svg",
            "close.svg" => "window-close.svg",
            other => other,
        };
        div()
            .id(id)
            .group(id)
            .size(px(34.))
            .flex_none()
            .cursor_pointer()
            .rounded(px(CONTROL_RADIUS))
            .flex()
            .items_center()
            .justify_center()
            .text_color(ui.rgb(TEXT))
            .when(hovered, |style| {
                style.bg(ui.rgb(if close { 0xC42B1C } else { HOVER }))
            })
            .hover(|style| {
                style
                    .bg(ui.rgb(if close { 0xC42B1C } else { HOVER }))
                    .text_color(ui.rgb(if close { 0xFFFFFF } else { TEXT }))
            })
            .child(
                svg()
                    .path(icon)
                    .size(px(16.))
                    .text_color(ui.rgb(if hovered && close {
                        0xFFFFFF
                    } else if hovered {
                        TEXT
                    } else {
                        MUTED
                    }))
                    .group_hover(id, |style| {
                        style.text_color(ui.rgb(if close { 0xFFFFFF } else { TEXT }))
                    }),
            )
    }
}
