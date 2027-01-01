//! Experimental 3D editing. Only the rail projection of the displayed frame
//! is interactive. The same Design mutations drive the layout and 3D assembly.
use super::*;
use crate::explorer::studio::RackGeometry;
use glam::Vec2;
use std::{cell::Cell, rc::Rc};

mod preview;
type Quad = [Vec2; 4];

#[derive(Default)]
pub(in crate::presentation::planner) struct Spatial {
    pub(in crate::presentation::planner) enabled: bool,
    pub(in crate::presentation::planner) geometry: Option<RackGeometry>,
    pub(in crate::presentation::planner) missing: BTreeSet<u8>,
    hover: Option<u8>,
    press: Option<(u8, Point<Pixels>)>,
    moving: bool,
    catalog: Option<Item>,
    template: Option<usize>,
    preview: preview::Preview,
}
impl Spatial {
    pub(in crate::presentation::planner) fn clear_pointer(&mut self) {
        self.hover = None;
        self.press = None;
        self.moving = false;
        self.catalog = None;
        self.template = None;
    }
    pub(in crate::presentation::planner) fn invalidate(&mut self, cx: &mut Context<Manager>) {
        self.preview.invalidate(cx);
        self.clear_pointer();
        self.geometry = None;
        self.missing.clear();
    }
}
impl Planner {
    pub(in crate::presentation) fn editing_3d(&self) -> bool {
        self.stage == Stage::Designer && self.scene && !self.live && self.spatial.enabled
    }

    fn destination(&self, unit: u8, item: &Item, from: Option<u8>) -> Option<u8> {
        let d = self.book.current();
        let grabbed = self.spatial.press.map_or(unit, |p| p.0);
        let height = d.moving_height(from, item);
        let offset = from.map_or(0, |start| (start + height - 1).saturating_sub(grabbed));
        d.target((unit + offset).min(d.size), height, from)
            .filter(|&low| low <= unit && unit < low + height)
            .or_else(|| d.target(unit, height, from))
    }

    fn action(&self, dragging: bool) -> Option<(&Item, Option<u8>)> {
        if dragging {
            return self.spatial.catalog.as_ref().map(|item| (item, None));
        }
        if self.spatial.moving {
            let d = self.book.current();
            let grabbed = self.spatial.press?.0;
            let device = d.stack(grabbed).map(|g| g.base).or_else(|| d.at(grabbed))?;
            return Some((&device.item, Some(device.start)));
        }
        self.selected.as_ref().map(|item| (item, self.moving))
    }

    pub(in crate::presentation::planner) fn feedback(
        &self,
        dragging: bool,
    ) -> Option<(u8, u8, u32, String)> {
        let d = self.book.current();
        let u = self
            .menu
            .map(|m| m.0)
            .or(self.spatial.hover)
            .or(self.last_placed)?;
        let device = d.at(u);
        if let Some(i) = if dragging {
            self.spatial.template
        } else {
            self.batch.template
        } {
            let t = &self.book.templates[i];
            let low = d.template_start(t, u);
            return Some((
                low.unwrap_or(u),
                t.span(),
                if low.is_some() { 0x2ccc88 } else { 0xe95764 },
                t.name.clone(),
            ));
        }
        let picking = self.spatial.hover.is_some() && self.menu.is_none();
        if picking
            && let Some((item, from)) = self.action(dragging)
            && (dragging || self.spatial.moving || device.is_none())
        {
            let stack = from.and_then(|start| d.stack(start));
            let height = stack.map_or(item.height, |g| g.height);
            if let Some(low) = self.destination(u, item, from) {
                return Some((
                    low,
                    height,
                    0x2ccc88,
                    format!(
                        "{}  ·  {}",
                        if from.is_some() { "Move" } else { "Place" },
                        stack.map_or_else(|| item.name.clone(), |g| g.label())
                    ),
                ));
            }
            let height = height.min(d.size);
            let offset = from
                .zip(self.spatial.press)
                .map_or(0, |(low, (grabbed, _))| grabbed.saturating_sub(low));
            let start = if from.is_some() {
                u.saturating_sub(offset)
            } else {
                u.saturating_sub(height - 1)
            };
            return Some((
                start.clamp(1, d.size - height + 1),
                height,
                0xe95764,
                format!("No free {height}U span here"),
            ));
        }
        if let Some(device) = device {
            if let Some(g) = d.stack(u)
                && (self.menu.is_none() || self.batch.picked.len() != 1)
            {
                return Some((
                    g.base.start,
                    g.height,
                    ACCENT,
                    format!("{}   ·   Right-click to edit", g.label()),
                ));
            }
            let suffix = if device.fixed {
                "   ·   Fixed"
            } else {
                "   ·   Right-click to edit"
            };
            Some((
                device.start,
                device.item.height,
                ACCENT,
                format!("{}{suffix}", device.label()),
            ))
        } else {
            Some((u, 1, ACCENT, "Free slot".into()))
        }
    }
}

fn hit(quads: &[Quad], bounds: Bounds<Pixels>, p: Point<Pixels>) -> Option<u8> {
    if !bounds.contains(&p) || bounds.size.width <= px(0.) || bounds.size.height <= px(0.) {
        return None;
    }
    let at = Vec2::new(
        (p.x - bounds.left()) / bounds.size.width,
        (p.y - bounds.top()) / bounds.size.height,
    );
    quads
        .iter()
        .position(|q| (0..4).all(|i| (q[(i + 1) % 4] - q[i]).perp_dot(at - q[i]) >= 0.))
        .map(|i| i as u8 + 1)
}

fn highlight(quads: &[Quad], low: u8, height: u8) -> Option<Quad> {
    let bottom = quads.get(usize::from(low.checked_sub(1)?))?;
    let top = quads.get(usize::from(low.checked_sub(1)?) + usize::from(height.checked_sub(1)?))?;
    Some([top[0], top[1], bottom[2], bottom[3]])
}

// Four corners of the top and bottom, in matching order. A multi-U
// selection has a single continuous shell, without internal seams.
type Volume = [Vec2; 8];
const FACES: [[usize; 4]; 6] = [
    [0, 1, 5, 4],
    [1, 2, 6, 5],
    [2, 3, 7, 6],
    [3, 0, 4, 7],
    [3, 2, 1, 0],
    [4, 5, 6, 7],
];

fn band(rails: &[Vec<Quad>; 2], low: u8, height: u8) -> Option<Volume> {
    let a = highlight(&rails[0], low, height)?;
    let b = highlight(&rails[1], low, height)?;
    Some([a[0], a[1], b[0], b[1], a[3], a[2], b[3], b[2]])
}

fn label_anchor(volume: &Volume, width: f32, height: f32) -> Option<(f32, f32, f32)> {
    let middle = |i: usize| volume[i].lerp(volume[i + 4], 0.5) * Vec2::new(width, height);
    let front = [middle(0), middle(1)];
    let rear = [middle(2), middle(3)];
    let span = |p: [Vec2; 2]| p[1].x - p[0].x;
    let face = if span(front) >= span(rear) {
        front
    } else {
        rear
    };
    // Ease toward the near pair of rails only when the end is edge-on.
    // At the crossover both ends have zero weight, so labels cannot snap.
    let side = if front[0].x < rear[1].x {
        [front[1], rear[0]]
    } else {
        [rear[1], front[0]]
    };
    // A projected ratio keeps the anchoring independent of zoom and DPI.
    let t = (span(face) / (span(side) * 0.35).max(0.001)).clamp(0., 1.);
    let weight = t * t * (3. - 2. * t);
    let a = side[0].lerp(face[0], weight);
    let b = side[1].lerp(face[1], weight);
    let x = a.x.max(0.) + 4.;
    let available = b.x.min(width) - x - 4.;
    if available < 38. {
        return None;
    }
    Some((x, a.lerp(b, (x - a.x) / (b.x - a.x)).y, available))
}

fn paint(bounds: Bounds<Pixels>, volume: &Volume, tone: u32, subtle: bool, window: &mut Window) {
    let points = volume.map(|p| {
        point(
            bounds.left() + bounds.size.width * p.x,
            bounds.top() + bounds.size.height * p.y,
        )
    });
    let mut edges = [[false; 8]; 8];
    let mut draw = |path: gpui::PathBuilder, alpha| {
        if let Ok(path) = path.build() {
            window.paint_path(path, rgba((tone << 8) | alpha));
        }
    };
    for (index, face) in FACES.iter().enumerate() {
        let [a, b, c, _] = face.map(|i| volume[i]);
        let facing = (b - a).perp_dot(c - a) > 0.;
        let mut path = gpui::PathBuilder::fill();
        path.move_to(points[face[0]]);
        for i in 0..4 {
            let from = face[i];
            let to = face[(i + 1) % 4];
            edges[from.min(to)][from.max(to)] |= facing;
            if i < 3 {
                path.line_to(points[to]);
            }
        }
        path.close();
        let opacity = if !facing {
            8
        } else if index >= 4 {
            68
        } else if index % 2 == 1 {
            32
        } else {
            42
        };
        draw(path, if subtle { opacity / 2 } else { opacity });
    }
    // Trace each of the twelve edges once. Keep the hidden edges faint.
    for i in 0..4 {
        for (a, b) in [(i, (i + 1) % 4), (i + 4, (i + 1) % 4 + 4), (i, i + 4)] {
            let visible = edges[a.min(b)][a.max(b)];
            let mut path = gpui::PathBuilder::stroke(px(if visible { 1.5 } else { 1. }));
            path.move_to(points[a]);
            path.line_to(points[b]);
            draw(
                path,
                match (visible, subtle) {
                    (true, false) => 225,
                    (true, true) => 150,
                    (false, false) => 86,
                    (false, true) => 48,
                },
            );
        }
    }
}
impl Manager {
    // Draw the same lower edge as in the 2D grid. Use the displayed camera,
    // including its zoom and pan, even when device labels are switched off.
    pub(in crate::presentation) fn template_limits_3d(&self, scale: f32) -> Option<Div> {
        let s = &self.planner;
        s.template_edit.as_ref()?;
        let (camera, viewport) = self.explorer.displayed?;
        let design = s.book.current();
        let faces = s
            .spatial
            .geometry?
            .annotations(camera, viewport, design.size);
        let mut layer = div().absolute().inset_0().overflow_hidden();
        let mut last_y: Option<f32> = None;
        for (limit, name) in templates::LIMITS {
            let Some(index) = design.template_top().checked_sub(limit) else {
                continue;
            };
            if s.template_stack() && limit > design.template_height() {
                continue;
            }
            let front = faces[0][usize::from(index)];
            let back = faces[1][usize::from(index)];
            let mut corners = [front[3], front[2], back[3], back[2]];
            if s.template_stack() {
                // In the cabinet-free preview, use the actual assembly depth.
                let Some(edge) = s.spatial.geometry?.stack_edge(camera, viewport, index) else {
                    continue;
                };
                corners = edge;
            }
            let tone = templates::capacity_tone(limit, design.template_height());
            layer = layer.child(
                div()
                    .absolute()
                    .inset_0()
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                let points = corners.map(|p| {
                                    point(
                                        bounds.left() + bounds.size.width * p.x,
                                        bounds.top() + bounds.size.height * p.y,
                                    )
                                });
                                for i in 0..4 {
                                    let a = points[i];
                                    let b = points[(i + 1) % 4];
                                    let mut line = gpui::PathBuilder::stroke(px(1.5));
                                    line.move_to(a);
                                    line.line_to(b);
                                    if let Ok(path) = line.build() {
                                        window.paint_path(
                                            path,
                                            rgba((tone << 8) | if a.x < b.x { 235 } else { 72 }),
                                        );
                                    }
                                }
                            },
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .debug_selector(move || format!("limit-3d-{limit}")),
            );
            let anchor = corners.into_iter().max_by(|a, b| a.x.total_cmp(&b.x))?;
            let y = anchor.y * viewport.1 as f32 / scale;
            if !(0.01..0.99).contains(&anchor.y)
                || !(0.0..1.0).contains(&anchor.x)
                || last_y.is_some_and(|prev| (prev - y).abs() < 18.)
            {
                continue;
            }
            last_y = Some(y);
            layer = layer.child(
                div()
                    .absolute()
                    .top(relative(anchor.y))
                    .mt(px(-9.))
                    .left(relative(anchor.x))
                    .ml(px(if anchor.x > 0.72 { -86. } else { 3. }))
                    .rounded_sm()
                    .bg(rgba(0x0b0b10ee))
                    .border_l_2()
                    .border_color(rgb(tone))
                    .px_1()
                    .text_size(px(11.))
                    .line_height(px(18.))
                    .text_color(rgb(0xffffff))
                    .child(format!("{limit}U · {name}")),
            );
        }
        Some(layer)
    }

    // The projected rails are normalized to the frame that is on screen.
    // Keep text upright and avoid intercepting drag, orbit or scroll events.
    pub(in crate::presentation) fn device_labels(&self, scale: f32) -> Option<Div> {
        let s = &self.planner;
        let enabled = s.labels_3d;
        if (!enabled && s.stage != Stage::Designer) || self.explorer.image.is_none() {
            return None;
        }
        let (camera, viewport) = self.explorer.displayed?;
        let geometry = s.spatial.geometry?;
        let design = s.scene_design();
        let faces = geometry.annotations(camera, viewport, design.size);
        let width = viewport.0 as f32 / scale;
        let height = viewport.1 as f32 / scale;
        if width < 48. || height < 36. {
            return None;
        }
        let mut layer = div().absolute().inset_0().overflow_hidden();
        let mut occupied = Vec::new();
        let mut has_mark = false;
        let mut devices = design.devices.iter().collect::<Vec<_>>();
        devices.sort_by_key(|d| (s.stage == Stage::Designer && !s.marked(d.start), d.start));
        for device in devices {
            let start = device.start;
            if s.spatial.missing.contains(&start)
                || (s.stage == Stage::Placement && s.placement.skip(start, device.design_only()))
            {
                continue;
            }
            let stack = design.stack(start).filter(|g| {
                s.stage != Stage::Placement
                    && !g.parts().any(|p| s.spatial.missing.contains(&p.start))
                    && !(s.menu.is_some()
                        && s.batch.picked.len() == 1
                        && g.parts().any(|p| s.batch.picked.contains(&p.start)))
            });
            if stack.is_some_and(|g| g.base.start != start) {
                continue;
            }
            let Some(outline) = band(
                &faces,
                start,
                stack.map_or(device.item.height, |g| g.height),
            ) else {
                continue;
            };
            let marked = s.stage == Stage::Designer && s.marked(start);
            let label = enabled
                .then(|| label_anchor(&outline, width, height))
                .flatten();
            if marked {
                has_mark = true;
                layer = layer.child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| paint(bounds, &outline, ACCENT, false, window),
                    )
                    .absolute()
                    .inset_0(),
                );
            }
            let Some((x, y, available)) = label else {
                continue;
            };
            if y < 8. || y > height - 8. || occupied.iter().any(|py: &f32| (py - y).abs() < 16.) {
                continue;
            }
            occupied.push(y);
            layer = layer.child(
                div()
                    .absolute()
                    .left(relative(x / width))
                    .top(relative(y / height))
                    .mt(px(-7.5))
                    .max_w(px(available.min(248.)))
                    .h(px(15.))
                    .px_1()
                    .rounded_sm()
                    .bg(if marked {
                        rgba(0x004779ee)
                    } else {
                        rgba(0x09090ddb)
                    })
                    .overflow_hidden()
                    .debug_selector({
                        let grouped = stack.is_some();
                        move || {
                            if grouped {
                                format!("model-stack-label-{start}")
                            } else {
                                format!("model-label-{start}")
                            }
                        }
                    })
                    .child(
                        div()
                            .text_size(px(11.))
                            .line_height(px(15.))
                            .text_color(rgb(0xf5f5f7))
                            .truncate()
                            .child(stack.map_or_else(|| device.designer_label(), |g| g.label())),
                    ),
            );
        }
        (has_mark || !occupied.is_empty()).then_some(layer)
    }

    fn rails(&self) -> Option<Vec<Quad>> {
        let (camera, viewport) = self.explorer.displayed?;
        let geometry = self.planner.spatial.geometry?;
        Some(geometry.project(camera, viewport, self.planner.book.current().size))
    }
    pub(super) fn spatial_panel(&self, cx: &Context<Self>) -> Div {
        let s = &self.planner;

        div()
            .flex()
            .flex_col()
            .gap_2()
            .flex_none()
            .min_h_0()
            .w(relative(0.52))
            .child(self.rack_viewport(cx))
            .relative()
            .when(
                s.selected.is_some() || s.batch.template.is_some() || !s.batch.picked.is_empty(),
                |v| {
                    v.child(
                        div().absolute().bottom_2().right_2().child(
                            self.ui
                                .button_variant(
                                    "finish-3d",
                                    "Done",
                                    ButtonVariant::Ghost,
                                    ControlSize::XSmall,
                                    true,
                                )
                                .on_click(cx.listener(|v, _, _, cx| {
                                    v.planner.reset_pick();
                                    cx.notify();
                                })),
                        ),
                    )
                },
            )
    }

    fn spatial_press(&mut self, u: u8, e: &MouseDownEvent, cx: &mut Context<Self>) {
        if e.modifiers.control && e.button == MouseButton::Left {
            self.toggle_pick(u, cx);
            cx.stop_propagation();
            return;
        }
        if e.modifiers.shift || e.modifiers.control {
            return;
        }
        let s = &mut self.planner;
        let device = s.book.current().at(u).map(|d| d.start);
        if e.button == MouseButton::Right {
            if let Some(start) = device {
                self.select_component(start, Some(e.position), cx);
            }
        } else if device.is_some() || s.selected.is_some() || s.batch.template.is_some() {
            s.spatial.press = Some((u, e.position));
            s.spatial.moving = false;
            s.spatial.hover = Some(u);
        } else {
            if !s.batch.picked.is_empty() {
                s.reset_pick();
                cx.notify();
            }
            return;
        }
        cx.stop_propagation();
        cx.notify();
    }
    fn spatial_release(&mut self, unit: Option<u8>, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        let Some((grabbed, _)) = s.spatial.press else {
            return;
        };
        let moving = s.spatial.moving;
        let d = s.book.current();
        let device = d.stack(grabbed).map(|g| g.base).or_else(|| d.at(grabbed));
        let start = device.map(|d| d.start);
        let target = unit.and_then(|u| {
            s.action(false)
                .and_then(|(item, from)| s.destination(u, item, from))
        });
        s.spatial.clear_pointer();
        cx.notify();
        let Some(unit) = unit else {
            return;
        };
        if moving {
            if let (Some(low), Some(old)) = (target, device)
                && !old.fixed
                && old.start != low
            {
                let item = old.item.clone();
                let from = old.start;
                self.design_change(cx, |b| b.edit().place(low, item, Some(from)));
                if self.planner.error.is_none() {
                    self.flash_placement(low, cx);
                }
            }
        } else if unit == grabbed {
            if let Some(start) = start {
                self.select_component(start, None, cx);
            } else if target.is_some() || s.batch.template.is_some() {
                self.place_rack(unit, cx);
            }
        }
    }
    fn spatial_motion(&mut self, unit: Option<u8>, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        let state = &mut s.spatial;
        let before = (state.hover, state.moving);
        if let Some((grabbed, at)) = state.press {
            if event.pressed_button != Some(MouseButton::Left) {
                state.clear_pointer();
            } else if (event.position.x - at.x)
                .abs()
                .max((event.position.y - at.y).abs())
                >= px(4.)
                && s.book.current().at(grabbed).is_some_and(|d| !d.fixed)
            {
                state.moving = true;
            }
        }
        state.hover = unit;
        if before != (state.hover, state.moving) {
            cx.notify();
        }
    }
    pub(in crate::presentation) fn spatial_layer(&self, cx: &Context<Self>) -> Stateful<Div> {
        let quads = Rc::new(self.rails().unwrap_or_default());
        let preview = &self.planner.spatial.preview;
        let mark = self
            .planner
            .feedback(cx.has_active_drag())
            .filter(|(_, _, tone, _)| *tone != ACCENT && !quads.is_empty())
            .and_then(|(u, h, tone, _)| {
                let s = &self.planner;
                let (camera, viewport) = self.explorer.displayed?;
                let faces =
                    s.spatial
                        .geometry?
                        .annotations(camera, viewport, s.book.current().size);
                Some((band(&faces, u, h)?, tone, preview.projecting()))
            });
        let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let measured = bounds.clone();
        let outside = bounds.clone();
        let pick = move |p| hit(&quads, bounds.get(), p);
        let down = pick.clone();
        let context = pick.clone();
        let motion = pick.clone();
        let up = pick.clone();
        let drop_at = pick.clone();
        let mut layer = div()
            .absolute()
            .inset_0()
            .id("edit-rails")
            .debug_selector(|| "edit-rails".into())
            .child(
                canvas(
                    move |b, _, _| measured.set(b),
                    move |b, _, window, _| {
                        if let Some((outline, tone, subtle)) = mark {
                            paint(b, &outline, tone, subtle, window);
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |v, e: &MouseDownEvent, window, cx| {
                    if let Some(u) = down(e.position) {
                        v.focus.focus(window);
                        v.spatial_press(u, e, cx);
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |v, e: &MouseDownEvent, window, cx| {
                    if let Some(u) = context(e.position) {
                        v.focus.focus(window);
                        v.spatial_press(u, e, cx);
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |v, e: &MouseMoveEvent, _, cx| {
                if !cx.has_active_drag() {
                    v.spatial_motion(motion(e.position), e, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |v, e: &MouseUpEvent, _, cx| {
                    v.spatial_release(up(e.position), cx)
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(move |v, e: &MouseUpEvent, _, cx| {
                    if !outside.get().contains(&e.position) && v.planner.spatial.press.is_some() {
                        v.planner.spatial.clear_pointer();
                        cx.notify();
                    }
                }),
            )
            .on_hover(cx.listener(|v, on: &bool, _, cx| {
                if !on && v.planner.spatial.hover.take().is_some() {
                    cx.notify();
                }
            }))
            .on_drag_move::<Drag>(cx.listener(move |v, e: &DragMoveEvent<Drag>, _, cx| {
                let unit = pick(e.event.position);
                let drag = e.drag(cx);
                drag.over_scene.set(unit.is_some());
                let state = &mut v.planner.spatial;
                if unit != state.hover
                    || unit.is_some()
                        && (state.catalog != drag.item || state.template != drag.template)
                {
                    state.hover = unit;
                    state.catalog = unit.and(drag.item.clone());
                    state.template = unit.and(drag.template);
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(move |v, d: &Drag, window, cx| {
                let unit = drop_at(window.mouse_position());
                v.planner.spatial.clear_pointer();
                if let Some(u) = unit
                    && d.from.is_none()
                {
                    d.drop_at(v, u, cx);
                }
                cx.notify();
            }));
        if self.planner.spatial.moving {
            layer = layer.cursor(gpui::CursorStyle::ClosedHand);
        }
        layer
    }
}

#[cfg(test)]
mod tests {
    use super::{Bounds, RackGeometry, band, highlight, hit, label_anchor, point, px, size};

    #[test]
    fn rack_volume_is_a_closed_shell_with_opposite_winding_on_shared_edges() {
        let mut edges = std::collections::BTreeSet::new();
        for face in super::FACES {
            for i in 0..4 {
                assert!(edges.insert((face[i], face[(i + 1) % 4])));
            }
        }
        assert_eq!(edges.len(), 24);
        for &(a, b) in &edges {
            assert!(edges.contains(&(b, a)));
        }
    }

    #[test]
    fn rack_volume_tracks_front_and_rear_rails_through_full_orbit() {
        for size in [4, 12, 24, 42, 48] {
            let frame = RackGeometry::cabinet_fixture(size);
            for pitch in [-0.45, 0.45] {
                for angle in -180i32..=180 {
                    let camera = Camera {
                        yaw: (angle as f32).to_radians(),
                        pitch,
                        zoom: 1.3,
                        pan: [0.02, -0.01],
                        framing: Some([0., 0.]),
                        ..Camera::default()
                    };
                    let faces = frame.annotations(camera, (1280, 920), size);
                    let shape = band(&faces, 2, 2).unwrap();
                    assert!(shape.iter().all(|p| p.is_finite()));
                    let a = highlight(&faces[0], 2, 2).unwrap();
                    let b = highlight(&faces[1], 2, 2).unwrap();
                    assert_eq!(shape, [a[0], a[1], b[0], b[1], a[3], a[2], b[3], b[2]]);
                    if angle.abs() <= 45 {
                        assert_eq!(frame.project(camera, (1280, 920), size), faces[0]);
                    }
                    assert!(band(&faces, size, 2).is_none());
                    if size == 42 {
                        let mid = band(&faces, 20, 3).unwrap();
                        let (x, y, w) = label_anchor(&mid, 1280., 920.).unwrap();
                        assert!(x >= 4. && x + w <= 1280. && y > 0. && y < 920.);
                        if angle.abs() <= 45 || angle.abs() >= 135 {
                            let left = if angle.abs() <= 45 { 0 } else { 2 };
                            let rail = mid[left].lerp(mid[left + 4], 0.5).x * 1280.;
                            assert!((x - rail.max(0.) - 4.).abs() < 0.01);
                        }
                    }
                }
            }
        }
    }
    use crate::explorer::studio::Camera;
    #[test]
    fn projection_picks_actual_units_after_orbit_and_rejects_rear() {
        let frame = RackGeometry::fixture();
        let bounds = Bounds::new(point(px(45.), px(48.)), size(px(1040.), px(780.)));
        for yaw in [0., -0.31, 0.68] {
            let camera = Camera {
                yaw,
                pitch: 0.21,
                zoom: 0.88,
                pan: [0.02, -0.01],
                ..Camera::default()
            };
            let rows = frame.project(camera, (2080, 1560), 42);
            for (i, q) in rows.iter().enumerate() {
                let centre = (q[0] + q[1] + q[2] + q[3]) * 0.25;
                let at = point(
                    bounds.left() + bounds.size.width * centre.x,
                    bounds.top() + bounds.size.height * centre.y,
                );
                assert_eq!(hit(&rows, bounds, at), Some(i as u8 + 1));
            }
            assert_eq!(rows.len(), 42);
            let section = highlight(&rows, 39, 4).unwrap();
            assert_eq!(section[0], rows[41][0]);
            assert_eq!(section[3], rows[38][3]);
        }
        let rear = Camera {
            yaw: std::f32::consts::PI,
            ..Camera::default()
        };
        assert!(frame.project(rear, (1040, 780), 42).is_empty());
    }
}
