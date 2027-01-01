//! Shared settings row renderer; Theme convenience API is unchanged.
use crate::*;
use gpui::{prelude::*, *};

impl Theme {
    pub fn row(
        &self,
        title: &str,
        description: impl Into<SharedString>,
        control: impl IntoElement,
    ) -> Div {
        let ui = *self;
        div()
            .px_3()
            .py_2()
            .min_h(px(54.))
            .mb(px(3.))
            .rounded(px(4.))
            .bg(if ui.islands && ui.dark {
                ui.rgb(0x20242c)
            } else {
                ui.rgb(BG).blend(ui.rgb(SURFACE).opacity(0.55))
            })
            .when(ui.islands, |r| r.hover(move |h| h.bg(ui.rgb(0x30313B))))
            .flex()
            .items_center()
            .gap_6()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        ui.navigation_label(
                            SharedString::from(title.to_owned()),
                            TEXT,
                            if ui.islands { 14. } else { FONT_BODY },
                        )
                        .font_weight(if ui.islands {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        }),
                    )
                    .child(ui.label(description, MUTED, 13.).mt(px(2.))),
            )
            .child(control)
    }
    pub fn read_only(&self, value: impl Into<SharedString>) -> Div {
        div()
            .flex()
            .flex_col()
            .items_end()
            .gap_1()
            .max_w(px(360.))
            .child(self.label(value, TEXT, FONT_BODY))
    }
    pub fn info_row(
        &self,
        title: &str,
        description: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Div {
        self.row(title, description, self.read_only(value))
    }
}
