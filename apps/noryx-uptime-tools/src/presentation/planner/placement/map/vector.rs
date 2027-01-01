//! Draw the bundled floor at the current physical pixel density. The SVG tree
//! stays on the map, never a texture the size of the entire zoomed campus.
use super::*;
use resvg::usvg;
use std::cell::{Cell, RefCell};
use tiny_skia::{Color, Paint, PathBuilder, Pixmap, Transform};

type Texture = Arc<RenderImage>;

fn texture(pixels: Pixmap) -> Texture {
    let (w, h) = (pixels.width(), pixels.height());
    let mut bytes = pixels.take();
    // tiny-skia uses premultiplied RGBA. GPUI images use straight BGRA.
    for p in bytes.chunks_exact_mut(4) {
        p.swap(0, 2);
        let a = u32::from(p[3]);
        if (1..255).contains(&a) {
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a) as u8;
            }
        }
    }
    let pixels = image::RgbaImage::from_raw(w, h, bytes).expect("RGBA pixmap");
    Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Crop {
    full: XY,
    start: XY,
    end: XY,
}
impl Crop {
    fn visible(projection: Projection, view: XY, density: f32, pad: f32) -> Option<Self> {
        let full = projection.extent * density;
        let start = projection.origin * -density;
        let end = start + view * density;
        let start = point(
            (start.x - pad).floor().max(0.),
            (start.y - pad).floor().max(0.),
        );
        let end = point(
            (end.x + pad).ceil().min(full.x.ceil()),
            (end.y + pad).ceil().min(full.y.ceil()),
        );
        (end.x > start.x && end.y > start.y).then_some(Self { full, start, end })
    }

    fn covers(self, area: Self) -> bool {
        self.full == area.full
            && self.start.x <= area.start.x
            && self.start.y <= area.start.y
            && self.end.x >= area.end.x
            && self.end.y >= area.end.y
    }

    fn draw(self, tree: &usvg::Tree) -> Texture {
        let extent = self.end - self.start;
        let mut pixels = Pixmap::new(extent.x as u32, extent.y as u32).expect("bounded viewport");
        pixels.fill(Color::from_rgba8(18, 18, 20, 255));
        let size = tree.size();
        let transform = Transform::from_row(
            self.full.x / size.width(),
            0.,
            0.,
            self.full.y / size.height(),
            -self.start.x,
            -self.start.y,
        );
        resvg::render(tree, transform, &mut pixels.as_mut());
        texture(pixels)
    }
}

// Release atlas allocations on replacement and when leaving the placement flow.
// The map is created off-thread, so the UI receiver is attached on first paint.
#[derive(Default)]
struct Retire(std::cell::OnceCell<async_channel::Sender<Texture>>);
impl Retire {
    fn attach(&self, cx: &Context<Manager>) {
        self.0.get_or_init(|| {
            let (send, recv) = async_channel::unbounded();
            cx.spawn(async move |_, cx| {
                while let Ok(image) = recv.recv().await {
                    if cx.update(|app| app.drop_image(image, None)).is_err() {
                        break;
                    }
                }
            })
            .detach();
            send
        });
    }
    fn release(&self, image: Texture) {
        if let Some(send) = self.0.get() {
            let _ = send.try_send(image);
        }
    }
}

pub(super) struct Artwork {
    tree: Arc<usvg::Tree>,
    overview: Texture,
    ready: RefCell<Option<(Crop, Texture)>>,
    busy: Cell<bool>,
    sprite_scale: Cell<XY>,
    sprites: RefCell<BTreeMap<Glyph, Texture>>,
    retire: Retire,
}
impl Drop for Artwork {
    fn drop(&mut self) {
        self.retire.release(self.overview.clone());
        if let Some((_, image)) = self.ready.take() {
            self.retire.release(image);
        }
        for image in self.sprites.take().into_values() {
            self.retire.release(image);
        }
    }
}

impl Artwork {
    pub(super) fn load(svg: &str, bounds: [f32; 4]) -> Result<Self> {
        let mut options = usvg::Options {
            font_family: "Exo 2".into(),
            ..Default::default()
        };
        let font = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/noryx-ui/assets/fonts/Exo2.ttf"
        ));
        options.fontdb_mut().load_font_data(font.to_vec());
        options.fontdb_mut().set_sans_serif_family("Exo 2");
        let tree = Arc::new(usvg::Tree::from_str(svg, &options)?);
        let size = tree.size();
        ensure!(
            (size.width() / size.height() - bounds[2] / bounds[3]).abs() < 0.002,
            "Floor plan scale does not match the rack positions."
        );
        let full = point(size.width(), size.height()) * (1024. / size.width().max(size.height()));
        let overview = Crop {
            full,
            start: XY::default(),
            end: point(full.x.ceil(), full.y.ceil()),
        }
        .draw(&tree);
        Ok(Self {
            tree,
            overview,
            ready: RefCell::default(),
            busy: Cell::default(),
            sprite_scale: Cell::default(),
            sprites: RefCell::default(),
            retire: Retire::default(),
        })
    }

    pub(super) fn background(
        &self,
        p: Projection,
        view: XY,
        dpi: f32,
        cx: &Context<Manager>,
    ) -> Div {
        self.retire.attach(cx);
        // Keep only the current physical zoom level, including during a resize.
        let scale = p.extent * dpi;
        if self.sprite_scale.replace(scale) != scale {
            for old in self.sprites.take().into_values() {
                self.retire.release(old);
            }
        }
        let layer = div().absolute().inset_0();
        // Limit even an extreme virtual desktop to a single bounded crop.
        let density = dpi
            .min(7680. / view.x.max(view.y))
            .min((12_000_000. / (view.x * view.y)).sqrt());
        let Some(area) = Crop::visible(p, view, density, 0.) else {
            return layer;
        };
        let ready = self.ready.borrow();
        let covers = ready.as_ref().is_some_and(|(crop, _)| crop.covers(area));
        if !covers && !self.busy.replace(true) {
            // Extra margin allows small pans to reuse the same pixels. Coalesce
            // scroll events: a completion schedules the newest view, never a queue.
            let crop = Crop::visible(p, view, density, 160.).expect("visible with margin");
            let tree = self.tree.clone();
            let job = cx.background_spawn(async move {
                let image = crop.draw(&tree);
                (tree, image)
            });
            cx.spawn(async move |this, cx| {
                let (tree, image) = job.await;
                let _ = this.update(cx, |v, cx| {
                    let Some(map) = &v.planner.placement.floor else {
                        return;
                    };
                    let art = &map.art;
                    if !Arc::ptr_eq(&tree, &art.tree) {
                        return;
                    }
                    art.busy.set(false);
                    if let Some((_, old)) = art.ready.replace(Some((crop, image))) {
                        art.retire.release(old);
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        let picture = |image: Texture, start: XY, extent: XY| {
            let pos = p.origin + start;
            img(image)
                .absolute()
                .left(px((pos.x * dpi).round() / dpi))
                .top(px((pos.y * dpi).round() / dpi))
                .w(px(extent.x))
                .h(px(extent.y))
                .object_fit(ObjectFit::Fill)
        };
        let mut layer = layer.when(!covers, |layer| {
            layer.child(picture(self.overview.clone(), XY::default(), p.extent))
        });
        if let Some((crop, image)) = ready.as_ref() {
            let scale = p.extent.x / crop.full.x;
            layer = layer.child(picture(
                image.clone(),
                crop.start * scale,
                (crop.end - crop.start) * scale,
            ));
        }
        layer
    }

    pub(super) fn sprite(&self, glyph: Glyph) -> Texture {
        let mut cache = self.sprites.borrow_mut();
        if let Some(img) = cache.get(&glyph) {
            return img.clone();
        }
        let image = texture(glyph.draw());
        cache.insert(glyph, image.clone());
        image
    }
}

// One antialiased drawing per physical size, orientation and state, shared
// by every matching slot. Numbers remain upright native text.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Glyph {
    width: u32,
    height: u32,
    yaw: i32,
    fixed: bool,
    wall: bool,
    tone: u32,
    hover: bool,
}
impl Glyph {
    pub(super) fn new(a: &Anchor, yaw: f32, size: XY, tone: u32, hover: bool) -> Self {
        Self {
            width: size.x.round().clamp(1., 1536.) as u32,
            height: size.y.round().clamp(1., 1536.) as u32,
            yaw: yaw.round() as i32,
            fixed: a.floor_slot.is_none(),
            wall: a.svg_id == "WallRack",
            tone,
            hover,
        }
    }

    fn draw(self) -> Pixmap {
        let w = self.width as f32;
        let h = self.height as f32;
        let short = w.min(h);
        let mut pixels = Pixmap::new(self.width, self.height).expect("bounded marker");
        let body = super::rack_fill(self.tone);
        let edge = if self.hover { 0xefeff1 } else { self.tone };
        let ink = if self.tone == SELECTED {
            0x121214
        } else {
            self.tone
        };
        let mut rect = |[x, y, width, height]: [f32; 4], radius: f32, rgb: u32| {
            let r = radius.min(width * 0.5).min(height * 0.5);
            let mut path = PathBuilder::new();
            path.move_to(x + r, y);
            path.line_to(x + width - r, y);
            path.quad_to(x + width, y, x + width, y + r);
            path.line_to(x + width, y + height - r);
            path.quad_to(x + width, y + height, x + width - r, y + height);
            path.line_to(x + r, y + height);
            path.quad_to(x, y + height, x, y + height - r);
            path.line_to(x, y + r);
            path.quad_to(x, y, x + r, y);
            path.close();
            let mut paint = Paint::default();
            paint.set_color_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255);
            pixels.fill_path(
                &path.finish().expect("rounded rectangle"),
                &paint,
                tiny_skia::FillRule::Winding,
                Transform::identity(),
                None,
            );
        };
        let radius = (short * 0.085).max(0.75);
        rect([0., 0., w, h], radius, edge);
        if short < 5. {
            return pixels;
        }
        let border = (short * 0.026).max(1.);
        rect(
            [border, border, w - 2. * border, h - 2. * border],
            (radius - border).max(0.4),
            body,
        );
        if short < 10. {
            return pixels;
        }
        let mut line = |shape: [f32; 4]| {
            let [x, y, dx, dy] = detail_rect(self.yaw as f32, self.fixed, shape);
            let width = (dx * w).max(1.);
            let height = (dy * h).max(1.);
            rect(
                [
                    (x + dx * 0.5) * w - width * 0.5,
                    (y + dy * 0.5) * h - height * 0.5,
                    width,
                    height,
                ],
                width.min(height) * 0.32,
                ink,
            );
        };
        if self.wall {
            line([0.05, 0.90, 0.90, 0.06]);
            for i in 0..4 {
                let x = 0.145 + 0.22 * i as f32;
                line([x, 0.12, 0.05, 0.57]);
                line([x, 0.77, 0.05, 0.05]);
            }
        } else if self.fixed {
            line([0.1, 0.07, 0.8, 0.08]);
            line([0.1, 0.86, 0.8, 0.04]);
        } else {
            // At small scales keep a dark gap between the outline and front bar.
            let inset = (2. / (w.max(h))).max(4. / 90.);
            line([
                inset,
                5. / 64.,
                if short < 28. { 7. / 90. } else { 5. / 90. },
                54. / 64.,
            ]);
            if short >= 28. {
                for i in 0..6 {
                    line([79. / 90., (11. + 8. * i as f32) / 64., 5. / 90., 2. / 64.]);
                }
            }
        }
        pixels
    }
}

#[cfg(test)]
mod tests {
    use super::{Crop, FloorMap, Glyph, Projection, Result, SELECTED, XY, point, usvg};

    #[test]
    fn campus_example_fits_and_shows_all_rack_states() -> Result<()> {
        use super::super::{BLOCKED, EMPTY, FREE, campus_example, color};
        let scene = campus_example()?;
        let map = scene.floor.as_ref().unwrap();
        assert_eq!(map.camera.level, 0);
        let viewport = point(1164., 764.);
        let projection = Projection::new(map, viewport);
        assert!(projection.origin.x >= 11.9 && projection.origin.y >= 51.9);
        let far = projection.origin + projection.extent;
        assert!(far.x <= viewport.x - 11.9 && far.y <= viewport.y - 51.9);
        let mut counts = std::collections::BTreeMap::new();
        let mut zones = std::collections::BTreeSet::new();
        for anchor in map.plan.anchors() {
            let target = scene
                .targets
                .iter()
                .find(|t| t.anchor == Some(&anchor.svg_id));
            let tone = color(target, &scene.chosen);
            *counts.entry(tone).or_insert(0_u32) += 1;
            if tone == SELECTED {
                zones.insert(anchor.az_id);
            }
            let (origin, size) = projection.rect(anchor);
            assert!(origin.x >= 0. && origin.y >= 0.);
            assert!(origin.x + size.x <= viewport.x && origin.y + size.y <= viewport.y);
        }
        assert_eq!(zones, [1, 2, 3].into());
        assert_eq!(
            (counts[&FREE], counts[&BLOCKED], counts[&SELECTED]),
            (63, 27, 6)
        );
        assert!(counts[&EMPTY] > 0);
        if std::env::var_os("NORYX_EXPORT_CAMPUS_EXAMPLE").is_some() {
            export_campus_example(map, &scene)?;
        }
        Ok(())
    }

    // Render the verified vector plan and its real marker sprites without a desktop session.
    fn export_campus_example(map: &FloorMap, scene: &super::super::State) -> Result<()> {
        use super::super::color;
        let width = 1788;
        let height = 1688;
        let p = Projection::new(map, point(width as f32 + 24., height as f32 + 104.));
        let mut pixels = tiny_skia::Pixmap::new(width, height).unwrap();
        pixels.fill(tiny_skia::Color::from_rgba8(18, 18, 20, 255));
        let size = map.art.tree.size();
        let scale = tiny_skia::Transform::from_scale(
            width as f32 / size.width(),
            height as f32 / size.height(),
        );
        resvg::render(&map.art.tree, scale, &mut pixels.as_mut());
        for a in map.plan.anchors() {
            let target = scene.targets.iter().find(|t| t.anchor == Some(&a.svg_id));
            let (origin, extent) = p.rect(a);
            let xy = origin - p.origin;
            let tone = color(target, &scene.chosen);
            let sprite = Glyph::new(a, map.facing(a), extent, tone, false).draw();
            pixels.draw_pixmap(
                xy.x.round() as i32,
                xy.y.round() as i32,
                sprite.as_ref(),
                &tiny_skia::PixmapPaint::default(),
                tiny_skia::Transform::identity(),
                None,
            );
        }
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../review/campus-example.png");
        let file = std::fs::File::create_new(path)?;
        image::write_buffer_with_format(
            &mut std::io::BufWriter::new(file),
            pixels.data(),
            width,
            height,
            image::ExtendedColorType::Rgba8,
            image::ImageFormat::Png,
        )?;
        Ok(())
    }

    #[test]
    fn thin_lines_are_redrawn_at_physical_resolution() -> Result<()> {
        // This 1/8-unit line would disappear at fit. At 4x zoom and 2x DPI
        // it must resolve to one crisp white pixel even after panning.
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect x="48" y="0" width=".125" height="100" fill="white"/></svg>"#;
        let tree = usvg::Tree::from_str(svg, &usvg::Options::default())?;
        let p = Projection {
            origin: point(-180., -184.),
            extent: point(400., 400.),
            units: 4.,
            min: XY::default(),
        };
        let view = point(24., 20.);
        let crop = Crop::visible(p, view, 2., 0.).unwrap();
        let image = crop.draw(&tree);
        let row = image.as_bytes(0).unwrap();
        assert_eq!(row.len(), 48 * 40 * 4);
        assert_eq!(&row[24 * 4..25 * 4], &[255; 4]);
        assert_eq!(row[23 * 4], 20);
        assert_eq!(row[25 * 4], 20);
        let padded = Crop::visible(p, view, 2., 160.).unwrap();
        let pan = Projection {
            origin: p.origin + point(45., -30.),
            ..p
        };
        assert!(padded.covers(Crop::visible(pan, view, 2., 0.).unwrap()));
        assert!(!padded.covers(Crop::visible(p, view, 1., 0.).unwrap()));
        assert!(
            Crop::visible(
                Projection {
                    origin: point(500., 500.),
                    ..p
                },
                view,
                2.,
                0.
            )
            .is_none()
        );
        Ok(())
    }

    #[test]
    fn all_floors_embed_grid_geometry_instead_of_repeating_tiles() -> Result<()> {
        for site in ["garage", "basement", "small_colo", "small_campus"] {
            let map = FloorMap::load(crate::plan::rack::floor::lookup(site)?, "0.2.1")?;
            assert!(map.art.tree.node_by_id("floor-grid").is_some(), "{site}");
            assert!(map.art.tree.patterns().is_empty(), "{site}");
        }
        Ok(())
    }

    #[test]
    fn campus_dots_stay_on_floor_coordinates() -> Result<()> {
        let map = FloorMap::load(crate::plan::rack::floor::lookup("small_campus")?, "0.2.1")?;
        let tree = &map.art.tree;
        // An open part of AZ 1, dozens of repeats away from the floor origin.
        // Fractional periods used to drift by several pixels at this position.
        let [left, top, _, _] = map.bounds;
        let dot = point(11.02 - left, -48.98 - top);
        for pitch in [46.3_f32, 57.875, 90.428, 135.642] {
            let at = dot * pitch;
            let start = point(at.x.floor() - 14., at.y.floor() - 14.);
            let crop = Crop {
                full: point(tree.size().width(), tree.size().height()) * (pitch / 100.),
                start,
                end: start + point(28., 28.),
            };
            let image = crop.draw(tree);
            let mut sum = XY::default();
            let mut weight = 0.;
            for (i, p) in image.as_bytes(0).unwrap().chunks_exact(4).enumerate() {
                let intensity = p[2].saturating_sub(29) as f32;
                sum += point((i % 28) as f32 + 0.5, (i / 28) as f32 + 0.5) * intensity;
                weight += intensity;
            }
            assert!(weight > 0.);
            let delta = sum * (1. / weight) - (at - start);
            assert!(
                delta.x.abs() < 0.25 && delta.y.abs() < 0.25,
                "pitch {pitch}, error {delta:?}"
            );
        }
        Ok(())
    }

    #[test]
    fn maximum_zoom_bounds_memory_and_preserves_marker_detail() -> Result<()> {
        let plan = crate::plan::rack::floor::lookup("small_campus")?;
        let mut map = FloorMap::load(plan, "0.2.1")?;
        let a = plan.anchors().find(|a| a.floor_slot == Some(11)).unwrap();
        let view = point(1280., 760.);
        map.camera.level = 14;
        let (pos, size) = Projection::new(&map, view).rect(a);
        map.camera.offset = (view - size) * 0.5 - pos;
        let p = Projection::new(&map, view);
        let crop = Crop::visible(p, view, 1.5, 160.).unwrap();
        assert!(crop.full.x > 20_000.);
        let size = crop.end - crop.start;
        assert!(size.x <= 2241. && size.y <= 1461.);
        let glyph = Glyph::new(a, map.facing(a), point(60., 86.), SELECTED, false);
        let pixmap = glyph.draw();
        let pixel = |x, y| pixmap.pixel(x, y).unwrap().demultiply();
        assert_eq!(pixel(0, 0).alpha(), 0);
        assert_eq!(pixel(30, 40).blue(), 241);
        assert_eq!(pixel(30, 6).blue(), 20);
        assert_eq!(pixel(30, 80).blue(), 241);
        // Six distinct vent strokes on the side opposite the front.
        assert_eq!((0..60).filter(|&x|pixel(x,78).blue()<128 && (x==0 || pixel(x-1,78).blue()>=128)).count(),6);
        Ok(())
    }
}
