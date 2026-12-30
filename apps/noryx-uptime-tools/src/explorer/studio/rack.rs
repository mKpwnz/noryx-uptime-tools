//! Rack coordinate system in metres. Rigid transforms only, no resizing of source geometry.
use super::*;
use crate::explorer::{Model, references::Preview};
use anyhow::Context;
// The labels in Uptime's rendered cabinets are 44.5 mm apart. Their first
// centre differs between the wall, half-height and full-height housings.
pub(super) const UNIT: f32 = 0.0445;

fn rail_labels(frame: &Mesh, size: u8) -> Result<Vec<f32>> {
    let front = if size <= 12 { -0.09 } else { -0.05 };
    let mut candidates = frame.parts.iter().filter_map(|part| {
        // A numbered U has one quad on each front rail. Require the complete
        // repeated pattern so a nearby flange cannot become a mounting datum.
        let mut y = part
            .vertices
            .iter()
            .filter(|v| (v.p[0].abs() - 0.24).abs() < 0.056 && (v.p[2] - front).abs() < 0.015)
            .map(|v| v.p[1])
            .take(usize::from(size) * 8 + 1)
            .collect::<Vec<_>>();
        if y.len() != usize::from(size) * 8 {
            return None;
        }
        y.sort_by(f32::total_cmp);
        let centers = y
            .chunks_exact(8)
            .map(|row| (row[0] + row[7]) * 0.5)
            .collect::<Vec<_>>();
        centers
            .iter()
            .enumerate()
            .all(|(i, &center)| (center - centers[0] - i as f32 * UNIT).abs() < 0.0001)
            .then_some(centers)
    });
    let centers = candidates
        .next()
        .context("Cannot locate rack unit labels")?;
    ensure!(candidates.next().is_none(), "Ambiguous rack unit labels");
    Ok(centers)
}

#[cfg(test)]
#[test]
#[ignore = "Installed open models, in-memory only"]
fn mpo_renders_with_blanks_and_cassettes() -> Result<()> {
    let game = std::env::var("NORYX_TEST_GAME")?;
    let game = Path::new(&game);
    let tray = Preview::Render("mpo_tray_1u6");
    let empty = Mesh::vanilla_quality(game, tray, true)?.front(1, true)?;
    let mut m = Mesh::vanilla_mesh(game, tray, true)?;
    m.populate_panel(game, tray, true, 0b10001)?;
    let mixed = m.front(1, true)?;
    let mut full = Mesh::vanilla_mesh(game, tray, true)?;
    full.populate_panel(game, tray, true, 31)?;
    let full = full.front(1, true)?;
    let changes =
        |a: &RgbaImage, b: &RgbaImage| a.pixels().zip(b.pixels()).filter(|(l, r)| l != r).count();
    assert!(changes(&empty, &mixed) > 100);
    assert!(changes(&mixed, &full) > 100);
    let plate = Mesh::vanilla_quality(game, Preview::Render("mpo_plate_tray_1u6"), true)?;
    let mut rack = Mesh::rack(game, 42, true)?;
    rack.mount(plate, vec![41], 42, 1)?;
    rack.mount(m, vec![40], 42, 1)?;
    let image = rack.render(Camera::default(), false, (900, 900))?;
    assert!(image.pixels().any(|v| v[0] > 80));
    Ok(())
}

fn connectors_behind(mesh: &Mesh) -> Result<bool> {
    let center = Bounds::new(mesh)?.center.z;
    let mut psus = mesh
        .markers
        .iter()
        .filter(|m| m.psu)
        .map(|m| m.p[2] - center)
        .collect::<Vec<_>>();
    if !psus.is_empty() {
        psus.sort_by(f32::total_cmp);
        return Ok(psus[psus.len() / 2] < 0.);
    }
    // Vanilla hosts and SIEM use a drive-side origin unless reversed.
    Ok(!rear_has_mounts(mesh)?)
}

fn rear_has_mounts(mesh: &Mesh) -> Result<bool> {
    let bounds = Bounds::new(mesh)?;
    // Rack ears extend beyond the chassis. Look near both ends, requiring
    // a matching pair on opposite sides before reversing the native pose.
    let mut ends = [0u8; 2];
    for v in mesh.parts.iter().flat_map(|p| &p.vertices) {
        let [x, _, z] = v.p;
        let depth = z - bounds.center.z;
        if x.abs() > 0.230 && depth.abs() > (bounds.half.z * bounds.span - 0.045).max(0.0) {
            ends[usize::from(depth > 0.)] |= if x > 0. { 1 } else { 2 };
        }
    }
    Ok(ends[0] == 3 && ends[1] != 3)
}
impl Mesh {
    pub fn hardware(model: &Model, game: Option<&Path>, hq: bool, mask: u8) -> Result<Self> {
        let mut mesh = if let Some(path) = &model.path {
            Self::load(path)?
        } else {
            let game = game.context("No game folder")?;
            let key = model.preview().context("No exact model")?;
            let mut mesh = Self::vanilla_mesh(game, key, hq)?;
            mesh.populate_panel(game, key, hq, mask)?;
            mesh
        };
        // Rack Studio shows the connection side. PIPS power buttons and PSU
        // sockets can be on opposite ends. Prefer the actual socket markers.
        let server = model.category == "Server";
        let siem = model.category == "Appliance"
            && (model.name.to_ascii_lowercase().contains("siem")
                || model.id.to_ascii_lowercase().contains("siem"));
        if (server || siem) && connectors_behind(&mesh)? {
            let axis = 2. * Bounds::new(&mesh)?.center.z;
            let turn = |p: &mut [f32; 3]| {
                p[0] = -p[0];
                p[2] = axis - p[2];
            };
            for vertex in mesh.parts.iter_mut().flat_map(|p| &mut p.vertices) {
                turn(&mut vertex.p);
                vertex.n[0] = -vertex.n[0];
                vertex.n[2] = -vertex.n[2];
            }
            for marker in &mut mesh.markers {
                turn(&mut marker.p);
            }
        }
        Ok(mesh)
    }
    /// T6 has a fixed left bank and five 16-fibre cassettes. P6 has six
    /// pass-through plates. Both use a 73 mm pitch and the same front datum.
    pub(super) fn populate_panel(
        &mut self,
        game: &Path,
        key: Preview<'_>,
        hq: bool,
        mask: u8,
    ) -> Result<()> {
        let start = match key {
            Preview::Render("mpo_tray_1u6") => 1,
            Preview::Render("mpo_plate_tray_1u6") => 0,
            _ => return Ok(()),
        };
        ensure!(
            mask <= 31 && (start == 1 || mask == 0),
            "Invalid cassette selection"
        );
        let mut modules = std::collections::BTreeMap::new();
        for slot in start..6 {
            let name = if start == 0 {
                "mpo_adapter_plate"
            } else if mask & (1 << (slot - 1)) != 0 {
                "mpo_cassette_16f"
            } else {
                "mpo_slot_blank"
            };
            let parts = match modules.entry(name) {
                std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::btree_map::Entry::Vacant(e) => {
                    e.insert(Self::vanilla_mesh(game, Preview::Render(name), hq)?.parts)
                }
            };
            self.check_capacity(parts)?;
            let offset = (slot as f32 - 2.5) * 0.073;
            for part in parts.iter() {
                let mut copy = part.clone();
                for v in &mut copy.vertices {
                    v.p[0] += offset;
                }
                self.parts.push(copy);
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn front(&self, u: u8, hq: bool) -> Result<RgbaImage> {
        self.front_at(u, if hq { 896 } else { 560 })
    }
    pub fn plan_front(&self, u: u8) -> Result<RgbaImage> {
        self.front_at(u, 1600)
    }
    pub(crate) fn front_at(&self, u: u8, width: u32) -> Result<RgbaImage> {
        let height = (width as f32 * f32::from(u) * UNIT / 0.4826 * 1.09).ceil() as u32;
        let camera = Camera {
            yaw: 0.,
            pitch: 0.,
            ..Default::default()
        };
        let frame = self.render(camera, false, (width, height))?;
        let (w, h) = frame.dimensions();
        Ok(
            image::imageops::crop_imm(&frame, w * 4 / 100, h * 7 / 100, w * 92 / 100, h * 86 / 100)
                .to_image(),
        )
    }
    pub fn rack(game: &Path, u: u8, hq: bool) -> Result<Self> {
        let key = match u {
            4 => "rack_garage_4u_wall",
            12 => "rack_wall_12u",
            24 => "rack_24u_half",
            42 => "rack_42u_full",
            48 => "rack_48u_full",
            _ => anyhow::bail!("Unknown rack"),
        };
        let mut frame = Self::vanilla_quality(game, Preview::Render(key), hq)?;
        // Both 450 mm wall cabinets have the front rails at the other end.
        if u <= 12 {
            for v in frame.parts.iter_mut().flat_map(|p| &mut p.vertices) {
                v.p[0] = -v.p[0];
                v.p[2] = -0.45 - v.p[2];
                v.n[0] = -v.n[0];
                v.n[2] = -v.n[2];
            }
        }
        // Move the entire cabinet rigidly so the U1 label is at y=0.
        let first = rail_labels(&frame, u)?[0];
        for v in frame.parts.iter_mut().flat_map(|p| &mut p.vertices) {
            v.p[1] -= first;
        }
        Ok(frame)
    }
    fn check_capacity(&self, extra: &[Part]) -> Result<()> {
        let parts = self.parts.iter().chain(extra);
        let mut pixels = 0usize;
        let mut images = std::collections::BTreeSet::new();
        let mut count = 0;
        let mut indices = 0;
        for p in parts {
            count += p.vertices.len();
            indices += p.ids.len();
            if let Some(map) = &p.texture
                && images.insert(Arc::as_ptr(map))
            {
                pixels += map.len();
            }
        }
        ensure!(
            count <= 3_000_000
                && indices <= 12_000_000
                && pixels <= 192 << 20
                && self.parts.len() + extra.len() <= 8192,
            "Scene too large for 3D preview"
        );
        Ok(())
    }
    pub fn mount(&mut self, mut mesh: Self, slots: Vec<u8>, size: u8, height: u8) -> Result<()> {
        ensure!(
            height > 0
                && height <= size
                && !slots.is_empty()
                && slots.iter().all(|u| *u <= size - height),
            "Unknown mounting position"
        );
        self.check_capacity(&mesh.parts)?;
        // The middle of a multi-U face sits halfway between the lowest and
        // highest label. Slot offsets are applied by the CPU and GPU renderers.
        let lift = f32::from(height - 1) * UNIT * 0.5 - Bounds::new(&mesh)?.center.y;
        for part in &mut mesh.parts {
            part.slots.clone_from(&slots);
            for v in &mut part.vertices {
                v.p[1] += lift;
                v.p[2] -= if size >= 24 { 0.05 } else { 0.09 };
            }
        }
        self.parts.extend(mesh.parts);
        Ok(())
    }
}

#[cfg(test)]
#[test]
#[ignore = "Installed catalogue and local mod folder, in-memory only"]
fn rack_fronts() -> Result<()> {
    let game = std::env::var("NORYX_TEST_GAME")?;
    let root = std::env::var("NORYX_TEST_ROOT")?;
    let mut packages =
        crate::explorer::Catalog::scan(&[std::env::var("NORYX_PREVIEW_PACKS")?.into()]).packages;
    packages.push(crate::explorer::products::read(
        Path::new(&game),
        Path::new(&root),
    )?);
    let mut counts = std::collections::BTreeMap::new();
    let mut scene = Mesh::rack(Path::new(&game), 42, true)?;
    let mut mounted = std::collections::BTreeSet::new();
    let mut slot = 0;
    for p in packages {
        for m in &p.models {
            if !matches!(
                m.category,
                "Server"
                    | "Switch"
                    | "Appliance"
                    | "Gateway"
                    | "Patch panel"
                    | "Cable manager"
                    | "Blanking panel"
                    | "EDD"
            ) {
                continue;
            }
            let count = counts
                .entry((p.vanilla, m.category))
                .or_insert((0usize, 0usize));
            count.1 += 1;
            let Some(u) = m.units.filter(|u| (1..=48).contains(u)) else {
                eprintln!("Missing size {}", m.id);
                continue;
            };
            if m.preview().is_none() && m.path.is_none() {
                eprintln!("No model {} {:?}", m.id, m.specs);
                continue;
            }
            let mesh =
                Mesh::hardware(m, Some(Path::new(&game)), true, 0).with_context(|| m.id.clone())?;
            let bounds = Bounds::new(&mesh)?;
            if (bounds.center.y - f32::from(u) * UNIT / 2.).abs() > 0.01
                || (bounds.center.z + bounds.half.z * bounds.span).abs() > 0.12
            {
                eprintln!(
                    "Check {} · {:?} {:?}",
                    m.id,
                    bounds.center,
                    bounds.half * bounds.span * 2.
                );
            }
            if m.category == "Server" && mesh.markers.iter().any(|m| m.psu) {
                assert!(
                    !connectors_behind(&mesh)?,
                    "Rear-facing power sockets on {}",
                    m.name
                );
            }
            let front = mesh.front(u, true)?;
            assert!(
                front.pixels().any(|v| v[0].max(v[1]).max(v[2]) > 55),
                "{}",
                m.id
            );
            if mounted.insert((p.vanilla, m.category)) && slot + u <= 42 {
                scene.mount(mesh, vec![slot], 42, u)?;
                slot += u;
            }
            count.0 += 1;
        }
    }
    eprintln!("{counts:?}");
    let frame = scene.render(Camera::default(), false, (1200, 900))?;
    assert!(frame.pixels().any(|v| v[0] > 80));
    eprintln!("Mixed rack {slot}U GPU {}", scene.accelerated());
    assert!(counts[&(true, "Server")].0 > 0);
    assert!(
        counts.get(&(false, "Server")).is_some_and(|c| c.0 > 0),
        "Expected installed server mods"
    );
    assert!(counts[&(true, "EDD")].0 > 0);
    Ok(())
}

#[cfg(test)]
#[test]
#[ignore = "Installed Uptime, synthetic in-memory previews only"]
fn rack_assembly() -> Result<()> {
    let game = std::env::var("NORYX_TEST_GAME")?;
    let root = std::env::var("NORYX_TEST_ROOT")?;
    let p = crate::explorer::products::read(Path::new(&game), Path::new(&root))?;
    let host = p
        .models
        .iter()
        .find(|m| m.category == "Server" && m.units == Some(1) && m.preview().is_some())
        .context("No server")?;
    for u in [4, 12, 24, 42] {
        // Public 0.2.1 lacks the communications cabinet. Never substitute a
        // different rack on that installation. Later versions must render it.
        if u == 12 && p.pack.manifest.version == "0.2.1" {
            for hq in [false, true] {
                let reason = Mesh::rack(Path::new(&game), u, hq)
                    .err()
                    .context("Unexpected 12U model on public 0.2.1")?;
                ensure!(reason.to_string() == "No matching import", "{reason:#}");
            }
            eprintln!("12U: verified unavailable on public 0.2.1 (both quality levels)");
            continue;
        }
        let mut rack = Mesh::rack(Path::new(&game), u, true)?;
        let front = if u <= 12 { -0.09 } else { -0.05 };
        let rail = rack
            .parts
            .iter()
            .flat_map(|p| &p.vertices)
            .filter(|v| (v.p[0].abs() - 0.232).abs() < 0.012 && (v.p[2] - front).abs() < 0.001)
            .count();
        let standard = Mesh::rack(Path::new(&game), u, false)?;
        let labels = rail_labels(&rack, u)?;
        assert_eq!(rail_labels(&standard, u)?, labels);
        for (index, y) in labels.iter().enumerate() {
            assert!(
                (*y - index as f32 * UNIT).abs() < 0.0001,
                "{u}U label {}",
                index + 1
            );
        }
        assert!(rail > 100, "Missing front rail on {u}U");
        let parts = rack.parts.len();
        let m = Mesh::hardware(host, Some(Path::new(&game)), true, 0)?;
        let frame = m.front(1, true)?;
        assert!(frame.pixels().any(|v| v[0] > 80));
        let expected = parts + m.parts.len();
        rack.mount(m, vec![0, u - 1], u, 1)?;
        assert_eq!(rack.parts.len(), expected);
        assert!(rack.parts[parts..].iter().all(|p| p.slots == [0, u - 1]));
        let middle = |parts: &[Part]| {
            let (lo, hi) = parts
                .iter()
                .flat_map(|p| &p.vertices)
                .map(|v| v.p[1])
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), y| {
                    (lo.min(y), hi.max(y))
                });
            (lo + hi) * 0.5
        };
        let single = middle(&rack.parts[parts..]);
        for (index, label) in labels.iter().enumerate() {
            assert!((single + index as f32 * UNIT - label).abs() < 0.0001);
        }
        let four = p
            .models
            .iter()
            .find(|m| m.category == "Server" && m.units == Some(4) && m.preview().is_some())
            .context("No 4U test server")?;
        let mut larger = Mesh::rack(Path::new(&game), u, true)?;
        let base = larger.parts.len();
        let server = Mesh::hardware(four, Some(Path::new(&game)), true, 0)?;
        larger.mount(server, vec![u - 4], u, 4)?;
        let index = usize::from(u - 4);
        let four_center = middle(&larger.parts[base..]) + index as f32 * UNIT;
        assert!((four_center - (labels[index] + labels[index + 3]) * 0.5).abs() < 0.0001);
        eprintln!(
            "{u}U: checked all {} label centres and upper 4U span",
            labels.len()
        );
        let image = rack.render(Camera::default(), false, (500, 800))?;
        assert!(image.pixels().any(|v| v[0] > 80));
        eprintln!("GPU {}", rack.accelerated());
    }
    Ok(())
}
