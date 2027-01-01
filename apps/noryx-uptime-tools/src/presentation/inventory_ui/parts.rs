//! Device ownership and saved part health; never infer unknown health from missing data.
use super::*;
use noryx_ui::tooltip;

pub(in crate::presentation) fn is_device(record: &Record) -> bool {
    matches!(
        record_value(record, "Type").as_deref(),
        Some(
            "Server" | "Switch" | "Gateway" | "EDD" | "Rack" | "Security appliance" | "Patch panel"
        )
    )
}
fn is_part(record: &Record) -> bool {
    record.id.starts_with("components:") || record.id.starts_with("modules:")
}
pub(super) enum PartLine {
    Title(String),
    Header,
    Item {
        index: usize,
        ordinal: usize,
        name: String,
    },
    Hint(&'static str),
}

fn section(indices: &[usize], records: &[Record], installed: bool) -> Vec<PartLine> {
    let title = if installed {
        "Installed parts"
    } else {
        "Unassigned parts"
    };
    let mut lines = vec![PartLine::Title(format!("{title} · {}", indices.len()))];
    if indices.is_empty() {
        lines.push(PartLine::Hint("No parts are linked to this device."));
        return lines;
    }
    let parts: Vec<_> = indices.iter().map(|&i| (i, &records[i])).collect();
    lines.push(PartLine::Header);
    for (ordinal, (&index, name)) in indices.iter().zip(part_names(&parts)).enumerate() {
        lines.push(PartLine::Item {
            index,
            ordinal,
            name,
        });
    }
    if installed {
        lines.push(PartLine::Hint(
            "Select a component to inspect or edit its saved values.",
        ));
    }
    lines
}

impl PartsIndex {
    pub(super) fn build(records: &[Record]) -> Self {
        let mut index = Self::default();
        for r in records {
            index.linked.extend(r.fields.iter().cloned());
            if is_device(r) {
                index.assigned.entry(r.id.clone()).or_default();
            }
        }
        for (i, p) in records.iter().enumerate().filter(|(_, r)| is_part(r)) {
            let mut found = false;
            for id in &p.links {
                if let Some(children) = index.assigned.get_mut(id) {
                    if children.last() != Some(&i) {
                        children.push(i);
                    }
                    found = true;
                }
            }
            if !found {
                index.unassigned.push(i);
            }
        }
        if !index.unassigned.is_empty() {
            index
                .sections
                .insert(None, section(&index.unassigned, records, false));
        }
        for (i, record) in records.iter().enumerate() {
            index.by_id.entry(record.id.clone()).or_insert(i);
            if let Some(children) = index.assigned.get(&record.id) {
                index
                    .sections
                    .insert(Some(i), section(children, records, true));
            }
        }
        index
    }
    fn for_device<'a>(&self, device: &Record, records: &'a [Record]) -> Vec<(usize, &'a Record)> {
        self.assigned
            .get(&device.id)
            .into_iter()
            .flatten()
            .filter_map(|&i| Some((i, records.get(i)?)))
            .collect()
    }
}
pub(super) fn belongs_to(part: &Record, device: &Record) -> bool {
    is_part(part) && is_device(device) && part.links.contains(&device.id)
}
fn part_names(records: &[(usize, &Record)]) -> Vec<String> {
    let mut counts = BTreeMap::<String, usize>::new();
    records
        .iter()
        .map(|(_, record)| {
            let kind = record_value(record, "kind")
                .or_else(|| record_value(record, "Model"))
                .unwrap_or_else(|| {
                    record
                        .title
                        .split('#')
                        .next()
                        .unwrap_or("Part")
                        .trim()
                        .to_owned()
                });
            let kind = match kind.to_ascii_lowercase().as_str() {
                "cpu" => "CPU".into(),
                "gpu" => "GPU".into(),
                "psu" => "PSU".into(),
                "nic" => "NIC".into(),
                _ => kind,
            };
            let count = counts.entry(kind.clone()).or_default();
            *count += 1;
            format!("{kind} {count}")
        })
        .collect()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Health {
    Good,
    Medium,
    Broken,
    Unknown,
}
impl Health {
    fn color(self) -> u32 {
        match self {
            Self::Good => 0x2ccc88,
            Self::Medium => 0xffbe61,
            Self::Broken => 0xe95764,
            Self::Unknown => MUTED,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Good => "Good",
            Self::Medium => "Degraded",
            Self::Broken => "Broken",
            Self::Unknown => "Unknown",
        }
    }
}
fn health(record: &Record) -> Health {
    let states: Vec<_> = ["status", "health", "lifecycle"]
        .iter()
        .filter_map(|label| record_value(record, label))
        .map(|value| value.to_ascii_lowercase())
        .collect();
    let condition = record
        .numbers
        .get("Condition (%)")
        .copied()
        .filter(|value| value.is_finite() && (0. ..=100.).contains(value));
    if condition == Some(0.)
        || states
            .iter()
            .any(|value| matches!(value.as_str(), "broken" | "failed" | "faulted" | "dead"))
    {
        return Health::Broken;
    }
    let expired = record
        .numbers
        .get("Wear (hours)")
        .zip(record.numbers.get("Rated lifetime (hours)"))
        .is_some_and(|(wear, life)| {
            wear.is_finite() && life.is_finite() && *life > 0. && wear >= life
        });
    if condition.is_some_and(|value| value < 80.)
        || expired
        || states
            .iter()
            .any(|value| matches!(value.as_str(), "degraded" | "worn" | "warning"))
    {
        return Health::Medium;
    }
    if condition.is_some()
        || states
            .iter()
            .any(|value| matches!(value.as_str(), "healthy" | "ok" | "operational" | "good"))
    {
        return Health::Good;
    }
    Health::Unknown
}
impl Manager {
    fn part_columns(&self) -> Div {
        let ui = self.ui;
        let col = |title: &'static str| ui.label(title, MUTED, 12.).flex_1().min_w_0();
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .h(px(30.))
            .bg(ui.rgb(if ui.dark { 0x2b323e } else { SURFACE }))
            .rounded_sm()
            .child(col("Component"))
            .child(col("Condition"))
            .child(col("Wear"))
            .child(col("Status"))
    }

    fn part_row(
        &self,
        index: usize,
        ordinal: usize,
        name: String,
        nested: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = self.ui;
        let beta = &self.editor.beta;
        let record = &beta.analysis.records[index];
        let mut shown = std::borrow::Cow::Borrowed(record);
        for id in &record.fields {
            let Some(field) = beta
                .part_index
                .fields
                .get(id)
                .and_then(|&i| beta.fields.get(i))
            else {
                continue;
            };
            if field.accepted == field.definition.original {
                continue;
            }
            let label = match field.definition.id.rsplit(':').next() {
                Some("health_pct") => "Condition (%)",
                Some("wear_hours") => "Wear (hours)",
                _ => continue,
            };
            if let Some(value) = field.accepted.as_f64() {
                shown.to_mut().numbers.insert(label.into(), value);
            }
        }
        let state = health(&shown);
        let detail = shown
            .numbers
            .get("Condition (%)")
            .map(|value| format!(" · Condition {value}%"))
            .unwrap_or_default();
        let owner = div()
            .id(("device-part", index))
            .debug_selector(move || format!("device-part-{index}"))
            .cursor_pointer()
            .w_full()
            .flex()
            .items_center()
            .rounded_sm()
            .gap_2()
            .px_2()
            .h(px(32.))
            .bg(ui.rgb(if ordinal.is_multiple_of(2) {
                BG
            } else if ui.dark {
                0x20242c
            } else {
                SURFACE
            }))
            .hover(move |v| v.bg(ui.rgb(if ui.dark { 0x282f39 } else { HOVER })))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .gap_2()
                    .items_center()
                    .text_color(ui.rgb(MUTED))
                    .child(
                        noryx_ui::icons::Icon::new(if name.starts_with("CPU") {
                            noryx_ui::icons::IconName::Cpu
                        } else if name.starts_with("Memory") {
                            noryx_ui::icons::IconName::RamMemory
                        } else {
                            noryx_ui::icons::IconName::HardDrive
                        })
                        .size(15.),
                    )
                    .child(ui.label(name, TEXT, 13.).flex_1().truncate()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .gap_2()
                    .items_center()
                    .when_some(shown.numbers.get("Condition (%)"), |row, pct| {
                        row.child(
                            div()
                                .flex_1()
                                .rounded_full()
                                .bg(ui.rgb(SURFACE))
                                .h(px(4.))
                                .child(
                                    div()
                                        .w(relative((*pct as f32 / 100.).clamp(0., 1.)))
                                        .h_full()
                                        .rounded_full()
                                        .bg(ui.rgb(state.color())),
                                ),
                        )
                    })
                    .child(
                        ui.label(
                            shown
                                .numbers
                                .get("Condition (%)")
                                .map_or("—".into(), |v| format!("{v:.1}%")),
                            TEXT,
                            13.,
                        ),
                    ),
            )
            .child(
                ui.label(
                    shown
                        .numbers
                        .get("Wear (hours)")
                        .map_or("—".into(), |v| format!("{v:.1} h")),
                    TEXT,
                    13.,
                )
                .flex_1()
                .truncate(),
            )
            .child(
                ui.label(state.label(), state.color(), 13.)
                    .flex_1()
                    .truncate(),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.is_busy() {
                    return;
                }
                if nested {
                    this.editor.beta.part_detail = Some(index);
                } else {
                    this.open_record(index, window, cx);
                    return;
                }
                this.focus.focus(window);
                this.scroll_to_start(scrollbars::Area::RecordFields);
                this.scroll_to_start(scrollbars::Area::RecordProperties);
                cx.notify();
            }));

        tooltip::text(
            SharedString::from(format!("part-health-{index}")),
            format!("{}{detail} · Click to inspect / edit", state.label()),
            owner,
        )
    }

    fn part_badges(&self, records: &[(usize, &Record)], nested: bool, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let mut cloud = div().w_full().flex().flex_col().gap(px(2.));
        if !records.is_empty() {
            cloud = cloud.child(self.part_columns());
        }
        let names = part_names(records);
        for (ordinal, (&(index, _), name)) in records.iter().take(512).zip(names).enumerate() {
            cloud = cloud.child(self.part_row(index, ordinal, name, nested, cx));
        }
        if records.len() > 512 {
            cloud = cloud.child(ui.meta(format!("Showing 512 of {} parts", records.len())));
        }
        cloud
    }
    pub(super) fn record_display_name(&self, record: &Record, parent: &Record) -> String {
        let parts = self
            .editor
            .beta
            .part_index
            .for_device(parent, &self.editor.beta.analysis.records);
        if let Some(position) = parts.iter().position(|(_, part)| part.id == record.id) {
            return part_names(&parts)[position].clone();
        }
        record.title.clone()
    }
    pub(super) fn device_parts(&self, index: usize, cx: &Context<Self>) -> Div {
        let record = &self.editor.beta.analysis.records[index];
        if !is_device(record) {
            return div();
        }
        let parts = self
            .editor
            .beta
            .part_index
            .for_device(record, &self.editor.beta.analysis.records);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                self.ui
                    .label(
                        format!("Installed parts · {}", parts.len()),
                        TEXT,
                        FONT_BODY,
                    )
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(self.part_badges(&parts, self.editor.beta.detail.is_some(), cx))
            .child(self.ui.meta(if parts.is_empty() {
                "No parts are linked to this device."
            } else {
                "Select a component to inspect or edit its saved values."
            }))
    }
    pub(super) fn parts_panel(&self, selected: Option<usize>, cx: &Context<Self>) -> Div {
        use noryx_ui::catalog::controls::scroll::{Scrollbar, ScrollbarShow};
        let index = &self.editor.beta.part_index;
        let installed = selected.and_then(|i| index.sections.get(&Some(i)));
        let extra = index.sections.get(&None);
        let installed_len = installed.map_or(0, Vec::len);
        let count = installed_len + extra.map_or(0, Vec::len);
        let handle = &index.scroll;
        let list = uniform_list(
            "part-scroll",
            count,
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                let index = &this.editor.beta.part_index;
                let installed = selected.and_then(|i| index.sections.get(&Some(i)));
                let extra = index.sections.get(&None);
                range
                    .filter_map(|row| {
                        let line = if row < installed_len {
                            installed?.get(row)?
                        } else {
                            extra?.get(row - installed_len)?
                        };
                        let content = match line {
                            PartLine::Title(title) => this
                                .ui
                                .label(title.clone(), TEXT, FONT_BODY)
                                .font_weight(FontWeight::SEMIBOLD)
                                .into_any_element(),
                            PartLine::Header => this.part_columns().into_any_element(),
                            PartLine::Item {
                                index,
                                ordinal,
                                name,
                            } => this
                                .part_row(*index, *ordinal, name.clone(), false, cx)
                                .into_any_element(),
                            PartLine::Hint(hint) => this.ui.meta(*hint).into_any_element(),
                        };
                        Some(div().h(px(34.)).flex().items_center().child(content))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(handle.clone())
        .size_full()
        .pr_3();
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(list)
            .child(Scrollbar::vertical(handle).scrollbar_show(ScrollbarShow::Always))
    }
}

#[cfg(test)]
mod tests {
    use super::{Health, Record, belongs_to, health, is_device, part_names};
    use crate::save;
    fn fixture() -> Vec<Record> {
        let saved = save::decode(save::analysis::tests::fixture()).unwrap();
        save::analysis::Analysis::read(&saved).records
    }
    #[test]
    fn devices_exclude_parts_and_ownership_uses_saved_identity() {
        let records = fixture();
        let host = records.iter().find(|r| r.id == "pool:1").unwrap();
        let part = records.iter().find(|r| r.id == "components:1").unwrap();
        assert!(is_device(host));
        assert!(!is_device(part));
        assert!(belongs_to(part, host));
        assert!(
            !records
                .iter()
                .filter(|r| r.id != host.id)
                .any(|r| belongs_to(part, r))
        );
    }
    #[test]
    fn part_numbers_restart_for_each_type_and_device() {
        let mut psu = fixture()
            .into_iter()
            .find(|r| r.id == "components:1")
            .unwrap();
        psu.facts.retain(|(label, _)| label != "kind");
        psu.facts.push(("kind".into(), "Psu".into()));
        let mut cpu = psu.clone();
        cpu.id = "components:11".into();
        cpu.facts.retain(|(label, _)| label != "kind");
        cpu.facts.push(("kind".into(), "Cpu".into()));
        assert_eq!(
            part_names(&[(0, &psu), (1, &cpu), (2, &cpu)]),
            vec!["PSU 1", "CPU 1", "CPU 2"]
        );
        assert_eq!(part_names(&[(3, &cpu)]), vec!["CPU 1"]);
    }
    #[test]
    fn bad_status_overrides_condition_and_missing_values_are_unknown() {
        let mut part = fixture()
            .into_iter()
            .find(|r| r.id == "components:1")
            .unwrap();
        assert_eq!(health(&part), Health::Good);
        part.numbers.insert("Condition (%)".into(), 79.);
        assert_eq!(health(&part), Health::Medium);
        part.numbers.insert("Condition (%)".into(), 0.);
        assert_eq!(health(&part), Health::Broken);
        part.numbers.insert("Condition (%)".into(), 100.);
        part.facts.push(("health".into(), "Failed".into()));
        assert_eq!(health(&part), Health::Broken);
        part.facts.clear();
        part.numbers.clear();
        assert_eq!(health(&part), Health::Unknown);
        part.numbers.insert("Wear (hours)".into(), 100.);
        part.numbers.insert("Rated lifetime (hours)".into(), 100.);
        assert_eq!(health(&part), Health::Medium);
    }
}
