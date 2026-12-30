use super::*;
pub(super) const PITCH: f32 = 36.;
pub(super) const RAIL: f32 = 27.;
type Snap = Option<(Point<Pixels>, u8)>;
#[derive(Clone)]
pub(super) struct Drag {
    pub(super) item: Item,
    pub(super) from: Option<u8>,
    frame: Option<Arc<RenderImage>>,
    width: Pixels,
    rack: scrollbars::ScrollState,
    offset: std::rc::Rc<std::cell::Cell<Point<Pixels>>>,
    pub(super) snap: std::rc::Rc<std::cell::Cell<Snap>>,
}
impl Drag {
    pub(super) fn new(s: &Planner, item: &Item, from: Option<u8>) -> Self {
        Self {
            item: item.clone(),
            from,
            frame: s.fronts.get(item).cloned().flatten(),
            width: px(362.),
            rack: s.scroll[1].clone(),
            offset: Default::default(),
            snap: Default::default(),
        }
    }
    pub(super) fn begin(
        &self,
        offset: Point<Pixels>,
        _: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        self.offset.set(offset);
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
        let h = self.item.height;
        let grab = if self.from.is_some() {
            ((f32::from(self.offset.get().y) / PITCH).floor() as u8).min(h - 1)
        } else {
            0
        };
        let top = (pointer + grab).min(plan.size);
        let low = plan
            .target(top, h, self.from)
            .filter(|&start| start <= pointer && pointer < start + h)
            .or_else(|| plan.target(pointer, h, self.from))?;
        let y = bounds.top() + px(f32::from(plan.size + 1 - low - h) * PITCH - scroll);
        Some((point(bounds.left() + px(RAIL), y), low))
    }
}
impl Render for Drag {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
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
        let height = PITCH * f32::from(self.item.height) - 3.;
        let mut preview = div()
            .absolute()
            .left(shift.x)
            .top(shift.y)
            .w(self.width)
            .h(px(height))
            .debug_selector(|| "rack-drag-preview".into())
            .rounded_md()
            .bg(rgba(0x101722b0));
        if let Some(frame) = &self.frame {
            preview = preview.child(
                img(frame.clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain)
                    .opacity(0.8),
            );
        }
        let label = if let Some((_, low)) = snap {
            for i in 0..self.item.height {
                preview = preview.child(
                    div()
                        .absolute()
                        .left(px(-RAIL))
                        .right(px(-RAIL))
                        .top(px(PITCH * f32::from(i)))
                        .h(px(PITCH - 3.))
                        .rounded_sm()
                        .debug_selector(move || format!("rack-drop-unit-{i}"))
                        .bg(rgba(0x0792f13d))
                        .border_1()
                        .border_color(rgba(0x0792f1e0)),
                );
            }
            if self.item.height > 1 {
                format!("U{:02}–U{low:02}", low + self.item.height - 1)
            } else {
                format!("U{low:02}")
            }
        } else {
            format!("{}U", self.item.height)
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
                        .child(format!("{label}   ·   {}", self.item.name)),
                ),
        )
    }
}
