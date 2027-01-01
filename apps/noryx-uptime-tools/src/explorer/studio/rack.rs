//! Rack coordinate system in metres. Rigid transforms only, no resizing of source geometry.
use super::*;
use crate::explorer::{Model, references::Preview};
use anyhow::Context;
// The labels in Uptime's rendered cabinets are 44.5 mm apart. Their first
// centre differs between the wall, half-height and full-height housings.
pub(super) const UNIT: f32 = 0.0445;

// Same mounting datum, perspective and frame as the CPU and GPU renderers.
// Cache bounds when assembling a cabinet, never walk the mesh on pointer motion.
#[derive(Clone, Copy)]
pub(crate) struct RackGeometry(pub(super) Bounds);
impl Mesh {
    pub(crate) fn template() -> Self {
        Self {
            parts: Vec::new(),
            markers: Vec::new(),
            scene: OnceLock::new(),
        }
    }

    pub(crate) fn rack_geometry(&self) -> Result<RackGeometry> {
        Ok(RackGeometry(Bounds::new(self)?))
    }
}
impl RackGeometry {
    #[cfg(test)]
    pub(crate) fn fixture() -> Self {
        Self(Bounds {
            center: Vec3::new(0., 20.5 * UNIT, -0.5),
            span: 2.,
            half: Vec3::new(0.15, 0.5, 0.25),
        })
    }
    #[cfg(test)]
    pub(crate) fn cabinet_fixture(size: u8) -> Self {
        let wall = size <= 12;
        let half = Vec3::new(
            if wall { 0.3 } else { 0.4 },
            (f32::from(size) * UNIT + 0.12) * 0.5,
            if wall { 0.225 } else { 0.5 },
        );
        let span = 2. * half.max_element();
        Self(Bounds {
            center: Vec3::new(
                0.,
                (f32::from(size) - 1.) * UNIT * 0.5,
                if wall {
                    -half.z
                } else {
                    rail_depth(size) + rear_depth(size) + half.z
                },
            ),
            span,
            half: half / span,
        })
    }
    pub(crate) fn project(self, camera: Camera, viewport: (u32, u32), size: u8) -> Vec<[Vec2; 4]> {
        let frame = Projection::new(self.0, camera, viewport);
        let front = rail_depth(size);
        let rear = rear_depth(size);
        let margin = 0.12 * self.0.span;
        if frame.eye.z > front + margin {
            frame.rows(size, [-HALF_RAIL, front], [HALF_RAIL, front])
        } else if frame.eye.z < rear - margin {
            frame.rows(size, [HALF_RAIL, rear], [-HALF_RAIL, rear])
        } else {
            Vec::new()
        }
    }

    pub(crate) fn stack_edge(
        self,
        camera: Camera,
        viewport: (u32, u32),
        index: u8,
    ) -> Option<[Vec2; 4]> {
        let frame = Projection::new(self.0, camera, viewport);
        let half = self.0.half * self.0.span;
        let front = self.0.center.z + half.z;
        let back = self.0.center.z - half.z;
        let y = (f32::from(index) - 0.5) * UNIT;
        let edge = [
            (-HALF_RAIL, front),
            (HALF_RAIL, front),
            (HALF_RAIL, back),
            (-HALF_RAIL, back),
        ]
        .map(|(x, z)| frame.project_point(Vec3::new(x, y, z)));
        edge.iter().all(|p| p.is_finite()).then_some(edge)
    }

    // Always use the mounting opening, even behind a visible side panel.
    // The rear is ordered from the perspective of someone facing the back.
    pub(crate) fn annotations(
        self,
        camera: Camera,
        viewport: (u32, u32),
        size: u8,
    ) -> [Vec<[Vec2; 4]>; 2] {
        let frame = Projection::new(self.0, camera, viewport);
        let front = rail_depth(size);
        let back = rear_depth(size);
        [
            frame.rows(size, [-HALF_RAIL, front], [HALF_RAIL, front]),
            frame.rows(size, [HALF_RAIL, back], [-HALF_RAIL, back]),
        ]
    }
}

const HALF_RAIL: f32 = 0.2413;

// The shallow wall models have a rear mounting bracket, not a second
// numbered upright. The standing models have a 740 mm rail separation.
fn rear_depth(size: u8) -> f32 {
    if size <= 12 { -0.414 } else { -0.790 }
}

fn rail_depth(size: u8) -> f32 {
    if size <= 12 { -0.09 } else { -0.05 }
}

struct Projection {
    bounds: Bounds,
    rotation: Mat3,
    scale: Vec2,
    offset: Vec2,
    eye: Vec3,
}

impl Projection {
    fn new(bounds: Bounds, camera: Camera, viewport: (u32, u32)) -> Self {
        let rotation = Camera::rotation(camera.yaw, camera.pitch);
        let (scale, offset) = bounds.framing(camera, dimensions(viewport, false).0);
        let eye = bounds.center + rotation.transpose() * Vec3::Z * (3.5 * bounds.span);
        Self {
            bounds,
            rotation,
            scale,
            offset,
            eye,
        }
    }
    fn project_point(&self, point: Vec3) -> Vec2 {
        let v = self.rotation * ((point - self.bounds.center) / self.bounds.span);
        Vec2::splat(0.5)
            + (self.offset + v.truncate() * self.scale / (3.5 - v.z)) * Vec2::new(1., -1.)
    }

    fn rows(&self, size: u8, left: [f32; 2], right: [f32; 2]) -> Vec<[Vec2; 4]> {
        let project = |[x, z]: [f32; 2], y: f32| self.project_point(Vec3::new(x, y, z));
        (0..size)
            .map(|row| {
                let bottom = (f32::from(row) - 0.5) * UNIT;
                let top = (f32::from(row) + 0.5) * UNIT;
                [
                    project(left, top),
                    project(right, top),
                    project(right, bottom),
                    project(left, bottom),
                ]
            })
            .collect()
    }
}

fn rail_labels(frame: &Mesh, size: u8) -> Result<Vec<f32>> {
    let front = rail_depth(size);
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
            mesh.turn_about_y(2. * Bounds::new(&mesh)?.center.z);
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
        self.render_side(u, width, false, false)
    }
    // The catalog loads original meshes, while installed servers already
    // face their connectors towards the rails. Inspect the actual mesh.
    pub(crate) fn property_front(&self, u: u8, server: bool) -> Result<RgbaImage> {
        self.side_at(u, 768, server && !connectors_behind(self)?)
    }
    pub(crate) fn side_at(&self, u: u8, width: u32, back: bool) -> Result<RgbaImage> {
        self.render_side(u, width, back, true)
    }
    fn render_side(&self, u: u8, width: u32, back: bool, transparent: bool) -> Result<RgbaImage> {
        let height = (width as f32 * f32::from(u) * UNIT / 0.4826 * 1.09).ceil() as u32;
        let camera = Camera {
            transparent,
            yaw: if back { std::f32::consts::PI } else { 0. },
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
    fn turn_about_y(&mut self, twice_center_z: f32) {
        let turn = |p: &mut [f32; 3]| {
            p[0] = -p[0];
            p[2] = twice_center_z - p[2];
        };
        for vertex in self.parts.iter_mut().flat_map(|p| &mut p.vertices) {
            turn(&mut vertex.p);
            vertex.n[0] = -vertex.n[0];
            vertex.n[2] = -vertex.n[2];
        }
        for marker in &mut self.markers {
            turn(&mut marker.p);
        }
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
        // Standing cabinets run cables along the native rear uprights. Rotate the
        // housing around the midpoint of the rails to keep the mounting plane fixed.
        // The wall models use their original shallow bracket datum.
        let axis = if u <= 12 {
            -0.45
        } else {
            rail_depth(u) + rear_depth(u)
        };
        frame.turn_about_y(axis);
        // Move the entire cabinet rigidly so the U1 label is at y=0.
        let first = rail_labels(&frame, u)?[0];
        for v in frame.parts.iter_mut().flat_map(|p| &mut p.vertices) {
            v.p[1] -= first;
        }
        Ok(frame)
    }
    // The side sheets are baked into the same surface as the rails. Omit
    // triangles entirely within the outer skin only, before mounting devices.
    pub(crate) fn open_sides(&mut self, size: u8) -> Result<()> {
        let edge = if size <= 12 { 0.296 } else { 0.393 };
        let mut removed = [0.; 2];
        for part in &mut self.parts {
            let mut kept = Vec::with_capacity(part.ids.len());
            for tri in part.ids.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from_array(part.vertices[tri[i]].p));
                let sign = a.x.signum();
                if [a, b, c].iter().all(|p| p.x * sign >= edge) {
                    removed[usize::from(sign > 0.)] += (b - a).cross(c - a).x.abs() * 0.5;
                } else {
                    kept.extend_from_slice(tri);
                }
            }
            part.ids = kept;
        }
        self.parts.retain(|p| !p.ids.is_empty());
        ensure!(
            removed.iter().all(|area| *area > size as f32 * 0.022),
            "Unrecognized side panels"
        );
        Ok(())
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
                v.p[2] += rail_depth(size);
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
fn rack_template_stack() -> Result<()> {
    let path = std::env::var("NORYX_TEST_GAME")?;
    let game = Path::new(&path);
    let mut scene = Mesh::template();
    let tray = Preview::Render("mpo_tray_1u6");
    scene.mount(
        Mesh::vanilla_quality(game, tray, true)?,
        vec![44, 47],
        48,
        1,
    )?;
    let bounds = scene.rack_geometry()?.0;
    assert!((bounds.center.y - 45.5 * UNIT).abs() < 0.01);
    assert!((bounds.half.y * bounds.span * 2. - 4. * UNIT).abs() < 0.012);
    let image = scene.render(Camera::default(), false, (720, 480))?;
    assert!(image.pixels().any(|p| p[0] > 80));
    Ok(())
}

#[cfg(test)]
#[test]
#[ignore = "Installed Uptime, synthetic in-memory previews only"]
fn rack_side_panels() -> Result<()> {
    let game = std::env::var("NORYX_TEST_GAME")?;
    for u in [4, 12, 24, 42, 48] {
        let mut mesh = Mesh::rack(Path::new(&game), u, true)?;
        let before: usize = mesh.parts.iter().map(|p| p.ids.len()).sum();
        if u >= 24 {
            // The repeating cable fingers add dense geometry outside both uprights.
            // Compare equivalent strips at each rail, excluding the side sheets.
            let channel_points = |rail: f32| {
                mesh.parts
                    .iter()
                    .flat_map(|p| &p.vertices)
                    .filter(|v| {
                        (0.285..0.392).contains(&v.p[0].abs()) && (v.p[2] - rail).abs() < 0.20
                    })
                    .count()
            };
            let front = channel_points(rail_depth(u));
            let back = channel_points(rear_depth(u));
            eprintln!("{u}U cable channel geometry: {front} connector side, {back} opposite");
            assert!(front > back, "Cable channels are on the wrong side of {u}U");
        }
        let rear = rear_depth(u);
        let rail_points = mesh
            .parts
            .iter()
            .flat_map(|p| &p.vertices)
            .filter(|v| (v.p[0].abs() - 0.24).abs() < 0.055 && (v.p[2] - rear).abs() < 0.001)
            .count();
        assert!(rail_points > 100, "unrecognized rear datum for {u}U");
        let rails = rail_labels(&mesh, u)?;
        mesh.open_sides(u)?;
        let after: usize = mesh.parts.iter().map(|p| p.ids.len()).sum();
        assert!(after < before && after > 0);
        assert_eq!(rail_labels(&mesh, u)?, rails);
        let frame = mesh.rack_geometry()?;
        for degrees in [30., 45., 130., -30., -45., -130.] {
            let camera = Camera {
                yaw: f32::to_radians(degrees),
                ..Camera::default()
            };
            let [front, back] = frame.annotations(camera, (1280, 920), u);
            assert_eq!(front.len(), usize::from(u));
            assert_eq!(front.len(), back.len());
            if degrees.abs() <= 45. {
                assert_eq!(frame.project(camera, (1280, 920), u), front);
            }
        }
        eprintln!(
            "{u}U: {} side triangles hidden, {} retained",
            (before - after) / 3,
            after / 3
        );
    }
    Ok(())
}

#[cfg(all(test, any(windows, target_os = "linux")))]
impl Mesh {
    // Match surfaces to 0.01 mm, ignoring material boundaries and draw order.
    pub(crate) fn geometry_signature(&self) -> Vec<[[i32; 3]; 3]> {
        let mut triangles = Vec::new();
        for part in &self.parts {
            for tri in part.ids.chunks_exact(3) {
                let mut points = [0, 1, 2].map(|i| {
                    part.vertices[tri[i]]
                        .p
                        .map(|v| (v * 100000.).round() as i32)
                });
                points.sort_unstable();
                triangles.push(points);
            }
        }
        triangles.sort_unstable();
        triangles
    }
}

#[cfg(test)]
#[test]
#[ignore = "Installed rack assembly"]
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
        if u == 24 || u == 42 {
            let switch = p
                .models
                .iter()
                .find(|m| m.category == "Switch" && m.units == Some(1) && m.preview().is_some())
                .context("No switch")?;
            rack.mount(
                Mesh::hardware(switch, Some(Path::new(&game)), true, 0)?,
                vec![u - 2],
                u,
                1,
            )?;

            if let Ok(dir) = std::env::var("NORYX_TEST_RACK_RENDER") {
                for (face, yaw) in [("front", -0.34), ("rear", 2.80)] {
                    let path = Path::new(&dir).join(format!("{u}-{face}.png"));
                    ensure!(!path.exists(), "Existing rack inspection image");
                    rack.render(
                        Camera {
                            yaw,
                            pitch: 0.11,
                            ..Default::default()
                        },
                        false,
                        (520, 740),
                    )?
                    .save(path)?;
                }
            }
        }
        let image = rack.render(Camera::default(), false, (500, 800))?;
        assert!(image.pixels().any(|v| v[0] > 80));
        eprintln!("GPU {}", rack.accelerated());
    }
    Ok(())
}
