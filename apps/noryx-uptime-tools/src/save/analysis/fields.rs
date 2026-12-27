use super::*;
use anyhow::{Result, ensure};
#[derive(Clone, PartialEq)]
pub enum Selector {
    Key(Value),
    Index(usize),
}
impl Selector {
    pub fn named(key: &str) -> Self {
        Self::Key(key.into())
    }
    pub fn label(&self) -> String {
        match self {
            Self::Key(v) => text(v),
            Self::Index(v) => v.to_string(),
        }
    }
}
#[derive(Clone)]
pub enum FieldKind {
    Bool,
    Integer(i64, i64),
    Decimal(f64, f64),
    Text,
    Choice(Vec<String>),
    Unlock(String),
}
impl FieldKind {
    pub fn supports(&self, value: &Value) -> bool {
        match self {
            Self::Bool | Self::Unlock(_) => value.is_bool(),
            Self::Integer(_, _) => value.as_i64().is_some(),
            Self::Decimal(_, _) => value.as_f64().is_some(),
            Self::Text | Self::Choice(_) => value.is_str(),
        }
    }
    pub fn parse(&self, input: &str) -> Result<Value> {
        match self {
            Self::Bool | Self::Unlock(_) => match input {
                "true" | "Yes" => Ok(true.into()),
                "false" | "No" => Ok(false.into()),
                _ => anyhow::bail!("Choose On or Off"),
            },
            Self::Integer(min, max) => {
                let value: i64 = input.trim().parse()?;
                ensure!(
                    (*min..=*max).contains(&value),
                    "Use a value from {min} to {max}"
                );
                Ok(value.into())
            }
            Self::Decimal(min, max) => {
                let value: f64 = input.trim().parse()?;
                ensure!(
                    value.is_finite() && value >= *min && value <= *max,
                    "Use a finite value from {min} to {max}"
                );
                Ok(value.into())
            }
            Self::Text => {
                let input = input.trim();
                ensure!(
                    !input.is_empty()
                        && input.chars().count() <= 120
                        && !input.chars().any(char::is_control),
                    "Use 1–120 printable characters"
                );
                Ok(input.into())
            }
            Self::Choice(options) => {
                ensure!(
                    options.iter().any(|choice| choice == input),
                    "Choose one of the supported values"
                );
                Ok(input.into())
            }
        }
    }
}
#[derive(Clone)]
pub struct FieldDef {
    pub id: String,
    pub area: Area,
    pub label: String,
    pub root: String,
    pub path: Vec<Selector>,
    pub mirror: Option<Vec<Selector>>,
    pub original: Value,
    pub kind: FieldKind,
}
impl FieldDef {
    pub fn new(
        id: String,
        area: Area,
        label: &str,
        root: &str,
        path: Vec<Selector>,
        original: Value,
        kind: FieldKind,
    ) -> Self {
        Self {
            id,
            area,
            label: label.into(),
            root: root.into(),
            path,
            mirror: None,
            original,
            kind,
        }
    }
    pub fn parse(&self, input: &str) -> Result<Value> {
        let value = self.kind.parse(input)?;
        if matches!(self.original, Value::F32(_))
            && let Some(number) = value.as_f64()
        {
            let narrowed = number as f32;
            ensure!(
                narrowed.is_finite(),
                "Value exceeds the saved field precision"
            );
            return Ok(Value::F32(narrowed));
        }
        Ok(value)
    }
    pub fn input(&self, value: &Value) -> String {
        match value {
            Value::Boolean(v) => v.to_string(),
            Value::String(v) => v.as_str().unwrap_or_default().into(),
            _ => format!("{value}"),
        }
    }
}
impl Analysis {
    pub(in crate::save) fn service_values(&mut self, settings: &Value) {
        let mut known = std::collections::BTreeSet::new();
        for (group, name, field, kind) in [
            (
                "db",
                "Database auto failover",
                "auto_failover_enabled",
                FieldKind::Bool,
            ),
            (
                "db",
                "Default backup retention (days)",
                "default_backup_retention_days",
                FieldKind::Integer(1, 365),
            ),
            (
                "vms",
                "VM anti-affinity",
                "anti_affinity_enabled",
                FieldKind::Bool,
            ),
            (
                "cdn",
                "CDN compression",
                "compression_enabled",
                FieldKind::Bool,
            ),
            (
                "cdn",
                "Default cache TTL (seconds)",
                "default_cache_ttl_secs",
                FieldKind::Integer(0, 604800),
            ),
            (
                "lb",
                "Load balancer health check (seconds)",
                "health_check_secs",
                FieldKind::Integer(1, 3600),
            ),
            (
                "lb",
                "Load balancer algorithm",
                "algorithm",
                FieldKind::Choice(vec![
                    "RoundRobin".into(),
                    "LeastConn".into(),
                    "IpHash".into(),
                ]),
            ),
            (
                "functions",
                "Functions distribution",
                "lb_strategy",
                FieldKind::Choice(vec![
                    "RoundRobin".into(),
                    "LeastLoaded".into(),
                    "FirstHost".into(),
                ]),
            ),
            (
                "k8s",
                "Kubernetes pod density",
                "pod_density_cap",
                FieldKind::Integer(1, 250),
            ),
        ] {
            known.insert((group, field));
            let id = format!("service:{group}:{field}");
            let value = get(settings, group).and_then(|v| get(v, field));
            let Some(value) = value else {
                self.unavailable
                    .insert(id, format!("{name} · Missing field"));
                continue;
            };
            if !kind.supports(value) {
                self.unavailable
                    .insert(id, format!("{name} · Unexpected type ({})", text(value)));
                continue;
            }
            let def = FieldDef::new(
                id.clone(),
                Area::Services,
                name,
                "service_settings",
                vec![Selector::named(group), Selector::named(field)],
                value.clone(),
                kind,
            );
            if let Err(error) = def.parse(&def.input(value)) {
                self.unavailable
                    .insert(id, format!("{name} · {} · {error}", text(value)));
                continue;
            }
            self.fields.push(def);
        }
        for (group, values) in settings.as_map().into_iter().flatten() {
            let Some(group) = group.as_str() else {
                continue;
            };
            for (field, val) in values.as_map().into_iter().flatten().take(128) {
                if self.unavailable.len() > 512 {
                    break;
                }
                if let Some(key) = field.as_str()
                    && !known.contains(&(group, key))
                {
                    self.unavailable.insert(
                        format!("service:{group}:{key}"),
                        format!("Unmapped · {} · preserved as saved", text(val)),
                    );
                }
            }
        }
    }
    pub(super) fn services(&mut self, saved: &Save) {
        if let Ok(settings) = saved.section("service_settings") {
            self.service_values(&settings);
            if saved.raw[4] <= crate::save::schema::NATIVE {
                self.unavailable
                    .retain(|_, reason| !reason.starts_with("Unmapped"));
            }
        }
        if let Ok(policy) = saved.section("business_policy")
            && let Some(value) = get(&policy, "auto_approve_growth").filter(|v| v.is_bool())
        {
            self.fields.push(FieldDef::new(
                "business:auto-growth".into(),
                Area::Customers,
                "Automatically approve customer growth",
                "business_policy",
                vec![Selector::named("auto_approve_growth")],
                value.clone(),
                FieldKind::Bool,
            ));
        }
        if let Ok(value) = saved.section("auto_l3_enabled")
            && value.is_bool()
        {
            self.fields.push(FieldDef::new(
                "network:auto-l3".into(),
                Area::Network,
                "Automatic Layer 3 configuration",
                "auto_l3_enabled",
                vec![],
                value,
                FieldKind::Bool,
            ));
        }
        if let Ok(policy) = saved.section("staff_policy")
            && let Some(flag) = get(&policy, "auto_evacuate_stranded").filter(|v| v.is_bool())
        {
            self.fields.push(FieldDef::new(
                "staff:auto-evacuate".into(),
                Area::Overview,
                "Automatically evacuate stranded workloads",
                "staff_policy",
                vec![Selector::named("auto_evacuate_stranded")],
                flag.clone(),
                FieldKind::Bool,
            ));
        }
        let unlocked = saved.section("unlocked_services").ok();
        let overrides = saved
            .section("service_control_plane_replica_overrides")
            .ok();
        let config = saved.section("config").ok();
        for (config_key, tag, name) in [
            ("vm", "Vm", "Virtual machines"),
            ("function", "Function", "Functions"),
            ("object_store", "ObjectStore", "Object storage"),
            ("database", "Database", "Databases"),
            ("cdn", "Cdn", "CDN"),
            ("kubernetes", "Kubernetes", "Kubernetes"),
            ("load_balancer", "LoadBalancer", "Load balancers"),
        ] {
            let settings = config
                .as_ref()
                .and_then(|v| get(v, "service_investment"))
                .and_then(|v| get(v, config_key));
            let default = settings
                .and_then(|v| get(v, "enabled_by_default"))
                .and_then(Value::as_bool);
            let explicit = unlocked
                .as_ref()
                .and_then(Value::as_array)
                .map(|values| values.iter().any(|v| v.as_str() == Some(tag)));
            if saved.raw[4] > crate::save::schema::NATIVE && default.is_none() {
                self.unavailable.insert(
                    format!("unlock:{tag}"),
                    format!("{name} · Missing or invalid scenario default. Unlock unavailable."),
                );
            }
            if let (Some(default), Some(explicit)) = (default, explicit) {
                let mut record = Record {
                    numbers: BTreeMap::new(),
                    booleans: [
                        ("Enabled in snapshot".into(), default || explicit),
                        ("Explicit unlock".into(), explicit),
                    ]
                    .into(),
                    id: format!("service:{tag}"),
                    title: name.into(),
                    area: Area::Services,
                    facts: vec![
                        (
                            "Enabled in snapshot".into(),
                            if default || explicit {
                                "Yes".into()
                            } else {
                                "No".into()
                            },
                        ),
                        (
                            "Scenario default".into(),
                            if default {
                                "Enabled".into()
                            } else {
                                "Not enabled".into()
                            },
                        ),
                        (
                            "Explicit unlock".into(),
                            if explicit { "Yes".into() } else { "No".into() },
                        ),
                    ],
                    fields: Vec::new(),
                    links: Vec::new(),
                };
                if !default {
                    let def = FieldDef::new(
                        format!("unlock:{tag}"),
                        Area::Services,
                        &format!("Unlock {name}"),
                        "unlocked_services",
                        vec![],
                        explicit.into(),
                        FieldKind::Unlock(tag.into()),
                    );
                    record.fields.push(def.id.clone());
                    self.fields.push(def);
                }
                if let Some(overrides) = &overrides
                    && let Some(base) = config
                        .as_ref()
                        .and_then(|v| get(v, "service_plane"))
                        .and_then(|v| get(v, config_key))
                    && let Some(base_count) =
                        get(base, "control_plane_replicas").and_then(Value::as_i64)
                {
                    if saved.raw[4] > crate::save::schema::NATIVE
                        && get(overrides, tag).is_some_and(|v| v.as_i64().is_none())
                    {
                        self.unavailable.insert(
                            format!("replicas:{tag}"),
                            format!("{name} · Invalid replica target. No default substituted."),
                        );
                        self.records.push(record);
                        continue;
                    }
                    let count = get(overrides, tag)
                        .cloned()
                        .unwrap_or_else(|| base_count.into());
                    let min = get(base, "min_control_plane_replicas")
                        .and_then(Value::as_i64)
                        .unwrap_or(1)
                        .max(1);
                    let def = FieldDef::new(
                        format!("replicas:{tag}"),
                        Area::Services,
                        &format!("{name} control-plane replicas"),
                        "service_control_plane_replica_overrides",
                        vec![Selector::named(tag)],
                        count,
                        FieldKind::Integer(min, min.max(3)),
                    );
                    record.fields.push(def.id.clone());
                    self.fields.push(def);
                }
                self.records.push(record);
            }
        }
    }
}
