//! The native sandbox catalogue is the source of vanilla products. It has no
//! distributable meshes. Never resolve a runner-supplied path into the game.
use super::{Manifest, Model, Pack, Package, Value};
use crate::{native::Session, save};
use anyhow::{Context, Result, ensure};
use std::path::Path;

const FAMILIES: &[(&str, &str)] = &[
    ("hosts", "Server"),
    ("switches", "Switch"),
    ("appliances", "Appliance"),
    ("gateway_skus", "Gateway"),
    ("modules", "Module"),
    ("patch_panels", "Patch panel"),
    ("cable_managers", "Cable manager"),
    ("racks", "Rack"),
    ("spares", "Spare"),
    ("pushables", "Mobile equipment"),
    ("pushable_kits", "Kit"),
    ("trays", "Cable routing"),
    ("cable_kinds", "Cable"),
    ("uplinks", "Uplink"),
    ("peering_kinds", "Peering"),
];

pub(super) fn stats(row: &Value, specs: &mut Vec<(&'static str, String)>) {
    if row["capex_dollars"].is_null()
        && let Some(price) = row["capex"].as_i64().filter(|v| *v > 0)
    {
        specs.push((
            "Price",
            format!("{} USD", crate::editor::display_amount(price)),
        ));
    }
    for (field, label, unit) in [
        ("model", "Base model", ""),
        ("model_sku", "Model SKU", ""),
        ("model_file", "Model", ""),
        ("kind", "Kind", ""),
        ("family", "Family", ""),
        ("form", "Form", ""),
        ("u_size", "Height", "U"),
        ("capacity_u", "Capacity", "U"),
        ("power_budget_w", "Power budget", " W"),
        ("capex_dollars", "Price", " USD"),
        ("monthly_cost_dollars", "Monthly", " USD"),
        ("monthly_opex_dollars", "Monthly cost", " USD"),
        ("capex_per_m_dollars", "Price / m", " USD"),
        ("port_summary", "Ports", ""),
        ("port_count", "Port count", ""),
        ("media_label", "Media", ""),
        ("port_capacity_gbps", "Per port", " Gb/s"),
        ("fabric_capacity_gbps", "Fabric", " Gb/s"),
        ("inspection_capacity_gbps", "Inspection", " Gb/s"),
        ("nic_capacity_gbps", "NIC", " Gb/s"),
        ("link_capacity_gbps", "Link", " Gb/s"),
        ("gbps_capacity", "Capacity", " Gb/s"),
        ("max_gbps", "Speed", " Gb/s"),
        ("max_length_m", "Max length", " m"),
        ("diameter_mm", "Diameter", " mm"),
        ("ssd_iops", "IOPS", ""),
        ("nic_count", "NICs", ""),
        ("accelerator", "Accelerator", ""),
        ("fan_count", "Fans", ""),
        ("mlag_capable", "MLAG", ""),
        ("switch_class", "Layer", ""),
        ("depth_m", "Depth", " m"),
        ("chassis_depth_m", "Chassis depth", " m"),
        ("pack_units", "Units per pack", ""),
        ("blank", "Blanking plate", ""),
        ("rating_w", "Power", " W"),
        ("runtime_min", "Runtime", " min"),
        ("max_served_racks", "Max racks", ""),
        ("serve_radius_m", "Range", " m"),
    ] {
        let text = match &row[field] {
            Value::String(v) if !v.is_empty() => v.chars().take(160).collect(),
            Value::Bool(v) => {
                if *v {
                    "Yes".to_owned()
                } else {
                    "No".to_owned()
                }
            }
            Value::Number(v) if v.is_f64() => {
                format!("{:.2}{unit}", v.as_f64().unwrap_or_default())
            }
            Value::Number(v) => format!("{v}{unit}"),
            _ => continue,
        };
        if !specs.iter().any(|(key, _)| *key == label) {
            specs.push((label, text));
        }
    }
}
// The SDK exposes some base chassis absent from the purchase catalog.
// Keep the distinction visible rather than implying unlock or availability.
fn base_chassis(game: &Path, work: &Path, models: &mut Vec<Model>) -> Result<()> {
    let mut command = std::process::Command::new(crate::platform::validator(game));
    let bytes = crate::native::query(command.args(["bases", "--json"]), work)?;
    let bases: Vec<Value> = serde_json::from_slice(&bytes)?;
    ensure!(bases.len() <= 1024, "Unexpected base chassis count");
    for (i, base) in bases.iter().enumerate() {
        let name = base["sku"].as_str().context("Unknown base SKU")?;
        let category = match base["kind"].as_str() {
            Some("host") => "Server",
            Some("switch") => "Switch",
            _ => continue,
        };
        let chassis = super::studio::Chassis::parse(base);
        if let Some(existing) = models
            .iter_mut()
            .find(|m| m.name == name && m.category == category)
        {
            existing.chassis = chassis;
            continue;
        }
        let mut row = base["row"].clone();
        ensure!(row.is_object(), "Missing SDK chassis row");
        if let Some(values) = base["scalars"].as_object() {
            for (key, value) in values {
                row[key] = value.clone();
            }
        }
        row["id"] = format!("base-{i}").into();
        row["name"] = name.into();
        row["description"] = "SDK base chassis. Absent from the sandbox purchase catalog.".into();
        row["module_slots"] = base["module_slots"].clone();
        let mut model = Model::from_row(&row, category, None)?;
        model.id = name.into();
        model.chassis = chassis;
        models.push(model);
    }
    Ok(())
}

// EDD front panels are installation assets. No game world or starter template
// is needed to choose a model, and a model does not imply a purchasable line.
fn starter_devices(game: &Path, models: &mut Vec<Model>) -> Result<()> {
    use super::{
        references::{Preview, edd},
        studio::Mesh,
    };
    for (ports, speed, height) in [
        (1, 1, 1),
        (2, 1, 1),
        (2, 10, 1),
        (4, 25, 1),
        (4, 200, 1),
        (4, 200, 3),
    ] {
        let preview = if height == 3 {
            Preview::Render("edd_4x200g_3u")
        } else {
            edd(ports, speed).context("Unknown EDD")?
        };
        if !Mesh::installed(game, preview) {
            continue;
        }
        let row = serde_json::json!({"id":format!("edd-{ports}x{speed}g-{height}u"),
            "name":format!("{ports}×{speed}G EDD · {height}U"),"rack_units":height,
            "port_summary":format!("{ports} × {speed}G WAN"),
            "description":"Vanilla rack model. Line availability depends on the scenario."});
        let mut model = Model::from_row(&row, "EDD", None)?;
        model.product_preview = Some(preview);
        models.push(model);
    }
    Ok(())
}

pub fn read(game: &Path, cache: &Path) -> Result<Package> {
    std::fs::create_dir_all(cache)?;
    save::regular_path(cache)?;
    let dir = tempfile::Builder::new()
        .prefix("catalog-")
        .tempdir_in(cache)?;
    let mut session = Session::start(game, dir.path())?;
    let data = session.boot(Value::Null, 7)?;
    ensure!(
        data["mods"].as_array().is_some_and(Vec::is_empty),
        "Expected a vanilla catalog"
    );
    let version = session.hello["engine_version"]
        .as_str()
        .context("Missing game version")?;
    let mut models = vec![];
    let mut warnings = vec![];
    for &(key, category) in FAMILIES {
        let Some(rows) = data[key].as_array() else {
            continue;
        };
        ensure!(
            models.len() + rows.len() <= 4096,
            "Vanilla catalogue limit exceeded"
        );
        for (i, row) in rows.iter().enumerate() {
            let name = ["name", "kind", "kind_id", "buy_id"]
                .into_iter()
                .filter_map(|k| row[k].as_str())
                .find(|s| !s.is_empty());
            let Some(name) = name else {
                warnings.push(format!("Skipped unknown {category} entry {}", i + 1));
                continue;
            };
            let category = if key == "cable_managers" && row["blank"] == true {
                "Blanking panel"
            } else {
                category
            };
            let mut product = row.clone();
            product["name"] = name.into();
            product["id"] = format!("{key}-{i}").into();
            product["description"] = row["blurb"].clone();
            let mut model = Model::from_row(&product, category, None)?;
            model.product_preview = super::references::product(key, row);
            if key == "cable_kinds" && model.product_preview.is_none() {
                model.product_preview = super::references::lc_end(row, &data["cable_choices"]);
            }
            model.id = ["model_sku", "kind_id", "buy_id", "model_file"]
                .into_iter()
                .filter_map(|k| row[k].as_str())
                .find(|s| !s.is_empty())
                .unwrap_or(name)
                .to_owned();
            model.search = format!("{} {}", model.search, model.id.to_lowercase());
            models.push(model);
        }
    }
    ensure!(!models.is_empty(), "No supported vanilla products returned");
    if let Err(error) = base_chassis(game, dir.path(), &mut models) {
        warnings.push(format!("Additional base chassis unavailable: {error}"));
    }
    if let Err(error) = starter_devices(game, &mut models) {
        warnings.push(format!("Starting devices unavailable: {error}"));
    }
    // The carrier panel comes preinstalled in Campus and is absent from the store.
    let panel = super::references::Preview::Render("mpo_plate_tray_1u6");
    if !models.iter().any(|m| m.preview() == Some(panel))
        && super::studio::Mesh::installed(game, panel)
    {
        let row = serde_json::json!({"id":"mpo_plate_tray_1u6","name":"MPO-P6","u_size":1,
            "port_summary":"36 MPO through ports","description":"Campus uplink panel with six MPO adapter plates."});
        let mut m = Model::from_row(&row, "Patch panel", None)?;
        m.product_preview = Some(panel);
        models.push(m);
    }
    super::references::disambiguate(&mut models);
    models.sort_by_key(|m| m.category);
    let mut package = source(game);
    package.models = models;
    package.warnings = warnings;
    package.pack.manifest.version = version.to_owned();
    Ok(package)
}
pub fn source(game: &Path) -> Package {
    Package {
        vanilla: true,
        models: vec![],
        warnings: vec![],
        workshop: None,
        pack: Pack {
            manifest: Manifest {
                script: None,
                id: "Vanilla".into(),
                version: String::new(),
                kind: vec![],
                content: vec!["hardware".into()],
                affects_gameplay: false,
                dependencies: Default::default(),
            },
            path: game.to_owned(),
            aliases: vec![],
            blocked: Some("Base game".into()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Installed Uptime, isolated cache"]
    fn native_scenario_catalog() -> Result<()> {
        let root = std::env::var("NORYX_TEST_ROOT")?;
        let game = std::env::var("NORYX_TEST_GAME")?;
        let package = read(Path::new(&game), Path::new(&root))?;
        eprintln!(
            "{} vanilla products in Uptime {}",
            package.models.len(),
            package.pack.manifest.version
        );
        assert!(package.warnings.is_empty(), "{:?}", package.warnings);
        assert!(package.models.iter().any(|m| m.category == "EDD"));
        for (_, category) in FAMILIES {
            assert!(
                package.models.iter().any(|m| m.category == *category),
                "{category}"
            );
        }
        assert!(
            package
                .models
                .iter()
                .all(|m| m.path.is_none() && !m.specs.is_empty())
        );
        let previews = package
            .models
            .iter()
            .filter_map(|m| m.chassis.as_ref())
            .collect::<Vec<_>>();
        eprintln!("{} dimensional chassis previews", previews.len());
        let mesh = crate::explorer::studio::Mesh::schematic(previews[0]);
        let frame = mesh.render(Default::default(), false, (640, 360))?;
        assert!(frame.pixels().any(|p| p[1] > 75));
        assert!(package.models.iter().any(|m| m.matches("arm64 server")));
        assert!(package.models.iter().any(|m| m.matches("400g cable")));
        Ok(())
    }
}
