//! Reference keys use SDK data only. Only inspect the folder the user picked
//! and its two known subfolders. Never derive paths from arbitrary model names.
use super::{Package, Value, regular_path};
use anyhow::{Result, ensure};
use std::collections::BTreeMap;
use std::path::Path;

pub(super) fn key(base: &Value) -> Option<String> {
    let ports = base["physical_nics"].as_u64()?;
    if !(1..=256).contains(&ports) {
        return None;
    }
    match base["kind"].as_str()? {
        "host" => {
            let u = base["rack_units"].as_u64()?;
            let family = match (base["arch"].as_str()?, base["category"].as_str()?) {
                ("arm64", "balanced") => "arm",
                ("riscv", "compute_dense") => "riscv",
                ("mainframe", "memory_opt") => "mainframe",
                ("x86_64", "balanced") => "balanced",
                ("x86_64", "storage") => "storage",
                ("x86_64", "compute_dense") => "compute",
                ("x86_64", "memory_opt") => "memory",
                ("x86_64", "gpu") => match base["sku"].as_str()? {
                    "GPU 2× 2U" => "gpu_2x",
                    "GPU 4× 4U" => "gpu_4x",
                    "GPU 8× 7U" => "gpu_8x",
                    _ => return None,
                },
                _ => return None,
            };
            Some(format!("host_{family}_{u}u_{ports}nic"))
        }
        "switch" => {
            let row = &base["row"];
            let mlag = if row["mlag"].as_bool()? { "_mlag" } else { "" };
            let role = match row["role"].as_str()? {
                "aggregation" => "agg",
                r @ ("access" | "tor" | "spine" | "leaf") => r,
                _ => return None,
            };
            let class = row["class"].as_str()?;
            if !matches!(class, "l2" | "l3") {
                return None;
            }
            let mut banks = base["port_banks"]
                .as_array()?
                .iter()
                .map(|b| {
                    let speed = b["speed_gbps"].as_f64()?;
                    let count = b["count"].as_u64()?;
                    (speed.fract() == 0.
                        && speed > 0.
                        && speed <= 10000.
                        && (1..=256).contains(&count))
                    .then_some((count, speed as u32))
                })
                .collect::<Option<Vec<_>>>()?;
            if banks.len() > 16 || banks.iter().map(|b| b.0).sum::<u64>() != ports {
                return None;
            }
            banks.sort_unstable_by(|a, b| b.cmp(a));
            let suffix = banks
                .iter()
                .map(|(n, g)| format!("{n}x{g}g"))
                .collect::<Vec<_>>()
                .join("_");
            Some(format!("switch_{role}_{class}_{suffix}{mlag}"))
        }
        _ => None,
    }
}

/// Only these catalogue matches can request a non-chassis scene. A node selects
/// one kit inside the cart. Untrusted catalogue strings never become paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Preview<'a> {
    Render(&'a str),
    Component(&'a str),
    Kit(&'a str),
}
impl Preview<'_> {
    pub fn caption(self) -> &'static str {
        match self {
            Self::Component("lc_fiber_dual") => "Uptime model · LC duplex end only",
            Self::Component("power_plug_c13") => "Uptime model · IEC C13 end only",
            Self::Component(
                "rj45_jack" | "sfp_dac_module" | "qsfp_module" | "qsfp_dd_module"
                | "sfp_aoc_module" | "qsfp_aoc_module" | "qsfp_dd_aoc_module",
            ) => "Uptime model · Connector only",
            Self::Kit(_) => "Uptime model · Crash cart kit",
            _ => "Uptime model · Studio lighting",
        }
    }
}

pub(super) fn edd(ports: u64, speed: u64) -> Option<Preview<'static>> {
    Some(Preview::Render(match (ports, speed) {
        (1, 1) => "edd_1x1g",
        (2, 1) => "edd_2x1g",
        (2, 10) => "edd_2x10g",
        (4, 25) => "edd_4x25g",
        (4, 200) => "edd_4x200g",
        _ => return None,
    }))
}
pub(super) fn product(family: &str, row: &Value) -> Option<Preview<'static>> {
    use Preview::{Component, Kit, Render};
    let height = row["u_size"].as_u64();
    let ports = row["port_count"].as_u64();
    let summary = row["port_summary"].as_str();
    let preview = match family {
        "appliances" => Render(match (row["kind"].as_str()?, height?, summary?) {
            ("Security Gateway", 1, "2×1G RJ45 + 2×10G SFP+") => "appliance_2x1g_2x10g",
            ("Security Gateway", 1, "4×10G SFP+") => "appliance_4x10g",
            ("Security Gateway", 2, "2×10G SFP+ + 2×25G SFP28") => "appliance_2x10g_2x25g",
            ("Security Gateway", 2, "4×100G QSFP28") => "appliance_4x100g",
            ("Security Gateway", 2, "4×400G QSFP-DD") => "appliance_4x400g",
            ("SIEM", 2, "2×1G RJ45 + 2×10G SFP+") => "appliance_siem_2u",
            _ => return None,
        }),
        "gateway_skus" if row["form"] == "Rack" && height == Some(1) => {
            Render(match (ports?, summary?) {
                (8, "8×1G RJ45") => "gateway_8x1g",
                (6, "4×1G RJ45 + 2×10G SFP+") => "gateway_4x1g_2x10g",
                (10, "8×10G SFP+ + 2×25G SFP28") => "gateway_8x10g_2x25g",
                (18, "16×25G SFP28 + 2×100G QSFP28") => "gateway_16x25g_2x100g",
                (24, "16×100G QSFP28 + 8×400G QSFP-DD") => "gateway_16x100g_8x400g",
                _ => return None,
            })
        }
        "patch_panels" if height == Some(1) && row["model_file"] == "mpo_tray_1u6" => {
            Render("mpo_tray_1u6")
        }
        "patch_panels" if height == Some(1) && row["model_file"] == "mpo_plate_tray_1u6" => {
            Render("mpo_plate_tray_1u6")
        }
        "patch_panels" => Render(match (row["model_file"].as_str()?, ports?, height?) {
            ("pp_rj45_24_1u", 24, 1) => "pp_rj45_24_1u",
            ("pp_rj45_48_2u", 48, 2) => "pp_rj45_48_2u",
            ("pp_lc_24_1u", 24, 1) => "pp_lc_24_1u",
            ("pp_lc_48_2u", 48, 2) => "pp_lc_48_2u",
            _ => return None,
        }),
        "cable_managers" => Render(
            match (row["model_sku"].as_str()?, height?, row["blank"].as_bool()?) {
                ("bp_blank_1u", 1, true) => "bp_blank_1u",
                ("bp_blank_2u", 2, true) => "bp_blank_2u",
                ("bp_blank_4u", 4, true) => "bp_blank_4u",
                ("hcm_ring_1u", 1, false) => "hcm_ring_1u",
                ("hcm_finger_1u", 1, false) => "hcm_finger_1u",
                ("hcm_hinged_2u", 2, false) => "hcm_hinged_2u",
                ("hbb_brush_1u", 1, false) => "hbb_brush_1u",
                _ => return None,
            },
        ),
        "racks" => Render(match (row["name"].as_str()?, row["capacity_u"].as_u64()?) {
            ("24U Half Rack", 24) => "rack_24u_half",
            ("42U Full Rack", 42) => "rack_42u_full",
            ("48U Full Rack", 48) => "rack_48u_full",
            ("4U Wall Rack", 4) => "rack_garage_4u_wall",
            _ => return None,
        }),
        "modules"
            if row["family"] == "NicCage"
                && ports == Some(2)
                && matches!(
                    (
                        row["media_label"].as_str()?,
                        row["link_capacity_gbps"].as_u64()?
                    ),
                    ("SFP+", 10) | ("SFP28", 25)
                ) =>
        {
            Component("nic_module_2xSFP")
        }
        "trays" if row["kind_id"] == "JHook" && row["is_point"] == true => Component("jhook_50mm"),
        "pushables" if row["kind"] == "CrashCart" && row["buy_id"] == "pushable:CrashCart" => {
            Component("crash-cart")
        }
        "pushable_kits" => Kit(match (row["kind"].as_str()?, row["model_node"].as_str()?) {
            ("FieldDiagnostics", "Kit_FieldDiag") => "Kit_FieldDiag",
            ("UpsBridge", "Kit_UPSBridge") => "Kit_UPSBridge",
            _ => return None,
        }),
        "cable_kinds" => Component(
            match (
                row["kind_id"].as_str()?,
                row["lane"].as_str()?,
                row["max_gbps"].as_u64()?,
            ) {
                ("Cat6a", "Copper", 10) | ("Cat8", "Copper", 40) => "rj45_jack",
                ("Dac", "Twinax", 10) | ("Dac25G", "Twinax", 25) => "sfp_dac_module",
                ("Dac40G", "Twinax", 40)
                | ("Dac100G", "Twinax", 100)
                | ("Dac200G", "Twinax", 200) => "qsfp_module",
                ("Dac400G", "Twinax", 400) => "qsfp_dd_module",
                ("Aoc10G", "Fibre", 10) | ("Aoc25G", "Fibre", 25) => "sfp_aoc_module",
                ("Aoc40G", "Fibre", 40) | ("Aoc100G", "Fibre", 100) | ("Aoc200G", "Fibre", 200) => {
                    "qsfp_aoc_module"
                }
                ("Aoc400G", "Fibre", 400) => "qsfp_dd_aoc_module",
                ("Power", "Power", 0) => "power_plug_c13",
                _ => return None,
            },
        ),
        _ => return None,
    };
    let expected = match preview {
        Render(k) | Component(k) => k,
        Kit(_) => "crash-cart",
    };
    ["model_sku", "model_file"]
        .iter()
        .all(|&k| row[k].is_null() || row[k] == expected)
        .then_some(preview)
}

// The same fibre can be used with different transceivers. Only show the LC
// termination when the runner offers that exact duplex connection for this SKU.
pub(super) fn lc_end(row: &Value, choices: &Value) -> Option<Preview<'static>> {
    if !matches!(
        (row["kind_id"].as_str()?, row["max_gbps"].as_u64()?),
        ("MmfOm4" | "Smf", 100)
    ) || row["lane"] != "Fibre"
        || !row["model_file"].is_null()
        || !row["model_sku"].is_null()
    {
        return None;
    }
    let mut found = false;
    for choice in choices.as_array()? {
        if choice["media"] != "FibreLc|FibreLc" {
            continue;
        }
        for option in choice["options"].as_array()? {
            if option["kind_id"] == row["kind_id"] {
                if option["is_duplex"] != true {
                    return None;
                }
                found = true;
            }
        }
    }
    found.then_some(Preview::Component("lc_fiber_dual"))
}

// Distinct cable speeds and NIC variants intentionally share a housing.
// For everything else a duplicate inferred identity means no exact preview.
pub(super) fn disambiguate(models: &mut [super::Model]) {
    fn identity(m: &super::Model) -> Option<(Preview<'_>, &str)> {
        let variant = match m.category {
            "Cable" => m.id.as_str(),
            "Module" => m.name.as_str(),
            _ => "",
        };
        Some((m.preview()?, variant))
    }
    let mut counts = BTreeMap::new();
    for key in models.iter().filter_map(identity) {
        *counts.entry(key).or_insert(0usize) += 1;
    }
    let ambiguous: Vec<_> = models
        .iter()
        .enumerate()
        .filter_map(|(i, m)| (*counts.get(&identity(m)?)? > 1).then_some(i))
        .collect();
    for i in ambiguous {
        models[i].product_preview = None;
        if let Some(chassis) = &mut models[i].chassis {
            chassis.reference = None;
        }
    }
}

pub fn attach(package: &mut Package, folder: &Path) -> Result<()> {
    ensure!(package.vanilla, "References are available only for Vanilla");
    regular_path(folder)?;
    ensure!(folder.is_dir(), "Choose a model directory");
    let mut keys = BTreeMap::new();
    for model in &package.models {
        if let Some(key) = model.chassis.as_ref().and_then(|c| c.reference.clone()) {
            *keys.entry(key).or_insert(0usize) += 1;
        }
    }
    for model in &mut package.models {
        let Some(key) = model.chassis.as_ref().and_then(|c| c.reference.as_deref()) else {
            continue;
        };
        if keys.get(key) != Some(&1) {
            continue;
        }
        let sub = if key.starts_with("host_") {
            "hosts"
        } else {
            "switches"
        };
        for suffix in ["_render.glb", ".glb"] {
            let name = format!("{key}{suffix}");
            let candidates = [folder.join(&name), folder.join(sub).join(&name)];
            let found = candidates
                .iter()
                .filter(|p| p.is_file() && regular_path(p).is_ok())
                .collect::<Vec<_>>();
            match found.as_slice() {
                [] => continue,
                [path] => model.path = Some((*path).clone()),
                _ => package.warnings.push(format!(
                    "Multiple references for {}. Using schematic.",
                    model.name
                )),
            }
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_product_identity_without_nics() {
        use serde_json::json;
        let mut row = json!({"kind":"SIEM","u_size":2,"port_summary":"2×1G RJ45 + 2×10G SFP+"});
        assert_eq!(
            product("appliances", &row),
            Some(Preview::Render("appliance_siem_2u"))
        );
        row["kind"] = "Security Gateway".into();
        assert_eq!(product("appliances", &row), None);
        row["u_size"] = 1.into();
        assert_eq!(
            product("appliances", &row),
            Some(Preview::Render("appliance_2x1g_2x10g"))
        );
        row["model_file"] = "../another".into();
        assert_eq!(product("appliances", &row), None);
        assert_eq!(edd(4, 200), Some(Preview::Render("edd_4x200g")));
        assert_eq!(edd(4, 400), None);
        assert_eq!(
            product(
                "cable_managers",
                &json!({"model_sku":"bp_blank_2u","blank":false,"u_size":2})
            ),
            None
        );
        assert_eq!(
            product(
                "pushable_kits",
                &json!({"kind":"UpsBridge","model_node":"Kit_FieldDiag"})
            ),
            None
        );
        assert_eq!(
            product("spares", &json!({"kind":"Fan","model_file":"fan_dc"})),
            None
        );
    }

    #[test]
    fn same_housing_requires_distinct_variants() -> Result<()> {
        use super::super::Model;
        let mut a = Model::from_row(&serde_json::json!({"id":"cable-a"}), "Cable", None)?;
        a.product_preview = Some(Preview::Component("sfp_dac_module"));
        let mut b = a.clone();
        b.id = "cable-b".into();
        let mut models = [a.clone(), b, a];
        disambiguate(&mut models);
        assert_eq!(models.map(|m| m.has_viewer()), [false, true, false]);
        Ok(())
    }

    #[test]
    fn lc_endpoint_requires_explicit_duplex_choice() {
        use serde_json::json;
        let row = json!({"kind_id":"Smf","lane":"Fibre","max_gbps":100});
        let mut choices =
            json!([{"media":"FibreLc|FibreLc","options":[{"kind_id":"Smf","is_duplex":true}]}]);
        assert_eq!(
            lc_end(&row, &choices),
            Some(Preview::Component("lc_fiber_dual"))
        );
        choices[0]["options"][0]["is_duplex"] = false.into();
        assert_eq!(lc_end(&row, &choices), None);
        assert_eq!(lc_end(&row, &Value::Null), None);
    }

    #[test]
    fn ambiguous_reference_keeps_schematic() -> Result<()> {
        use super::super::{Model, products};
        let base = serde_json::json!({"kind":"host","sku":"ARM 2U","arch":"arm64","category":"balanced","physical_nics":2,"rack_units":2,"envelope":{"half_width_m":0.24,"height_m":0.089,"depth_m":0.7}});
        let dir = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
        let root = dir.path();
        std::fs::create_dir(root.join("hosts"))?;
        for folder in [root.to_owned(), root.join("hosts")] {
            std::fs::write(folder.join("host_arm_2u_2nic_render.glb"), b"unopened")?;
        }
        let mut package = products::source(root);
        let mut model = Model::from_row(&serde_json::json!({"id":"arm-2u"}), "Server", None)?;
        model.chassis = crate::explorer::studio::Chassis::parse(&base);
        package.models.push(model);
        attach(&mut package, root)?;
        assert!(package.models[0].path.is_none() && package.models[0].has_viewer());
        assert_eq!(package.warnings.len(), 1);
        Ok(())
    }
    #[test]
    #[ignore = "Installed SDK, explicitly supplied local reference directory"]
    fn external_references() -> Result<()> {
        let root = std::env::var("NORYX_TEST_ROOT")?;
        let game = std::env::var("NORYX_TEST_GAME")?;
        let mut package = crate::explorer::products::read(Path::new(&game), Path::new(&root))?;
        attach(
            &mut package,
            Path::new(&std::env::var("NORYX_TEST_MODELS")?),
        )?;
        let matches = package.models.iter().filter(|m| m.path.is_some()).count();
        eprintln!("{matches} reference models matched");
        for (sku, expected) in [
            ("ARM 2U", "host_arm_2u_2nic_render.glb"),
            (
                "24×GbE + 2×SFP+ Access",
                "switch_access_l2_24x1g_2x10g_render.glb",
            ),
        ] {
            let path = package
                .models
                .iter()
                .find(|m| m.name == sku)
                .and_then(|m| m.path.as_ref())
                .ok_or_else(|| anyhow::anyhow!("No match for {sku}"))?;
            assert_eq!(path.file_name().unwrap(), expected);
            let mesh = crate::explorer::studio::Mesh::load(path)?;
            let frame = mesh.render(Default::default(), false, (800, 450))?;
            let pixels = frame
                .pixels()
                .filter(|p| p[0].max(p[1]).max(p[2]) > 55)
                .count();
            eprintln!("{sku} · {expected} · {pixels} visible pixels");
            ensure!(pixels > 1000, "Missing preview");
        }
        assert!(
            package
                .models
                .iter()
                .filter(|m| m.name.contains("MLAG"))
                .all(|m| m.path.is_none())
        );
        Ok(())
    }
}
