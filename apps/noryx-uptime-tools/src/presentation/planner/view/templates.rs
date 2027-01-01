//! Shared template previews use the original slot offsets and the same front
//! images as the designer. Empty space outside the first/last item is ignored.
use super::*;
use data::Design;

// Future heights are informational only. Do not extend the save format or
// turn these into placement targets before they are supported by the game.
pub(super) const LIMITS: [(u8, &str); 5] = [
    (4, "Wall"),
    (12, "Comms"),
    (24, "Half"),
    (42, "Full"),
    (48, "Future"),
];

pub(super) fn capacity_tone(capacity: u8, span: u8) -> u32 {
    if capacity > 42 {
        0xa2a5b3
    } else if span > capacity {
        0xe95764
    } else {
        ACCENT
    }
}

impl Design {
    // Saving a template trims leading and trailing blanks. Use the same
    // top edge here so moving the whole stack never changes its fit.
    pub(super) fn template_top(&self) -> u8 {
        if self.devices.is_empty() {
            self.size
        } else {
            self.span()
        }
    }
}

impl Manager {
    pub(in crate::presentation) fn template_scale(&self) -> Option<Div> {
        self.planner.template_edit.as_ref()?;
        let span = self.planner.book.current().template_height();
        let ui = self.ui;
        let mut scale = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap_1()
            .w_full()
            .debug_selector(|| "template-scale".into());
        for (limit, label) in LIMITS {
            let text = if limit == 48 {
                "48/52U".into()
            } else {
                format!("{limit}U")
            };
            scale = scale.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .flex_1()
                    .min_w_0()
                    .child(
                        ui.label(text, TEXT, FONT_SMALL)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(ui.label(label, MUTED, FONT_SMALL))
                    .child(
                        div()
                            .mt_1()
                            .rounded_sm()
                            .h(px(3.))
                            .w_full()
                            .bg(rgb(capacity_tone(limit, span))),
                    ),
            );
        }
        Some(scale)
    }

    pub(super) fn flat_limits(&self, mut row: Stateful<Div>, low: u8, high: u8) -> Stateful<Div> {
        let d = self.planner.book.current();
        for (limit, name) in LIMITS {
            let Some(unit) = (d.template_top() + 1).checked_sub(limit) else {
                continue;
            };
            if !(low..=high).contains(&unit) {
                continue;
            }
            let tone = capacity_tone(limit, d.template_height());
            let y = PITCH * f32::from(high + 1 - unit) - 3.;
            row = row
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(y - 1.))
                        .h(px(2.))
                        .bg(rgb(tone))
                        .debug_selector(move || format!("limit-2d-{limit}")),
                )
                .child(
                    div()
                        .absolute()
                        .right(px(29.))
                        .top(px(y - 17.))
                        .bg(rgba(0x101014ed))
                        .rounded_sm()
                        .px_1()
                        .text_size(px(11.))
                        .line_height(px(16.))
                        .text_color(rgb(0xffffff))
                        .child(format!("{limit}U · {name}")),
                );
        }
        row
    }
}

impl Planner {
    pub(in crate::presentation::planner) fn template_details(
        &self,
        t: &Design,
        i: usize,
        ui: Ui,
        status: Option<&'static str>,
    ) -> Div {
        let compact = self.template_edit.is_none();
        let mut summary = t.template_summary();
        if let Some(reason) = status {
            summary.push_str(&format!(" · {reason}"));
        } else if t.template_height() > 42 {
            summary.push_str(" · Future size");
        }
        let mut info = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(
                ui.label(t.name.clone(), TEXT, FONT_TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate(),
            )
            .child(ui.meta(summary).truncate());
        let mut devices = t.devices.iter().collect::<Vec<_>>();
        devices.sort_by_key(|p| std::cmp::Reverse(p.start));
        let top = t.span();
        let span = t.template_height();
        let limit = if compact { 152. } else { 260. };
        let pitch = (limit / f32::from(span.max(1))).min(28.);
        let mut entries = Vec::<(&Item, String, u8, u8)>::new();
        let mut stack = div()
            .relative()
            .flex_none()
            .w(relative(0.44))
            .max_w(px(pitch * 10.85))
            .h(px(pitch * f32::from(span)))
            .rounded_sm()
            .bg(ui.rgb(BG))
            .overflow_hidden();
        let mut cursor = top;
        for p in devices {
            let start = p.start;
            let height = p.item.height;
            let end = start + height - 1;
            let available = self.find(&p.item).is_some();
            stack = stack.child(
                self.front_image(&p.item, available, ui)
                    .absolute()
                    .left_0()
                    .w_full()
                    .top(px(pitch * f32::from(top - end)))
                    .h(px(pitch * f32::from(height) - 1.))
                    .debug_selector(move || format!("template-front-{i}-{start}")),
            );

            let mut title = p.item.name.clone();
            if !p.local_name.is_empty() {
                title = format!("{} · {title}", p.local_name);
            }
            if p.item.tray() {
                title.push_str(&format!(" · {}/5 cassettes", p.item.cassettes.count_ones()));
            }
            if !available {
                title.push_str(" · Missing source");
            }
            if compact
                && let Some(entry) = entries.iter_mut().find(|e| *e.0 == p.item && e.1 == title)
            {
                entry.3 += 1;
            } else {
                entries.push((&p.item, title, start, 1));
            }
        }
        let count = entries.len();
        for (index, (item, title, start, qty)) in entries.into_iter().enumerate() {
            if compact && index == 3 && count > 4 {
                info = info.child(
                    ui.meta(format!("+ {} more types", count - index))
                        .truncate(),
                );
                break;
            }
            let end = start + item.height - 1;
            if !compact && cursor > end {
                info = info.child(ui.meta(format!("{}U gap", cursor - end)));
            }
            cursor = start - 1;
            let height = if qty > 1 {
                format!("{qty} × {}U", item.height)
            } else {
                format!("{}U", item.height)
            };
            info = info.child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .debug_selector(move || format!("template-part-{i}-{start}"))
                    .child(ui.badge(height, false))
                    .child(
                        ui.label(title, TEXT, FONT_SMALL)
                            .flex_1()
                            .min_w_0()
                            .when(compact, |l| l.truncate()),
                    ),
            );
        }
        div()
            .flex()
            .items_center()
            .gap_3()
            .flex_1()
            .min_w_0()
            .when(span > 0, |el| el.child(stack))
            .child(info)
    }
}

impl Manager {
    pub(super) fn template_rows(&self, cx: &Context<Self>) -> Stateful<Div> {
        let s = &self.planner;
        let ui = self.ui;
        let editing = s.template_edit.is_some();
        let mut rows = div().id("catalog-templates").overflow_y_scroll();
        if editing {
            rows = rows
                .child(s.template_details(s.book.current(), 0, ui, None))
                .child(
                    ui.meta("Only devices and the gaps between them are saved.")
                        .mt_3(),
                );
        } else if s.book.templates.is_empty() {
            rows = rows.child(ui.meta(
                "Create a template in Projects → Templates or save a selection from the rack.",
            ));
        } else {
            let plan = s.book.current();
            let mut matching = s.matching_templates().peekable();
            if matching.peek().is_none() {
                return rows.child(ui.meta("No matching templates."));
            }
            for (i, t) in matching {
                let status = if t.devices.iter().any(|d| s.find(&d.item).is_none()) {
                    Some("Missing source")
                } else if !(1..=plan.size).any(|u| plan.template_start(t, u).is_some()) {
                    Some("No room")
                } else {
                    None
                };
                let selected = s.batch.template == Some(i);
                let mut card = div()
                    .id(("template-card", i))
                    .mb_2()
                    .rounded_md()
                    .p_3()
                    .bg(ui.rgb(if selected { ACCENT_BG } else { SURFACE }))
                    .debug_selector(move || format!("use-entry-{i}"))
                    .max_h(px(188.))
                    .overflow_hidden()
                    .child(s.template_details(t, i, ui, status));
                if status.is_none() {
                    card = card
                        .on_drag(Drag::template(s, i), Drag::begin)
                        .cursor_pointer()
                        .hover(move |el| el.bg(ui.rgb(HOVER)))
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.planner.reset_pick();
                            if !selected {
                                v.planner.batch.template = Some(i);
                            }
                            cx.notify();
                        }));
                }
                rows = rows.child(card);
            }
        }
        rows.debug_selector(|| "template-catalog".into())
    }
}
impl Planner {
    pub(in crate::presentation::planner) fn matching_templates(
        &self,
    ) -> impl Iterator<Item = (usize, &Design)> {
        self.book
            .templates
            .iter()
            .enumerate()
            .filter(|(_, design)| {
                let sources = &self.filters.source_filter;
                if !matches!(sources, SourceFilter::All)
                    && !design
                        .devices
                        .iter()
                        .any(|d| sources.contains(&d.item.origin()))
                {
                    return false;
                }
                if self.query.is_empty() {
                    return true;
                }
                let mut text = design.name.to_lowercase();
                for device in &design.devices {
                    for part in [&device.item.name, &device.item.source, &device.local_name] {
                        text.push(' ');
                        text.push_str(&part.to_lowercase());
                    }
                }
                self.query
                    .split_whitespace()
                    .all(|word| text.contains(word))
            })
    }
}
