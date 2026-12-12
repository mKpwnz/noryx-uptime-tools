//! Application data binding for the shared typed table and detail pages.
use super::*;
use crate::save::analysis::{Area, Record};
mod business;
mod parts;
pub(super) use business::Location;
use noryx_ui::catalog::{
    data_table::{DataTable, RowAction},
    table_model as model,
};
pub(super) use parts::is_device;

const CUSTOMER_WORKLOADS: usize = 4;
const SERVER_WORKLOADS: usize = 5;
const TYPES: &[&str] = &[
    "Server",
    "Switch",
    "Gateway",
    "EDD",
    "Rack",
    "Component",
    "Customer",
    "Workload",
    "Cable",
    "Power cable",
    "Link group",
    "Security appliance",
    "Patch panel",
    "Module",
    "Delivery",
    "Unknown",
];
pub(super) fn table_index(area: Area) -> Option<usize> {
    match area {
        Area::Hardware => Some(0),
        Area::Network => Some(1),
        Area::Customers => Some(2),
        Area::Workloads => Some(3),
        _ => None,
    }
}
pub(super) fn tables(window: &mut Window, cx: &mut Context<Manager>) -> [Entity<DataTable>; 6] {
    std::array::from_fn(|index| {
        use model::Kind::{Choices, Number, Text};
        let mut columns = vec![
            ("name", "Name", Text),
            (
                "type",
                "Type",
                Choices(TYPES.iter().map(|name| (*name).into()).collect()),
            ),
            ("status", "Status", Text),
        ];
        let widths = match index {
            0 => {
                columns.extend([
                    ("model", "Model", Text),
                    ("place", "Rack / U", Text),
                    ("condition", "Lowest %", Number),
                ]);
                vec![195., 122., 145., 190., 138., 142.]
            }
            1 => {
                columns.extend([
                    ("from", "Device / From", Text),
                    ("to", "To / Policy", Text),
                    ("speed", "WAN Gb/s", Number),
                ]);
                vec![166., 140., 145., 180., 180., 155.]
            }
            CUSTOMER_WORKLOADS | SERVER_WORKLOADS => {
                columns = vec![
                    ("id", "Workload ID", Text),
                    ("service", "Type", Text),
                    if index == CUSTOMER_WORKLOADS {
                        ("server", "Server", Text)
                    } else {
                        ("customer", "Customer", Text)
                    },
                    ("cpu", "vCPU", Number),
                    ("memory", "RAM MB", Number),
                    ("storage", "Disk GB", Number),
                    ("iops", "IOPS", Number),
                    ("accelerator", "GPU", Text),
                ];
                vec![210., 138., 176., 110., 123., 115., 105., 125.]
            }
            3 => {
                columns = vec![
                    ("name", "Workload", Text),
                    ("type", "Type", Text),
                    ("customer", "Customer", Text),
                    ("server", "Server", Text),
                    ("cpu", "vCPU", Number),
                    ("memory", "RAM MB", Number),
                    ("storage", "Disk GB", Number),
                    ("accelerator", "Accelerator", Text),
                ];
                vec![166., 154., 164., 154., 108., 122., 118., 148.]
            }
            _ => {
                columns.extend([
                    ("service", "Service", Text),
                    ("in", "Ingress", Number),
                    ("out", "Egress", Number),
                    ("outage", "Outage min", Number),
                ]);
                vec![176., 135., 125., 156., 142., 142., 158.]
            }
        };
        let model = model::Model::new(
            columns
                .into_iter()
                .map(|(id, label, kind)| model::Column {
                    id: id.into(),
                    label: label.into(),
                    kind,
                })
                .collect(),
            Vec::new(),
        )
        .expect("Static inventory schema");
        let table = cx.new(|cx| {
            DataTable::new_with_columns(
                model,
                &widths,
                |col, value| match (col.id.as_str(), value) {
                    ("in" | "out", model::Value::Number(v)) => {
                        display_fact("Ingress (Gb/s)", &v.to_string()).1
                    }
                    _ => value.display(),
                },
                window,
                cx,
            )
            .distinct_filters(
                match index {
                    3 => &["type", "customer", "server"],
                    CUSTOMER_WORKLOADS => &["service", "server"],
                    SERVER_WORKLOADS => &["service", "customer"],
                    0 | 2 => &["name"],
                    _ => &[],
                },
                cx,
            )
            .row_actions(cx)
            .fill_column(if index >= CUSTOMER_WORKLOADS { 2 } else { 0 }, cx)
        });
        cx.subscribe_in(
            &table,
            window,
            move |this, _, action: &RowAction, window, cx| {
                if this.is_busy() {
                    return;
                }
                if let Some(id) = this.editor.beta.table_records[index].get(action.source_row)
                    && let Some(record) = this
                        .editor
                        .beta
                        .analysis
                        .records
                        .iter()
                        .position(|record| &record.id == id)
                {
                    this.open_record(record, window, cx);
                }
            },
        )
        .detach();
        table
    })
}
fn record_value(record: &Record, label: &str) -> Option<String> {
    record
        .facts
        .iter()
        .find(|(key, _)| key == label)
        .map(|(_, value)| value.clone())
}
fn gpu_summary(record: &Record) -> String {
    let mut values = Vec::new();
    for (key, suffix) in [("vGPU slices", "slices"), ("GPU memory (MB)", "MB")] {
        if let Some(value) = record.numbers.get(key) {
            values.push(format!("{value} {suffix}"));
        }
    }
    if values.is_empty() {
        record_value(record, "vGPU")
            .or_else(|| record_value(record, "Accelerator"))
            .map(|s| if s == "Gpu" { "GPU".into() } else { s })
            .unwrap_or_else(|| "—".into())
    } else {
        values.join(" / ")
    }
}
fn display_fact(label: &str, value: &str) -> (String, String) {
    if matches!(label, "Egress (Gb/s)" | "Ingress (Gb/s)")
        && let Ok(value) = value.parse::<f64>()
        && value.is_finite()
    {
        let bps = value * 1_000_000_000.;
        let (divisor, unit) = [
            (1e12, "Tb/s"),
            (1e9, "Gb/s"),
            (1e6, "Mb/s"),
            (1e3, "kb/s"),
            (1., "b/s"),
        ]
        .into_iter()
        .find(|(scale, _)| bps.abs() >= *scale)
        .unwrap_or((1., "b/s"));
        return (
            label.trim_end_matches(" (Gb/s)").into(),
            format!("{:.2} {unit}", bps / divisor),
        );
    }
    (label.into(), value.into())
}
fn row(record: &Record, index: usize) -> Vec<model::Value> {
    let status = ["status", "lifecycle", "health"]
        .iter()
        .find_map(|label| record_value(record, label))
        .or_else(|| {
            record
                .numbers
                .get("Condition (%)")
                .map(|value| format!("Condition {value}%"))
        })
        .or_else(|| {
            record.booleans.get("powered").map(|value| {
                if *value {
                    "Powered on".into()
                } else {
                    "Powered off".into()
                }
            })
        })
        .unwrap_or_else(|| "Not recorded".into());
    let num = |key: &str| {
        record
            .numbers
            .get(key)
            .copied()
            .map(model::Value::Number)
            .unwrap_or(model::Value::Missing)
    };
    let val = |key: &str| record_value(record, key).unwrap_or_else(|| "—".into());
    if matches!(index, CUSTOMER_WORKLOADS | SERVER_WORKLOADS) {
        return vec![
            model::Value::Text(
                record_value(record, "Workload ID").unwrap_or_else(|| "Request".into()),
            ),
            model::Value::Text(val("Service")),
            model::Value::Text(val(if index == CUSTOMER_WORKLOADS {
                "Server"
            } else {
                "Customer"
            })),
            num("vCPU"),
            num("RAM (MB)"),
            num("Storage (GB)"),
            num("IOPS"),
            model::Value::Text(gpu_summary(record)),
        ];
    }
    if index == 3 {
        return vec![
            model::Value::Text(record.title.clone()),
            model::Value::Text(val("Service")),
            model::Value::Text(val("Customer")),
            model::Value::Text(val("Server")),
            num("vCPU"),
            num("RAM (MB)"),
            num("Storage (GB)"),
            model::Value::Text(gpu_summary(record)),
        ];
    }
    let mut cells = vec![
        model::Value::Text(record.title.clone()),
        model::Value::Choice(
            if record.id.starts_with("cables:")
                && record_value(record, "kind").as_deref() == Some("Power")
            {
                "Power cable".into()
            } else {
                record_value(record, "Type")
                    .filter(|s| TYPES.contains(&s.as_str()))
                    .unwrap_or_else(|| "Unknown".into())
            },
        ),
        model::Value::Text(if record.id.starts_with("cables:") {
            record_value(record, "kind").unwrap_or(status)
        } else {
            status
        }),
    ];
    use model::Value::Text;
    match index {
        0 => cells.extend([
            Text(val("Model name")),
            Text(format!("{} / {}", val("Rack ID"), val("Rack position (U)"))),
            num("Lowest condition"),
        ]),
        1 => cells.extend([
            Text(record_value(record, "From").unwrap_or_else(|| val("Model name"))),
            Text(record_value(record, "To").unwrap_or_else(|| val("wan policy"))),
            num("WAN capacity"),
        ]),
        _ => cells.extend([
            Text(
                record
                    .facts
                    .iter()
                    .filter(|(k, _)| k == "Service")
                    .take(8)
                    .map(|(_, v)| v.clone())
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
            num("Ingress (Gb/s)"),
            num("Egress (Gb/s)"),
            num("Total outage (minutes)"),
        ]),
    }
    cells
}
impl beta_ui::State {
    fn populate_linked_workloads(&mut self, index: usize, cx: &mut Context<Manager>) {
        let owner = &self.analysis.records[index];
        let table_index = if owner.area == Area::Customers {
            CUSTOMER_WORKLOADS
        } else if owner.id.starts_with("pool:") {
            SERVER_WORKLOADS
        } else {
            return;
        };
        let source = &mut self.workload_sources[table_index - CUSTOMER_WORKLOADS];
        if *source == Some(index) {
            return;
        }
        *source = Some(index);
        let records: Vec<_> = self
            .analysis
            .records
            .iter()
            .filter(|r| r.area == Area::Workloads && r.links.contains(&owner.id))
            .take(10000)
            .collect();
        self.table_records[table_index] = records.iter().map(|r| r.id.clone()).collect();
        self.tables[table_index].update(cx, |table, cx| {
            table
                .replace_rows(
                    records.into_iter().map(|r| row(r, table_index)).collect(),
                    cx,
                )
                .expect("Bounded linked workload rows");
            table.reset_view(cx);
        });
    }
    pub(super) fn populate_tables(&mut self, cx: &mut Context<Manager>) {
        self.clear_detail();
        self.workload_sources = [None; 2];
        self.table_query.clear();
        for (index, area) in [
            Area::Hardware,
            Area::Network,
            Area::Customers,
            Area::Workloads,
        ]
        .into_iter()
        .enumerate()
        {
            let records: Vec<_> = self
                .analysis
                .records
                .iter()
                .filter(|record| {
                    if area == Area::Hardware {
                        is_device(record)
                    } else {
                        record.area == area
                    }
                })
                .take(10000)
                .collect();
            self.table_records[index] = records.iter().map(|record| record.id.clone()).collect();
            self.tables[index]
                .update(cx, |table, cx| {
                    table.replace_rows(records.into_iter().map(|r| row(r, index)).collect(), cx)?;
                    table.reset_view(cx);
                    Ok::<_, anyhow::Error>(())
                })
                .expect("Decoded bounded inventory table");
        }
    }
}
impl Manager {
    pub(super) fn sync_inventory_query(&mut self, cx: &mut Context<Self>) {
        let query = self.editor.beta.query.read(cx).value().to_string();
        if query == self.editor.beta.table_query {
            return;
        }
        self.editor.beta.table_query = query.clone();
        for table in &self.editor.beta.tables[..CUSTOMER_WORKLOADS] {
            table.update(cx, |table, cx| table.search(&query, cx));
        }
    }
    pub(super) fn inventory_table(&self, area: Area, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let index = table_index(area).expect("Inventory route");
        let linked: BTreeSet<_> = self
            .editor
            .beta
            .analysis
            .records
            .iter()
            .flat_map(|record| record.fields.iter().map(String::as_str))
            .collect();
        div().flex_1().min_h_0().flex().flex_col().gap_2()
            .children(self.editor.beta.fields.iter().enumerate().filter(|(_,field)|field.definition.area==area && !linked.contains(field.definition.id.as_str())).map(|(index,_)|self.beta_field(index,cx).mb_0()))
            .child(ui.island().p_2().child(self.editor.beta.query.clone()))
            .child(ui.island().p_4().flex_1().min_h_0().child(self.editor.beta.tables[index].clone()))
            .when(area == Area::Hardware, |body| body.child(self.unassigned_parts(cx)))
            .child(ui.meta(match area{Area::Workloads=>"Request rows show demand without a matching unit. A dash means the snapshot provides no confirmed value.",Area::Customers=>"Traffic filters use Gb/s. Double-click a customer to inspect saved services and contracts.", Area::Network=>"WAN capacity sums subscribed lines. It does not measure throughput. Port numbers use saved indices.",_=>"Lowest % shows the lowest reported condition of linked parts. A dash means unavailable."}))
    }
}

#[cfg(test)]
mod workload_tests {
    use super::{Area, BTreeMap, CUSTOMER_WORKLOADS, Record, model, row};
    #[test]
    fn customer_row_preserves_wide_ids_and_distinguishes_missing_resources() {
        let id = "72057594037927937";
        let record = Record {
            id: format!("units:{id}"),
            title: "VM".into(),
            area: Area::Workloads,
            facts: vec![
                ("Workload ID".into(), id.into()),
                ("Service".into(), "VM".into()),
                ("Server".into(), "Server A".into()),
                ("Customer".into(), "Customer B".into()),
            ],
            numbers: BTreeMap::from([
                ("vCPU".into(), 0.536),
                ("RAM (MB)".into(), 530.),
                ("Storage (GB)".into(), 0.),
                ("GPU memory (MB)".into(), 4096.),
            ]),
            booleans: Default::default(),
            links: vec![],
            fields: vec![],
        };
        use model::Value::{Missing, Number, Text};
        let all = row(&record, 3);
        assert_eq!(all.len(), 8);
        assert_eq!(all[1], Text("VM".into()));
        assert_eq!(all[3], Text("Server A".into()));
        let server = row(&record, super::SERVER_WORKLOADS);
        assert_eq!(server[2], Text("Customer B".into()));
        assert_eq!(server[0], Text(id.into()));
        assert_eq!(
            row(&record, CUSTOMER_WORKLOADS),
            vec![
                Text(id.into()),
                Text("VM".into()),
                Text("Server A".into()),
                Number(0.536),
                Number(530.),
                Number(0.),
                Missing,
                Text("4096 MB".into()),
            ]
        );
    }
}

#[cfg(all(test, target_os = "linux"))]
mod regression {
    use crate::save::analysis::Area;
    use crate::{
        presentation::{Manager, beta_ui, editor_ui, theme},
        save,
    };
    use gpui::{AppContext, IntoElement, px};
    use gpui::{Modifiers, TestAppContext, WindowAppearance, point, size};
    #[gpui::test]
    fn actual_row_action_opens_detail_page_and_confirmed_record_edit_joins_global_review(
        cx: &mut TestAppContext,
    ) {
        let executor = cx.executor();
        executor.allow_parking();
        let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let target = slot.clone();
        let (root, cx) = cx.add_window_view(|window, cx| {
            let manager = cx.new(|cx| {
                Manager::with_preferences(
                    window,
                    cx,
                    WindowAppearance::Dark,
                    theme::Preferences::default(),
                )
            });
            *target.borrow_mut() = Some(manager.clone());
            noryx_ui::catalog::Root::new(manager, window, cx)
        });
        let manager = slot.borrow_mut().take().unwrap();
        manager.update(cx, |this, cx| {
            this.selected_save = Some("synthetic.save".into());
            this.loaded = Some(save::decode(save::analysis::tests::fixture()).unwrap());
            this.sync_editor(cx);
            this.editor.section = editor_ui::Section::Beta(Area::Hardware);
        });
        for _ in 0..6 {
            cx.draw(point(px(0.), px(0.)), size(px(1600.), px(900.)), |_, _| {
                root.clone().into_any_element()
            });
            executor.run_until_parked();
        }
        let action = cx
            .debug_bounds("table-row-action-0")
            .expect("Actual shared table action");
        assert_eq!(action.size.height, px(24.));
        assert!(manager.read_with(cx, |this, _| {
            !this.editor.beta.table_records[0]
                .iter()
                .any(|id| id.starts_with("components:"))
        }));
        cx.simulate_click(action.center(), Modifiers::default());
        for _ in 0..6 {
            cx.draw(point(px(0.), px(0.)), size(px(1600.), px(900.)), |_, _| {
                root.clone().into_any_element()
            });
            executor.run_until_parked();
        }
        let (record, index, original) = manager.read_with(cx, |this, _| {
            let record = this.editor.beta.detail.expect("Selected record");
            let id = &this.editor.beta.analysis.records[record].fields[0];
            let index = this
                .editor
                .beta
                .fields
                .iter()
                .position(|field| &field.definition.id == id)
                .unwrap();
            (record, index, this.loaded.as_ref().unwrap().raw.clone())
        });
        assert!(cx.debug_bounds("record-page-content").is_some());
        assert!(!manager.read_with(cx, |this, _| this.editor.beta.fields[index].editing));
        cx.update(|window, cx| {
            manager.update(cx, |this, cx| {
                this.beta_action(index, beta_ui::Action::Edit, window, cx)
            })
        });
        manager.update(cx, |this, cx| {
            let input = this.editor.beta.fields[index]
                .input
                .as_ref()
                .expect("Editable record name");
            input.update(cx, |input, cx| {
                input.set_value("Renamed synthetic server", cx)
            });
        });
        cx.update(|window, cx| {
            manager.update(cx, |this, cx| {
                this.beta_action(index, beta_ui::Action::Save, window, cx)
            })
        });
        manager.read_with(cx, |this, _| {
            assert_eq!(this.editor.beta.detail, Some(record));
            assert_eq!(this.editor.beta.edits().len(), 1);
            assert_eq!(this.loaded.as_ref().unwrap().raw, original);
            assert!(this.plan.is_none());
        });
        for _ in 0..2 {
            cx.draw(point(px(0.), px(0.)), size(px(1600.), px(900.)), |_, _| {
                root.clone().into_any_element()
            });
            executor.run_until_parked();
        }
        let part = manager.read_with(cx, |this, _| {
            this.editor
                .beta
                .analysis
                .records
                .iter()
                .position(|record| record.id == "components:1")
                .unwrap()
        });
        let badge = cx
            .debug_bounds(format!("device-part-{part}").leak())
            .expect("Owned PSU badge");
        cx.simulate_click(badge.center(), Modifiers::default());
        executor.run_until_parked();
        assert_eq!(
            manager.read_with(cx, |this, _| this.editor.beta.part_detail),
            Some(part)
        );
        let condition = manager.read_with(cx, |this, _| {
            this.editor
                .beta
                .fields
                .iter()
                .position(|field| field.definition.id == "components:1:health_pct")
                .unwrap()
        });
        cx.update(|window, cx| {
            manager.update(cx, |this, cx| {
                this.beta_action(condition, beta_ui::Action::Edit, window, cx)
            })
        });
        cx.update(|window, cx| {
            manager.update(cx, |this, cx| {
                this.editor.beta.fields[condition]
                    .number
                    .as_ref()
                    .unwrap()
                    .update(cx, |input, cx| input.set_value("55", window, cx))
            })
        });
        cx.update(|window, cx| {
            manager.update(cx, |this, cx| {
                this.beta_action(condition, beta_ui::Action::Save, window, cx)
            })
        });
        manager.read_with(cx, |this, _| {
            assert_eq!(this.editor.beta.detail, Some(record));
            assert_eq!(this.editor.beta.edits().len(), 2);
            assert_eq!(this.loaded.as_ref().unwrap().raw, original);
        });
        for _ in 0..2 {
            cx.draw(point(px(0.), px(0.)), size(px(1600.), px(900.)), |_, _| {
                root.clone().into_any_element()
            });
            executor.run_until_parked();
        }
        let back = cx.debug_bounds("record-back").expect("Page back button");
        cx.simulate_click(back.center(), Modifiers::default());
        executor.run_until_parked();
        assert!(manager.read_with(cx, |this, _| this.editor.beta.detail.is_none()));
    }
}

#[cfg(test)]
mod display_tests {
    use super::display_fact;
    #[test]
    fn traffic_units_are_display_only_with_two_decimals() {
        assert_eq!(
            display_fact("Egress (Gb/s)", "0.000510308983246436"),
            ("Egress".into(), "510.31 kb/s".into())
        );
        assert_eq!(
            display_fact("Ingress (Gb/s)", "0.03"),
            ("Ingress".into(), "30.00 Mb/s".into())
        );
        assert_eq!(
            display_fact("Egress (Gb/s)", "1.123456"),
            ("Egress".into(), "1.12 Gb/s".into())
        );
        assert_eq!(
            display_fact("Egress (Gb/s)", "NaN"),
            ("Egress (Gb/s)".into(), "NaN".into())
        );
        assert_eq!(display_fact("ID", "1234"), ("ID".into(), "1234".into()));
    }
}
