//! Read-only catalogue. Errors are local to a package, never relax the editor's strict scan.
use crate::{
    avatars,
    packs::{Manifest, Pack},
    plan,
    save::{bounded_read, regular_path},
};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::path::{Path, PathBuf};
pub mod products;
pub mod references;
pub mod studio;
#[cfg(test)]
mod tests;
#[test]
#[ignore = "Requires a read-only local hardware catalogue"]
fn preview_packs() -> Result<()> {
    let catalog = Catalog::scan(&[PathBuf::from(std::env::var("NORYX_PREVIEW_PACKS")?)]);
    let mut count = 0;
    for p in catalog
        .packages
        .iter()
        .filter(|p| p.pack.manifest.id.starts_with("com.noryx.hardware."))
    {
        for m in &p.models {
            let path = m.path.as_ref().context("Missing model")?;
            let started = std::time::Instant::now();
            let mesh = studio::Mesh::load(path).with_context(|| m.id.clone())?;
            if ["nx-aero-1", "nx-core-48-mlag", "nx-sw-1g"].contains(&m.id.as_str()) {
                let loaded = started.elapsed();
                let t = std::time::Instant::now();
                let _ = mesh.render(studio::Camera::default(), true, (1592, 560))?;
                let drag = t.elapsed();
                let t = std::time::Instant::now();
                let mut pixels = mesh.render(studio::Camera::default(), false, (1592, 560))?;
                let still = t.elapsed();
                let t = std::time::Instant::now();
                for p in pixels.pixels_mut() {
                    p.0.swap(0, 2);
                }
                let _ =
                    std::hint::black_box(gpui::RenderImage::new(vec![image::Frame::new(pixels)]));
                eprintln!(
                    "{} load {loaded:?} drag {drag:?} still {still:?} GPUI frame {:?}",
                    m.id,
                    t.elapsed()
                );
                for (name, camera) in [
                    ("studio", studio::Camera::default()),
                    (
                        "rear",
                        studio::Camera {
                            yaw: std::f32::consts::PI,
                            pitch: 0.018,
                            markers: true,
                            ..Default::default()
                        },
                    ),
                ] {
                    mesh.render(camera, false, (1592, 560))?
                        .save(format!("../../target/{}-{name}.png", m.id))?;
                }
            } else {
                mesh.render(studio::Camera::default(), true, (1592, 560))?;
            }
            count += 1;
        }
    }
    eprintln!("Previewed {count} local models");
    assert!(count > 0);
    Ok(())
}

#[test]
#[ignore = "Requires the local OpenCase HQ hardware catalogue"]
fn preview_product() -> Result<()> {
    let catalog = Catalog::scan(&[PathBuf::from(std::env::var("NORYX_PREVIEW_PACKS")?)]);
    let model = catalog
        .packages
        .iter()
        .filter(|p| p.pack.manifest.id == "com.noryx.opencase.hq")
        .flat_map(|p| &p.models)
        .find(|m| m.id == "nx-oc-swift-1d")
        .context("OpenCase model unavailable")?;
    let mesh = studio::Mesh::load(model.path.as_ref().context("No GLB")?)?;
    for (name, cam, size) in [
        ("studio", studio::Camera::default(), (1592, 662)),
        (
            "rear",
            studio::Camera {
                yaw: std::f32::consts::PI,
                pitch: 0.21,
                markers: true,
                ..Default::default()
            },
            (1592, 662),
        ),
        ("narrow", studio::Camera::default(), (780, 450)),
    ] {
        let start = std::time::Instant::now();
        let pixels = mesh.render(cam, false, size)?;
        assert!(mesh.accelerated(), "GPU renderer unavailable");
        assert_eq!(pixels.dimensions(), size);
        if name == "studio" {
            let mut camera = cam;
            let tick = std::time::Instant::now();
            for _ in 0..40 {
                camera.orbit(4., 2.);
                let frame = mesh.render(camera, true, size)?;
                assert_eq!(frame.dimensions(), size);
                std::hint::black_box(gpui::RenderImage::new(vec![image::Frame::new(frame)]));
            }
            eprintln!(
                "Mean orbit frame including readback + GPUI image: {:?}",
                tick.elapsed() / 40
            );
        }
        eprintln!("{name} {:?}", start.elapsed());
        pixels.save(format!("../../target/product-{name}.png"))?;
    }
    Ok(())
}

#[derive(Default, Clone)]
pub struct Catalog {
    pub packages: Vec<Package>,
    pub warnings: Vec<String>,
}
#[derive(Clone)]
pub struct Package {
    pub vanilla: bool,
    pub pack: Pack,
    pub workshop: Option<u64>,
    pub models: Vec<Model>,
    pub warnings: Vec<String>,
}
#[derive(Clone, Debug)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub category: &'static str,
    pub units: Option<u8>,
    pub description: String,
    pub price_units: Option<i64>,
    pub specs: Vec<(&'static str, String)>,
    pub path: Option<PathBuf>,
    pub chassis: Option<studio::Chassis>,
    product_preview: Option<references::Preview<'static>>,
    search: String,
}
/// Quoted in the save's fixed point units. A pack price is never a single unit price.
pub(crate) fn unit_price(row: &Value) -> Option<i64> {
    let dollars = |v: &Value| {
        v.as_f64()
            .filter(|v| v.is_finite() && *v > 0. && *v <= 1e9)
            .map(|v| (v * crate::editor::UNITS as f64).round() as i64)
    };
    let count = if !row["pack_units"].is_null() {
        row["pack_units"].as_i64()?
    } else if !row["pack_size"].is_null() {
        row["pack_size"].as_i64()?
    } else {
        1
    };
    let total = if !row["capex_dollars"].is_null() {
        dollars(&row["capex_dollars"])?
    } else if !row["pack_capex"].is_null() {
        row["pack_capex"].as_i64()?
    } else {
        row["capex"].as_i64()?
    };
    if count <= 0 || total <= 0 || total % count != 0 {
        return None;
    }
    let unit = total / count;
    if !row["unit_capex_dollars"].is_null() && dollars(&row["unit_capex_dollars"])? != unit {
        return None;
    }
    Some(unit)
}

#[test]
fn rack_unit_prices() {
    use serde_json::json;
    let usd = crate::editor::UNITS;
    assert_eq!(
        unit_price(&json!({"pack_units":5,"capex_dollars":25.0,"unit_capex_dollars":5.0})),
        Some(5 * usd)
    );
    assert_eq!(
        unit_price(&json!({"pack_size":5,"pack_capex":120*usd})),
        Some(24 * usd)
    );
    for data in [
        json!({"pack_units":0,"capex_dollars":25}),
        json!({"pack_size":5,"pack_capex":11}),
        json!({"pack_units":5,"capex_dollars":25,"unit_capex_dollars":4}),
    ] {
        assert_eq!(unit_price(&data), None);
    }
}

impl Model {
    pub fn preview(&self) -> Option<references::Preview<'_>> {
        self.product_preview.or_else(|| {
            self.chassis
                .as_ref()?
                .reference
                .as_deref()
                .map(references::Preview::Render)
        })
    }
    pub fn disable_product_preview(&mut self) -> bool {
        self.product_preview.take().is_some()
    }
    pub fn has_viewer(&self) -> bool {
        self.path.is_some() || self.chassis.is_some() || self.product_preview.is_some()
    }
    fn parse(row: &Value, category: &'static str, root: &Path) -> Result<Self> {
        Self::from_row(row, category, Some(root))
    }
    pub(crate) fn from_row(
        row: &Value,
        category: &'static str,
        root: Option<&Path>,
    ) -> Result<Self> {
        let id = row["id"].as_str().context("Missing hardware ID")?;
        ensure!(
            !id.is_empty()
                && id.len() <= 96
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)),
            "Invalid hardware ID"
        );
        let category = if category == "Cable manager"
            && (row["blank"] == true
                || row["model"]
                    .as_str()
                    .is_some_and(|s| s.starts_with("BP_Blank")))
        {
            "Blanking panel"
        } else {
            category
        };
        let name: String = row["name"]
            .as_str()
            .unwrap_or(id)
            .chars()
            .take(100)
            .collect();
        let description: String = row["description"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(512)
            .collect();
        let mut specs = vec![];
        for (k, name, unit) in [
            ("rack_units", "Height", "U"),
            ("power_w", "Power", " W"),
            ("vcpu", "vCPU", ""),
            ("mem_mb", "Memory", " MiB"),
            ("ssd_gb", "Storage", " GB"),
            ("arch", "Architecture", ""),
            ("psu_count", "PSUs", ""),
            ("depth_mm", "Depth", " mm"),
            ("module_slots", "Module slots", ""),
            ("role", "Role", ""),
            ("class", "Layer", ""),
            ("mlag", "MLAG", ""),
            ("mtbf_hours", "MTBF", " h"),
        ] {
            let value = match &row[k] {
                Value::Number(v) => format!("{v}{unit}"),
                Value::Bool(v) => {
                    if *v {
                        "Yes".into()
                    } else {
                        "No".into()
                    }
                }
                Value::String(v) => v.chars().take(64).collect(),
                _ => continue,
            };
            specs.push((name, value));
        }
        if let Some(groups) = row["ports"]
            .as_array()
            .or_else(|| row["port_groups"].as_array())
        {
            let ports = groups
                .iter()
                .take(16)
                .filter_map(|g| {
                    let media = g["media"]
                        .as_str()?
                        .chars()
                        .take(24)
                        .collect::<String>()
                        .to_uppercase()
                        .replace("_PLUS", "+");
                    Some(format!(
                        "{} × {}G {media}",
                        g["count"].as_u64()?,
                        g["speed_gbps"].as_f64()?
                    ))
                })
                .collect::<Vec<_>>();
            if !ports.is_empty() {
                specs.push(("Ports", ports.join("  ·  ")));
            }
        }
        products::stats(row, &mut specs);
        let path = root.and_then(|root| {
            ["render", "proxy"]
                .into_iter()
                .map(|suffix| root.join("art/models").join(format!("{id}_{suffix}.glb")))
                .find(|path| path.is_file())
        });
        let search = format!("{id} {name} {category} {description} {specs:?}").to_lowercase();
        Ok(Self {
            id: id.to_owned(),
            price_units: unit_price(row),
            units: ["capacity_u", "rack_units", "u_size"]
                .into_iter()
                .find_map(|k| row[k].as_u64().and_then(|u| u8::try_from(u).ok()))
                .or_else(|| match (category, row["model"].as_str()?) {
                    ("Blanking panel", "BP_Blank_1U")
                    | ("Cable manager", "HCM_Finger_1U" | "HCM_Ring_1U" | "HBB_Brush_1U") => {
                        Some(1)
                    }
                    ("Blanking panel", "BP_Blank_2U") | ("Cable manager", "HCM_Hinged_2U") => {
                        Some(2)
                    }
                    ("Blanking panel", "BP_Blank_4U") => Some(4),
                    _ => None,
                }),
            name,
            category,
            description,
            specs,
            path,
            chassis: None,
            product_preview: None,
            search,
        })
    }
    pub fn matches(&self, query: &str) -> bool {
        query.split_whitespace().all(|s| self.search.contains(s))
    }
}
impl Package {
    fn source(path: PathBuf) -> Result<Self> {
        let manifest: Manifest =
            serde_json::from_slice(&bounded_read(&path.join("manifest.json"), 65536)?)?;
        ensure!(
            !manifest.id.is_empty() && manifest.id.len() <= 160 && manifest.version.len() <= 64,
            "Invalid package identity"
        );
        let pack = Pack {
            manifest,
            path,
            aliases: vec![],
            blocked: None,
        };
        let workshop = avatars::workshop_id(&pack);
        Ok(Self {
            vanilla: false,
            pack,
            workshop,
            models: vec![],
            warnings: vec![],
        })
    }
    pub(crate) fn read(path: PathBuf, remaining: &mut usize) -> Result<Self> {
        let mut package = Self::source(path)?;
        for (key, category) in [
            ("hosts", "Server"),
            ("switches", "Switch"),
            ("patch_panels", "Patch panel"),
            ("appliances", "Appliance"),
            ("gateway_skus", "Gateway"),
            ("cable_managers", "Cable manager"),
        ] {
            let file = package
                .pack
                .path
                .join("hardware")
                .join(format!("{key}.json"));
            if !file.exists() {
                continue;
            }
            if let Err(error) = package.hardware(&file, key, category, remaining) {
                package.warnings.push(format!("{key}.json · {error}"));
            }
        }
        package.models.sort_by_key(|m| m.category);
        Ok(package)
    }
    fn hardware(
        &mut self,
        file: &Path,
        key: &str,
        category: &'static str,
        remaining: &mut usize,
    ) -> Result<()> {
        let value: Value = serde_json::from_slice(&bounded_read(file, 8 * 1024 * 1024)?)?;
        let rows = value[key].as_array().context("Missing hardware list")?;
        let limit = rows.len().min(*remaining);
        *remaining -= limit;
        let before = self.models.len();
        self.models.extend(
            rows.iter()
                .take(limit)
                .filter_map(|row| Model::parse(row, category, &self.pack.path).ok()),
        );
        ensure!(
            self.models.len() - before == rows.len(),
            "Some models were skipped (invalid ID or catalogue limit)"
        );
        Ok(())
    }
}
impl Catalog {
    #[cfg(any(test, feature = "dev-build"))]
    pub fn scan(roots: &[PathBuf]) -> Self {
        Self::scan_inner(roots, false)
    }
    pub fn sources(roots: &[PathBuf]) -> Self {
        Self::scan_inner(roots, true)
    }
    fn scan_inner(roots: &[PathBuf], lazy: bool) -> Self {
        let mut result = Self::default();
        let mut remaining = 4096;
        let mut scanned = std::collections::BTreeSet::new();
        for root in roots.iter().take(16) {
            let Ok(entries) = regular_path(root).and_then(|_| Ok(std::fs::read_dir(root)?)) else {
                result
                    .warnings
                    .push(format!("Cannot open {}", root.display()));
                continue;
            };
            if let Ok(key) = std::fs::canonicalize(root)
                && !scanned.insert(key)
            {
                continue;
            }
            for (index, entry) in entries.take(1025).enumerate() {
                if index == 1024 {
                    result
                        .warnings
                        .push("Directory limit reached. Some packages are not displayed.".into());
                    break;
                }
                let Ok(entry) = entry else {
                    result
                        .warnings
                        .push("An installed directory could not be read.".into());
                    continue;
                };
                if result.packages.len() >= 1024 {
                    result.warnings.push("Showing up to 1,024 packages.".into());
                    break;
                }
                if !entry.file_type().is_ok_and(|t| t.is_dir())
                    || regular_path(&entry.path()).is_err()
                    || !entry.path().join("manifest.json").is_file()
                {
                    continue;
                }
                let entry_data = if lazy {
                    Package::source(entry.path())
                } else {
                    Package::read(entry.path(), &mut remaining)
                };
                match entry_data {
                    Ok(p) => result.packages.push(p),
                    Err(e) => result
                        .warnings
                        .push(format!("{} · {e}", entry.file_name().to_string_lossy())),
                }
            }
        }
        result.packages.sort_by_key(|p| {
            let priority = if p.models.iter().any(|m| m.path.is_some()) {
                0
            } else if !p.models.is_empty() {
                1
            } else {
                2
            };
            (priority, p.pack.manifest.id.clone(), p.pack.path.clone())
        });
        let mut versions = std::collections::BTreeMap::<String, Vec<_>>::new();
        for p in &result.packages {
            let m = &p.pack.manifest;
            versions
                .entry(m.id.clone())
                .or_default()
                .push(m.version.clone());
        }
        for p in &mut result.packages {
            let m = &p.pack.manifest;
            let copies = &versions[&m.id];
            if copies.len() > 1 {
                p.warnings.push(if copies.iter().any(|v| v != &m.version) {
                    "Conflicting installed versions".into()
                } else {
                    "Multiple installations · check the source path".into()
                });
            }
            for (id, range) in m.dependencies.iter().take(64) {
                let Some(found) = versions.get(id) else {
                    p.warnings
                        .push(format!("Missing dependency · {id} {range}"));
                    continue;
                };
                match plan::dependency_range(range) {
                    Ok(req)
                        if found
                            .iter()
                            .any(|v| semver::Version::parse(v).is_ok_and(|v| req.matches(&v))) => {}
                    Ok(_) => p
                        .warnings
                        .push(format!("Version mismatch · requires {id} {range}")),
                    Err(_) => p
                        .warnings
                        .push(format!("Unrecognized requirement · {id} {range}")),
                }
            }
        }
        result
    }
}
