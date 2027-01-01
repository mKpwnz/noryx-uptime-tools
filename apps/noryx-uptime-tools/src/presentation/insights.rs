use super::*;
use noryx_ui::BadgeVariant;
impl Manager {
    pub(super) fn overview(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let analysis = &self.editor.beta.analysis;
        let mut metrics = div().flex().flex_wrap().gap_2();
        for (key, label) in [
            ("Customer", "Customers"),
            ("Workload", "Workloads"),
            ("Server", "Servers"),
            ("Rack", "Racks"),
            ("Component", "Parts"),
            ("Work order", "Work orders"),
            ("Spare", "Spares"),
        ] {
            let value = analysis
                .counts
                .get(key)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "—".into());
            metrics = metrics.child(
                ui.island()
                    .flex_1()
                    .min_w(px(112.))
                    .p_4()
                    .child(ui.meta(label))
                    .child(
                        ui.label(value, TEXT, FONT_HEADING)
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
            );
        }
        let mut incidents = ui.island().p_4().child(
            ui.label("Open incidents", TEXT, FONT_SECTION)
                .font_weight(FontWeight::SEMIBOLD),
        );
        if let Some(items) = &analysis.incidents {
            if items.is_empty() {
                incidents = incidents.child(ui.meta("No unresolved incidents recorded.").mt_2());
            }
            for (i, item) in items.iter().take(40).enumerate() {
                let index = item.customer.and_then(|id| {
                    let key = format!("customers:{id}");
                    analysis.records.iter().position(|r| r.id == key)
                });
                let customer = item.customer.map(|id| {
                    index
                        .map(|index| format!("{} · #{id}", analysis.records[index].title))
                        .unwrap_or_else(|| format!("Customer {id}"))
                });
                let service = if item.service == "Vm" {
                    "Virtual machines"
                } else {
                    &item.service
                };
                let title = [
                    customer.as_deref().unwrap_or_default(),
                    service,
                    &item.symptom,
                ]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
                incidents = incidents.child(
                    div()
                        .flex()
                        .gap_3()
                        .items_center()
                        .mt_3()
                        .child(
                            ui.badge(if item.confirmed { "CONFIRMED" } else { "OPEN" }, false)
                                .variant(BadgeVariant::Warning),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(ui.label(item.reason.clone(), TEXT, FONT_BODY))
                                .child(ui.meta(title)),
                        )
                        .when_some(index, |row, index| {
                            row.child(
                                ui.button(("inspect-incident", i), "Customer", false, true)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_record(index, window, cx);
                                    })),
                            )
                        }),
                );
            }
            if items.len() > 40 {
                incidents = incidents.child(ui.meta(format!(
                    "Showing the first 40 of {} incidents.",
                    items.len()
                )));
            }
        } else {
            incidents = incidents.child(ui.meta("Incident data unavailable or incomplete.").mt_2());
        }
        let mut body = div()
            .flex()
            .flex_col()
            .gap_2()
            .mb_2()
            .child(metrics)
            .child(incidents);
        let low = analysis
            .records
            .iter()
            .filter(|r| {
                r.numbers.get("Condition (%)").is_some_and(|n| *n < 50.)
                    && r.facts
                        .iter()
                        .any(|(label, value)| label == "status" && value == "Healthy")
            })
            .count();
        if low > 0 {
            body=body.child(ui.row("Condition and status",format!("{low} parts below 50% condition still report Healthy. Check the stored values before editing."),ui.button("condition-details","Diagnostics",false,true).on_click(cx.listener(|this,_,window,cx|this.editor_navigate(editor_ui::Section::Beta(save::analysis::Area::Diagnostics),window,cx)))).rounded(px(8.)));
        }
        let mut risk = ui
            .island()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                ui.label("Shared racks and zones", TEXT, FONT_SECTION)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(ui.meta("A rack or zone outage could affect multiple control-plane hosts."));
        let mut show = false;
        for service in editor_ui::Service::ALL {
            if let Some(p) = analysis
                .placements
                .get(&service.record_id())
                .filter(|p| p.shared())
            {
                let (racks, zones) = p.spread();
                show = true;
                risk = risk.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(ui.label(service.label(), TEXT, FONT_BODY).flex_1())
                        .child(ui.meta(format!(
                            "Hosts {}   ·   Racks {racks}   ·   Zones {zones}",
                            p.hosts.len()
                        )))
                        .child(
                            ui.button(
                                SharedString::from(format!("placement-{}", service.tag())),
                                "Inspect",
                                false,
                                true,
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.editor_navigate(
                                        editor_ui::Section::Service(service),
                                        window,
                                        cx,
                                    )
                                },
                            )),
                        )
                        .rounded(px(8.)),
                );
            }
        }
        if show {
            body = body.child(risk);
        }
        if let Some(i) = self
            .editor
            .beta
            .fields
            .iter()
            .position(|f| f.definition.id == "staff:auto-evacuate")
        {
            body = body.child(self.beta_field(i, cx).mb_0());
        }
        body
    }

    pub(super) fn placement(&self, service: editor_ui::Service, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let state = &self.editor.beta;
        let mut panel = div().flex().flex_col().gap(px(3.)).child(
            ui.label("Control-plane placement", TEXT, 15.)
                .font_weight(FontWeight::SEMIBOLD)
                .mb_2(),
        );
        let Some(p) = state.analysis.placements.get(&service.record_id()) else {
            return panel.child(ui.meta("No placement recorded for this service. A configured target does not confirm capacity."));
        };
        let (racks, zones) = p.spread();
        let label = if !p.complete {
            "Incomplete"
        } else if racks < p.hosts.len() {
            "Shared rack"
        } else if zones < p.hosts.len() {
            "Shared zone"
        } else {
            "Recorded"
        };
        for &(host, rack, zone, unit) in &p.hosts {
            let pos = |n: Option<u64>| n.map(|v| v.to_string()).unwrap_or_else(|| "—".into());
            let key = format!("pool:{host}");
            let record = state
                .analysis
                .records
                .iter()
                .enumerate()
                .find(|(_, r)| r.id == key);
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .min_h(px(54.))
                    .rounded(px(4.))
                    .bg(ui.rgb(if ui.dark { 0x20242c } else { SURFACE }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                ui.label(
                                    record.map_or_else(
                                        || format!("Host {host}"),
                                        |(_, r)| r.title.clone(),
                                    ),
                                    TEXT,
                                    14.,
                                )
                                .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(ui.meta(format!(
                                "Rack {} / U{} · AZ {}",
                                pos(rack),
                                pos(unit),
                                pos(zone)
                            ))),
                    )
                    .child(ui.label(
                        label,
                        if p.complete && !p.shared() {
                            0x2ccc88
                        } else {
                            0xffb54a
                        },
                        12.,
                    ))
                    .when_some(record, |row, (i, _)| {
                        row.child(
                            ui.icon_button(
                                ("inspect-host", i),
                                noryx_ui::icons::IconName::Server,
                                "Inspect",
                                false,
                                true,
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| this.open_record(i, window, cx),
                            )),
                        )
                    }),
            );
        }
        panel.child(
            ui.meta("Original placement only. Applying a target does not move running services."),
        )
    }
}
