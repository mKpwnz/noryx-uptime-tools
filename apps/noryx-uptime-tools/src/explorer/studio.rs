//! Offscreen hardware rendering with a bounded software fallback.
mod gpu;
mod hologram;
pub(crate) use hologram::Hologram;
mod rack;
pub(crate) use rack::RackGeometry;
mod schematic;
mod vanilla;
use glam::{Mat3, Vec2, Vec3};
pub use schematic::Chassis;
use std::sync::{Mutex, OnceLock};
mod glb;
use anyhow::{Result, ensure};
use image::{Rgba, RgbaImage};
use std::{path::Path, sync::Arc};

pub struct Mesh {
    parts: Vec<Part>,
    markers: Vec<Marker>,
    scene: OnceLock<Mutex<Option<gpu::Scene>>>,
}
struct Marker {
    p: [f32; 3],
    power: bool,
    psu: bool,
}
#[derive(Clone)]
struct Part {
    slots: Vec<u8>,
    vertices: Vec<Vertex>,
    ids: Vec<usize>,
    color: [f32; 3],
    material: [f32; 2],
    texture: Option<Arc<RgbaImage>>,
}
#[derive(Clone)]
struct Vertex {
    p: [f32; 3],
    n: [f32; 3],
    uv: [f32; 2],
    tint: [f32; 3],
}
#[derive(Clone, Copy, PartialEq)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub markers: bool,
    pub transparent: bool,
    pub offset: Vec3,
    pub pan: [f32; 2],
    pub framing: Option<[f32; 2]>,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: -0.31,
            pitch: 0.173,
            zoom: 1.,
            markers: false,
            transparent: false,
            offset: Vec3::ZERO,
            pan: [0.; 2],
            framing: None,
        }
    }
}
impl Camera {
    pub fn fit(&mut self) {
        self.offset = Vec3::ZERO;
        self.zoom = 1.;
        self.pan = [0.; 2];
        self.framing = None;
    }
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.framing.get_or_insert([self.yaw, self.pitch]);
        self.yaw = (self.yaw - dx * 0.006) % std::f32::consts::TAU;
        self.pitch = (self.pitch + dy * 0.006) % std::f32::consts::TAU;
    }

    fn rotation(yaw: f32, pitch: f32) -> Mat3 {
        Mat3::from_rotation_x(pitch) * Mat3::from_rotation_y(-yaw)
    }
}
#[derive(Clone, Copy)]
struct Bounds {
    center: Vec3,
    span: f32,
    half: Vec3,
}
impl Bounds {
    fn new(mesh: &Mesh) -> Result<Self> {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for part in &mesh.parts {
            // A standalone template may start high above U1 without a cabinet.
            let min_y = f32::from(*part.slots.iter().min().unwrap_or(&0)) * rack::UNIT;
            let max_y = f32::from(*part.slots.iter().max().unwrap_or(&0)) * rack::UNIT;
            for v in &part.vertices {
                let point = Vec3::from_array(v.p);
                lo = lo.min(point + Vec3::Y * min_y);
                hi = hi.max(point + Vec3::Y * max_y);
            }
        }
        let span = (hi - lo).max_element();
        ensure!(
            span.is_finite() && span > 1e-6 && (hi + lo).is_finite(),
            "Invalid model bounds"
        );
        Ok(Self {
            center: (lo + hi) * 0.5,
            span,
            half: (hi - lo) * (0.5 / span),
        })
    }
    // Fit only on explicit camera changes. Orbiting never pumps the lens or shifts the pivot.
    fn framing(&self, camera: Camera, (w, h): (u32, u32)) -> (Vec2, Vec2) {
        let [yaw, pitch] = camera.framing.unwrap_or([camera.yaw, camera.pitch]);
        let rotation = Camera::rotation(yaw, pitch);
        let mut lo = Vec2::ONE;
        let mut hi = -Vec2::ONE;
        for i in 0..8 {
            let sign = |mask| if i & mask == 0 { -1. } else { 1. };
            let p = rotation * (self.half * Vec3::new(sign(1), sign(2), sign(4)));
            let q = p.truncate() / (3.5 - p.z);
            lo = lo.min(q);
            hi = hi.max(q);
        }
        let size = Vec2::new(w as f32, h as f32);
        let scale = (Vec2::new(0.91, 0.84) * size / (hi - lo).max(Vec2::splat(1e-5))).min_element();
        let pan = Vec2::from_array(camera.pan) * Vec2::new(1., -1.);
        (
            Vec2::splat(scale * camera.zoom) / size,
            pan - (hi + lo) * 0.5 * scale / size,
        )
    }
}
#[derive(Clone, Copy)]
struct Point {
    x: f32,
    y: f32,
    z: f32,
    u: f32,
    v: f32,
    light: f32,
    tint: [f32; 3],
}
struct Frame {
    pixels: RgbaImage,
    depths: Vec<f32>,
    budget: i64,
}
fn soft(x: f32) -> f32 {
    (-x * x).exp()
}
// Match physical pixels, keeping both the framebuffer and supersampling bounded.
fn dimensions((width, height): (u32, u32), quick: bool) -> ((u32, u32), (u32, u32)) {
    let (w, h) = (width.max(1) as f64, height.max(1) as f64);
    let size = |factor: f64| {
        (
            (w * factor).round().max(1.) as u32,
            (h * factor).round().max(1.) as u32,
        )
    };
    let pixels = 6_000_000.;
    let limit = (pixels / (w * h)).sqrt().min(4096. / w.max(h));
    (
        size(limit.min(1.)),
        size(limit.min(if quick { 1. } else { 2. })),
    )
}

fn sample_texture(t: &RgbaImage, u: f32, v: f32) -> [f32; 4] {
    let axis = |v: f32, n: u32| {
        let p = v * n as f32 - 0.5;
        let i = (p.floor() as i64).rem_euclid(n as i64) as u32;
        (i, (i + 1) % n, p - p.floor())
    };
    let (x, x1, a) = axis(u, t.width());
    let (y, y1, b) = axis(v, t.height());
    let top = (t.get_pixel(x, y), t.get_pixel(x1, y));
    let bottom = (t.get_pixel(x, y1), t.get_pixel(x1, y1));
    std::array::from_fn(|k| {
        let mix = |(l, r): (&Rgba<u8>, &Rgba<u8>)| l[k] as f32 * (1. - a) + r[k] as f32 * a;
        mix(top) * (1. - b) + mix(bottom) * b
    })
}
impl Frame {
    fn new(w: u32, h: u32, angle: f32) -> Self {
        let pixels = RgbaImage::from_fn(w, h, |i, j| {
            let x = i as f32 / w as f32;
            let y = j as f32 / h as f32;
            let rim = soft((x - 0.68) * 2.5) * soft((y - 0.34) * 2.8);
            let key = soft((x - 0.15) * 2.8) * soft((y - 0.26) * 2.);
            let floor = soft((y - 0.71) * 4.2);
            let shadow = 1.
                - 0.91
                    * soft((x - 0.5) * 3.6)
                    * soft((y - 0.64 - (x - 0.5) * angle * 0.65) * (11. - angle.abs() * 6.));
            let edge = ((0.5 - (x - 0.5).abs()) * 10.).clamp(0., 1.);
            let light = |base: f32, c: f32| (base + (c * shadow - base) * edge) as u8;
            let glow = 19. * rim + 8. * key + 22. * floor;
            Rgba([
                light(18., 18. + glow),
                light(18., 18. + glow),
                light(20., 20. + glow),
                255,
            ])
        });
        Self {
            pixels,
            depths: vec![0.; (w * h) as usize],
            budget: 125_000_000.max(i64::from(w * h) * 72),
        }
    }
    fn triangle(
        &mut self,
        [p, q, r]: [Point; 3],
        color: [f32; 3],
        metal: bool,
        tex: Option<&RgbaImage>,
    ) -> Result<()> {
        let (a, b, c, d) = (q.x - p.x, q.y - p.y, r.x - p.x, r.y - p.y);
        let det = a * d - b * c;
        if det.abs() < 0.001 {
            return Ok(());
        }
        let (w, h) = self.pixels.dimensions();
        let x0 = (p.x.min(q.x).min(r.x) as u32).min(w);
        let x1 = (p.x.max(q.x).max(r.x).ceil() as u32).min(w);
        let y0 = (p.y.min(q.y).min(r.y) as u32).min(h);
        let y1 = (p.y.max(q.y).max(r.y).ceil() as u32).min(h);
        self.budget -= i64::from((x1 - x0) * (y1 - y0));
        ensure!(self.budget >= 0, "Model exceeds preview complexity budget");
        for j in y0..y1 {
            for i in x0..x1 {
                let dx = i as f32 + 0.5 - p.x;
                let dy = j as f32 + 0.5 - p.y;
                let l = (dx * d - dy * c) / det;
                let m = (dy * a - dx * b) / det;
                if l < 0. || m < 0. || l + m > 1. {
                    continue;
                }
                let z = p.z + l * (q.z - p.z) + m * (r.z - p.z);
                let idx = (j * w + i) as usize;
                if z <= self.depths[idx] {
                    continue;
                }
                let light = (p.light + l * (q.light - p.light) + m * (r.light - p.light)) / z;
                let mut rgb: [f32; 3] = std::array::from_fn(|k| {
                    let tint =
                        (p.tint[k] + l * (q.tint[k] - p.tint[k]) + m * (r.tint[k] - p.tint[k])) / z;
                    (color[k] * tint * light).max(0.).powf(1. / 2.2) * 225.
                });
                if let Some(t) = tex {
                    let u = ((p.u + l * (q.u - p.u) + m * (r.u - p.u)) / z).rem_euclid(1.);
                    let v = ((p.v + l * (q.v - p.v) + m * (r.v - p.v)) / z).rem_euclid(1.);
                    let sample = sample_texture(t, u, v);
                    if sample[3] < 125. {
                        continue;
                    }
                    for k in 0..3 {
                        rgb[k] *= sample[k] / 255.;
                    }
                }
                let x = i as f32 / w as f32;
                let y = j as f32 / h as f32;
                let glow = (1. - (x - 0.725).abs() * 3.1).max(0.).powi(3);
                let mut shade = 0.64 + 0.47 * (1. - x) + 0.28 * glow;
                if metal {
                    let k = x + y * 0.28;
                    let sweep = soft((k - 0.38) * 5.);
                    let strip = soft((k - 0.855) * 19.);
                    shade *= 0.65 + 0.74 * sweep + 0.31 * strip + 0.09 * soft((k - 0.901) * 42.);
                    rgb[0] += 24. * sweep + 10. * strip;
                    rgb[1] += 27. * sweep + 26. * strip;
                    rgb[2] += 32. * sweep + 49. * strip;
                }
                let edge = soft((x - 0.15) * 8.);
                self.pixels.put_pixel(
                    i,
                    j,
                    Rgba([
                        ((rgb[0] + 3. * edge) * shade) as u8,
                        ((rgb[1] + 12. * edge) * shade * (1. + 0.085 * glow)) as u8,
                        ((rgb[2] + 18. * edge) * shade * (1. + 0.22 * glow)) as u8,
                        255,
                    ]),
                );
                self.depths[idx] = z;
            }
        }
        Ok(())
    }
    fn pin(&mut self, p: Point, power: bool) {
        let (w, h) = self.pixels.dimensions();
        if !(0.0..w as f32).contains(&p.x)
            || !(0.0..h as f32).contains(&p.y)
            || p.z * 1.025 < self.depths[p.y as usize * w as usize + p.x as usize]
        {
            return;
        }
        let radius = (w / 220).clamp(3, 18) as i32;
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let (i, j) = ((p.x as i32 + dx) as u32, (p.y as i32 + dy) as u32);
                let d = dx * dx + dy * dy;
                if i < w && j < h && d <= radius * radius {
                    self.pixels.put_pixel(
                        i,
                        j,
                        Rgba(if d > (radius - 2).pow(2) {
                            [11, 18, 28, 255]
                        } else if power {
                            [255, 198, 54, 255]
                        } else {
                            [24, 222, 255, 255]
                        }),
                    );
                }
            }
        }
    }
}
impl Mesh {
    pub fn load(path: &Path) -> Result<Self> {
        glb::load(path)
    }
    pub fn render(&self, cam: Camera, quick: bool, viewport: (u32, u32)) -> Result<RgbaImage> {
        let scene = self.scene.get_or_init(|| {
            Mutex::new(
                gpu::Scene::new(self)
                    .map_err(|e| eprintln!("Studio GPU unavailable: {e:#}"))
                    .ok(),
            )
        });
        if let Ok(mut state) = scene.lock()
            && let Some(renderer) = state.as_mut()
        {
            match renderer.render(cam, dimensions(viewport, false).0) {
                Ok(image) => return Ok(image),
                Err(e) => {
                    eprintln!("Studio GPU fallback: {e:#}");
                    *state = None;
                }
            }
        }
        self.cpu_render(cam, quick, viewport)
    }
    #[cfg(test)]
    pub fn accelerated(&self) -> bool {
        // A frame in flight must never block the UI thread.
        self.scene
            .get()
            .is_some_and(|scene| match scene.try_lock() {
                Ok(state) => state.is_some(),
                Err(std::sync::TryLockError::WouldBlock) => true,
                Err(std::sync::TryLockError::Poisoned(_)) => false,
            })
    }
    fn cpu_render(&self, cam: Camera, quick: bool, viewport: (u32, u32)) -> Result<RgbaImage> {
        let (output, (w, h)) = dimensions(viewport, quick);
        let bounds = Bounds::new(self)?;
        let pixels = self.raster(cam, bounds, (w, h), bounds.framing(cam, (w, h)), None)?;
        if output == (w, h) {
            Ok(pixels)
        } else {
            Ok(image::imageops::resize(
                &pixels,
                output.0,
                output.1,
                image::imageops::FilterType::CatmullRom,
            ))
        }
    }

    fn raster(
        &self,
        cam: Camera,
        bounds: Bounds,
        (w, h): (u32, u32),
        (scale, offset): (Vec2, Vec2),
        preview_slot: Option<u8>,
    ) -> Result<RgbaImage> {
        let (sy, cy) = cam.yaw.sin_cos();
        let (sp, cp) = cam.pitch.sin_cos();
        let project = |p: [f32; 3], uv: [f32; 2]| {
            let [x, y, z] = ((Vec3::from_array(p) - bounds.center) / bounds.span).to_array();
            let dz = x * sy + z * cy;
            let depth = 1. / (3.5 - dz * cp - y * sp - cam.offset.z).max(0.01);
            Point {
                x: (x * cy - z * sy + cam.offset.x) * depth,
                y: (dz * sp - y * cp - cam.offset.y) * depth,
                z: depth,
                u: uv[0] * depth,
                v: uv[1] * depth,
                light: depth,
                tint: [depth; 3],
            }
        };
        let screen = |p: Point| Point {
            x: w as f32 * (0.5 + offset.x + p.x * scale.x),
            y: h as f32 * (0.5 - offset.y + p.y * scale.y),
            ..p
        };
        let mut frame = if cam.transparent || preview_slot.is_some() {
            Frame {
                pixels: RgbaImage::new(w, h),
                depths: vec![0.; (w * h) as usize],
                budget: 125_000_000,
            }
        } else {
            Frame::new(w, h, sy * cy)
        };
        for part in &self.parts {
            for &slot in &part.slots {
                let pts: Vec<_> = part
                    .vertices
                    .iter()
                    .map(|v| {
                        let mut position = v.p;
                        // A preview moves the whole stack, preserving relative slots.
                        position[1] +=
                            (f32::from(slot) + f32::from(preview_slot.unwrap_or(0))) * rack::UNIT;
                        let mut p = project(position, v.uv);
                        p.tint = v.tint.map(|c| c * p.z);
                        let [nx, ny, nz] = v.n;
                        let side = nx * cy - nz * sy;
                        let facing = nx * sy + nz * cy;
                        let rim = (1. - (facing * cp + ny * sp).abs()).clamp(0., 1.).powi(3);
                        p.light *= 0.36
                            + 0.47 * facing.max(0.)
                            + 0.51 * ny.max(0.)
                            + 0.38 * (-side).max(0.)
                            + 0.28 * side.max(0.)
                            + 0.09 * rim;
                        screen(p)
                    })
                    .collect();
                for tri in part.ids.chunks_exact(3) {
                    let ny = part.vertices[tri[0]].n[1];
                    frame.triangle(
                        [pts[tri[0]], pts[tri[1]], pts[tri[2]]],
                        part.color,
                        ny > 0.9 && part.material[0] > 0.45,
                        part.texture.as_deref(),
                    )?;
                }
            }
        }
        if cam.markers {
            for marker in &self.markers {
                frame.pin(screen(project(marker.p, [0.; 2])), marker.power);
            }
        }
        Ok(frame.pixels)
    }
    pub fn marker_count(&self) -> usize {
        self.markers.len()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fit_returns_to_center_after_orbit() {
        let mut cam = Camera::default();
        cam.orbit(40., 12.);
        cam.pan = [0.1, 0.2];
        assert!(cam.framing.is_some());
        cam.fit();
        assert_eq!(cam.offset, Vec3::ZERO);
    }
    #[test]
    fn explorer_front_is_transparent_outside_the_model_and_rack_keeps_studio() -> Result<()> {
        let chassis=Chassis::parse(&serde_json::json!({"envelope":{"half_width_m":0.22,"height_m":0.09,"depth_m":0.54},"physical_nics":2})).unwrap();
        let mesh = Mesh::schematic(&chassis);
        let front = Camera {
            yaw: 0.,
            pitch: 0.,
            transparent: true,
            ..Default::default()
        };
        let size = (360, 160);
        for image in [
            mesh.cpu_render(front, false, size)?,
            mesh.render(front, false, size)?,
        ] {
            assert_eq!(image.get_pixel(0, 0)[3], 0);
            assert!(image.pixels().any(|p| p[3] == 255));
        }
        for back in [false, true] {
            let image = mesh.side_at(3, 360, back)?;
            assert!(image.pixels().any(|p| p[3] == 0));
            assert!(image.pixels().any(|p| p[3] == 255));
        }
        let studio = mesh.render(Camera::default(), false, size)?;
        assert_eq!(studio.get_pixel(0, 0)[3], 255);
        Ok(())
    }
    #[test]
    fn orbit_crosses_the_poles_without_reframing() {
        let mut c = Camera::default();
        let bounds = Bounds {
            center: Vec3::ZERO,
            span: 1.,
            half: Vec3::new(0.35, 0.1, 0.5),
        };
        let before = bounds.framing(c, (1650, 520));
        c.orbit(400., 600.);
        assert!(c.pitch > std::f32::consts::PI);
        assert_eq!(before, bounds.framing(c, (1650, 520)));
        assert_eq!(
            dimensions((1650, 520), true).0,
            dimensions((1650, 520), false).0
        );
        c.fit();
        assert!(c.framing.is_none());
    }
    #[test]
    fn studio_matches_viewport_without_letterboxing() {
        for size in [(1592, 557), (844, 725), (2000, 350)] {
            let (output, raster) = dimensions(size, false);
            assert_eq!(output, size);
            assert_eq!(raster, (size.0 * 2, size.1 * 2));
        }
        for quick in [true, false] {
            let (_, r) = dimensions((7680, 4320), quick);
            assert!(r.0 <= 4096 && r.0 * r.1 <= 6_010_000);
            assert!((r.0 as f32 / r.1 as f32 - 16. / 9.).abs() < 0.01);
        }
    }
    #[test]
    fn texture_filter_wraps_at_the_seam() {
        let t = RgbaImage::from_fn(2, 1, |i, _| Rgba([(200 * i) as u8, 0, 0, 255]));
        assert_eq!(sample_texture(&t, 0., 0.5)[0], 100.);
        assert_eq!(sample_texture(&t, 0.75, 0.5)[0], 200.);
    }
}
