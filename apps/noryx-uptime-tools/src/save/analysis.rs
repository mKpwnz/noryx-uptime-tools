//! Typed, bounded snapshot inventory. No native world load or mutation.
use super::{Save, field};
use rmpv::Value;
use std::collections::BTreeMap;
pub mod diagnostics;
pub mod fields;
mod insights;
mod workloads;
pub use fields::{FieldDef, FieldKind, Selector};
pub use insights::Placement;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Area {
    Overview,
    Services,
    Hardware,
    Network,
    Customers,
    Workloads,
    Diagnostics,
}
#[derive(Clone)]
pub struct Record {
    pub id: String,
    pub title: String,
    pub area: Area,
    pub facts: Vec<(String, String)>,
    pub numbers: BTreeMap<String, f64>,
    pub booleans: BTreeMap<String, bool>,
    pub fields: Vec<String>,
    pub links: Vec<String>,
}
#[derive(Clone)]
pub struct Finding {
    pub warning: bool,
    pub title: String,
    pub detail: String,
}
#[derive(Clone, Default)]
pub struct Analysis {
    pub records: Vec<Record>,
    pub unavailable: BTreeMap<String, String>,
    pub fields: Vec<FieldDef>,
    pub findings: Vec<Finding>,
    pub counts: BTreeMap<String, usize>,
    pub checks: Vec<diagnostics::Check>,
    pub placements: BTreeMap<String, Placement>,
    pub incidents: Option<Vec<insights::Incident>>,
    pub reference_errors: usize,
    pub partial: bool,
}
pub fn text(value: &Value) -> String {
    match value {
        Value::String(value) => value
            .as_str()
            .unwrap_or("Invalid text")
            .chars()
            .take(240)
            .collect(),
        Value::Nil => "Not set".into(),
        Value::Boolean(value) => {
            if *value {
                "Yes".into()
            } else {
                "No".into()
            }
        }
        Value::Array(values) => format!("{} entries", values.len()),
        Value::Map(values) => {
            if values.len() <= 3
                && values.iter().all(|(key, value)| {
                    key.is_str() && (value.is_number() || value.is_bool() || value.is_nil())
                })
            {
                values
                    .iter()
                    .map(|(key, value)| format!("{}: {value}", key.as_str().unwrap_or_default()))
                    .collect::<Vec<_>>()
                    .join(", ")
            } else {
                format!("{} fields", values.len())
            }
        }
        Value::Binary(values) => format!("{} bytes", values.len()),
        Value::Ext(_, values) => format!("{} extension bytes", values.len()),
        _ => format!("{value}"),
    }
}

fn fact_label(key: &str) -> String {
    match key {
        "rack_id" => "Rack ID",
        "az_id" => "Availability zone ID",
        "start_u" => "Rack position (U)",
        "capacity_u" => "Rack capacity (U)",
        "power_budget_w" => "Power budget (W)",
        "inv" => "Placement",
        "health_pct" => "Condition (%)",
        "wear_hours" => "Wear (hours)",
        "life_hours" => "Rated lifetime (hours)",
        "swap_count" => "Replacements",
        "vm_used_mb" => "VM memory used (MB)",
        "vm_used_millivcpu" => "VM CPU used (milli-vCPU)",
        "ssd_used_gb" => "Storage used (GB)",
        "egress_gbps" => "Egress (Gb/s)",
        "ingress_gbps" => "Ingress (Gb/s)",
        "builtin_firewall_enabled" => "Built-in firewall",
        "host_id" => "Host ID",
        "customer_id" => "Customer ID",
        "price_multiplier" => "Price multiplier",
        "cumulative_outage_minutes" => "Total outage (minutes)",
        _ => return key.replace('_', " "),
    }
    .into()
}

pub fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    field(value, key).ok()
}
pub fn rows(value: &Value) -> Vec<(Selector, &Value)> {
    match value {
        Value::Array(values) => values
            .iter()
            .take(4096)
            .enumerate()
            .map(|(index, value)| (Selector::Index(index), value))
            .collect(),
        Value::Map(values) => values
            .iter()
            .take(4096)
            .map(|(key, value)| (Selector::Key(key.clone()), value))
            .collect(),
        _ => Vec::new(),
    }
}
impl Analysis {
    pub fn read(saved: &Save) -> Self {
        let mut result = Self::default();
        result.services(saved);
        result.inventory(saved, "pool", Some("hosts"), "Server", Area::Hardware);
        for (root, label, area) in [
            ("switches", "Switch", Area::Network),
            ("gateways", "Gateway", Area::Network),
            ("edds", "EDD", Area::Network),
            ("racks", "Rack", Area::Hardware),
            ("components", "Component", Area::Hardware),
            ("customers", "Customer", Area::Customers),
            ("cables", "Cable", Area::Network),
            ("lags", "Link group", Area::Network),
            ("security_appliances", "Security appliance", Area::Network),
            ("patch_panels", "Patch panel", Area::Network),
            ("modules", "Module", Area::Hardware),
            ("deliveries", "Delivery", Area::Hardware),
        ] {
            result.inventory(saved, root, None, label, area);
        }
        for (root, label) in [("work_orders", "Work order"), ("spares", "Spare")] {
            if let Ok(entries) = saved.section(root)
                && let Some(n) = entries
                    .as_map()
                    .map(Vec::len)
                    .or_else(|| entries.as_array().map(Vec::len))
            {
                result.counts.insert(label.into(), n);
            }
        }
        result.workloads(saved);
        result.enrich(saved);
        if saved.raw[4] > super::schema::NATIVE {
            for (root, field, label) in [
                ("auto_l3_enabled", None, "Automatic Layer 3 configuration"),
                (
                    "business_policy",
                    Some("auto_approve_growth"),
                    "Automatic customer growth",
                ),
                (
                    "staff_policy",
                    Some("auto_evacuate_stranded"),
                    "Automatic evacuation",
                ),
            ] {
                let value = saved.section(root).ok();
                let flag = match field {
                    Some(k) => value.as_ref().and_then(|v| get(v, k)),
                    None => value.as_ref(),
                };
                if !flag.is_some_and(Value::is_bool) {
                    result.unavailable.insert(
                        format!("{root}.{}", field.unwrap_or("value")),
                        format!(
                            "{label} · {}",
                            flag.map(|v| format!("Expected boolean, found {}", text(v)))
                                .unwrap_or_else(|| "Missing flag".into())
                        ),
                    );
                }
            }
            for root in saved.spans.keys().filter(|k| {
                !super::schema::CORE.contains(&k.as_str())
                    && !super::schema::MODERN.contains(&k.as_str())
            }) {
                result.unavailable.insert(
                    format!("extra:{root}"),
                    format!(
                        "Additional section · {} · preserved as saved",
                        saved
                            .section(root)
                            .map(|v| text(&v))
                            .unwrap_or_else(|_| "Unavailable".into())
                    ),
                );
            }
            result.fields.retain(|def| {
                if !matches!(def.kind, FieldKind::Text)
                    && let Err(error) = def.parse(&def.input(&def.original))
                {
                    result
                        .unavailable
                        .insert(def.id.clone(), format!("{} · {error}", def.label));
                    return false;
                }
                true
            });
        }
        result.integrity(saved);
        result.checks = diagnostics::build(saved, &result);
        result
    }
    fn inventory(
        &mut self,
        saved: &Save,
        root: &str,
        child: Option<&str>,
        label: &str,
        area: Area,
    ) {
        let Ok(value) = saved.section(root) else {
            self.partial = true;
            self.findings.push(Finding {
                warning: false,
                title: format!("{label} data unavailable"),
                detail: format!("The snapshot does not contain a supported {root} section."),
            });
            return;
        };
        let mut prefix = Vec::new();
        let collection = if let Some(key) = child {
            prefix.push(Selector::named(key));
            match get(&value, key) {
                Some(value) => value,
                None => {
                    self.partial = true;
                    return;
                }
            }
        } else {
            &value
        };
        if !matches!(collection, Value::Map(_) | Value::Array(_)) {
            self.partial = true;
            self.findings.push(Finding {
                warning: true,
                title: format!("Unsupported {label} layout"),
                detail: format!("{root} is not a named map/array collection."),
            });
            return;
        }
        let all = rows(collection);
        let count = collection
            .as_array()
            .map(Vec::len)
            .or_else(|| collection.as_map().map(Vec::len))
            .unwrap_or(0);
        self.counts.insert(label.into(), count);
        if count > 4096 {
            self.partial = true;
            self.findings.push(Finding {
                warning: false,
                title: format!("{label} preview limited"),
                detail: format!("{count} records saved; decoding the first 4096 in this BETA."),
            });
        }
        for (position, object) in all {
            if object.as_map().is_none() {
                self.partial = true;
                self.findings.push(Finding {
                    warning: true,
                    title: format!("Unsupported {label} record"),
                    detail: "Compact/unknown records are not guessed or edited.".into(),
                });
                continue;
            }
            let id = get(object, "id")
                .or_else(|| {
                    if root == "customers" {
                        get(get(object, "customer")?, "id")
                    } else {
                        None
                    }
                })
                .map(text)
                .unwrap_or_else(|| position.label());
            let key = format!("{root}:{id}");
            let customer = get(object, "customer");
            let mut title = [
                "display_name_plain",
                "name",
                "display_name",
                "label",
                "spec",
            ]
            .iter()
            .find_map(|field| get(object, field).and_then(Value::as_str))
            .filter(|name| !name.is_empty())
            .map(|name| name.chars().take(160).collect::<String>())
            .or_else(|| {
                customer
                    .and_then(|customer| {
                        get(customer, "name").or_else(|| get(customer, "display_name"))
                    })
                    .and_then(Value::as_str)
                    .map(|s| s.chars().take(160).collect())
            })
            .unwrap_or_else(|| format!("{label} {id}"));
            if root == "components" {
                title = format!(
                    "{} #{}",
                    get(object, "kind")
                        .map(text)
                        .unwrap_or_else(|| "Component".into()),
                    id
                );
            }
            let mut path = prefix.clone();
            path.push(position);
            let mut record = Record {
                id: key.clone(),
                title,
                area,
                facts: vec![("Type".into(), label.into()), ("ID".into(), id.clone())],
                numbers: BTreeMap::new(),
                booleans: BTreeMap::new(),
                fields: Vec::new(),
                links: Vec::new(),
            };
            for field in [
                "kind",
                "owner",
                "rack_id",
                "az_id",
                "slot",
                "start_u",
                "capacity_u",
                "power_budget_w",
                "powered",
                "inv",
                "status",
                "health_pct",
                "wear_hours",
                "life_hours",
                "swap_count",
                "down_until",
                "vm_used_mb",
                "vm_used_millivcpu",
                "ssd_used_gb",
                "egress_gbps",
                "ingress_gbps",
                "fabric_saturated",
                "builtin_firewall_enabled",
                "wan_policy",
                "customer_id",
                "host_id",
                "services",
                "lifecycle",
                "health",
                "recent_availability",
                "revenue_last_hour",
                "sla_credits",
                "on_probation",
                "price_multiplier",
                "rps",
                "cumulative_outage_minutes",
                "breached",
                "block_quality",
                "nic_team",
                "wear_factor",
                "failed_until",
                "saturated",
                "length_m",
                "link_mode",
                "min_active",
                "fabric_load_gbps",
                "wan_egress_gbps",
                "wan_ingress_gbps",
                "gpu_mem_used_mb",
                "ssd_iops_actual",
                "block_contended",
                "sla_period_requests_failed",
                "sla_period_requests_total",
                "spread_compromise",
            ] {
                if let Some(value) = get(object, field) {
                    let label = fact_label(field);
                    record.facts.push((label.clone(), text(value)));
                    if let Some(value) = value.as_bool() {
                        record.booleans.insert(label.clone(), value);
                    }
                    if [
                        "health_pct",
                        "wear_hours",
                        "life_hours",
                        "ingress_gbps",
                        "egress_gbps",
                        "cumulative_outage_minutes",
                        "rps",
                        "price_multiplier",
                        "start_u",
                    ]
                    .contains(&field)
                        && let Some(number) = value
                            .as_f64()
                            .or_else(|| value.as_i64().map(|value| value as f64))
                            .or_else(|| value.as_u64().map(|value| value as f64))
                            .filter(|value| value.is_finite())
                    {
                        record.numbers.insert(label, number);
                    }
                }
            }
            for (field, root_name) in [
                ("rack_id", "racks"),
                ("host_id", "pool"),
                ("customer_id", "customers"),
            ] {
                if let Some(id) = get(object, field)
                    .and_then(Value::as_u64)
                    .filter(|id| *id > 0)
                {
                    record.links.push(format!("{root_name}:{id}"));
                }
            }
            if root == "cables" {
                insights::cable(&mut record, object);
            }
            insights::device(&mut record, object);
            let mount = if root == "modules" {
                get(object, "mount")
            } else {
                None
            };
            if let Some(mount) = mount {
                for key in ["family", "slot"] {
                    if let Some(value) = get(mount, key) {
                        record.facts.push((format!("Module {key}"), text(value)));
                    }
                }
            }
            if root == "modules"
                && let Some(sku) = get(object, "sku")
            {
                if let Some(name) = get(sku, "name").and_then(Value::as_str) {
                    record.title = name.chars().take(160).collect();
                    record.facts.push(("Model".into(), record.title.clone()));
                }
                if let Some(bank) = get(sku, "port_bank") {
                    for key in ["media", "role", "count", "link_capacity_gbps"] {
                        if let Some(value) = get(bank, key) {
                            record
                                .facts
                                .push((format!("Module {}", key.replace('_', " ")), text(value)));
                        }
                    }
                }
            }
            if let Some(owner) = mount
                .and_then(|mount| get(mount, "owner"))
                .or_else(|| get(object, "owner"))
                .and_then(Value::as_map)
            {
                for (kind, id) in owner.iter().take(4) {
                    if let Some(root_name) = match kind.as_str() {
                        Some("Host") => Some("pool"),
                        Some("Switch") => Some("switches"),
                        Some("Gateway") => Some("gateways"),
                        Some("Edd") => Some("edds"),
                        Some("Appliance") => Some("security_appliances"),
                        _ => None,
                    } {
                        record.links.push(format!("{root_name}:{}", text(id)));
                    }
                }
            }
            if let Some(customer) = customer {
                for field in [
                    "name",
                    "display_name",
                    "tier",
                    "archetype",
                    "archetype_id",
                    "happiness",
                    "requires_fault_isolation",
                    "requires_multi_az",
                    "requires_private_segment",
                    "requires_dedicated_hosts",
                    "required_region",
                    "redundancy",
                    "contract",
                ] {
                    if let Some(value) = get(customer, field) {
                        record.facts.push((fact_label(field), text(value)));
                    }
                }
                if let Some(name) = get(customer, "name").filter(|value| value.is_str()) {
                    let mut address = path.clone();
                    address.extend([Selector::named("customer"), Selector::named("name")]);
                    let def = FieldDef::new(
                        format!("{key}:customer-name"),
                        area,
                        "Customer name",
                        root,
                        address,
                        name.clone(),
                        FieldKind::Text,
                    );
                    record.fields.push(def.id.clone());
                    self.fields.push(def);
                }
            }
            if let Some(sku) = get(object, "sku") {
                for field in [
                    "id",
                    "name",
                    "vcpu",
                    "mem_mb",
                    "ssd_gb",
                    "nic_gbps",
                    "nic_capacity_gbps",
                    "power_w",
                    "pack",
                    "model",
                    "u_size",
                    "fabric_capacity_gbps",
                ] {
                    if let Some(value) = get(sku, field) {
                        record
                            .facts
                            .push((format!("Model {}", field.replace('_', " ")), text(value)));
                    }
                }
            }
            let name_key = if get(object, "display_name_plain").is_some() {
                Some("display_name_plain")
            } else if get(object, "name").is_some() {
                Some("name")
            } else {
                None
            };
            if let Some(name) = name_key
                && get(object, name).is_some_and(Value::is_str)
            {
                let mut address = path.clone();
                address.push(Selector::named(name));
                let mut def = FieldDef::new(
                    format!("{key}:name"),
                    area,
                    "Name",
                    root,
                    address,
                    get(object, name).unwrap().clone(),
                    FieldKind::Text,
                );
                if name == "display_name_plain"
                    && get(object, "display_name").is_some_and(Value::is_str)
                {
                    let mut mirror = path.clone();
                    mirror.push(Selector::named("display_name"));
                    def.mirror = Some(mirror);
                }
                record.fields.push(def.id.clone());
                self.fields.push(def);
            }
            for (field, title, kind) in [
                ("health_pct", "Condition (%)", FieldKind::Integer(0, 100)),
                (
                    "wear_hours",
                    "Wear (hours)",
                    FieldKind::Decimal(0., 1_000_000.),
                ),
                (
                    "reserved_headroom_pct",
                    "Reserved headroom (%)",
                    FieldKind::Integer(0, 90),
                ),
                (
                    "overcommit_target",
                    "CPU overcommit target",
                    FieldKind::Decimal(1., 16.),
                ),
                (
                    "builtin_firewall_enabled",
                    "Built-in firewall",
                    FieldKind::Bool,
                ),
                (
                    "price_multiplier",
                    "Customer price multiplier",
                    FieldKind::Decimal(0.1, 10.),
                ),
            ] {
                if saved.raw[4] > super::schema::NATIVE
                    && let Some(original) = get(object, field)
                    && !kind.supports(original)
                {
                    let id = format!("{key}:{field}");
                    self.unavailable.insert(
                        id.clone(),
                        format!("{title} · Unexpected type ({})", text(original)),
                    );
                    record.fields.push(id);
                }
                if let Some(original) = get(object, field).filter(|v| kind.supports(v)) {
                    let mut address = path.clone();
                    address.push(Selector::named(field));
                    let def = FieldDef::new(
                        format!("{key}:{field}"),
                        area,
                        title,
                        root,
                        address,
                        original.clone(),
                        kind,
                    );
                    record.fields.push(def.id.clone());
                    self.fields.push(def);
                }
            }
            if get(object, "health_pct")
                .and_then(Value::as_u64)
                .is_some_and(|health| health < 50)
            {
                self.findings.push(Finding{warning:true,title:format!("Low condition: {}",record.title),detail:format!("Saved condition is {}%. Inspect its stored status and repair state before assuming it works.",get(object,"health_pct").map(text).unwrap_or_default())});
            }
            if get(object, "powered").and_then(Value::as_bool) == Some(false) {
                self.findings.push(Finding {
                    warning: false,
                    title: format!("Powered off: {}", record.title),
                    detail: "Stored power state; this is not a live process measurement.".into(),
                });
            }
            if self.records.len() < 16384 && self.fields.len() < 32768 {
                self.records.push(record);
            } else {
                self.partial = true;
                break;
            }
        }
    }
    fn integrity(&mut self, saved: &Save) {
        let mut names = BTreeMap::new();
        for record in &self.records {
            if names
                .insert(record.id.clone(), record.title.clone())
                .is_some()
            {
                self.reference_errors += 1;
                self.findings.push(Finding {
                    warning: true,
                    title: "Duplicate saved identity".into(),
                    detail: record.id.clone(),
                });
            }
        }
        for record in &mut self.records {
            for id in &record.links {
                if let Some(name) = names.get(id) {
                    record
                        .facts
                        .push(("Linked entity".into(), format!("{name} ({id})")));
                } else {
                    self.reference_errors += 1;
                    self.findings.push(Finding{warning:true,title:format!("Missing reference for {}",record.title),detail:format!("Saved reference {id} has no matching decoded entity; check its availability before editing.")});
                }
            }
        }
        for pack in &saved.active {
            self.findings.push(Finding{warning:false,title:format!("Saved mod: {}",pack.id),detail:format!("Version {}. Installed package identity and removal safety are checked in Mods.",pack.version)});
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
