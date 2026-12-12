//! Offline evidence. A replica target is never a substitute for a saved placement.
use super::{Analysis, Record, Save, Value, get, rows, text};
use std::collections::{BTreeMap, BTreeSet};

type HostLocation = (u64, Option<u64>, Option<u64>, Option<u64>);
#[derive(Clone, Default)]
pub struct Placement {
    pub hosts: Vec<HostLocation>,
    pub complete: bool,
}
impl Placement {
    pub fn spread(&self) -> (usize, usize) {
        let racks: BTreeSet<_> = self.hosts.iter().filter_map(|row| row.1).collect();
        let zones: BTreeSet<_> = self.hosts.iter().filter_map(|row| row.2).collect();
        (racks.len(), zones.len())
    }
    pub fn shared(&self) -> bool {
        let (racks, zones) = self.spread();
        self.complete && (racks < self.hosts.len() || zones < self.hosts.len())
    }
}
#[derive(Clone)]
pub struct Incident {
    pub customer: Option<u64>,
    pub service: String,
    pub symptom: String,
    pub reason: String,
    pub confirmed: bool,
}
fn variant(v: &Value) -> Option<(&str, &Value)> {
    let [(key, body)] = v.as_map()?.as_slice() else {
        return None;
    };
    Some((key.as_str()?, body))
}
fn incident(v: &Value) -> Option<Incident> {
    let symptom = get(v, "symptom")?;
    let (label, payload) =
        variant(symptom).or_else(|| symptom.as_str().map(|name| (name, symptom)))?;
    let mut reason = "No confirmed cause recorded".to_owned();
    let mut confirmed = false;
    let mut candidate = None;
    let mut customer = get(payload, "customer").and_then(Value::as_u64);
    let mut service = get(payload, "service").map(text);
    if let Some(causes) = get(v, "causes").and_then(Value::as_array) {
        for entry in causes.iter().take(64) {
            if get(entry, "cleared").and_then(Value::as_bool) != Some(false)
                || get(entry, "ruled_out").and_then(Value::as_bool) != Some(false)
            {
                continue;
            }
            let Some((kind, body)) = get(entry, "cause").and_then(variant) else {
                continue;
            };
            if get(entry, "confirmed").and_then(Value::as_bool) != Some(true) {
                if get(entry, "confirmed").and_then(Value::as_bool) == Some(false)
                    && candidate.is_none()
                {
                    candidate = Some(format!(
                        "Suspected · {}",
                        kind.chars().take(80).collect::<String>()
                    ));
                }
                continue;
            }
            customer = customer.or_else(|| get(body, "customer").and_then(Value::as_u64));
            service = service.or_else(|| get(body, "service").map(text));
            reason = match get(body, "reason").and_then(Value::as_str).unwrap_or(kind) {
                "FleetCapacityExhausted" => "Fleet capacity exhausted".into(),
                other => other.chars().take(100).collect(),
            };
            confirmed = true;
            break;
        }
    }
    Some(Incident {
        customer,
        service: service.unwrap_or_default(),
        symptom: label.chars().take(80).collect(),
        reason: if confirmed {
            reason
        } else {
            candidate.unwrap_or(reason)
        },
        confirmed,
    })
}
fn incidents(value: &Value) -> Option<Vec<Incident>> {
    let count = value
        .as_map()
        .map(Vec::len)
        .or_else(|| value.as_array().map(Vec::len))?;
    if count > 4096 {
        return None;
    }
    let mut result = Vec::new();
    for (_, v) in rows(value) {
        if get(v, "resolved_at")?.is_nil() {
            result.push(incident(v)?);
        }
    }
    Some(result)
}
fn number(v: &Value, key: &str) -> Option<u64> {
    get(v, key)?.as_u64()
}
fn placements(saved: &Save, records: &mut [Record]) -> BTreeMap<String, Placement> {
    let mut result = BTreeMap::new();
    let Ok(planes) = saved.section("service_control_planes") else {
        return result;
    };
    let mut index = BTreeMap::new();
    for r in records
        .iter()
        .filter(|r| r.id.starts_with("pool:") || r.id.starts_with("racks:"))
    {
        let ids = ["Rack ID", "Availability zone ID", "Rack position (U)"].map(|k| {
            r.facts
                .iter()
                .find(|f| f.0 == k)
                .and_then(|f| f.1.parse::<u64>().ok())
        });
        index
            .entry(r.id.clone())
            .and_modify(|v| *v = None)
            .or_insert(Some(ids));
    }
    for record in records
        .iter_mut()
        .filter(|r| r.area == super::Area::Services)
    {
        let Some(items) = record
            .id
            .strip_prefix("service:")
            .and_then(|tag| get(&planes, tag))
            .and_then(Value::as_array)
        else {
            continue;
        };
        let mut placement = Placement {
            complete: !items.is_empty() && items.len() <= 32,
            ..Default::default()
        };
        let mut unique = BTreeSet::new();
        for entry in items.iter().take(32) {
            let Some(id) = entry
                .as_u64()
                .or_else(|| number(entry, "host_id"))
                .filter(|id| *id > 0)
            else {
                placement.complete = false;
                continue;
            };
            if !unique.insert(id) {
                placement.complete = false;
                continue;
            }
            let key = format!("pool:{id}");
            let host = index.get(&key).copied().flatten();
            let rack = host.and_then(|v| v[0]);
            let zone = rack
                .and_then(|id| index.get(&format!("racks:{id}")).copied().flatten())
                .and_then(|v| v[1]);
            placement.complete &= zone.is_some();
            placement
                .hosts
                .push((id, rack, zone, host.and_then(|v| v[2])));
            record.links.push(key);
        }
        result.insert(record.id.clone(), placement);
    }
    result
}
fn endpoint(v: &Value) -> String {
    let Some((kind, p)) = variant(v) else {
        return "Unknown endpoint".into();
    };
    let (title, key) = match kind {
        "HostNic" => ("Server", "host_id"),
        "SwitchPort" => ("Switch", "switch_id"),
        "EddPort" => ("EDD", "edd_id"),
        "EdgeGatewayPort" => ("Gateway", "gateway_id"),
        "RackPower" => ("Rack", "rack_id"),
        _ => return kind.chars().take(64).collect(),
    };
    let Some(id) = number(p, key) else {
        return "Unknown endpoint".into();
    };
    if let Some(feed) = number(p, "feed") {
        format!("{title} {id} · feed {feed}")
    } else if let Some(port) = number(p, "port") {
        format!("{title} {id} · port {port}")
    } else {
        format!("{title} {id}")
    }
}
pub(super) fn cable(record: &mut Record, v: &Value) {
    for (name, key) in [("From", "a"), ("To", "b")] {
        if let Some(end) = get(v, key) {
            record.facts.push((name.into(), endpoint(end)));
        }
    }
    for key in ["a_port", "b_port", "lag_id"] {
        if let Some(id) = number(v, key) {
            record.facts.push((key.replace('_', " "), id.to_string()));
        }
    }
}
pub(super) fn device(record: &mut Record, v: &Value) {
    if let Some(lines) = get(v, "uplinks").and_then(Value::as_array) {
        if !lines.is_empty()
            && lines.len() <= 32
            && let Some(capacity) = lines
                .iter()
                .try_fold(0., |sum, line| {
                    Some(sum + get(line, "link_capacity_gbps")?.as_f64()?)
                })
                .filter(|n| n.is_finite())
        {
            record.numbers.insert("WAN capacity".into(), capacity);
        }
        for (i, line) in lines.iter().take(32).enumerate() {
            let name = get(line, "name").map(text).unwrap_or_default();
            if let Some(speed) = get(line, "link_capacity_gbps") {
                record.facts.push((
                    format!("WAN line {}", i + 1),
                    format!("{name} · {} Gb/s", text(speed)),
                ));
            }
        }
    }
    if let Some(services) = get(v, "services").and_then(Value::as_array) {
        for svc in services.iter().take(32) {
            if let Some((name, body)) = variant(svc) {
                let amount = number(body, "target_count")
                    .map(|n| format!(" · target {n}"))
                    .unwrap_or_default();
                record.facts.push((
                    "Service".into(),
                    format!(
                        "{}{amount}",
                        match name {
                            "Vms" => "Virtual machines".into(),
                            _ => name.chars().take(80).collect::<String>(),
                        }
                    ),
                ));
            }
        }
    }
}
impl Analysis {
    pub(super) fn enrich(&mut self, saved: &Save) {
        self.placements = placements(saved, &mut self.records);
        self.incidents = saved
            .section("active_incidents")
            .ok()
            .as_ref()
            .and_then(incidents);
        let mut incidents_by_customer = BTreeMap::new();
        for incident in self.incidents.iter().flatten() {
            if let Some(id) = incident.customer {
                incidents_by_customer
                    .entry(format!("customers:{id}"))
                    .or_insert_with(Vec::new)
                    .push(incident);
            }
        }
        let mut worst = BTreeMap::new();
        for part in self
            .records
            .iter()
            .filter(|r| r.id.starts_with("components:"))
        {
            if let Some(&v) = part
                .numbers
                .get("Condition (%)")
                .filter(|&&v| (0. ..=100.).contains(&v))
            {
                for owner in &part.links {
                    let min = worst.entry(owner.clone()).or_insert(v);
                    *min = min.min(v);
                }
            }
        }
        for r in &mut self.records {
            if let Some(items) = incidents_by_customer.get(&r.id) {
                for item in items.iter().take(16) {
                    r.facts.push((
                        "Open incident".into(),
                        format!("{} · {}", item.service, item.reason),
                    ));
                }
            }
            if let Some(value) = worst.get(&r.id) {
                r.numbers.insert("Lowest condition".into(), *value);
            }
        }
    }
}
