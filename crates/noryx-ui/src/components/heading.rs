//! Shared heading renderer; Theme convenience API is unchanged.
use crate::*;
use gpui::{prelude::*, *};

impl Theme {
    pub fn heading(
        &self,
        title: impl Into<SharedString>,
        subtitle: impl Into<SharedString>,
    ) -> Div {
        let ui = *self;
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                ui.label(title, TEXT, if ui.islands { 19. } else { FONT_HEADING })
                    .when(ui.islands, |value| value.line_height(px(24.)).truncate())
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                ui.label(subtitle, MUTED, if ui.islands { 13. } else { FONT_META })
                    .when(ui.islands, |value| value.line_height(px(17.)).truncate()),
            )
    }
    pub fn section_title(&self, title: &str, count: usize, action: Option<Control>) -> Div {
        let ui = *self;
        ui.island()
            .h(px(48.))
            .px_4()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .child(
                ui.navigation_label(SharedString::from(title.to_owned()), TEXT, FONT_BODY)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(ui.navigation_label(count.to_string(), MUTED, FONT_SMALL))
                    .children(action),
            )
    }
}
