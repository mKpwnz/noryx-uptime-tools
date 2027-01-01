//! Common title and summary surfaces for Tools workspaces.
use super::*;
use noryx_ui::icons::{Icon, IconName};

pub(super) fn detail_grid() -> impl IntoElement + Styled {
    canvas(
        |_, _, _| (),
        |bounds, _, window, _| {
            let columns = (bounds.size.width / px(14.)) as i32;
            let rows = (bounds.size.height / px(14.)) as i32;
            for x in 0..columns {
                let tint = Hsla::from(rgba(0x77c6fa40)).opacity(x as f32 / columns as f32);
                for y in 0..rows {
                    let origin =
                        bounds.origin + point(px(7. + x as f32 * 14.), px(7. + y as f32 * 14.));
                    window.paint_quad(
                        fill(Bounds::new(origin, size(px(2.), px(2.))), tint).corner_radii(px(1.)),
                    );
                }
            }
        },
    )
    .absolute()
    .top_0()
    .right_0()
    .h_full()
    .w(relative(0.45))
}

impl Manager {
    pub(super) fn nav_width(&self) -> f32 {
        (self.viewport_width * 0.19)
            .ceil()
            .clamp(layout::NAV_WIDTH, layout::SIDEBAR_WIDTH)
    }
    pub(super) fn inspector_width(&self) -> f32 {
        (self.viewport_width * 0.195).round().clamp(286., 420.)
    }
}
impl Ui {
    pub(super) fn page_title(
        &self,
        title: impl Into<SharedString>,
        context: impl Into<SharedString>,
    ) -> Div {
        self.island()
            .debug_selector(|| "islands-page-title".into())
            .flex_none()
            .h(px(68.))
            .px_5()
            .flex()
            .gap_3()
            .items_center()
            .child(
                self.heading(title, context)
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden(),
            )
    }
    pub(super) fn workspace_title(
        &self,
        symbol: IconName,
        title: impl Into<SharedString>,
        context: impl Into<SharedString>,
    ) -> Div {
        self.island()
            .flex_none()
            .min_w_0()
            .flex()
            .gap_3()
            .items_center()
            .min_h(px(68.))
            .py_2()
            .px_4()
            .child(
                div()
                    .size(px(36.))
                    .debug_selector(|| "islands-title-icon".into())
                    .flex_shrink_0()
                    .rounded(px(7.))
                    .bg(self.rgb(ACCENT_BG))
                    .text_color(self.rgb(ACCENT_TEXT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(Icon::new(symbol).size(19.).color(self.rgb(ACCENT_TEXT))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(
                        self.label(title, TEXT, FONT_TITLE)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(self.label(context, MUTED, 13.).mt(px(2.))),
            )
    }
    pub(super) fn site_summary(
        &self,
        site: &str,
        viewport_width: f32,
        values: [(&'static str, String); 4],
    ) -> Div {
        let wide = viewport_width >= 1460.;
        let spacious = viewport_width >= 1700.;
        let height = if spacious { 152. } else { 128. };
        let glyphs = [
            IconName::Maps,
            IconName::Activity01,
            IconName::File01,
            if values[3].0 == "Branch" {
                IconName::Database
            } else {
                IconName::FloppyDisk
            },
        ];
        let mut facts = div()
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_w_0()
            .max_w(px(1100.));
        for (r, pair) in values.chunks(if wide { 4 } else { 2 }).enumerate() {
            let mut row = div().flex().gap_3();
            for (i, (key, value)) in pair.iter().enumerate() {
                row = row.child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap(px(if spacious { 14. } else { 10. }))
                        .pl(px(if spacious { 22. } else { 16. }))
                        .text_color(self.rgb(ACCENT_TEXT))
                        .child(
                            Icon::new(glyphs[if wide { i } else { 2 * r + i }])
                                .size(18.)
                                .color(self.rgb(ACCENT_TEXT)),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .child(self.label(*key, MUTED, 12.))
                                .child(
                                    self.label(value.clone(), TEXT, if wide { 16. } else { 14. })
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .truncate(),
                                ),
                        ),
                );
            }
            facts = facts.child(row);
        }
        div()
            .rounded_md()
            .debug_selector(|| "site-summary".into())
            .relative()
            .overflow_hidden()
            .h(px(height))
            .pl_2()
            .pr_2()
            .justify_between()
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .bg(self.rgb(BG).blend(self.rgb(ACCENT_BG).opacity(0.54)))
            .when(self.dark, |banner| {
                banner.bg(linear_gradient(
                    104.,
                    linear_color_stop(rgb(0x232c37), 0.),
                    linear_color_stop(rgb(0x1a3046), 1.),
                ))
            })
            .child(detail_grid())
            .child(facts)
            .child(
                site_art::illustration(site, height * 230. / 146.)
                    .when(spacious, |art| art.mr(relative(0.03))),
            )
    }
}
impl Manager {
    pub(super) fn run_modes(&self, sandbox: bool, context: String, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .pb_2()
            .child(ui.workspace_title(
                if sandbox {
                    IconName::MapsLocation01
                } else {
                    IconName::Play
                },
                "New run",
                context,
            ))
            .child(
                ui.segment_track()
                    .mx_3()
                    .child(
                        ui.segment("mode-scenarios", "Scenarios", !sandbox, !self.is_busy())
                            .flex_1()
                            .debug_selector(|| "mode-scenarios".into())
                            .on_click(cx.listener(|v, _, w, cx| {
                                if v.page != Page::Scenarios {
                                    v.navigate(Page::Scenarios, w, cx)
                                }
                            })),
                    )
                    .child(
                        ui.segment("mode-sandbox", "Sandbox", sandbox, !self.is_busy())
                            .flex_1()
                            .debug_selector(|| "mode-sandbox".into())
                            .on_click(cx.listener(|v, _, w, cx| {
                                if v.page != Page::Sandbox {
                                    v.navigate(Page::Sandbox, w, cx)
                                }
                            })),
                    ),
            )
    }
}
