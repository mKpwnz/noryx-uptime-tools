//! Application data binding for the shared typed table and detail pages.
use super::*;
use crate::save::analysis::{Area, Record};
mod business;
mod parts;
#[derive(Default)]
pub(super) struct PartsIndex {
    assigned: BTreeMap<String, Vec<usize>>,
    unassigned: Vec<usize>,
    linked: BTreeSet<String>,
    fields: BTreeMap<String, usize>,
    by_id: BTreeMap<String, usize>,
    unlinked: Vec<usize>,
    scroll: UniformListScrollHandle,
    sections: BTreeMap<Option<usize>, Vec<parts::PartLine>>,
}
pub(super) use business::Location;
use noryx_ui::catalog::{
    data_table::{DataTable, RowAction},
    table_model as model,
};
pub(super) use parts::is_device;

#[derive(Default)]
pub(super) struct DevicePreview {
    key: Option<(String, String, String)>,
    image: Option<std::sync::Arc<RenderImage>>,
    revision: u64,
    shared: bool,
}
impl DevicePreview {
    #[cfg(all(windows, feature = "dev-build"))]
    pub(super) fn ready_for_audit(&self) -> bool {
        self.image.is_some()
    }
    pub(super) fn clear(&mut self, cx: &mut Context<Manager>) {
        self.key = None;
        self.revision = self.revision.wrapping_add(1);
        if let Some(image) = self.image.take() {
            if !self.shared {
                cx.drop_image(image, None);
            }
            self.shared = false;
        }
    }
}
impl Manager {
    pub(super) fn inventory_preview(&mut self, cx: &mut Context<Self>) {
        use crate::explorer::studio::Mesh;
        if self.planner.editor_loading {
            return;
        }
        let editor_ui::Section::Beta(area @ (Area::Network | Area::Hardware)) = self.editor.section
        else {
            return;
        };
        let index = usize::from(area == Area::Network);
        let state = &self.editor.beta;
        let record = state.tables[index]
            .read(cx)
            .selected_source(cx)
            .and_then(|row| state.table_records[index].get(row))
            .and_then(|id| state.part_index.by_id.get(id))
            .and_then(|&i| state.analysis.records.get(i));
        let resolve = |r: &Record| {
            let name = record_value(r, "Model name")?;
            let saved = |field| {
                record_value(r, field).filter(|s| !matches!(s.as_str(), "" | "Not set" | "—"))
            };
            let source = saved("Model pack");
            let id = saved("Model model");
            let mut candidates = self
                .explorer
                .catalog
                .packages
                .iter()
                .filter(|p| source.as_ref().is_none_or(|s| s == &p.pack.manifest.id))
                .flat_map(|p| p.models.iter().map(move |m| (p, m)))
                .filter(|(_, m)| {
                    let model_id = id
                        .as_deref()
                        .filter(|v| *v != "procedural")
                        .unwrap_or(&name);
                    model_id == m.id
                        || model_id == format!("{}:{}", source.as_deref().unwrap_or_default(), m.id)
                        || (model_id == name && m.name == name)
                });
            let (pack, model) = candidates.next()?;
            if candidates.next().is_some() {
                return None;
            }
            Some((
                (
                    pack.pack.manifest.id.clone(),
                    pack.pack.manifest.version.clone(),
                    model.id.clone(),
                ),
                model.clone(),
                self.cached_face(pack, model),
            ))
        };
        let request = record.and_then(resolve);
        let preview = &mut self.editor.beta.preview;
        if preview.key.as_ref() == request.as_ref().map(|(key, _, _)| key) {
            return;
        }
        preview.clear(cx);
        let Some((key, model, cached)) = request else {
            return;
        };
        preview.key = Some(key);
        if cached.is_some() {
            preview.shared = true;
            preview.image = cached;
            return;
        }
        let revision = preview.revision;
        let game = self.discovery.game.clone();
        let task = cx.background_spawn(async move {
            let mesh = Mesh::hardware(&model, game.as_deref(), true, 0).ok()?;
            explorer::property_face(&mesh, &model)
        });
        cx.spawn(async move |weak, cx| {
            let image = task.await;
            let _ = weak.update(cx, |v, cx| {
                if v.editor.beta.preview.revision == revision {
                    v.editor.beta.preview.image = image;
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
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
        let mut widths = match index {
            0 => {
                columns.extend([
                    ("model", "Model", Text),
                    ("place", "Rack / U", Text),
                    ("condition", "Lowest %", Number),
                ]);
                vec![178., 108., 118., 150., 116., 122.]
            }
            1 => {
                columns.pop();
                columns.extend([("speed", "Capacity", Number), ("policy", "Policy", Text)]);
                vec![160., 152., 142., 142.]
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
        let numbered = index < 4;
        if numbered {
            columns.insert(0, ("ordinal", "#", Number));
            widths.insert(0, 56.);
        }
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
            let table = DataTable::new_with_columns(
                model,
                &widths,
                |col, value| match (col.id.as_str(), value) {
                    ("speed", model::Value::Number(v)) => format!("{v} Gb/s"),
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
            );
            let table = if index <= 1 {
                table
            } else {
                table.row_actions(cx)
            };
            table
                .row_icon(
                    if numbered { 2 } else { 1 },
                    |kind| {
                        use noryx_ui::icons::IconName;
                        match kind.display().to_ascii_lowercase().as_str() {
                            "switch" | "network" | "gateway" | "cable" => IconName::Network,
                            "server" | "host" | "rack" => IconName::Server,
                            "customer" => IconName::Users,
                            "database" => IconName::Database,
                            "appliance" => IconName::Shield01,
                            _ => IconName::Cube,
                        }
                    },
                    cx,
                )
                .fill_column(if numbered { 1 } else { 2 }, cx)
        });
        let mut previous = None;
        cx.observe(&table, move |v, table, cx| {
            let table = table.read(cx);
            let next = (
                table.selected_source(cx),
                table.visible_rows(cx),
                table.wide_rows(),
            );
            if previous == Some(next) {
                return;
            }
            if index == 0 && previous.is_some_and(|(selected, _, _)| selected != next.0) {
                v.editor
                    .beta
                    .part_index
                    .scroll
                    .scroll_to_item(0, ScrollStrategy::Top);
            }
            previous = Some(next);
            if index <= 1 {
                v.inventory_preview(cx);
            }
            cx.notify();
        })
        .detach();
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
        1 => {
            cells.truncate(2);
            cells.extend([
                num("WAN capacity"),
                Text(
                    record_value(record, "wan policy")
                        .or_else(|| record_value(record, "link mode"))
                        .unwrap_or_else(|| "—".into()),
                ),
            ]);
        }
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
        self.part_index = PartsIndex::build(&self.analysis.records);
        for (i, field) in self.fields.iter().enumerate() {
            self.part_index
                .fields
                .insert(field.definition.id.clone(), i);
            if !self.part_index.linked.contains(&field.definition.id) {
                self.part_index.unlinked.push(i);
            }
        }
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
                    table.replace_rows(
                        records
                            .into_iter()
                            .enumerate()
                            .map(|(n, r)| {
                                let mut cells = row(r, index);
                                cells.insert(0, model::Value::Number((n + 1) as f64));
                                cells
                            })
                            .collect(),
                        cx,
                    )?;
                    table.reset_view(cx);
                    if index <= 1 {
                        table.select_row(0, cx);
                    }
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
    // A percentage width alone leaves GPUI using the original raster height.
    pub(super) fn property_thumbnail(
        image: std::sync::Arc<RenderImage>,
        width: f32,
    ) -> impl IntoElement + use<> {
        let size = image.size(0);
        let height = (width * size.height.0 as f32 / size.width.0.max(1) as f32)
            .ceil()
            .clamp(1., 162.);
        div()
            .debug_selector(|| "property-face".into())
            .w_full()
            .h(px(height))
            .flex_none()
            .child(img(image).size_full().object_fit(ObjectFit::Contain))
    }

    pub(super) fn hardware_width(&self) -> f32 {
        let max_width = (self.viewport_width - self.nav_width() - 504.).clamp(260., 680.);
        self.editor
            .inspector_width
            .unwrap_or_else(|| self.inspector_width())
            .clamp(260., max_width)
    }

    fn table_strip(&self, index: usize, cx: &Context<Self>) -> Div {
        use noryx_ui::icons::IconName;
        let ui = self.ui;
        let table = self.editor.beta.tables[index].read(cx);
        let title = match index {
            0 => "Devices",
            1 => "Network",
            2 => "Customers",
            _ => "Workloads",
        };
        let visible = table.visible_rows(cx);
        let total = self.editor.beta.table_records[index].len();
        let count = if visible == total {
            format!("{total} records")
        } else {
            format!("{visible} of {total}")
        };
        div()
            .debug_selector(|| "inventory-toolbar".into())
            .flex()
            .items_center()
            .gap_2()
            .flex_none()
            .min_h(px(32.))
            .when(self.viewport_width >= 1450., |v| {
                v.child(ui.label(title, TEXT, 15.).font_weight(FontWeight::SEMIBOLD))
            })
            .child(ui.badge(count, false))
            .child(div().flex_1())
            .child(table.type_picker(cx))
            .child(
                div()
                    .w(px(270.))
                    .min_w(px(110.))
                    .child(self.editor.beta.query.clone()),
            )
            .child(noryx_ui::tooltip::text(
                "density-tip",
                "Toggle row spacing",
                ui.glyph_action("toggle-density", IconName::GridTable, true)
                    .debug_selector(|| "table-density".into())
                    .when(table.wide_rows(), |v| v.bg(ui.rgb(HOVER)))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.editor.beta.tables[index].update(cx, |table, cx| table.toggle_density(cx))
                    })),
            ))
            .child(noryx_ui::tooltip::text(
                "clear-table-tip",
                "Clear sorting, filters and search",
                ui.glyph_action("table-reset", IconName::ArrowReloadHorizontal, true)
                    .debug_selector(|| "table-reset".into())
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.editor.beta.tables[index].update(cx, |table, cx| table.reset_view(cx));
                        v.editor
                            .beta
                            .query
                            .update(cx, |field, cx| field.set_value("", cx));
                        v.sync_inventory_query(cx);
                        cx.notify();
                    })),
            ))
    }

    fn network_settings(&self, cx: &Context<Self>) -> Vec<Div> {
        let beta = &self.editor.beta;
        beta.part_index
            .unlinked
            .iter()
            .copied()
            .filter(|&i| beta.fields[i].definition.area == Area::Network)
            .map(|idx| self.beta_field_content(idx, cx).w_full().mb_2())
            .collect()
    }
    pub(super) fn inventory_table(&self, area: Area, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let index = table_index(area).expect("Inventory route");
        let beta = &self.editor.beta;
        let selected = beta.tables[index]
            .read(cx)
            .selected_source(cx)
            .and_then(|row| beta.table_records[index].get(row))
            .and_then(|id| beta.part_index.by_id.get(id))
            .map(|&i| (i, &beta.analysis.records[i]));
        let hardware = area == Area::Hardware;
        let standalone = beta
            .part_index
            .unlinked
            .iter()
            .copied()
            .filter(|&i| beta.fields[i].definition.area == area)
            .map(|index| self.beta_field(index, cx).mb_0());
        let mut grid = ui.island().flex_1().min_h_0().min_w_0().p_3().flex().flex_col().gap_3()
            .when(area != Area::Network, |v| v.children(standalone))
            .child(self.table_strip(index,cx))
            .child(div().flex_1().min_h_0().child(beta.tables[index].clone()))
            .when(!hardware && area != Area::Network, |v| v.child(ui.meta(match area {
                Area::Workloads => "Request rows show demand without a matching unit. A dash means the snapshot provides no confirmed value.",
                Area::Customers => "Traffic filters use Gb/s. Double-click a customer to inspect saved services and contracts.",
                _ => "Lowest % shows the lowest reported condition of linked parts. A dash means unavailable."
            })));
        if !hardware && area != Area::Network {
            return grid;
        }
        grid = grid.debug_selector(move || {
            if hardware {
                "hardware-grid".into()
            } else {
                "network-grid".into()
            }
        });
        let mut center = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(grid);
        let mut inspector = ui
            .island()
            .flex_none()
            .w(px(self.hardware_width()))
            .debug_selector(move || {
                if hardware {
                    "hardware-inspector".into()
                } else {
                    "network-inspector".into()
                }
            })
            .p_4()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                ui.label("Properties", TEXT, FONT_TITLE)
                    .mb_1()
                    .font_weight(FontWeight::SEMIBOLD),
            );
        if let Some((i, record)) = selected {
            let button = ui
                .icon_button(
                    "inspect-record",
                    noryx_ui::icons::IconName::File01,
                    "Saved properties",
                    false,
                    !self.is_busy(),
                )
                .debug_selector(|| "inspect-record".into())
                .on_click(cx.listener(move |this, _, window, cx| this.open_record(i, window, cx)));
            let collapsed = |title: &'static str| self.editor.beta.expanded.contains(title);
            let heading = |title: &'static str| {
                let hidden = collapsed(title);
                use noryx_ui::icons::{Icon, IconName};
                div()
                    .id(title)
                    .w_full()
                    .h(px(32.))
                    .when(title != "Identification", |row| row.mt_2())
                    .mb_1()
                    .rounded(px(4.))
                    .flex()
                    .gap_1()
                    .items_center()
                    .cursor_pointer()
                    .hover(move |v| v.bg(ui.rgb(HOVER)))
                    .child(
                        Icon::new(if hidden {
                            IconName::ChevronRight
                        } else {
                            IconName::ChevronDown
                        })
                        .size(14.),
                    )
                    .child(ui.label(title, TEXT, 14.).font_weight(FontWeight::SEMIBOLD))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        let set = &mut v.editor.beta.expanded;
                        if !set.remove(title) {
                            set.insert(title.to_owned());
                        }
                        cx.notify();
                    }))
            };
            let mut facts = div()
                .id(("inspector-fields", i))
                .w_full()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll();
            let fields = &self.editor.beta.fields;
            let editable = |idx| self.beta_field_content(idx, cx).w_full().mb_2();
            let local = || {
                record
                    .fields
                    .iter()
                    .filter_map(|id| beta.part_index.fields.get(id).copied())
            };

            facts = facts.child(heading("Identification"));
            if !collapsed("Identification") {
                for idx in local().filter(|&i| fields[i].definition.label == "Name") {
                    facts = facts.child(editable(idx));
                }
            }
            let fact = |key: &str, value: &str| {
                let (key, value) = match key {
                    "Model power w" => ("Rated power".to_owned(), format!("{value} W")),
                    "Model name" => ("Model".to_owned(), value.to_owned()),
                    "wan policy" => ("WAN policy".to_owned(), value.to_owned()),
                    _ => display_fact(key, value),
                };
                div()
                    .mb_2()
                    .flex()
                    .w_full()
                    .min_h(px(24.))
                    .gap_2()
                    .child(
                        ui.label(key, MUTED, 13.)
                            .w(px((self.hardware_width() * 0.32).min(136.)))
                            .flex_none()
                            .whitespace_normal(),
                    )
                    .child(
                        ui.label(value, TEXT, 13.)
                            .flex_1()
                            .min_w_0()
                            .whitespace_normal(),
                    )
            };
            let identity = |key: &str| {
                matches!(
                    key,
                    "Model name"
                        | "Model"
                        | "Type"
                        | "Rack ID"
                        | "Rack position (U)"
                        | "Availability zone ID"
                        | "ID"
                        | "Rated power (W)"
                        | "Model power w"
                )
            };
            if !collapsed("Identification") {
                for (key, value) in record.facts.iter().filter(|(k, _)| identity(k)) {
                    facts = facts.child(fact(key, value));
                }
            }
            if !hardware {
                facts = facts.child(heading("Network policy"));
                if !collapsed("Network policy") {
                    facts = facts.children(self.network_settings(cx));
                    for idx in local().filter(|&i| fields[i].definition.label != "Name") {
                        facts = facts.child(editable(idx));
                    }
                    for key in ["wan policy", "From", "To", "link mode"] {
                        if let Some(value) = record_value(record, key) {
                            facts = facts.child(fact(key, &value));
                        }
                    }
                    if let Some(capacity) = record.numbers.get("WAN capacity") {
                        facts = facts.child(fact("WAN capacity", &format!("{capacity} Gb/s")));
                    }
                }
            }
            facts = facts.child(heading("Saved details"));
            if !collapsed("Saved details") {
                facts = facts.children(
                    record
                        .facts
                        .iter()
                        .filter(|(k, _)| {
                            !identity(k)
                                && (hardware
                                    || !matches!(
                                        k.as_str(),
                                        "wan policy" | "From" | "To" | "link mode"
                                    ))
                                && (hardware || !local().any(|i| fields[i].definition.label == *k))
                        })
                        .map(|(k, v)| fact(k, v)),
                );
            }

            inspector = inspector
                .child(
                    ui.label(record.title.clone(), TEXT, 15.)
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate(),
                )
                .when_some(self.editor.beta.preview.image.clone(), |panel, image| {
                    panel.child(Self::property_thumbnail(image, self.hardware_width() - 32.))
                })
                .child(self.scroller(scrollbars::Area::RecordProperties, facts, cx))
                .child(button);
        } else {
            inspector = inspector.child(div().debug_selector(|| "inspector-empty".into()).child(
                ui.meta("Select a device to see its saved properties and installed parts."),
            ));
            if !hardware {
                inspector = inspector.children(self.network_settings(cx));
            }
        }
        if hardware && (selected.is_some() || !beta.part_index.unassigned.is_empty()) {
            center = center.child(
                ui.island()
                    .flex()
                    .flex_col()
                    .p_3()
                    .h(relative(0.38))
                    .min_h_0()
                    .debug_selector(|| "parts-island".into())
                    .child(self.parts_panel(selected.map(|(i, _)| i), cx)),
            );
        }
        let owner = cx.weak_entity();
        let splitter = div()
            .id("resize-hardware")
            .w(px(8.))
            .h_full()
            .flex_none()
            .debug_selector(|| "hardware-splitter".into())
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        let drag = owner.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                            if phase != DispatchPhase::Capture
                                || event.pressed_button != Some(MouseButton::Left)
                            {
                                return;
                            }
                            if let Some((x, width)) = drag
                                .read_with(cx, |v, _| v.editor.inspector_drag)
                                .ok()
                                .flatten()
                            {
                                drop(drag.update(cx, |v, cx| {
                                    v.editor.inspector_width =
                                        Some(width + f32::from(x - event.position.x));
                                    cx.notify();
                                }));
                                cx.stop_propagation();
                            }
                        });
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture && event.button == MouseButton::Left
                            {
                                drop(owner.update(cx, |v, cx| {
                                    if let Some((x, width)) = v.editor.inspector_drag.take() {
                                        v.editor.inspector_width =
                                            Some(width + f32::from(x - event.position.x));
                                        cx.notify();
                                    }
                                }));
                            }
                        });
                    },
                )
                .size_full(),
            )
            .cursor(CursorStyle::ResizeLeftRight)
            .hover(|style| style.bg(ui.rgb(ACCENT_TEXT).opacity(0.25)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|v, e: &MouseDownEvent, _, cx| {
                    if e.click_count == 2 {
                        v.editor.inspector_width = None;
                        v.editor.inspector_drag = None;
                    } else {
                        v.editor.inspector_drag = Some((e.position.x, v.hardware_width()));
                    }
                    cx.stop_propagation();
                    cx.notify();
                }),
            );
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(center)
            .child(splitter)
            .child(inspector)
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

#[cfg(all(test, any(windows, target_os = "linux")))]
mod regression {
    use crate::save::analysis::Area;
    use crate::{
        presentation::{Manager, beta_ui, editor_ui, theme},
        save,
    };
    use gpui::{AppContext, IntoElement, px};
    use gpui::{Modifiers, TestAppContext, WindowAppearance, point, size};
    #[gpui::test]
    fn large_hardware_view_keeps_offscreen_parts_out_of_the_frame(cx: &mut TestAppContext) {
        let executor = cx.executor();
        executor.allow_parking();
        let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let target = slot.clone();
        let (root, cx) = cx.add_window_view(|window, cx| {
            let manager = cx.new(|cx| {
                let mut manager = Manager::with_preferences(
                    window,
                    cx,
                    WindowAppearance::Dark,
                    theme::Preferences::default(),
                );
                manager.applied_caption =
                    Some(manager.preferences.appearance.dark(window.appearance()));
                manager
            });
            *target.borrow_mut() = Some(manager.clone());
            noryx_ui::catalog::Root::new(manager, window, cx)
        });
        let manager = slot.borrow_mut().take().unwrap();
        manager.update(cx, |this, cx| {
            this.selected_save = Some("synthetic.save".into());
            this.loaded = Some(save::decode(save::analysis::tests::fixture()).unwrap());
            let mut analysis = save::analysis::Analysis::read(this.loaded.as_ref().unwrap());
            let device = analysis
                .records
                .iter()
                .find(|r| r.id == "pool:1")
                .unwrap()
                .clone();
            let part = analysis
                .records
                .iter()
                .find(|r| r.id == "components:1")
                .unwrap()
                .clone();
            for i in 0..130 {
                let mut copy = device.clone();
                copy.id = format!("pool:{}", 1000 + i);
                analysis.records.push(copy);
            }
            for i in 0..256 {
                let mut copy = part.clone();
                copy.id = format!("components:{}", 1000 + i);
                copy.links.clear();
                analysis.records.push(copy);
            }
            this.initialize_editor(analysis, cx);
            this.editor.section = editor_ui::Section::Beta(Area::Hardware);
        });
        let start = std::time::Instant::now();
        for _ in 0..10 {
            manager.update(cx, |_, cx| cx.notify());
            cx.draw(point(px(0.), px(0.)), size(px(1600.), px(900.)), |_, _| {
                root.clone().into_any_element()
            });
        }
        let last = manager.read_with(cx, |this, _| this.editor.beta.analysis.records.len() - 1);
        let selector: &'static str = format!("device-part-{last}").leak();
        eprintln!(
            "Ten synthetic Hardware & Parts redraws {:?}",
            start.elapsed()
        );
        assert!(cx.debug_bounds("parts-island").is_some());
        assert!(cx.debug_bounds(selector).is_none());
        manager.update(cx, |this, cx| {
            let parts = &this.editor.beta.part_index;
            let selected = this.editor.beta.tables[0]
                .read(cx)
                .selected_source(cx)
                .unwrap();
            let id = &this.editor.beta.table_records[0][selected];
            let rows = parts.sections[&None].len() + parts.sections[&Some(parts.by_id[id])].len();
            parts
                .scroll
                .scroll_to_item_strict(rows - 1, gpui::ScrollStrategy::Bottom);
            cx.notify();
        });
        cx.draw(point(px(0.), px(0.)), size(px(1600.), px(900.)), |_, _| {
            root.clone().into_any_element()
        });
        assert!(cx.debug_bounds(selector).is_some());
    }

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
                let mut manager = Manager::with_preferences(
                    window,
                    cx,
                    WindowAppearance::Dark,
                    theme::Preferences::default(),
                );
                manager.applied_caption =
                    Some(manager.preferences.appearance.dark(window.appearance()));
                manager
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
            .debug_bounds("inspect-record")
            .expect("Properties action for the first selected row");
        assert_eq!(action.size.height, px(32.));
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
