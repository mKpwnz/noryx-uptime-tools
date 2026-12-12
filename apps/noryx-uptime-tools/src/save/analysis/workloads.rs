//! A requested service target and a concrete, placed unit are different evidence.
//! Join by saved identity only. Never infer placement from host utilisation.
use super::{Analysis, Area, Record, Save, Value, get, rows, text};
use std::collections::BTreeMap;

fn variant(value: &Value) -> Option<(&str, &Value)> {
    let [(key, body)] = value.as_map()?.as_slice() else {
        return None;
    };
    Some((key.as_str()?, body))
}
fn service(kind: &str) -> String {
    match kind {
        "Vm" | "Vms" | "VM" => "VM",
        "Database" | "ManagedDb" | "Db" | "Databases" => "Database",
        "Functions" | "Function" => "Function",
        "K8s" | "Kubernetes" => "Kubernetes",
        "ObjectStore" => "Object storage",
        "Cdn" => "CDN",
        "LoadBalancer" | "LoadBalancers" => "Load balancer",
        _ => return kind.chars().take(64).collect(),
    }
    .to_owned()
}
fn id(v: &Value, keys: &[&str]) -> Option<u64> {
    keys.iter()
        .find_map(|k| get(v, k)?.as_u64())
        .filter(|n| *n != 0)
}
fn named(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|k| get(v, k)?.as_str())
        .map(|s| s.chars().take(100).collect())
}
fn number(v: &Value) -> Option<f64> {
    v.as_u64()
        .map(|n| n as f64)
        .or_else(|| v.as_f64())
        .filter(|n| n.is_finite() && *n >= 0.)
}
fn resources(record: &mut Record, body: &Value) {
    for entry in [
        Some(body),
        get(body, "spec"),
        get(body, "resources"),
        get(body, "block"),
        get(body, "vm_spec"),
        get(body, "primary_spec"),
        get(body, "block_spec"),
    ]
    .into_iter()
    .flatten()
    {
        for (key, label, factor) in [
            ("vcpu", "vCPU", 1.),
            ("millivcpu", "vCPU", 0.001),
            ("memory_mb", "RAM (MB)", 1.),
            ("mem_mb", "RAM (MB)", 1.),
            ("gb", "Storage (GB)", 1.),
            ("provisioned_iops", "IOPS", 1.),
            ("storage_gb", "Storage (GB)", 1.),
            ("size_gb", "Storage (GB)", 1.),
            ("ssd_gb", "Storage (GB)", 1.),
            ("iops", "IOPS", 1.),
            ("gpu_memory_mb", "GPU memory (MB)", 1.),
        ] {
            if let Some(n) = get(entry, key).and_then(number)
                && !record.numbers.contains_key(label)
            {
                record.numbers.insert(label.into(), n * factor);
                record.facts.push((label.into(), (n * factor).to_string()));
            }
        }
        // Some snapshots store GPU reservations only inside a VM's vgpu map.
        // Prefer a concrete footprint over this secondary representation.
        if let Some(gpu) = get(entry, "vgpu").filter(|gpu| gpu.is_map()) {
            for (key, label) in [("slices", "vGPU slices"), ("gpu_mem_mb", "GPU memory (MB)")] {
                if let Some(n) = get(gpu, key).and_then(number)
                    && !record.numbers.contains_key(label)
                {
                    record.numbers.insert(label.into(), n);
                    record.facts.push((label.into(), n.to_string()));
                }
            }
        }
        for (key, label) in [
            ("required_arch", "Architecture"),
            ("required_accelerator", "Accelerator"),
            ("vgpu", "vGPU"),
            ("durability", "Durability"),
        ] {
            if let Some(v) = get(entry, key).filter(|v| !v.is_nil())
                && !(key == "vgpu"
                    && v.is_map()
                    && (get(v, "slices").and_then(number).is_some()
                        || get(v, "gpu_mem_mb").and_then(number).is_some()))
                && !record.facts.iter().any(|(name, _)| name == label)
            {
                record.facts.push((label.into(), text(v)));
            }
        }
    }
}

fn workload(key: String, title: String, kind: &str) -> Record {
    Record {
        id: key,
        title,
        area: Area::Workloads,
        facts: vec![
            ("Type".into(), "Workload".into()),
            ("Service".into(), service(kind)),
        ],
        numbers: BTreeMap::new(),
        booleans: BTreeMap::new(),
        fields: vec![],
        links: vec![],
    }
}
fn link(record: &mut Record, names: &BTreeMap<String, String>, prefix: &str, label: &str, id: u64) {
    let key = format!("{prefix}:{id}");
    let name = names
        .get(&key)
        .cloned()
        .unwrap_or_else(|| format!("Unresolved #{id}"));
    record.facts.push((label.into(), name));
    record.links.push(key);
}

// A managed database also has a VM allocation. Its product and placement
// come from the unit; only supplemental VM details come from the allocation.
fn footprint(r: &mut Record, unit: &Value) {
    let Some(entries) = get(unit, "footprint").and_then(Value::as_array) else {
        return;
    };
    for entry in entries.iter().take(64) {
        let Some([key, v]) = entry.as_array().map(Vec::as_slice) else {
            continue;
        };
        let Some(n) = number(v) else { continue };
        let (label, value) = match key.as_str() {
            Some("mvcpu") => ("vCPU", n / 1000.),
            Some("mem_mb") => ("RAM (MB)", n),
            Some("ssd_gb") => ("Storage (GB)", n),
            Some("ssd_iops") => ("IOPS", n),
            Some("gpu_mem_mb" | "gpu_memory_mb") => ("GPU memory (MB)", n),
            Some("vgpu_slices") => ("vGPU slices", n),
            Some(key) => {
                r.facts
                    .push((key.chars().take(64).collect(), n.to_string()));
                continue;
            }
            None => continue,
        };
        r.numbers.insert(label.into(), value);
        r.facts.push((label.into(), value.to_string()));
    }
}
fn placement(unit: &Value, payload: &Value) -> Option<u64> {
    if let Some(value) = get(unit, "placement") {
        return get(value, "Placed")
            .and_then(Value::as_u64)
            .filter(|n| *n > 0);
    }
    id(unit, &["host_id", "host"]).or_else(|| id(payload, &["host_id", "host"]))
}
fn group_info(r: &mut Record, unit: &Value, groups: &BTreeMap<u64, &Value>) {
    for (field, label) in [
        ("group", "Group ID"),
        ("substrate", "Substrate"),
        ("mobility", "Mobility"),
        ("billability", "Billing"),
    ] {
        if let Some(v) = get(unit, field) {
            r.facts.push((label.into(), text(v)));
        }
    }
    let Some(group) = id(unit, &["group"]).and_then(|gid| groups.get(&gid)) else {
        return;
    };
    if id(group, &["customer"]) != id(unit, &["customer"])
        || get(group, "product") != get(unit, "product")
    {
        return;
    }
    if let Some(n) = get(group, "target_units").and_then(Value::as_u64) {
        r.facts.push(("Group target".into(), n.to_string()));
    }
    if let Some(gb) = get(group, "per_copy_gb").and_then(Value::as_u64) {
        r.facts.push(("GB per copy".into(), gb.to_string()));
    }
}

impl Analysis {
    pub(super) fn workloads(&mut self, saved: &Save) {
        let names = self
            .records
            .iter()
            .filter(|r| r.id.starts_with("customers:") || r.id.starts_with("pool:"))
            .map(|r| (r.id.clone(), r.title.clone()))
            .collect::<BTreeMap<_, _>>();
        let mut requests = BTreeMap::<(u64, String), Vec<Record>>::new();
        let mut count = 0;
        if let Ok(customers) = saved.section("customers") {
            for (position, customer) in rows(&customers) {
                let Some(cid) = id(customer, &["id"])
                    .or_else(|| id(get(customer, "customer")?, &["id"]))
                    .or_else(|| position.label().parse().ok())
                else {
                    continue;
                };
                let Some(services) = get(customer, "services").and_then(Value::as_array) else {
                    continue;
                };
                for (idx, svc) in services.iter().take(32).enumerate() {
                    if count >= 4096 {
                        self.partial = true;
                        break;
                    }
                    let Some((kind, body)) = variant(svc) else {
                        continue;
                    };
                    let mut r = workload(
                        format!("request:{cid}:{idx}"),
                        format!("{} request", service(kind)),
                        kind,
                    );
                    link(&mut r, &names, "customers", "Customer", cid);
                    if let Some(v) = id(body, &["target_count", "replicas", "replica_count"])
                        .or_else(|| get(body, "target_count")?.as_u64())
                    {
                        r.numbers.insert("Target".into(), v as f64);
                        r.facts.push(("Target".into(), v.to_string()));
                    }
                    resources(&mut r, body);
                    r.facts.push(("Source".into(), "Customer request".into()));
                    requests.entry((cid, service(kind))).or_default().push(r);
                    count += 1;
                }
            }
        }
        let mut matched = BTreeMap::<(u64, String), usize>::new();
        let mut allocations = BTreeMap::new();
        let mut known = false;
        let groups = saved.section("groups").ok();
        let groups = groups
            .as_ref()
            .map(rows)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(_, g)| Some((id(g, &["id"])?, g)))
            .collect::<BTreeMap<_, _>>();
        let mut vm_units = BTreeMap::new();
        for (root, default_kind) in [
            ("units", ""),
            ("vm_allocations", "Vm"),
            ("managed_db_allocations", "Database"),
            ("lb_allocations", "LoadBalancer"),
            ("k8s_allocations", "Kubernetes"),
            ("cdn_allocations", "Cdn"),
            ("object_store_allocations", "ObjectStore"),
        ] {
            let Ok(entries) = saved.section(root) else {
                continue;
            };
            let Some(len) = entries
                .as_map()
                .map(Vec::len)
                .or_else(|| entries.as_array().map(Vec::len))
            else {
                self.partial = true;
                continue;
            };
            known = true;
            if len > 4096 {
                self.partial = true;
            }
            for (position, unit) in rows(&entries) {
                if allocations.len() >= 4096 {
                    self.partial = true;
                    break;
                }
                if unit.as_map().is_none() {
                    self.partial = true;
                    continue;
                }
                let (tag, payload) = get(unit, "kind")
                    .and_then(variant)
                    .or_else(|| variant(unit))
                    .unwrap_or(("", unit));
                let kind = if !default_kind.is_empty() {
                    service(default_kind)
                } else {
                    service(
                        &named(unit, &["product", "kind_tag", "kind", "service"]).unwrap_or_else(
                            || {
                                if tag.is_empty() {
                                    "Unit".into()
                                } else {
                                    tag.chars().take(64).collect()
                                }
                            },
                        ),
                    )
                };
                let identity = |keys: &[&str]| id(unit, keys).or_else(|| id(payload, keys));
                let uid = identity(&["vm_id", "unit_id", "id"])
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| position.label());
                let cid = identity(&["customer_id", "customer"]);
                let host = placement(unit, payload);
                if root == "units"
                    && (kind == "VM" || named(unit, &["substrate"]).as_deref() == Some("Vm"))
                {
                    vm_units.insert((uid.clone(), cid), (kind.clone(), uid.clone(), cid, host));
                }
                if root == "vm_allocations"
                    && let Some(key) = vm_units.get(&(uid.clone(), cid))
                {
                    // A VM-backed service is one workload. Only enrich an exact match.
                    if cid.is_some()
                        && host.is_some()
                        && host == key.3
                        && let Some(existing) = allocations.get_mut(key)
                    {
                        resources(existing, unit);
                    }
                    continue;
                }
                let mut r = workload(format!("{root}:{uid}"), format!("{kind} #{uid}"), &kind);
                r.facts.push(("Source".into(), root.replace('_', " ")));
                r.facts.push(("Workload ID".into(), uid.clone()));
                footprint(&mut r, unit);
                group_info(&mut r, unit, &groups);
                resources(&mut r, unit);
                if !std::ptr::eq(payload, unit) {
                    resources(&mut r, payload);
                }
                if let Some(cid) = cid {
                    link(&mut r, &names, "customers", "Customer", cid);
                }
                if let Some(host) = host {
                    link(&mut r, &names, "pool", "Server", host);
                } else if let Some(state) = get(unit, "placement") {
                    r.facts.push((
                        "Server".into(),
                        state
                            .as_str()
                            .unwrap_or("Placement unknown")
                            .chars()
                            .take(80)
                            .collect(),
                    ));
                }
                let key = (kind, uid, cid, host);
                allocations.entry(key).or_insert(r);
            }
        }
        let mut total = allocations.len();
        if known {
            self.counts.insert("Workload".into(), total);
        } else {
            self.partial = true;
        }
        for ((kind, _, cid, _), mut r) in allocations {
            if let Some(cid) = cid {
                let key = (cid, kind);
                if let Some([req]) = requests.get(&key).map(Vec::as_slice) {
                    *matched.entry(key).or_default() += 1;
                    for (name, value) in &req.facts {
                        if matches!(name.as_str(), "Customer" | "Service" | "Type" | "Source") {
                            continue;
                        }
                        if r.facts.iter().any(|(k, _)| k == "Substrate")
                            && req.numbers.contains_key(name)
                            && name != "Target"
                        {
                            r.facts.push((format!("Requested {name}"), value.clone()));
                            continue;
                        }
                        if !r.facts.iter().any(|(k, _)| k == name) {
                            r.facts.push((name.clone(), value.clone()));
                            if let Some(n) = req.numbers.get(name) {
                                r.numbers.insert(name.clone(), *n);
                            }
                        }
                    }
                    r.facts
                        .push(("Request".into(), "Matched by customer and service".into()));
                }
            }
            self.records.push(r);
        }
        for (key, entries) in requests {
            let placed = matched.get(&key).copied().unwrap_or_default();
            for mut r in entries {
                if placed > 0
                    && r.numbers
                        .get("Target")
                        .is_none_or(|&target| target <= placed as f64)
                {
                    continue;
                }
                if placed > 0 {
                    r.facts.push(("Saved units".into(), placed.to_string()));
                    r.title.push_str(" · partial");
                }
                r.facts.push(("Server".into(), "No linked unit".into()));
                self.records.push(r);
                total += 1;
            }
        }
        self.counts.insert("Workload rows".into(), total);
    }
}
