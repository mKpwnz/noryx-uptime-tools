//! Snapshot detail pages preserve list state and linked record navigation.
use super::*;
use noryx_ui::catalog::controls::tab::{Tab, TabBar};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::presentation) struct Location {
    index: usize,
    tab: usize,
    part: Option<usize>,
}

// Returning to an ancestor via its link should behave like going back,
// not grow the history for every customer → VM → customer cycle.
fn visit(history: &mut Vec<Location>, current: Option<Location>, index: usize) -> Location {
    if let Some(position) = history.iter().position(|page| page.index == index) {
        let target = history[position];
        history.truncate(position);
        return target;
    }
    if let Some(page) = current {
        if page.index == index {
            return page;
        }
        history.push(page);
    }
    Location {
        index,
        ..Default::default()
    }
}

impl beta_ui::State {
    pub(in crate::presentation) fn clear_detail(&mut self) {
        self.history.clear();
        self.detail = None;
        self.detail_tab = 0;
        self.part_detail = None;
    }
}

fn stat(record: &Record, label: &str) -> String {
    record_value(record, label)
        .map(|v| {
            if matches!(label, "health" | "recent availability")
                && let Ok(fraction) = v.parse::<f64>()
                && (0.0..=1.0).contains(&fraction)
            {
                return format!("{:.2}%", fraction * 100.);
            }
            display_fact(label, &v).1
        })
        .unwrap_or_else(|| "—".into())
}

fn readable_label(key: &str) -> String {
    match key {
        "sla credits" => "SLA credits".into(),
        "sla period requests total" => "SLA requests".into(),
        "sla period requests failed" => "Failed SLA requests".into(),
        "requires multi az" => "Requires multiple zones".into(),
        "rps" => "Requests per second".into(),
        "archetype id" => "Archetype ID".into(),
        _ => {
            let mut chars = key.chars();
            let Some(first) = chars.next() else {
                return String::new();
            };
            format!("{}{}", first.to_uppercase(), chars.as_str())
        }
    }
}

fn workload_stats(record: &Record) -> Vec<(&'static str, String)> {
    let mut stats = Vec::new();
    for (key, name, suffix) in [
        ("vCPU", "vCPU", ""),
        ("RAM (MB)", "Memory", " MB"),
        ("Storage (GB)", "Disk", " GB"),
        ("IOPS", "IOPS", ""),
        ("vGPU slices", "vGPU slices", ""),
        ("GPU memory (MB)", "GPU memory", " MB"),
    ] {
        if let Some(value) = record.numbers.get(key) {
            stats.push((name, format!("{value}{suffix}")));
        }
    }
    stats
}

fn workload_extra(key: &str, record: &Record) -> bool {
    match key {
        "Type" | "Server" | "Customer" | "Service" | "Workload ID" | "Linked entity" => false,
        "vGPU" => {
            !(record.numbers.contains_key("vGPU slices")
                && record.numbers.contains_key("GPU memory (MB)"))
        }
        "vCPU" | "RAM (MB)" | "Storage (GB)" | "IOPS" | "GPU memory (MB)" | "vGPU slices" => {
            !record.numbers.contains_key(key)
        }
        _ => true,
    }
}

impl Manager {
    pub(in crate::presentation) fn open_record(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = &mut self.editor.beta;
        if index >= state.analysis.records.len() {
            return;
        }
        let current = state.detail.map(|index| Location {
            index,
            tab: state.detail_tab,
            part: state.part_detail,
        });
        let page = visit(&mut state.history, current, index);
        self.show_location(Some(page), window, cx);
    }

    pub(in crate::presentation) fn back_from_record(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let previous = self.editor.beta.history.pop();
        self.show_location(previous, window, cx);
    }

    fn show_location(
        &mut self,
        page: Option<Location>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = &mut self.editor.beta;
        if let Some(page) = page {
            state.detail = Some(page.index);
            state.detail_tab = page.tab;
            state.part_detail = page.part;
            state.populate_linked_workloads(page.index, cx);
        } else {
            state.clear_detail();
        }
        self.reset_detail_view(window, cx);
    }

    fn reset_detail_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.select.dismiss = true;
        self.focus.focus(window);
        self.scroll_to_start(scrollbars::Area::RecordFields);
        cx.notify();
    }

    pub(super) fn record_fields(&self, record: &Record, cx: &Context<Self>) -> Vec<Div> {
        record
            .fields
            .iter()
            .filter_map(|id| {
                if let Some(reason) = self.editor.beta.analysis.unavailable.get(id) {
                    return Some(
                        self.ui
                            .island()
                            .p_3()
                            .flex_none()
                            .child(self.ui.meta(format!("Read only · {reason}"))),
                    );
                }
                let index = self
                    .editor
                    .beta
                    .fields
                    .iter()
                    .position(|f| f.definition.id == *id)?;
                Some(self.beta_field(index, cx).mb_0().flex_none())
            })
            .collect()
    }

    fn detail_grid<'a>(
        &self,
        record: &Record,
        facts: impl Iterator<Item = &'a (String, String)>,
    ) -> Div {
        let ui = self.ui;
        div()
            .flex()
            .flex_wrap()
            .gap_3()
            .children(facts.map(|(key, value)| {
                let (label, value) = display_fact(key, value);
                let value = match (key.as_str(), value.as_str()) {
                    (_, "1 entries") => "1 entry".to_owned(),
                    ("Accelerator", "Gpu") => "GPU".to_owned(),
                    ("Substrate", "Vm") => "VM".to_owned(),
                    _ => value,
                };
                div()
                    .w(relative(0.31))
                    .min_w_0()
                    .child(ui.meta(readable_label(&label)))
                    .child(if let Some(&checked) = record.booleans.get(key) {
                        ui.switch(
                            SharedString::from(format!("record-fact-{key}")),
                            checked,
                            false,
                        )
                        .into_any_element()
                    } else {
                        ui.label(value, TEXT, FONT_BODY).into_any_element()
                    })
            }))
    }

    pub(in crate::presentation) fn detail_page(&self, index: usize, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let state = &self.editor.beta;
        let Some(record) = state.analysis.records.get(index) else {
            return div();
        };
        let back = state
            .history
            .last()
            .and_then(|location| state.analysis.records.get(location.index))
            .map(|r| match r.area {
                Area::Customers => "Customer",
                Area::Workloads => "Workload",
                Area::Hardware => "Device",
                _ => "Back",
            })
            .unwrap_or(match self.editor.section {
                editor_ui::Section::Beta(Area::Overview) => "Overview",
                editor_ui::Section::Beta(Area::Diagnostics) => "Diagnostics",
                editor_ui::Section::Beta(Area::Workloads) => "Workloads",
                editor_ui::Section::Beta(Area::Hardware) => "Hardware & parts",
                editor_ui::Section::Beta(Area::Network) => "Network",
                editor_ui::Section::Service(_) => "Service",
                _ => "Customers",
            });
        let labels: &[&str] = match record.area {
            Area::Customers => &["Workloads", "Settings & contract"],
            Area::Workloads => &["Resources & placement", "Details"],
            _ if record.id.starts_with("pool:") => &["Overview", "Workloads", "Details"],
            _ if is_device(record) || !record.fields.is_empty() => &["Overview", "Details"],
            _ => &["Details"],
        };
        let tab = state.detail_tab.min(labels.len() - 1);
        let badge = match record.area {
            Area::Customers => record_value(record, "lifecycle"),
            Area::Workloads => Some(
                if record.id.starts_with("request:") {
                    "Request"
                } else {
                    "Read only"
                }
                .to_owned(),
            ),
            _ => record_value(record, "Type"),
        };
        let header = ui
            .island()
            .flex_none()
            .p_4()
            .flex()
            .items_center()
            .gap_3()
            .child(
                ui.icon_button(
                    "record-back",
                    noryx_ui::icons::IconName::ArrowLeft01,
                    back,
                    false,
                    true,
                )
                .debug_selector(|| "record-back".into())
                .on_click(cx.listener(|this, _, window, cx| this.back_from_record(window, cx))),
            )
            .child(
                div().flex_1().min_w_0().child(
                    ui.label(record.title.clone(), TEXT, FONT_HEADING)
                        .font_weight(FontWeight::SEMIBOLD),
                ),
            )
            .when_some(badge, |h, status| {
                h.child(ui.label(status, MUTED, FONT_META))
            });
        let body = div()
            .track_focus(&state.detail_focus)
            .debug_selector(|| "record-page-content".into())
            .min_h_0()
            .min_w_0()
            .flex_1()
            .flex()
            .flex_col()
            .gap_2()
            .child(header)
            .when(labels.len() > 1, |page| {
                page.child(
                    div().flex_none().flex().child(
                        TabBar::new(("record-tabs", index))
                            .segmented()
                            .selected_index(tab)
                            .children(labels.iter().map(|&label| {
                                use noryx_ui::icons::{Icon, IconName};
                                let glyph = match label {
                                    "Overview" => IconName::DashboardSquare01,
                                    "Workloads" => IconName::Layers01,
                                    "Resources & placement" => IconName::Server,
                                    "Settings & contract" => IconName::Settings02,
                                    _ => IconName::InformationCircle,
                                };
                                Tab::new().prefix(Icon::new(glyph).size(15.)).label(label)
                            }))
                            .on_click(cx.listener(|this, selected, window, cx| {
                                if this.editor.beta.detail_tab != *selected {
                                    this.editor.beta.detail_tab = *selected;
                                    this.reset_detail_view(window, cx);
                                }
                            })),
                    ),
                )
            });
        match record.area {
            Area::Customers => self.customer_content(body, record, tab, cx),
            Area::Workloads => body.child(self.workload_content(record, tab, cx)),
            _ if tab == 1 && record.id.starts_with("pool:") => {
                body.child(self.linked_workloads(SERVER_WORKLOADS))
            }
            _ => {
                let content = div().id("record-fields").overflow_y_scroll();
                let content = if tab > 0 || labels.len() == 1 {
                    content.child(self.properties(record))
                } else {
                    content.child(self.device_overview(index, record, cx))
                };
                body.child(self.scroller(scrollbars::Area::RecordFields, content, cx))
            }
        }
    }

    fn properties(&self, record: &Record) -> Div {
        self.ui
            .island()
            .p_4()
            .child(self.detail_grid(record, record.facts.iter()))
    }

    fn device_overview(&self, index: usize, parent: &Record, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let record = self
            .editor
            .beta
            .part_detail
            .and_then(|part| self.editor.beta.analysis.records.get(part))
            .filter(|part| parts::belongs_to(part, parent))
            .unwrap_or(parent);
        let mut content = div().flex().flex_col().gap_2();
        let stats = [
            "Model name",
            "Rack ID",
            "Rack position (U)",
            "Lowest condition",
            "WAN capacity",
            "From",
            "To",
            "kind",
            "Condition (%)",
            "Wear (hours)",
        ]
        .into_iter()
        .filter_map(|key| {
            let value = record_value(record, key)
                .or_else(|| record.numbers.get(key).map(ToString::to_string))?;
            let (title, value) = match key {
                "Lowest condition" => ("Lowest condition", format!("{value}%")),
                "WAN capacity" => ("WAN capacity", format!("{value} Gb/s")),
                "kind" => ("Kind", value),
                _ => (key, value),
            };
            Some((title, value))
        })
        .collect::<Vec<_>>();
        if is_device(parent) {
            content = content.child(ui.island().p_4().child(self.device_parts(index, cx)));
        }
        if record.id != parent.id {
            content = content.child(
                ui.island()
                    .p_3()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        ui.icon_button(
                            "back-to-device",
                            noryx_ui::icons::IconName::ArrowLeft01,
                            "Device settings",
                            false,
                            true,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.editor.beta.part_detail = None;
                            this.reset_detail_view(window, cx);
                        })),
                    )
                    .child(
                        ui.label(self.record_display_name(record, parent), TEXT, FONT_BODY)
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
            );
        }
        if !stats.is_empty() {
            content = content.child(ui.island().p_3().child(ui.stat_panels(stats)));
        }
        content = content.children(self.record_fields(record, cx));
        if record.id != parent.id || (record.fields.is_empty() && !is_device(parent)) {
            content = content.child(self.properties(record));
        } else if record.fields.is_empty() {
            content = content.child(ui.island().p_4().child(ui.meta(
                "No editable settings for this device. Open Details for its saved properties.",
            )));
        }
        content
    }

    fn linked_workloads(&self, table: usize) -> Div {
        let state = &self.editor.beta;
        let count = state.table_records[table].len();
        let ui = self.ui;
        ui.island()
            .flex_1()
            .min_h_0()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(ui.section_title("Workloads", count, None))
            .when(count > 0, |panel| {
                panel.child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .child(state.tables[table].clone()),
                )
            })
            .when(count == 0, |panel| {
                panel.child(ui.meta(if table == SERVER_WORKLOADS {
                    "No workloads are linked to this server in the snapshot."
                } else {
                    "No workloads or service requests were recorded for this customer."
                }))
            })
    }

    fn customer_content(&self, body: Div, record: &Record, tab: usize, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let metrics = ui.island().p_3().flex_none().child(ui.stat_panels([
            ("Ingress", stat(record, "Ingress (Gb/s)")),
            ("Egress", stat(record, "Egress (Gb/s)")),
            ("Health", stat(record, "health")),
            ("Recent availability", stat(record, "recent availability")),
            ("Outage (min)", stat(record, "Total outage (minutes)")),
            ("SLA credits", stat(record, "sla credits")),
        ]));
        let body = body.child(metrics);
        if tab == 0 {
            return body.child(self.linked_workloads(CUSTOMER_WORKLOADS));
        }
        let mut profile = div().id("customer-profile").overflow_y_scroll();
        for field in self.record_fields(record, cx) {
            profile = profile.child(field.mb_2());
        }
        let details = record.facts.iter().filter(|(k, _)| {
            if k == "Price multiplier" {
                return !record
                    .fields
                    .iter()
                    .any(|id| id.ends_with(":price_multiplier"));
            }
            !matches!(
                k.as_str(),
                "Type"
                    | "name"
                    | "display name"
                    | "lifecycle"
                    | "health"
                    | "Ingress (Gb/s)"
                    | "Egress (Gb/s)"
                    | "recent availability"
                    | "Total outage (minutes)"
                    | "sla credits"
            )
        });
        profile = profile.child(
            ui.island()
                .p_4()
                .child(
                    ui.label("Saved contract & services", TEXT, FONT_BODY)
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(self.detail_grid(record, details).mt_3()),
        );
        body.child(self.scroller(scrollbars::Area::RecordFields, profile, cx))
    }

    fn workload_content(&self, record: &Record, tab: usize, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let request = record.id.starts_with("request:");
        let mut links = div().flex().gap_2();
        for (label, prefix) in [("Customer", "customers:"), ("Server", "pool:")] {
            let target = self
                .editor
                .beta
                .analysis
                .records
                .iter()
                .position(|r| r.id.starts_with(prefix) && record.links.contains(&r.id));
            let card = ui
                .island()
                .flex_1()
                .min_w_0()
                .p_3()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div().flex_1().min_w_0().child(ui.meta(label)).child(
                        ui.label(stat(record, label), TEXT, FONT_BODY)
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
                )
                .when_some(target, |card, index| {
                    card.child(
                        ui.button_variant(
                            ("workload-open", index),
                            "Open",
                            noryx_ui::ButtonVariant::Secondary,
                            noryx_ui::ControlSize::Small,
                            true,
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| this.open_record(index, window, cx),
                        )),
                    )
                });
            links = links.child(card);
        }
        let stats = workload_stats(record);
        let mut resources =
            ui.island()
                .p_3()
                .flex()
                .flex_col()
                .gap_2()
                .child(ui.meta(if request {
                    "Requested resources"
                } else {
                    "Saved resources"
                }));
        resources = if stats.is_empty() {
            resources.child(ui.meta("No resource specification recorded."))
        } else {
            resources.child(ui.stat_panels(stats))
        };
        let details = record
            .facts
            .iter()
            .filter(|(key, _)| workload_extra(key, record));
        let contents = div().id("workload-content").overflow_y_scroll();
        let contents = if tab == 0 {
            contents
                .child(resources)
                .child(links.mt_2())
                .child(ui.island().p_4().mt_2().child(ui.meta(if request {
                    "This request has no matched instance in the snapshot."
                } else {
                    "Saved resources are reservations. Live usage can differ."
                })))
        } else {
            contents.child(ui.island().p_4().child(self.detail_grid(record, details)))
        };
        self.scroller(scrollbars::Area::RecordFields, contents, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::{Location, visit};

    #[test]
    fn revisiting_customer_restores_tab_and_discards_cycle() {
        let mut history = Vec::new();
        let customer = Location {
            index: 4,
            tab: 1,
            part: None,
        };
        let workload = visit(&mut history, Some(customer), 7);
        let server = visit(&mut history, Some(workload), 9);
        assert_eq!(history, [customer, workload]);
        assert_eq!(visit(&mut history, Some(server), 4), customer);
        assert!(history.is_empty());
    }
}
