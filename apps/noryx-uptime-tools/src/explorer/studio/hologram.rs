//! A mounted device or contiguous stack, in the coordinates of the displayed rack.
//! Render only its projected bounds. No preview enters the rack mesh or exports.
use super::*;

pub(crate) struct Hologram {
    mesh: Mesh,
    frame: Bounds,
    bounds: Bounds,
    gpu: Option<gpu::Scene>,
}

pub(crate) struct Projection {
    pub rect: [f32; 4],
    pub pixels: RgbaImage,
}

impl Hologram {
    pub(crate) fn mounted(mesh: Mesh, frame: RackGeometry) -> Result<Self> {
        let bounds = Bounds::new(&mesh)?;
        let gpu = gpu::Scene::with_bounds(&mesh, frame.0).ok();
        Ok(Self {
            mesh,
            frame: frame.0,
            bounds,
            gpu,
        })
    }

    fn crop(
        &self,
        camera: Camera,
        slot: u8,
        scale: Vec2,
        offset: Vec2,
        screen: Vec2,
    ) -> Result<(Vec2, Vec2)> {
        let rotation = Camera::rotation(camera.yaw, camera.pitch);
        let center = self.bounds.center + Vec3::Y * (f32::from(slot) * rack::UNIT);
        let half = self.bounds.half * self.bounds.span;
        let mut lo = Vec2::ONE;
        let mut hi = Vec2::ZERO;
        for i in 0..8 {
            let sign = |mask| if i & mask == 0 { -1. } else { 1. };
            let world = center + half * Vec3::new(sign(1), sign(2), sign(4));
            let v = rotation * ((world - self.frame.center) / self.frame.span);
            ensure!(v.is_finite() && v.z < 3.4, "Device outside viewing volume");
            let uv = Vec2::splat(0.5)
                + (offset + v.truncate() * scale / (3.5 - v.z)) * Vec2::new(1., -1.);
            lo = lo.min(uv);
            hi = hi.max(uv);
        }
        let min = ((lo * screen).floor() - Vec2::splat(4.)).max(Vec2::ZERO);
        let max = ((hi * screen).ceil() + Vec2::splat(4.)).min(screen);
        ensure!((max - min).min_element() > 1., "Device outside viewport");
        Ok((min / screen, (max - min) / screen))
    }

    pub(crate) fn render(
        &mut self,
        camera: Camera,
        viewport: (u32, u32),
        start: u8,
        tone: u32,
    ) -> Result<Projection> {
        ensure!(start > 0, "Invalid rack unit");
        let slot = start - 1;
        let size = dimensions(viewport, false).0;
        let screen = Vec2::new(size.0 as f32, size.1 as f32);
        let (scale, offset) = self.frame.framing(camera, size);
        let (origin, extent) = self.crop(camera, slot, scale, offset, screen)?;
        // Transform the rack camera into the cropped framebuffer without refitting.
        let shift = (Vec2::splat(0.5) - origin - extent * 0.5) * Vec2::new(1., -1.);
        let framing = (scale / extent, (offset + shift) / extent);
        let pixels = extent * screen;
        let pixels = (pixels * (1152. / pixels.max_element()).min(1.))
            .round()
            .max(Vec2::ONE);
        let size = (pixels.x as u32, pixels.y as u32);
        let raw = if let Some(gpu) = &mut self.gpu {
            gpu.draw(camera, size, framing, Some(slot)).ok()
        } else {
            None
        };
        let raw = match raw {
            Some(image) => image,
            None => {
                self.gpu = None;
                self.mesh
                    .raster(camera, self.frame, size, framing, Some(slot))?
            }
        };
        Ok(Projection {
            rect: [origin.x, origin.y, extent.x, extent.y],
            pixels: illuminate(&raw, tone),
        })
    }
}

// Use the actual lit surface, including texture cutouts. Brighten both
// silhouette edges and small details such as grille slots and port bezels.
fn illuminate(raw: &RgbaImage, tone: u32) -> RgbaImage {
    let (w, h) = raw.dimensions();
    let base = [(tone >> 16) as u8, (tone >> 8) as u8, tone as u8];
    let luma =
        |p: &Rgba<u8>| (u16::from(p[0]) + 2 * u16::from(p[1]) + u16::from(p[2])) as f32 / 1020.;
    let mut out = RgbaImage::new(w, h);
    for (x, y, p) in raw.enumerate_pixels() {
        let light = luma(p);
        let mut edge = 0_f32;
        let mut rim = 0_u8;
        for (u, v) in [
            (x.saturating_sub(1), y),
            ((x + 1).min(w - 1), y),
            (x, y.saturating_sub(1)),
            (x, (y + 1).min(h - 1)),
        ] {
            let n = raw.get_pixel(u, v);
            rim = rim.max(n[3]);
            edge = edge
                .max((luma(n) - light).abs() * 2.6)
                .max(f32::from(n[3].abs_diff(p[3])) / 255.);
        }
        if p[3] == 0 {
            if rim > 0 {
                out.put_pixel(x, y, Rgba([base[0], base[1], base[2], rim / 5]));
            }
            continue;
        }
        let edge = edge.min(1.);
        // Preserve the actual finish. Reserve the stronger tint for contours.
        let tint = 0.16 + edge * 0.40;
        let line = if y % 5 == 0 { 0.96 } else { 1. };
        let rgb: [u8; 3] = std::array::from_fn(|i| {
            let natural = f32::from(p[i]);
            ((natural * (1. - tint) + f32::from(base[i]) * tint) * line + edge * 14.) as u8
        });
        let opacity = (0.82 + edge * 0.15) * line;
        out.put_pixel(
            x,
            y,
            Rgba([rgb[0], rgb[1], rgb[2], (f32::from(p[3]) * opacity) as u8]),
        );
    }
    out
}

#[cfg(test)]
fn panels() -> Mesh {
    // Two separated faces make it impossible for a solid rectangle to pass.
    let mut parts = Vec::new();
    for x in [-0.23, 0.03] {
        let vertices = [
            [x, -0.082],
            [x + 0.20, -0.082],
            [x + 0.20, 0.082],
            [x, 0.082],
        ]
        .into_iter()
        .map(|[a, b]| Vertex {
            p: [a, b, 0.],
            n: [0., 0., 1.],
            uv: [0.; 2],
            tint: [1.; 3],
        })
        .collect();
        parts.push(Part {
            slots: vec![0],
            vertices,
            ids: vec![0, 1, 2, 2, 3, 0],
            color: [0.3; 3],
            material: [0., 0.6],
            texture: None,
        });
    }
    Mesh {
        parts,
        markers: vec![],
        scene: OnceLock::new(),
    }
}
#[cfg(test)]
impl Hologram {
    pub(crate) fn fixture() -> Self {
        let mut mesh = Mesh {
            parts: vec![],
            markers: vec![],
            scene: OnceLock::new(),
        };
        mesh.mount(panels(), vec![0], 42, 4).unwrap();
        Self {
            bounds: Bounds::new(&mesh).unwrap(),
            frame: RackGeometry::fixture().0,
            gpu: None,
            mesh,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn check(mut preview: Hologram) -> Result<()> {
        let viewport = (1140, 890);
        let accelerated = preview.gpu.is_some();
        let camera = Camera {
            yaw: 0.,
            pitch: 0.,
            ..Camera::default()
        };
        let mut last = 1.;
        for (u, color, channel) in [(1, 0x2ccc88, 1), (18, 0xe95764, 0), (39, 0x0792f1, 2)] {
            let frame = preview.render(camera, viewport, u, color)?;
            let [x, y, w, h] = frame.rect;
            let (width, height) = frame.pixels.dimensions();
            assert!(y < last && w < 0.5 && h < 0.2);
            last = y;
            let mid = frame.pixels.get_pixel(width / 2, height / 2);
            assert_eq!(mid[3], 0);
            let lit = frame.pixels.get_pixel(width / 4, height / 2);
            assert!(
                lit[3] > 45
                    && lit[3] < 255
                    && lit[channel] > lit[(channel + 1) % 3]
                    && lit[channel] > lit[(channel + 2) % 3],
                "{lit:?}"
            );
            let rows = RackGeometry::fixture().project(camera, viewport, 42);
            let top = rows[usize::from(u + 2)][0];
            let bottom = rows[usize::from(u - 1)][2];
            assert!(
                (y + h * 0.5 - (top.y + bottom.y) * 0.5).abs() < 0.002
                    && (x + w * 0.5 - 0.5).abs() < 0.002
            );
        }
        let camera = Camera {
            zoom: 1.55,
            pan: [0.04, -0.06],
            ..Camera::default()
        };
        let frame = preview.render(camera, viewport, 21, 0x2ccc88)?;
        let [x, y, w, h] = frame.rect;
        let rows = RackGeometry::fixture().project(camera, viewport, 42);
        let q = rows[21];
        let anchor = q[0].lerp(q[1], 0.25).lerp(q[3].lerp(q[2], 0.25), 0.5);
        let image = &frame.pixels;
        let sample = image.get_pixel(
            ((anchor.x - x) / w * image.width() as f32) as u32,
            ((anchor.y - y) / h * image.height() as f32) as u32,
        );
        assert!(sample[3] > 0);
        assert_eq!(accelerated, preview.gpu.is_some());
        Ok(())
    }

    #[test]
    fn material_survives_tint() {
        let raw = RgbaImage::from_pixel(8, 8, Rgba([204, 94, 30, 255]));
        let result = illuminate(&raw, 0x0792f1);
        let p = result.get_pixel(4, 4);
        assert!(p[0] > p[1] && p[1] > p[2] && p[3] > 190 && p[3] < 255);
    }

    #[test]
    fn hologram_transparency_colors_and_camera() -> Result<()> {
        check(Hologram::fixture())
    }

    #[test]
    #[ignore = "Requires hardware GPU. Synthetic geometry, no game assets."]
    fn hologram_gpu_offscreen() -> Result<()> {
        let mut mesh = Mesh::template();
        mesh.mount(panels(), vec![0], 42, 4)?;
        let preview = Hologram::mounted(mesh, RackGeometry::fixture())?;
        ensure!(preview.gpu.is_some(), "No GPU adapter");
        check(preview)?;
        let mut group = Mesh::template();
        group.mount(panels(), vec![0, 4], 42, 4)?;
        let mut stack = Hologram::mounted(group, RackGeometry::fixture())?;
        let camera = Camera {
            yaw: 0.,
            pitch: 0.,
            ..Camera::default()
        };
        for gpu in [true, false] {
            if !gpu {
                stack.gpu = None;
            }
            let frame = stack.render(camera, (1140, 890), 16, 0x0792f1)?;
            assert_eq!(stack.gpu.is_some(), gpu);
            let (w, h) = frame.pixels.dimensions();
            for y in [h / 4, h * 3 / 4] {
                assert!(frame.pixels.get_pixel(w / 4, y)[3] > 0);
            }
        }
        let mut scene = gpu::Scene::new(&panels())?;
        let image = scene.render(Camera::default(), (320, 220))?;
        assert!(image.pixels().all(|p| p[3] == 255));
        Ok(())
    }
}
