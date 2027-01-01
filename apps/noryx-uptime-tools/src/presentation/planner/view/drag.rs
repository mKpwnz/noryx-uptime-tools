use super::*;
pub(super) const PITCH: f32 = 36.;
pub(super) const RAIL: f32 = 27.;
type Snap = Option<(Point<Pixels>, u8)>;
#[derive(Clone)]
pub(super) struct Drag {
    pub(super) item: Option<Item>,
    pub(super) template: Option<usize>,
    name: String,
    height: u8,
    pub(super) from: Option<u8>,
    frames: Vec<(u8, u8, Option<Arc<RenderImage>>)>,
    pub(super) over_scene: std::rc::Rc<std::cell::Cell<bool>>,
    width: Pixels,
    rack: scrollbars::ScrollState,
    offset: std::rc::Rc<std::cell::Cell<Point<Pixels>>>,
    pub(super) snap: std::rc::Rc<std::cell::Cell<Snap>>,
}
impl Drag {
    pub(super) fn new(s: &Planner, item: &Item, from: Option<u8>) -> Self {
        let stack = from.and_then(|u| s.book.current().stack(u));
        let height = stack.map_or(item.height, |g| g.height);
        Self {
            item: Some(item.clone()),
            template: None,
            height,
            name: stack.map_or_else(|| item.name.clone(), |g| g.label()),
            from,
            over_scene: Default::default(),
            frames: if let Some(g) = stack {
                g.parts()
                    .map(|p| {
                        (
                            g.base.start + height - p.start - p.item.height,
                            p.item.height,
                            s.face(&p.item).cloned().flatten(),
                        )
                    })
                    .collect()
            } else {
                vec![(0, item.height, s.face(item).cloned().flatten())]
            },
            width: px(362.),
            rack: s.scroll[1].clone(),
            offset: Default::default(),
            snap: Default::default(),
        }
    }
    pub(super) fn template(s: &Planner, index: usize) -> Self {
        let t = &s.book.templates[index];
        let height = t.span();
        Self {
            item: None,
            template: Some(index),
            height,
            name: t.name.clone(),
            from: None,
            frames: t
                .devices
                .iter()
                .map(|p| {
                    (
                        height + 1 - p.start - p.item.height,
                        p.item.height,
                        s.face(&p.item).cloned().flatten(),
                    )
                })
                .collect(),
            over_scene: Default::default(),
            width: px(362.),
            rack: s.scroll[1].clone(),
            offset: Default::default(),
            snap: Default::default(),
        }
    }

    pub(super) fn drop_at(&self, v: &mut Manager, u: u8, cx: &mut Context<Manager>) {
        let s = &mut v.planner;
        let plan = s.book.current();
        if let Some(i) = self.template {
            let Some(t) = s.book.templates.get(i) else {
                return;
            };
            if plan.template_start(t, u).is_none()
                || t.devices.iter().any(|d| s.find(&d.item).is_none())
            {
                return;
            }
        } else if plan.target(u, self.height, self.from).is_none() {
            return;
        }
        s.reset_pick();
        s.selected = self.item.clone();
        s.batch.template = self.template;
        s.moving = self.from;
        v.place_rack(u, cx);
    }

    pub(super) fn begin(
        &self,
        offset: Point<Pixels>,
        _: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        self.offset.set(offset);
        self.over_scene.set(false);
        self.snap.set(None);
        let width = self.rack.vertical_viewport().2;
        cx.new(|_| Self {
            width: if width > 2. * RAIL {
                px(width - 2. * RAIL)
            } else {
                self.width
            },
            ..self.clone()
        })
    }
    pub(super) fn target(
        &self,
        s: &Planner,
        bounds: Bounds<Pixels>,
        mouse: Point<Pixels>,
    ) -> Option<(Point<Pixels>, u8)> {
        if !bounds.contains(&mouse) {
            return None;
        }
        let scroll = s.scroll[1].vertical_viewport().0;
        let y = f32::from(mouse.y - bounds.top()) + scroll;
        let plan = s.book.current();
        let pointer = plan.size.checked_sub((y / PITCH).floor() as u8)?;
        if pointer == 0 {
            return None;
        }
        let h = self.height;
        let grab = if self.from.is_some() {
            ((f32::from(self.offset.get().y) / PITCH).floor() as u8).min(h - 1)
        } else {
            0
        };
        let top = (pointer + grab).min(plan.size);
        let low = if let Some(i) = self.template {
            plan.template_start(s.book.templates.get(i)?, pointer)?
        } else {
            plan.target(top, h, self.from)
                .filter(|&start| start <= pointer && pointer < start + h)
                .or_else(|| plan.target(pointer, h, self.from))?
        };
        let y = bounds.top() + px(f32::from(plan.size + 1 - low - h) * PITCH - scroll);
        Some((
            point(bounds.left() + px(RAIL), y),
            if self.template.is_some() {
                pointer
            } else {
                low + h - 1
            },
        ))
    }
}
impl Render for Drag {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if self.over_scene.get() {
            return div().size_0();
        }
        let mouse = window.mouse_position();
        let offset = self.offset.get();
        let snap = self.snap.get();
        // Keep the grab point and the physical width stable between valid slots.
        let shift = if let Some((origin, _)) = snap {
            origin - mouse + offset
        } else if self.from.is_some() {
            point(px(RAIL), px(0.))
        } else {
            offset - point(self.width * 0.5, px(16.))
        };
        let height = PITCH * f32::from(self.height) - 3.;
        let mut preview = div()
            .absolute()
            .left(shift.x)
            .top(shift.y)
            .w(self.width)
            .h(px(height))
            .debug_selector(|| "rack-drag-preview".into())
            .rounded_md()
            .bg(rgba(0x101722b0));
        let stacked = self.from.is_some() && self.frames.len() > 1;
        for (row, units, image) in &self.frames {
            if let Some(frame) = image {
                preview = preview.child(
                    img(frame.clone())
                        .absolute()
                        .left_0()
                        .top(px(PITCH * f32::from(*row)))
                        .w_full()
                        .h(px(PITCH * f32::from(*units)
                            - if stacked && row + units < self.height {
                                0.
                            } else {
                                3.
                            }))
                        .object_fit(ObjectFit::Contain)
                        .opacity(0.8),
                );
            }
        }
        let label = if let Some((_, top)) = snap {
            for i in 0..self.height {
                if !self
                    .frames
                    .iter()
                    .any(|(row, n, _)| (*row..*row + *n).contains(&i))
                {
                    continue;
                }
                preview = preview.child(
                    div()
                        .absolute()
                        .left(px(-RAIL))
                        .right(px(-RAIL))
                        .top(px(PITCH * f32::from(i)))
                        .h(px(if stacked && i + 1 < self.height {
                            PITCH
                        } else {
                            PITCH - 3.
                        }))
                        .debug_selector(move || format!("rack-drop-unit-{i}"))
                        .bg(rgba(0x0792f13d))
                        .when(!stacked, |v| {
                            v.rounded_sm().border_1().border_color(rgba(0x0792f1e0))
                        }),
                );
            }
            if self.template.is_some() {
                format!("{}U", self.height)
            } else if self.height > 1 {
                format!("U{top:02}–U{:02}", top + 1 - self.height)
            } else {
                format!("U{top:02}")
            }
        } else {
            format!("{}U", self.height)
        };
        // GPUI prepaints a drag root at mouse minus the original cursor offset.
        // Apply the adjustment to its child so it survives root positioning.
        div().relative().size_0().child(
            preview
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded_md()
                        .bg(rgba(0x22496c44))
                        .border_1()
                        .border_color(rgb(ACCENT)),
                )
                .child(
                    div()
                        .absolute()
                        .left_1()
                        .top_1()
                        .px_2()
                        .rounded_sm()
                        .bg(rgba(0x090c13d9))
                        .text_color(rgb(0xffffff))
                        .text_size(px(12.))
                        .max_w(relative(0.94))
                        .truncate()
                        .child(format!("{label}   ·   {}", self.name)),
                ),
        )
    }
}
