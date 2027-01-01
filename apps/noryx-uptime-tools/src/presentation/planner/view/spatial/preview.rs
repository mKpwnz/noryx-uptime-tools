//! One transient device or contiguous stack per designer. Never enqueue a render per crossed unit.
use super::*;
use crate::explorer::studio::{Camera, Hologram};

type Parts = BTreeMap<Item, Vec<u8>>;
#[derive(PartialEq)]
struct Request {
    parts: Parts,
    height: u8,
    start: u8,
    tone: u32,
    camera: Camera,
    viewport: (u32, u32),
}
struct Overlay {
    rect: [f32; 4],
    image: Arc<RenderImage>,
}

#[derive(Default)]
pub(super) struct Preview {
    busy: bool,
    requested: Option<Request>,
    ready: Option<Overlay>,
    device: Option<(Parts, Hologram)>,
}

impl Preview {
    pub(super) fn invalidate(&mut self, cx: &mut Context<Manager>) {
        self.clear(cx);
        self.device = None;
    }

    pub(super) fn element(&self) -> Option<Div> {
        let overlay = self.ready.as_ref()?;
        let [x, y, w, h] = overlay.rect;
        Some(
            div()
                .absolute()
                .left(relative(x))
                .top(relative(y))
                .w(relative(w))
                .h(relative(h))
                .debug_selector(|| "rack-hologram".into())
                .child(
                    img(overlay.image.clone())
                        .size_full()
                        .object_fit(ObjectFit::Fill),
                ),
        )
    }

    pub(super) fn projecting(&self) -> bool {
        self.requested.is_some() && (self.busy || self.ready.is_some())
    }
    pub(super) fn clear(&mut self, cx: &mut Context<Manager>) {
        self.requested = None;
        if let Some(old) = self.ready.take() {
            cx.defer(move |cx| {
                cx.drop_image(old.image, None);
            });
        }
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
impl Spatial {
    pub(in crate::presentation::planner) fn visible_preview(&self) -> Option<(u8, u8, u32)> {
        let request = self.preview.requested.as_ref()?;
        self.preview.ready.as_ref()?;
        Some((request.start, request.height, request.tone))
    }
    pub(in crate::presentation::planner) fn install_test_preview(&mut self, item: Item) {
        self.preview.device = Some(([(item, vec![0])].into(), Hologram::fixture()));
    }
}
impl Manager {
    pub(in crate::presentation) fn hologram_layer(&self) -> Option<Div> {
        self.planner.spatial.preview.element()
    }

    fn projection_request(&self, dragging: bool) -> Option<Request> {
        let s = &self.planner;
        let (camera, viewport) = self.explorer.displayed?;
        let (start, height, tone, _) = s.feedback(dragging)?;
        if tone == ACCENT && !s.marked(start) {
            return None;
        }
        let design = s.book.current();
        let (item, from) = if tone == ACCENT {
            (&design.at(start)?.item, Some(start))
        } else {
            if s.spatial
                .geometry?
                .project(camera, viewport, design.size)
                .is_empty()
            {
                return None;
            }
            s.action(dragging)?
        };
        let mut parts = Parts::new();
        if height == item.height {
            parts.insert(item.clone(), vec![0]);
        } else {
            let group = design.stack(from?)?;
            if group.height != height {
                return None;
            }
            for p in group.parts() {
                parts
                    .entry(p.item.clone())
                    .or_default()
                    .push(p.start - group.base.start);
            }
        }
        Some(Request {
            parts,
            height,
            start,
            tone,
            camera,
            viewport,
        })
    }

    pub(in crate::presentation) fn sync_hologram(&mut self, cx: &mut Context<Self>) {
        let active = self.page == Page::Rack
            && self.planner.editing_3d()
            && self.planner.spatial.geometry.is_some();
        let wanted = active
            .then(|| self.projection_request(cx.has_active_drag()))
            .flatten();
        let state = &mut self.planner.spatial.preview;
        if !active {
            state.device = None;
        }
        if state.requested == wanted {
            return;
        }
        state.clear(cx);
        if state.busy {
            return;
        }
        let Some(key) = wanted else { return };
        let Some(frame) = self.planner.spatial.geometry else {
            return;
        };
        let size = self.planner.book.current().size;
        let models = key
            .parts
            .keys()
            .map(|p| self.planner.find(p).cloned())
            .collect::<Vec<_>>();
        let game = self.discovery.game.clone();
        let ticket = Arc::downgrade(&self.planner.scene_ticket);
        let state = &mut self.planner.spatial.preview;
        let existing = state.device.take().filter(|(parts, _)| parts == &key.parts);
        let Request {
            ref parts,
            start,
            tone,
            camera,
            viewport,
            ..
        } = key;
        let parts = parts.clone();
        state.requested = Some(key);
        state.busy = true;
        let task = cx.background_spawn(async move {
            let mut device = match existing {
                Some((_, cached)) => cached,
                None => {
                    let mut mesh = Mesh::template();
                    for ((item, slots), model) in parts.iter().zip(models) {
                        let part =
                            Mesh::hardware(model.as_ref()?, game.as_deref(), true, item.cassettes)
                                .ok()?;
                        mesh.mount(part, slots.clone(), size, item.height).ok()?;
                    }
                    Hologram::mounted(mesh, frame).ok()?
                }
            };
            let output = device
                .render(camera, viewport, start, tone)
                .ok()
                .map(|mut frame| {
                    for p in frame.pixels.pixels_mut() {
                        p.0.swap(0, 2);
                        if tone == ACCENT {
                            p.0[3] /= 2;
                        }
                    }
                    Overlay {
                        rect: frame.rect,
                        image: Arc::new(RenderImage::new(vec![image::Frame::new(frame.pixels)])),
                    }
                });
            Some(((parts, device), output))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |v, cx| {
                let active = ticket.strong_count() > 0 && v.planner.editing_3d();
                let state = &mut v.planner.spatial.preview;
                state.busy = false;
                if !active {
                    state.clear(cx);
                } else if let Some((device, overlay)) = result {
                    state.device = Some(device);
                    // A change during this job clears requested. The next frame
                    // starts only the latest request and never shows a stale image.
                    if state.requested.is_some() {
                        state.ready = overlay;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
