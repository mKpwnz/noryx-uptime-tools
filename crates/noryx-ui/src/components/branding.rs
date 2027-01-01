//! Shared branding renderer; Theme convenience API is unchanged.
use crate::*;
use gpui::{prelude::*, *};

impl Theme {
    pub fn brand(
        &self,
        width: f32,
        notice: Option<AnyElement>,
        subtitle: &str,
        version: &str,
    ) -> Div {
        let compact = width < 280. && !version.is_empty();
        div()
            .w(px(width))
            .h_full()
            .flex_shrink_0()
            .px(px(if compact { 8. } else { 16. }))
            .flex()
            .items_center()
            .gap(px(if compact { 4. } else { 8. }))
            .child(
                div()
                    .relative()
                    // Exo 2's subtitle ink sits above its line-box center.
                    // Align the original symbol optically to the complete text block.
                    .top(px(-2.))
                    .size(px(if compact { 28. } else { 32. }))
                    .flex_shrink_0()
                    .child(
                        svg()
                            .path("noryx-symbol-accent.svg")
                            .absolute()
                            .inset_0()
                            .size_full()
                            .text_color(self.rgb(ACCENT)),
                    )
                    .child(
                        svg()
                            .path("noryx-symbol-light.svg")
                            .absolute()
                            .inset_0()
                            .size_full()
                            .text_color(self.rgb(TEXT)),
                    ),
            )
            .map(|brand| {
                brand.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            svg()
                                .path("noryx-lettering.svg")
                                .w(px(if compact {
                                    88.
                                } else {
                                    (width - 40.).clamp(88., 104.)
                                }))
                                .h(px(15.))
                                .text_color(self.rgb(TEXT)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(if compact { 4. } else { 8. }))
                                .child(
                                    self.label(subtitle.to_owned(), TEXT, FONT_SMALL)
                                        .font_weight(FontWeight::MEDIUM),
                                )
                                .when(!version.is_empty(), |row| {
                                    row.child(
                                        self.badge(format!("v{version}"), false)
                                            .text_size(px(FONT_SMALL))
                                            .px_1()
                                            .py(px(1.)),
                                    )
                                }),
                        ),
                )
            })
            .child(div().flex_1().min_w_0())
            .children(notice)
    }
}
