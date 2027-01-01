//! Carbon R2. The visible SVG region, slot artwork, hit testing and the
//! hover card all use one shared projection in logical window pixels.
mod vector;
use super::*;
use crate::plan::rack::floor::{Anchor, Plan};

const EMPTY: u32 = 0x92929c;
const BLOCKED: u32 = 0xe95764;
const FREE: u32 = 0x2ccc88;
const SELECTED: u32 = ACCENT;
const THRESHOLD: f32 = 4.;
type XY = Point<f32>;

pub(super) struct FloorMap {
    public_021: bool,
    extent: XY,
    plan: &'static Plan,
    bounds: [f32; 4],
    art: vector::Artwork,
    camera: Camera,
    hover: Option<XY>,
    press: Option<Press>,
}

struct Press {
    start: XY,
    offset: XY,
    dragging: bool,
    anchor: Option<usize>,
}
#[derive(Clone, Copy, Default)]
struct Camera {
    offset: XY,
    level: i8,
}
impl Camera {
    fn zoom(&mut self, step: i8, cursor: XY, center: XY) {
        let next = (self.level + step).clamp(-2, 14);
        let ratio = 1.25_f32.powi(i32::from(next - self.level));
        let relative = cursor - center;
        self.offset = relative - (relative - self.offset) * ratio;
        self.level = next;
    }
}
#[derive(Clone, Copy)]
struct Projection {
    origin: XY,
    extent: XY,
    units: f32,
    min: XY,
}
impl Projection {
    fn new(map: &FloorMap, extent: XY) -> Self {
        let [x, y, w, h] = map.bounds;
        let scale = ((extent.x - 24.) / w).min((extent.y - 104.).max(40.) / h)
            * 1.25_f32.powi(i32::from(map.camera.level));
        let image = point(w * scale, h * scale);
        Self {
            origin: (extent - image) * 0.5 + map.camera.offset,
            extent: image,
            units: scale,
            min: point(x, y),
        }
    }
    fn rect(self, anchor: &Anchor) -> (XY, XY) {
        let [x, y, r, b] = anchor.hitbox;
        (
            self.origin + (point(x, y) - self.min) * self.units,
            point(r - x, b - y) * self.units,
        )
    }
    fn hit(self, plan: &Plan, at: XY) -> Option<usize> {
        plan.anchors().position(|a| {
            let (o, s) = self.rect(a);
            at.x >= o.x && at.y >= o.y && at.x < o.x + s.x && at.y < o.y + s.y
        })
    }
}
impl FloorMap {
    pub(super) fn load(plan: &'static Plan, engine: &str) -> Result<Self> {
        ensure!(
            matches!(engine, "0.2.1" | "0.2.2"),
            "Rack locations have not been verified for Uptime {engine}. No hardware was purchased."
        );
        let data = match plan.site_id.as_str() {
            "garage" => include_str!(concat!(env!("OUT_DIR"), "/garage.svg")),
            "basement" => include_str!(concat!(env!("OUT_DIR"), "/basement.svg")),
            "small_colo" => include_str!(concat!(env!("OUT_DIR"), "/small_colo.svg")),
            "small_campus" => include_str!(concat!(env!("OUT_DIR"), "/small_campus.svg")),
            _ => anyhow::bail!("No built-in map for this site. Choose another snapshot."),
        };
        let bounds = plan.view_box()?;
        let art = vector::Artwork::load(data, bounds)?;
        Ok(Self {
            plan,
            art,
            bounds,
            public_021: engine == "0.2.1",
            extent: XY::default(),
            camera: Camera::default(),
            hover: None,
            press: None,
        })
    }
    fn release(&mut self, projection: Projection, at: XY) -> Option<usize> {
        let press = self.press.take()?;
        if press.dragging || moved(press.start, at) {
            return None;
        }
        self.hover = Some(at);
        press
            .anchor
            .filter(|&index| projection.hit(self.plan, at) == Some(index))
    }
    fn motion(&mut self, at: XY, left: bool) {
        if !left {
            self.press = None;
        }
        if let Some(press) = &mut self.press {
            press.dragging |= moved(press.start, at);
            if press.dragging {
                self.camera.offset = press.offset + (at - press.start);
            }
        } else {
            self.hover = Some(at);
        }
    }
}
fn moved(from: XY, to: XY) -> bool {
    let delta = to - from;
    delta.x * delta.x + delta.y * delta.y >= THRESHOLD * THRESHOLD
}
fn local(origin: Point<Pixels>, p: Point<Pixels>) -> XY {
    point(f32::from(p.x - origin.x), f32::from(p.y - origin.y))
}
fn color(target: Option<&Target>, chosen: &BTreeSet<u64>) -> u32 {
    match target {
        None => EMPTY,
        Some(t) if t.blocked.is_some() => BLOCKED,
        Some(t) if chosen.contains(&t.id) => SELECTED,
        Some(_) => FREE,
    }
}
// Marker and hover card always use the same status, even on a light UI.
fn rack_fill(tone: u32) -> u32 {
    match tone {
        SELECTED => SELECTED,
        FREE => 0x133328,
        BLOCKED => 0x3c2028,
        _ => 0x28282f,
    }
}
fn rack_text(tone: u32) -> u32 {
    if tone == SELECTED { 0x121214 } else { 0xefeff1 }
}
fn location(a: &Anchor) -> String {
    let name = a.floor_slot.map_or_else(
        || format!("Fixed · {}", a.svg_id),
        |id| format!("Slot {id}"),
    );
    format!("AZ {}   ·   {name}", a.az_id)
}
fn tooltip(a: &Anchor, t: Option<&Target>, selected: bool) -> (String, String, String) {
    let Some(t) = t else {
        return (
            location(a),
            "No rack   ·   Capacity and occupancy unavailable".into(),
            "No installed rack. Install one in Uptime first.".into(),
        );
    };
    let used = t
        .occupied
        .map_or_else(|| "Unknown occupancy".into(), |u| format!("{u}U occupied"));
    let status = t.blocked.clone().unwrap_or_else(|| {
        let mut s = if selected {
            "Selected. Click to remove."
        } else {
            "Compatible. Click to select."
        }
        .to_string();
        if !t.kept.is_empty() {
            s.push_str(&format!(
                " {} preinstalled devices stay in place.",
                t.kept.len()
            ));
        }
        s
    });
    (
        format!("{}   ·   #{}", t.name, t.id),
        format!("{}   ·   {}U   ·   {used}", location(a), t.size),
        status,
    )
}

impl State {
    fn toggle_anchor(&mut self, projection: Projection, at: XY) {
        let Some(map) = self.floor.as_mut() else {
            return;
        };
        if self.focus_targets {
            map.press = None;
            return;
        }
        let Some(index) = map.release(projection, at) else {
            return;
        };
        let Some(a) = map.plan.anchors().nth(index) else {
            return;
        };
        let Some(t) = self
            .targets
            .iter()
            .find(|t| t.anchor == Some(a.svg_id.as_str()) && t.blocked.is_none())
        else {
            return;
        };
        if !self.chosen.remove(&t.id) {
            self.chosen.insert(t.id);
        }
        self.message.clear();
    }
}

fn marker_label(a: &Anchor) -> String {
    a.floor_slot.map_or_else(
        || {
            if a.svg_id.contains("Internet") {
                "I"
            } else if a.svg_id.contains("Gateway") {
                "G"
            } else if a.svg_id.contains("Fibre") {
                "F"
            } else {
                ""
            }
            .into()
        },
        |id| format!("{id:02}"),
    )
}

// Project local vector details onto the already rotated floor hitbox.
fn detail_rect(yaw: f32, fixed: bool, mut rect: [f32; 4]) -> [f32; 4] {
    let angle = if fixed { 180. } else { 270. };
    for _ in 0..(((angle - yaw) / 90.).round() as i32).rem_euclid(4) {
        let [x, y, w, h] = rect;
        rect = [1. - y - h, x, h, w];
    }
    rect
}
fn marker(a: &Anchor, size: XY, tone: u32, sprite: Arc<RenderImage>) -> Div {
    let short = size.x.min(size.y);
    let mut tile = div()
        .absolute()
        .w(px(size.x))
        .h(px(size.y))
        .flex()
        .justify_center()
        .items_center()
        .child(
            img(sprite)
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Fill),
        );
    if a.svg_id == "WallRack" {
        if short > 42. {
            tile = tile.child(
                div()
                    .absolute()
                    .right(px(size.x + 8.))
                    .w(px(90.))
                    .flex()
                    .flex_col()
                    .items_end()
                    .text_color(rgb(0xefeff1))
                    .text_size(px(13.))
                    .child("Wall rack")
                    .child("4U"),
            );
        }
        return tile;
    }
    let label = marker_label(a);
    let font = (short * 0.38)
        .max(if short >= 21. { 9. } else { 0. })
        .min(size.x * 1.02 / label.len().max(1) as f32)
        .min(32.);
    if font >= 9. {
        tile = tile
            .text_color(rgb(rack_text(tone)))
            .text_size(px(font))
            .line_height(px(font * 1.1))
            .font_weight(FontWeight::BOLD)
            .child(label);
    }
    tile
}

impl FloorMap {
    // 0.2.1 shares the 262 slot centers. Only the AZ-3 front direction changed.
    fn facing(&self, a: &Anchor) -> f32 {
        if self.public_021
            && self.plan.site_id == "small_campus"
            && a.az_id == 3
            && matches!(a.floor_slot, Some(128..=191))
        {
            (a.yaw_deg + 180.).rem_euclid(360.)
        } else {
            a.yaw_deg
        }
    }
    pub(super) fn focus(&mut self) {
        self.camera = Camera::default();
        self.hover = None;
        self.press = None;
    }
    pub(super) fn position(&self, t: &Target) -> String {
        self.plan
            .anchors()
            .find(|a| Some(a.svg_id.as_str()) == t.anchor)
            .map(|a| {
                a.floor_slot.map_or_else(
                    || format!("Fixed · {}", a.svg_id),
                    |n| format!("Slot {n:02}"),
                )
            })
            .unwrap_or_else(|| "Unmapped".into())
    }
}

// The synthetic Campus uses the same fit projection and status rules as a loaded save.
#[cfg(any(test, all(windows, feature = "dev-build")))]
fn campus_example() -> Result<State> {
    let plan = crate::plan::rack::floor::lookup("small_campus")?;
    let mut scene = State {
        step: Step::Racks,
        source: Some(PathBuf::from("synthetic")),
        floor: Some(FloorMap::load(plan, "0.2.2")?),
        ..Default::default()
    };
    for anchor in plan.anchors() {
        let Some(slot) = anchor.floor_slot else {
            continue;
        };
        let bay = slot % 64;
        if !matches!(bay, 0..=11 | 16..=25 | 32..=37 | 48..=51) {
            continue;
        }
        let occupied = matches!(bay, 0..=3 | 16..=18 | 32..=33);
        let id = scene.targets.len() as u64 + 101;
        if matches!(bay, 6 | 7) {
            scene.chosen.insert(id);
        }
        scene.targets.push(Target {
            id,
            name: format!("Compute {}-{:02}", anchor.az_id, bay + 1),
            az: anchor.az_id,
            size: 42,
            anchor: Some(&anchor.svg_id),
            occupied: Some(if occupied { 24 } else { 0 }),
            kept: Vec::new(),
            matched: BTreeSet::new(),
            blocked: occupied.then(|| "Rack already contains installed hardware.".into()),
        });
    }
    Ok(scene)
}

impl Manager {
    #[cfg(all(windows, feature = "dev-build"))]
    pub(in crate::presentation) fn audit_floor(&mut self) -> Result<()> {
        self.planner.reset_pick();
        self.planner.stage = Stage::Placement;
        self.planner.placement = campus_example()?;
        Ok(())
    }
    pub(super) fn floor_picker(&self, window: &Window, cx: &Context<Self>) -> Div {
        let p = &self.planner.placement;
        let Some(map) = &p.floor else {
            return div().child(self.ui.meta("Map unavailable. Check this snapshot again."));
        };
        let ui = self.ui;
        let site = match map.plan.site_id.as_str() {
            "garage" => "Garage",
            "basement" => "Basement",
            "small_colo" => "Data Center",
            "small_campus" => "Campus",
            _ => "Floor plan",
        };
        let mut actions = div().flex().gap_1().items_center();
        for (id, label, step) in [
            ("floor-minus", "−", -1),
            ("floor-plus", "+", 1),
            ("floor-fit", "Fit", 0),
        ] {
            actions = actions.child(
                ui.button_variant(
                    id,
                    if step == 0 { label } else { "" },
                    noryx_ui::ButtonVariant::Ghost,
                    noryx_ui::ControlSize::XSmall,
                    true,
                )
                .h(px(26.))
                .px_1()
                .when(step != 0, |button| {
                    button.w(px(26.)).child(
                        noryx_ui::icons::Icon::new(if step < 0 {
                            noryx_ui::icons::IconName::ZoomOut
                        } else {
                            noryx_ui::icons::IconName::ZoomIn
                        })
                        .size(14.),
                    )
                })
                .debug_selector(move || id.into())
                .on_click(cx.listener(move |v, _, _, cx| {
                    if let Some(m) = &mut v.planner.placement.floor {
                        if step == 0 {
                            m.camera = Camera::default();
                        } else {
                            m.camera.zoom(step, XY::default(), XY::default());
                        }
                        m.hover = None;
                        m.press = None;
                        cx.notify();
                    }
                })),
            );
        }
        let title = div()
            .flex()
            .gap_2()
            .items_center()
            .child(
                ui.label(site, TEXT, FONT_BODY)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(ui.meta(format!(
                "{} compatible",
                p.targets.iter().filter(|t| t.blocked.is_none()).count()
            )))
            .child(ui.meta(format!(
                "{:.0}%",
                100. * 1.25_f32.powi(i32::from(map.camera.level))
            )))
            .child(actions);
        let mut legend = div().flex().flex_wrap().gap_3().items_center();
        for (tone, name) in [
            (FREE, "Available"),
            (SELECTED, "Selected"),
            (BLOCKED, "Blocked"),
            (EMPTY, "No rack"),
        ] {
            legend = legend.child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(div().size(px(11.)).rounded_sm().bg(rgb(tone)))
                    .child(ui.meta(name)),
            );
        }
        let note = if p.focus_targets {
            "Selected racks highlighted   ·   Review positions before checking"
        } else {
            "Click racks to select   ·   Drag to pan   ·   Scroll to zoom"
        };
        let wh = if map.extent.x > 0. {
            map.extent
        } else {
            point(
                (f32::from(window.viewport_size().width) - sidebar_width_for_map(window) - 24.)
                    .max(260.),
                (f32::from(window.viewport_size().height) - 235.).max(220.),
            )
        };
        let panel = || {
            div()
                .bg(ui.rgb(BG))
                .rounded(px(8.))
                .border_1()
                .border_color(ui.rgb(BORDER))
                .py_1()
                .px_2()
        };
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .rounded(px(8.))
            .child(self.map_surface(map, wh, window.scale_factor(), cx))
            .child(map_corners(ui.rgb(SIDEBAR)))
            .child(
                div()
                    .absolute()
                    .top_2()
                    .left_2()
                    .right_2()
                    .flex()
                    .justify_center()
                    .child(panel().occlude().child(title)),
            )
            .child(
                div()
                    .absolute()
                    .bottom_2()
                    .left_2()
                    .right_2()
                    .flex()
                    .justify_center()
                    .child(
                        panel()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .items_center()
                            .child(legend)
                            .child(ui.meta(note)),
                    ),
            )
    }
    fn map_surface(
        &self,
        map: &FloorMap,
        wh: XY,
        dpi: f32,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = &self.planner.placement;
        let ui = self.ui;
        let projection = Projection::new(map, wh);
        let origin = std::rc::Rc::new(std::cell::Cell::new(Point::<Pixels>::default()));
        let cache = origin.clone();
        let owner = cx.weak_entity();
        let measured = map.extent;
        let down = origin.clone();
        let motion = origin.clone();
        let exit = origin.clone();
        let up = origin.clone();
        let mut scene = div()
            .id("rack-floor")
            .debug_selector(|| "rack-floor".into())
            .relative()
            .overflow_hidden()
            .flex_none()
            .rounded(px(8.))
            .absolute()
            .inset_0()
            .cursor(if map.press.is_some() {
                gpui::CursorStyle::ClosedHand
            } else {
                gpui::CursorStyle::OpenHand
            })
            .bg(rgb(0x121214))
            .child(
                canvas(
                    move |b, _, cx| {
                        cache.set(b.origin);
                        let next = point(f32::from(b.size.width), f32::from(b.size.height));
                        if next != measured && next.x > 0. && next.y > 0. {
                            cx.defer(move |cx| {
                                let _ = owner.update(cx, |v, cx| {
                                    if let Some(m) = &mut v.planner.placement.floor
                                        && m.extent != next
                                    {
                                        m.extent = next;
                                        m.press = None;
                                        m.hover = None;
                                        cx.notify();
                                    }
                                });
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(
                map.art
                    .background(projection, wh, dpi, cx)
                    .when(p.focus_targets, |v| v.opacity(0.32)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |v, e: &MouseDownEvent, _, cx| {
                    if let Some(m) = &mut v.planner.placement.floor {
                        let at = local(down.get(), e.position);
                        m.press = Some(Press {
                            start: at,
                            offset: m.camera.offset,
                            dragging: false,
                            anchor: projection.hit(m.plan, at),
                        });
                        m.hover = None;
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |v, e: &MouseMoveEvent, _, cx| {
                if let Some(m) = &mut v.planner.placement.floor {
                    m.motion(
                        local(motion.get(), e.position),
                        e.pressed_button == Some(MouseButton::Left),
                    );
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |v, e: &MouseUpEvent, _, cx| {
                    v.planner
                        .placement
                        .toggle_anchor(projection, local(up.get(), e.position));
                    cx.notify();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|v, _, _, cx| {
                    if let Some(m) = &mut v.planner.placement.floor
                        && m.press.take().is_some()
                    {
                        cx.notify();
                    }
                }),
            )
            .on_hover(cx.listener(move |v, inside, window, cx| {
                let at = local(exit.get(), window.mouse_position());
                if !inside
                    && (at.x < 0. || at.y < 0. || at.x >= wh.x || at.y >= wh.y)
                    && let Some(m) = &mut v.planner.placement.floor
                    && m.hover.take().is_some()
                {
                    cx.notify();
                }
            }))
            .on_scroll_wheel(cx.listener(move |v, e: &ScrollWheelEvent, _, cx| {
                cx.stop_propagation();
                let delta = e.delta.pixel_delta(px(16.)).y;
                if let Some(m) = &mut v.planner.placement.floor
                    && delta != px(0.)
                {
                    let at = local(origin.get(), e.position);
                    m.camera
                        .zoom(if delta > px(0.) { 1 } else { -1 }, at, wh * 0.5);
                    m.hover = Some(at);
                    m.press = None;
                    cx.notify();
                }
            }));
        let hover = map.hover.and_then(|at| projection.hit(map.plan, at));
        let by_anchor = p
            .targets
            .iter()
            .enumerate()
            .filter_map(|(i, t)| Some((t.anchor?, (i, t))))
            .collect::<BTreeMap<_, _>>();
        let mut tip = None;
        for (i, a) in map.plan.anchors().enumerate() {
            let (o, s) = projection.rect(a);
            let entry = by_anchor.get(a.svg_id.as_str()).copied();
            let target = entry.map(|(_, t)| t);
            let shade = color(target, &p.chosen);
            let selector = entry.map_or_else(
                || format!("floor-{}", a.svg_id),
                |(j, _)| format!("placement-target-{j}"),
            );
            if o.x + s.x < 0. || o.y + s.y < 0. || o.x >= wh.x || o.y >= wh.y {
                continue;
            }
            // Snap the texture as a whole, keeping all vector details on the same grid.
            let origin = point((o.x * dpi).round() / dpi, (o.y * dpi).round() / dpi);
            let s = point(
                (s.x * dpi).round().max(1.) / dpi,
                (s.y * dpi).round().max(1.) / dpi,
            );
            let glyph = vector::Glyph::new(a, map.facing(a), s * dpi, shade, hover == Some(i));
            let marker = marker(a, s, shade, map.art.sprite(glyph))
                .left(px(origin.x))
                .top(px(origin.y))
                .debug_selector(move || selector.clone())
                .when(p.focus_targets && shade != SELECTED, |v| v.opacity(0.22))
                .when(p.focus_targets && shade == SELECTED, |v| {
                    v.rounded(px(s.x.min(s.y) * 0.085)).shadow_lg()
                });
            scene = scene.child(marker);
            if hover == Some(i) {
                tip = Some((shade, tooltip(a, target, shade == SELECTED)));
                if !p.focus_targets && map.press.is_none() && (shade == SELECTED || shade == FREE) {
                    scene = scene.cursor_pointer();
                }
            }
        }
        if let (Some((tone, (title, stats, status))), Some(at)) = (tip, map.hover) {
            let ink = rgb(rack_text(tone));
            let width = 360_f32.min(wh.x - 12.);
            let left = if at.x + width + 18. < wh.x {
                at.x + 12.
            } else {
                (at.x - width - 12.).max(6.)
            };
            let top = if at.y + 145. < wh.y {
                at.y + 12.
            } else {
                (at.y - 138.).max(6.)
            };
            scene = scene.child(
                div()
                    .absolute()
                    .debug_selector(|| "rack-map-tooltip".into())
                    .left(px(left))
                    .top(px(top))
                    .w(px(width))
                    .rounded_md()
                    .shadow_lg()
                    .p_3()
                    .bg(rgb(rack_fill(tone)))
                    .border_1()
                    .border_color(rgb(tone))
                    .child(
                        ui.label(title, TEXT, FONT_BODY)
                            .text_color(ink)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(ui.meta(stats).text_color(ink))
                    .child(
                        ui.label(status, TEXT, FONT_META)
                            .text_color(ink)
                            .font_weight(FontWeight::SEMIBOLD)
                            .mt_1(),
                    ),
            );
        }
        scene
    }
}

// GPUI clips children to a rectangle. Mask the outer corners after all
// zoomable layers so the map edge stays fixed in window coordinates.
fn map_corners(color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            for (origin, sx, sy) in [
                (bounds.origin, 1., 1.),
                (bounds.top_right(), -1., 1.),
                (bounds.bottom_left(), 1., -1.),
                (bounds.bottom_right(), -1., -1.),
            ] {
                let mut path = gpui::PathBuilder::fill();
                path.move_to(origin);
                for n in 0..=12 {
                    let t = std::f32::consts::FRAC_PI_2 * n as f32 / 12.;
                    path.line_to(
                        origin + point(px(8. * sx * (1. - t.sin())), px(8. * sy * (1. - t.cos()))),
                    );
                }
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .absolute()
    .inset_0()
}
#[cfg(test)]
mod tests {
    use super::{
        BLOCKED, BTreeSet, EMPTY, FREE, FloorMap, Press, Projection, Result, Target, color, point,
        tooltip,
    };
    #[test]
    fn garage_and_campus_vectors_match_their_slots() -> Result<()> {
        for (site, zone) in [("garage", 1), ("small_campus", 3)] {
            let plan = crate::plan::rack::floor::lookup(site)?;
            let mut map = FloorMap::load(plan, "0.2.1")?;
            let area = point(1560., 790.);
            let (i, a) = plan
                .anchors()
                .enumerate()
                .find(|(_, a)| a.floor_slot.is_some() && a.az_id == zone)
                .unwrap();
            let slot = a.floor_slot.unwrap();
            let changed = plan
                .anchors()
                .filter(|pos| map.facing(pos).rem_euclid(360.) != pos.yaw_deg.rem_euclid(360.))
                .count();
            assert_eq!(changed, if zone == 3 { 64 } else { 0 });
            assert!(FloorMap::load(plan, "unknown").is_err());
            assert_eq!(super::marker_label(a), format!("{slot:02}"));
            let fit = Projection::new(&map, area);
            let (o, s) = fit.rect(a);
            let cursor = o + s * 0.5;
            assert_eq!(fit.hit(plan, cursor), Some(i));
            for _ in 0..10 {
                map.camera.zoom(1, cursor, area * 0.5);
            }
            let zoom = Projection::new(&map, area);
            assert_eq!(zoom.hit(plan, cursor), Some(i));
            let (_, z) = zoom.rect(a);
            assert!(z.x.min(z.y) > 28.);
            eprintln!("{site} AZ {zone} slot {slot} · fit {s:?} zoom {z:?}");
            let [x, y, w, h] = super::detail_rect(
                map.facing(a),
                false,
                [4. / 90., 5. / 64., 5. / 90., 54. / 64.],
            );
            assert!(x >= 0. && y >= 0. && x + w <= 1. && y + h <= 1.);
            if site == "garage" {
                assert!(x < 0.1 && h > w);
            }
            map.focus();
            assert_eq!(Projection::new(&map, area).rect(a), (o, s));
        }
        Ok(())
    }
    #[test]
    fn campus_hit_and_drag() -> Result<()> {
        let plan = crate::plan::rack::floor::lookup("small_campus")?;
        let mut map = FloorMap::load(plan, "0.2.2")?;
        let viewport = point(1200., 730.);
        let first = Projection::new(&map, viewport);
        let (origin, size) = first.rect(plan.anchors().next().unwrap());
        let center = origin + size * 0.5;
        for _ in 0..10 {
            map.camera.zoom(1, center, viewport * 0.5);
            assert_eq!(Projection::new(&map, viewport).hit(plan, center), Some(0));
        }
        let projection = Projection::new(&map, viewport);
        map.press = Some(Press {
            start: center,
            offset: map.camera.offset,
            dragging: false,
            anchor: Some(0),
        });
        map.motion(center + point(6., 0.), true);
        map.motion(center, true);
        assert!(map.release(projection, center).is_none());
        for (i, a) in plan.anchors().enumerate() {
            let (o, s) = projection.rect(a);
            assert_eq!(projection.hit(plan, o + s * 0.5), Some(i));
        }
        Ok(())
    }
    #[test]
    fn map_colors_and_tooltips() {
        let mut t = Target {
            id: 42,
            name: "Test".into(),
            az: 1,
            size: 42,
            kept: vec![],
            blocked: None,
            matched: BTreeSet::new(),
            occupied: Some(0),
            anchor: Some("slot-0"),
        };
        let mut chosen = BTreeSet::new();
        assert_eq!(color(None, &chosen), EMPTY);
        for (tone, fill, ink) in [
            (EMPTY, 0x28282f, 0xefeff1),
            (FREE, 0x133328, 0xefeff1),
            (BLOCKED, 0x3c2028, 0xefeff1),
            (super::SELECTED, 0x0792f1, 0x121214),
        ] {
            assert_eq!(super::rack_fill(tone), fill);
            assert_eq!(super::rack_text(tone), ink);
        }
        assert_eq!(color(Some(&t), &chosen), FREE);
        chosen.insert(t.id);
        assert_eq!(color(Some(&t), &chosen), 0x0792f1);
        chosen.remove(&t.id);
        assert_eq!(color(Some(&t), &chosen), FREE);
        t.blocked = Some("Reserved".into());
        assert_eq!(color(Some(&t), &chosen), BLOCKED);
        let plan = crate::plan::rack::floor::lookup("small_campus").unwrap();
        let (name, info, reason) = tooltip(plan.anchors().next().unwrap(), Some(&t), false);
        assert!(name.contains("Test") && name.contains("#42"));
        assert!(
            info.contains("Slot 0")
                && info.contains("AZ 1")
                && info.contains("42U")
                && info.contains("0U occupied")
        );
        assert_eq!(reason, "Reserved");
    }
}
