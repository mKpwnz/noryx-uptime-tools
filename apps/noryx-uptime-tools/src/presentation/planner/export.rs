//! Labelled rack elevations and selectable 3D views, independent of scroll position.
use super::*;
use anyhow::{Context as _, ensure};
use noryx_ui::catalog::notifications::Notification;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Transform};
use ttf_parser::{Face, OutlineBuilder};

const WIDTH: u32 = 2688;
const TOP: u32 = 356;
const UNIT: u32 = 136;
const INK: u32 = 0xf2f5fb;
const SOFT: u32 = 0xa7afbd;
const BLUE: u32 = 0x47b5ff;
const DARK: u32 = 0x0b0c10;
const PANEL: u32 = 0x191c23;

struct Glyph(PathBuilder);

impl OutlineBuilder for Glyph {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }
    fn quad_to(&mut self, x: f32, y: f32, u: f32, v: f32) {
        self.0.quad_to(x, y, u, v);
    }
    fn curve_to(&mut self, x: f32, y: f32, u: f32, v: f32, a: f32, b: f32) {
        self.0.cubic_to(x, y, u, v, a, b);
    }
    fn close(&mut self) {
        self.0.close();
    }
}
struct Sheet {
    canvas: Pixmap,
    font: Face<'static>,
}
fn color(rgb: u32) -> Color {
    Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255)
}
impl Sheet {
    fn rect(&mut self, x: u32, y: u32, w: u32, h: u32, fill: u32) {
        let Some(rect) = Rect::from_xywh(x as f32, y as f32, w as f32, h as f32) else {
            return;
        };
        let mut paint = Paint::default();
        paint.set_color(color(fill));
        self.canvas
            .fill_rect(rect, &paint, Transform::identity(), None);
    }
    fn text(&mut self, x: u32, y: u32, width: u32, size: u32, ink: u32, label: &str) {
        let mut paint = Paint::default();
        paint.set_color(color(ink));
        let scale = size as f32 / f32::from(self.font.units_per_em());
        let mut pen = x as f32;
        let edge = (x + width) as f32;
        let mut chars = label.chars().peekable();
        while let Some(c) = chars.next() {
            let Some(id) = self
                .font
                .glyph_index(c)
                .or_else(|| self.font.glyph_index('?'))
            else {
                continue;
            };
            let advance = f32::from(self.font.glyph_hor_advance(id).unwrap_or_default()) * scale;
            let ellipsis = pen
                + advance
                + if chars.peek().is_some() {
                    size as f32 * 0.9
                } else {
                    0.
                }
                > edge;
            let glyph = if ellipsis {
                self.font.glyph_index('…').unwrap_or(id)
            } else {
                id
            };
            let mut shape = Glyph(PathBuilder::new());
            self.font.outline_glyph(glyph, &mut shape);
            if let Some(path) = shape.0.finish() {
                self.canvas.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    Transform::from_row(scale, 0., 0., -scale, pen, y as f32),
                    None,
                );
            }
            if ellipsis {
                break;
            }
            pen += advance;
        }
    }
}
use crate::explorer::studio::Camera;
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(super) enum View {
    #[default]
    Designer,
    Current,
    Front,
    Rear,
    Studio,
    Gallery,
}
impl View {
    const ALL: [View; 6] = [
        Self::Designer,
        Self::Current,
        Self::Front,
        Self::Rear,
        Self::Studio,
        Self::Gallery,
    ];
    fn name(self) -> &'static str {
        match self {
            Self::Designer => "Designer",
            Self::Current => "Current 3D view",
            Self::Front => "3D Front",
            Self::Rear => "3D Rear",
            Self::Studio => "3D Studio",
            Self::Gallery => "Gallery",
        }
    }
    fn camera(self, current: Camera) -> Camera {
        match self {
            Self::Current => current,
            Self::Front | Self::Rear => Camera {
                pitch: 0.,
                yaw: if self == Self::Rear {
                    std::f32::consts::PI
                } else {
                    0.
                },
                ..Default::default()
            },
            _ => Camera::default(),
        }
    }
}
impl Manager {
    pub(super) fn export_dialog(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        use noryx_ui::catalog::controls::checkbox::Checkbox;
        let mut choices = div().flex().flex_col().gap_1();
        for (i, mode) in View::ALL.into_iter().enumerate() {
            let detail = match mode {
                View::Designer => "Labels, U positions and cost",
                View::Current if !s.scene => "Studio angle while Layout is active",
                View::Current => "Your zoom, angle and pan",
                View::Front => "Connection side",
                View::Rear => "Opposite side",
                View::Studio => "Three-quarter view",
                View::Gallery => "All five views in one extra PNG",
            };
            let selected = s.output.contains(&mode);
            choices = choices.child(
                div()
                    .flex()
                    .items_center()
                    .p_2()
                    .rounded_md()
                    .bg(ui.rgb(if selected { ACCENT_BG } else { SURFACE }))
                    .child(
                        Checkbox::new(("export-mode", i))
                            .debug_selector(move || format!("rack-export-{i}"))
                            .checked(selected)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .w(px(486.))
                                    .child(ui.label(mode.name(), TEXT, FONT_BODY).flex_1())
                                    .child(ui.meta(detail)),
                            )
                            .on_click(cx.listener(move |v, checked, _, cx| {
                                if *checked {
                                    v.planner.output.insert(mode);
                                } else {
                                    v.planner.output.remove(&mode);
                                }
                                cx.notify();
                            })),
                    ),
            );
        }
        let hint = match s.output.len() {
            0 => "Select at least one view.".into(),
            1 => "1 PNG · The destination folder opens after export.".into(),
            n => format!("{n} PNGs · The destination folder opens after export."),
        };
        ui.island()
            .flex()
            .flex_col()
            .p_4()
            .gap_3()
            .child(
                ui.label("Export PNG", TEXT, FONT_HEADING)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(ui.meta(s.book.current().name.clone()))
            .child(choices)
            .child(ui.meta(hint))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        ui.button("cancel-export", "Cancel", false, true)
                            .debug_selector(|| "cancel-export".into())
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.planner.export_dialog = false;
                                cx.notify();
                            })),
                    )
                    .child(
                        ui.button(
                            "choose-export",
                            "Choose folder…",
                            true,
                            !s.output.is_empty(),
                        )
                        .on_click(cx.listener(|v, _, w, cx| v.export_plan(w, cx))),
                    ),
            )
    }
}
impl Plan {
    fn scene(&self) -> Result<Mesh> {
        let game = self
            .game
            .as_deref()
            .context("Select your Uptime installation for 3D export.")?;
        let mut rack = Mesh::rack(game, self.design.size, true)?;
        let mut groups = BTreeMap::<&Item, Vec<u8>>::new();
        for d in &self.design.devices {
            groups.entry(&d.item).or_default().push(d.start - 1);
        }
        for (item, slots) in groups {
            let model = self
                .models
                .get(item)
                .with_context(|| format!("Missing source for {}", item.name))?;
            let mesh =
                Mesh::hardware(model, Some(game), true, item.cassettes).with_context(|| {
                    format!(
                        "No 3D preview for {}. Export the designer plan instead.",
                        item.name
                    )
                })?;
            rack.mount(mesh, slots, self.design.size, item.height)?;
        }
        Ok(rack)
    }
    fn output(
        &self,
        mode: View,
        current: Camera,
        aspect: f32,
        scene: Option<&Mesh>,
    ) -> Result<Pixmap> {
        if mode == View::Designer {
            return Ok(self.render()?.canvas);
        }
        let mesh = scene.context("Missing 3D scene")?;
        let render = |mode: View| -> Result<Pixmap> {
            let ratio = if mode == View::Current {
                aspect
            } else if self.design.size <= 12 {
                1.25
            } else {
                0.72
            };
            let h = (2350. / ratio.max(1.)).min((5_800_000. / ratio).sqrt());
            let frame = mesh.render(
                mode.camera(current),
                false,
                ((h * ratio).round() as u32, h.round() as u32),
            )?;
            let size =
                tiny_skia::IntSize::from_wh(frame.width(), frame.height()).context("Empty view")?;
            Pixmap::from_vec(frame.into_raw(), size).context("Invalid render")
        };
        if mode != View::Gallery {
            return render(mode);
        }
        let layout = self.render()?;
        let height = layout.canvas.height().max(3300);
        let mut gallery = Sheet {
            canvas: Pixmap::new(WIDTH + 2820, height).context("Gallery too large")?,
            font: layout.font,
        };
        gallery.canvas.fill(color(DARK));
        gallery.canvas.draw_pixmap(
            0,
            0,
            layout.canvas.as_ref(),
            &Default::default(),
            Transform::identity(),
            None,
        );
        for (i, v) in [View::Current, View::Studio, View::Front, View::Rear]
            .into_iter()
            .enumerate()
        {
            let image = render(v)?;
            let x = WIDTH + 36 + (i as u32 % 2) * 1380;
            let y = 48 + (height / 2) * (i as u32 / 2);
            let area = height / 2 - 160;
            gallery.rect(x, y + 64, 1344, area, PANEL);
            gallery.text(x, y + 32, 1300, 36, BLUE, v.name());
            let scale = (1344. / image.width() as f32).min(area as f32 / image.height() as f32);
            let tx = x as f32 + (1344. - image.width() as f32 * scale) * 0.5;
            let ty = (y + 64) as f32 + (area as f32 - image.height() as f32 * scale) * 0.5;
            let paint = tiny_skia::PixmapPaint {
                quality: tiny_skia::FilterQuality::Bicubic,
                ..Default::default()
            };
            gallery.canvas.draw_pixmap(
                0,
                0,
                image.as_ref(),
                &paint,
                Transform::from_scale(scale, scale).post_translate(tx, ty),
                None,
            );
        }
        Ok(gallery.canvas)
    }
}

struct Plan {
    design: data::Design,
    project: String,
    estimate: String,
    game: Option<PathBuf>,
    models: BTreeMap<Item, Model>,
}
impl Plan {
    fn from_planner(s: &Planner, game: Option<PathBuf>) -> Self {
        let design = s.book.current().clone();
        let models = design
            .devices
            .iter()
            .filter_map(|d| s.find(&d.item).map(|m| (d.item.clone(), m.clone())))
            .collect();
        Self {
            design,
            project: s.book.project().name.clone(),
            estimate: s.estimate(),
            game,
            models,
        }
    }
    fn render(&self) -> Result<Sheet> {
        let d = &self.design;
        ensure!((1..=48).contains(&d.size), "Unsupported rack size");
        let body = UNIT * u32::from(d.size);
        let mut sheet = Sheet {
            canvas: Pixmap::new(WIDTH, TOP + body + 156)
                .context("Cannot allocate the rack sheet")?,
            font: Face::parse(
                include_bytes!("../../../../../crates/noryx-ui/assets/fonts/Exo2.ttf"),
                0,
            )
            .map_err(|_| anyhow::anyhow!("Cannot read Exo 2"))?,
        };
        sheet.canvas.fill(color(DARK));
        sheet.rect(72, 66, 12, 155, 0x0792f1);
        sheet.text(
            115,
            98,
            1540,
            34,
            BLUE,
            &format!("RACK STUDIO    /    {}", self.project),
        );
        sheet.text(110, 200, 1540, 82, INK, &d.name);
        sheet.text(1720, 98, 888, 31, SOFT, "ESTIMATED COST");
        sheet.text(1718, 190, 900, 60, INK, &self.estimate);
        sheet.text(
            72,
            305,
            1540,
            36,
            INK,
            &format!(
                "{}U   /   {}U occupied   /   {}U free",
                d.size,
                d.used(),
                d.size - d.used()
            ),
        );
        sheet.text(
            1720,
            305,
            898,
            36,
            INK,
            &format!("Equipment    ·    {} devices", d.devices.len()),
        );
        let mut fronts = BTreeMap::new();
        for n in (1..=d.size).rev() {
            let y = TOP + UNIT * u32::from(d.size - n);
            let pos = d.at(n);
            for x in [72, 1580] {
                sheet.rect(x, y, 92, UNIT - 4, PANEL);
                sheet.text(
                    x + 22,
                    y + 80,
                    70,
                    38,
                    if pos.is_some() { INK } else { SOFT },
                    &format!("{n:02}"),
                );
            }
            let Some(part) = pos else {
                sheet.rect(170, y, 1404, UNIT - 4, 0x101217);
                for x in [198, 1536] {
                    sheet.rect(x, y + 60, 10, 10, 0x373c46);
                }
                continue;
            };
            let item = &part.item;
            if n != part.start + item.height - 1 {
                continue;
            }
            let height = UNIT * u32::from(item.height) - 4;
            sheet.rect(170, y, 1404, height, 0x111318);
            let frame = fronts.entry(item).or_insert_with(|| {
                let m = self.models.get(item)?;
                let mesh = Mesh::hardware(m, self.game.as_deref(), true, item.cassettes).ok()?;
                let img = mesh.plan_front(item.height).ok()?;
                let mut scaled = image::imageops::resize(
                    &img,
                    1404,
                    height,
                    image::imageops::FilterType::Lanczos3,
                );
                for px in scaled.pixels_mut() {
                    let a = u16::from(px.0[3]);
                    for c in &mut px.0[..3] {
                        *c = ((u16::from(*c) * a + 127) / 255) as u8;
                    }
                }
                let size = tiny_skia::IntSize::from_wh(scaled.width(), scaled.height())?;
                Pixmap::from_vec(scaled.into_raw(), size)
            });
            if let Some(image) = frame {
                sheet.canvas.draw_pixmap(
                    170,
                    (y + (height - image.height()) / 2) as i32,
                    image.as_ref(),
                    &Default::default(),
                    Transform::identity(),
                    None,
                );
            } else {
                sheet.text(
                    212,
                    y + height / 2 + 12,
                    1300,
                    36,
                    SOFT,
                    &format!("{}    /    No preview", item.name),
                );
            }
            sheet.rect(1720, y, 896, height, PANEL);
            sheet.rect(
                1720,
                y,
                6,
                height,
                if part.fixed { 0xe0b448 } else { 0x0792f1 },
            );
            let mid = y + height / 2;
            let range = if n == part.start {
                format!("U{n:02}")
            } else {
                format!("U{n:02}–{:02}", part.start)
            };
            sheet.text(1754, mid - 6, 156, 34, BLUE, &range);
            sheet.text(1910, mid - 6, 680, 39, INK, part.label());
            let mut detail = if !part.local_name.is_empty() {
                item.name.clone()
            } else {
                format!("{}   ·   {}", item.kind, pretty_id(&item.source))
            };
            if item.tray() {
                detail = format!("MPO-T6   ·   {}", item.ports());
            }
            if part.fixed {
                detail.push_str("   ·   Fixed");
            }
            sheet.text(1754, mid + 40, 830, 29, SOFT, &detail);
        }
        sheet.text(
            72,
            TOP + body + 96,
            1500,
            32,
            SOFT,
            "NORYX   /   Uptime Tools     ·     Rack Studio",
        );
        sheet.text(
            1720,
            TOP + body + 96,
            892,
            32,
            SOFT,
            "Connection side    /    U01 at bottom",
        );
        Ok(sheet)
    }
    fn save(
        &self,
        folder: &std::path::Path,
        modes: &BTreeSet<View>,
        current: Camera,
        aspect: f32,
    ) -> Result<Vec<PathBuf>> {
        ensure!(!modes.is_empty(), "Choose a view.");
        ensure!(folder.is_dir(), "Choose an existing folder.");
        let name: String = self
            .design
            .name
            .chars()
            .take(64)
            .map(|c| {
                if c.is_alphanumeric() || matches!(c, '-' | ' ') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let stamp = chrono::Local::now()
            .format("%Y-%m-%d %H-%M-%S-%3f")
            .to_string();
        let scene = modes
            .iter()
            .any(|m| *m != View::Designer)
            .then(|| self.scene())
            .transpose()?;
        let mut pending = Vec::with_capacity(modes.len());
        for &mode in modes {
            let path = folder.join(format!("Rack - {name} - {stamp} - {}.png", mode.name()));
            ensure!(!path.try_exists()?, "File already exists. Retry export.");
            let canvas = self.output(mode, current, aspect, scene.as_ref())?;
            pending.push((Self::stage_png(folder, canvas)?, path));
        }
        let mut paths = Vec::with_capacity(pending.len());
        for (tmp, path) in pending {
            tmp.persist_noclobber(&path).with_context(|| {
                format!(
                    "{} files saved. Cannot write {}",
                    paths.len(),
                    path.display()
                )
            })?;
            paths.push(path);
        }
        Ok(paths)
    }
    fn stage_png(parent: &std::path::Path, canvas: Pixmap) -> Result<tempfile::NamedTempFile> {
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        image::write_buffer_with_format(
            tmp.as_file_mut(),
            canvas.data(),
            canvas.width(),
            canvas.height(),
            image::ExtendedColorType::Rgba8,
            image::ImageFormat::Png,
        )?;
        tmp.as_file().sync_all()?;
        Ok(tmp)
    }
}

impl Manager {
    pub(super) fn export_plan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.planner.exporting || self.planner.output.is_empty() {
            return;
        }
        let modes = self.planner.output.clone();
        let current = if self.planner.scene {
            self.explorer.camera
        } else {
            Camera::default()
        };
        let aspect = self.explorer.rack_aspect();
        self.planner.export_dialog = false;
        let plan = Plan::from_planner(&self.planner, self.discovery.game.clone());
        let dest = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Export PNGs here".into()),
        });
        self.planner.exporting = true;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = match dest.await {
                Ok(Ok(Some(paths))) if paths.len() == 1 => Some(
                    cx.background_spawn(
                        async move { plan.save(&paths[0], &modes, current, aspect) },
                    )
                    .await,
                ),
                Ok(Err(e)) => Some(Err(e)),
                _ => None,
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.planner.exporting = false;
                if let Some(result) = result {
                    let note = match result {
                        Ok(paths) => {
                            if let Some(first) = paths.first() {
                                cx.reveal_path(first);
                            }
                            Notification::success(format!("Exported {} PNG file(s)", paths.len()))
                        }
                        Err(e) => Notification::error(format!("{e:#}")),
                    };
                    this.notify(note.title("Rack Studio PNG"), window, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}
#[cfg(test)]
mod tests {
    use super::{BTreeMap, Item, Model, Plan, Result, TOP, UNIT, WIDTH, data};
    use anyhow::Context;
    #[test]
    #[ignore = "Installed catalog and GPU"]
    fn rack_gallery_views() -> Result<()> {
        let dir = tempfile::tempdir_in(std::env::var("NORYX_TEST_ROOT")?)?;
        let game = std::path::PathBuf::from(std::env::var("NORYX_TEST_GAME")?);
        let p = crate::explorer::products::read(&game, dir.path())?;
        let m = p
            .models
            .iter()
            .find(|m| m.category == "Server" && m.units == Some(1) && m.preview().is_some())
            .context("No server")?;
        let item = Item::from(&p, m).context("Not mountable")?;
        let mut design = data::Design::empty(1);
        design.resize(4)?;
        design.place(2, item.clone(), None)?;
        let plan = Plan {
            design,
            project: "GPU".into(),
            estimate: "Test".into(),
            game: Some(game),
            models: BTreeMap::from([(item, m.clone())]),
        };
        let mesh = plan.scene()?;
        let gallery = plan.output(super::View::Gallery, Default::default(), 1.25, Some(&mesh))?;
        assert_eq!(gallery.width(), WIDTH + 2820);
        assert!(gallery.height() >= 3300);
        Ok(())
    }
    #[test]
    fn labelled_png_roundtrip() -> Result<()> {
        let dir = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
        let mut design = data::Design::empty(1);
        design.resize(4)?;
        let p = crate::explorer::products::source(dir.path());
        let m = Model::from_row(
            &serde_json::json!({"id":"fixture","u_size":2}),
            "Server",
            None,
        )?;
        design.place(2, Item::from(&p, &m).context("Fixture")?, None)?;
        design.rename_device(2, "API • 02")?;
        let make = || Plan {
            design: design.clone(),
            project: "Planning".into(),
            estimate: "$1,200".into(),
            models: BTreeMap::new(),
            game: None,
        };
        let modes = std::collections::BTreeSet::from([super::View::Designer]);
        let out = make()
            .save(dir.path(), &modes, Default::default(), 1.)?
            .remove(0);
        let img = image::open(&out)?.to_rgba8();
        assert_eq!(img.dimensions(), (WIDTH, TOP + 4 * UNIT + 156));
        assert!(
            img.enumerate_pixels()
                .any(|(x, y, p)| x > 1910 && y > TOP + UNIT && y < TOP + 2 * UNIT && p[0] > 210)
        );
        assert!(
            make()
                .save(dir.path(), &Default::default(), Default::default(), 1.)
                .is_err()
        );
        let mixed = std::collections::BTreeSet::from([super::View::Designer, super::View::Front]);
        assert!(
            make()
                .save(dir.path(), &mixed, Default::default(), 1.)
                .is_err()
        );
        assert_eq!(std::fs::read_dir(dir.path())?.count(), 1);
        Ok(())
    }
}
