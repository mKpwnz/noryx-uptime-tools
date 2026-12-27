//! A version is only a candidate. Validate while decoding so no caller can
//! obtain an editable Save for an unrecognized layout.
use super::{BTreeSet, Value, field};
use anyhow::{Context, Result, ensure};

pub(super) const FIRST: u8 = 67;
pub(super) const NATIVE: u8 = 70;
// Limit automatic recognition to a small number of successive schema revisions.
// Re-evaluate the window after another native round trip, never on a header alone.
pub(super) const LAST: u8 = NATIVE + 4;

pub(super) const CORE: &[&str] = &[
    "config",
    "base_config",
    "scenario_id",
    "cash",
    "pool",
    "customers",
    "mods",
];
pub(super) const MODERN: &[&str] = &[
    "now",
    "current_site",
    "thread_id",
    "racks",
    "components",
    "switches",
    "units",
    "groups",
    "service_settings",
    "unlocked_services",
    "service_control_planes",
    "service_control_plane_replica_overrides",
];

pub(super) fn required(version: u8, keys: &BTreeSet<String>) -> Result<()> {
    for &name in CORE.iter().chain(MODERN.iter().filter(|_| version >= 69)) {
        ensure!(keys.contains(name), "Missing required section '{name}'");
    }
    Ok(())
}

fn named(value: &Value) -> Result<()> {
    let rows = value.as_map().context("Expected named fields")?;
    ensure!(rows.len() <= 4096, "Too many named fields");
    let mut keys = BTreeSet::new();
    for (key, _) in rows {
        let name = key.as_str().context("Expected a text field name")?;
        ensure!(
            !name.is_empty() && keys.insert(name),
            "Empty or duplicate field name"
        );
    }
    Ok(())
}

fn registry(value: &Value, modern: bool) -> Result<()> {
    named(value)?;
    let active = field(value, "active")?
        .as_array()
        .context("Invalid active mod list")?;
    ensure!(active.len() <= 256, "Too many active mods");
    for entry in active {
        if entry.is_map() {
            named(entry)?;
            if modern {
                let digest = field(entry, "hash")?
                    .as_str()
                    .and_then(|s| s.strip_prefix("sha256:"))
                    .context("Missing content hash")?;
                ensure!(
                    digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
                    "Invalid content hash"
                );
                ensure!(
                    field(entry, "kinds")?
                        .as_array()
                        .is_some_and(|k| k.iter().all(Value::is_str)),
                    "Unknown package kinds"
                );
            }
        } else {
            ensure!(!modern && entry.is_array(), "Unknown mod entry layout");
        }
    }
    if modern {
        ensure!(
            field(value, "recovered_without")?.is_array(),
            "Unknown recovery list"
        );
        ensure!(
            field(value, "dev_reloaded")?.is_bool(),
            "Unknown mod reload state"
        );
    }
    Ok(())
}

fn records(value: &Value) -> Result<()> {
    let entries = value.as_map().context("Expected a record map")?;
    let mut ids = BTreeSet::new();
    for (id, record) in entries {
        let id = id.as_u64().context("Invalid record ID")?;
        ensure!(ids.insert(id), "Duplicate record ID");
        named(record)?;
        if let Ok(stored) = field(record, "id") {
            ensure!(stored.as_u64() == Some(id), "Conflicting record IDs");
        }
    }
    Ok(())
}

fn modern_field(version: u8, key: &str, value: &Value) -> Result<()> {
    match key {
        "config" | "base_config" => {
            named(value)?;
            for part in ["tuning", "sites", "service_plane", "service_investment"] {
                named(field(value, part)?)?;
            }
        }
        "pool" => {
            named(value)?;
            let hosts = field(value, "hosts")?
                .as_array()
                .context("Unknown server list")?;
            for host in hosts {
                named(host)?;
            }
            ensure!(
                field(value, "total_mem_mb")?.as_u64().is_some(),
                "Invalid pool capacity"
            );
        }
        "customers" | "switches" | "components" | "units" | "groups" => records(value)?,
        "racks" | "gateways" | "edds" | "patch_panels" | "security_appliances" => {
            for item in value.as_array().context("Expected equipment list")? {
                named(item)?;
            }
        }
        "now" => ensure!(value.as_u64().is_some(), "Invalid simulation time"),
        "current_site" => ensure!(
            value.as_str().is_some_and(|s| !s.is_empty()),
            "Invalid site"
        ),
        "thread_id" => ensure!(value.is_str(), "Invalid thread ID"),
        "unlocked_services" => {
            let entries = value.as_array().context("Unknown unlock registry")?;
            ensure!(
                entries.iter().all(Value::is_str),
                "Unknown service identifier"
            );
        }
        "service_control_plane_replica_overrides" => {
            named(value)?;
            ensure!(
                version > NATIVE
                    || value
                        .as_map()
                        .is_some_and(|m| m.iter().all(|(_, v)| v.as_u64().is_some())),
                "Invalid replica count"
            );
        }
        "service_settings" => {
            named(value)?;
            let mut recognized = 0;
            for (section, flag) in [
                ("db", "auto_failover_enabled"),
                ("vms", "anti_affinity_enabled"),
                ("cdn", "compression_enabled"),
            ] {
                if field(field(value, section)?, flag).is_ok_and(Value::is_bool) {
                    recognized += 1;
                }
            }
            // Only isolate a changed leaf when the service maps and other
            // independently typed settings still identify the same schema.
            ensure!(
                recognized == 3 || (version > NATIVE && recognized >= 2),
                "Unrecognized service settings layout"
            );
            for name in ["vms", "db", "cdn", "functions", "lb", "k8s"] {
                named(field(value, name)?)?;
            }
        }
        "business_policy" | "staff_policy" | "service_control_planes" => named(value)?,
        _ => {}
    }
    Ok(())
}

pub(super) fn check(version: u8, key: &str, value: &Value) -> Result<()> {
    match key {
        "cash" => ensure!(value.as_i64().is_some(), "Expected an integer balance"),
        "scenario_id" => ensure!(
            value.as_str().is_some_and(|s| !s.is_empty()),
            "Expected a scenario ID"
        ),
        "mods" => registry(value, version >= 69)?,
        _ if version >= 69 => modern_field(version, key, value)?,
        "config" | "base_config" => ensure!(value.is_map(), "Invalid configuration"),
        "pool" | "customers" => ensure!(value.is_map() || value.is_array(), "Invalid collection"),
        _ => {}
    }
    Ok(())
}
