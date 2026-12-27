//! Persistent scroll handles and visible, draggable scrollbars for every scroll viewport.
use crate::*;
use gpui::{prelude::*, *};
mod smooth;
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy)]
pub enum Area {
    Groups,
    Snapshots,
    Installed,
    Registered,
    Settings,
    Creator,
    Components,
    Summary,
    Tasks,
    Edds,
    #[cfg(windows)]
    Diagnostics,
    Maps,
    ReleaseNotes,
    SettingsNav,
    FolderPicker,
    Dashboard,
    RecordFields,
    RecordProperties,
}

impl Area {
    fn horizontal(self) -> bool {
        matches!(self, Self::Edds)
    }
    fn name(self) -> &'static str {
        match self {
            Self::Groups => "groups",
            Self::Snapshots => "snapshots",
            Self::Installed => "installed",
            Self::Registered => "registered",
            Self::Settings => "settings",
            Self::Creator => "creator",
            Self::Components => "components",
            Self::Summary => "summary",
            Self::Tasks => "tasks",
            Self::Edds => "edds",
            #[cfg(windows)]
            Self::Diagnostics => "diagnostics",
            Self::Maps => "sandbox-maps",
            Self::ReleaseNotes => "update-release-notes",
            Self::SettingsNav => "settings-navigation",
            Self::FolderPicker => "folder-picker",
            Self::Dashboard => "dashboard",
            Self::RecordFields => "record-fields",
            Self::RecordProperties => "record-properties",
        }
    }
}

#[derive(Clone)]
pub struct ScrollState {
    handle: ScrollHandle,
    track: Rc<Cell<Bounds<Pixels>>>,
    motion: Rc<Cell<Option<motion::Tween>>>,
    drag: Rc<Cell<Option<Drag>>>,
}
impl ScrollState {
    pub fn new() -> Self {
        Self {
            handle: ScrollHandle::new(),
            track: Rc::new(Cell::new(Bounds::default())),
            motion: Rc::new(Cell::new(None)),
            drag: Rc::new(Cell::new(None)),
        }
    }
}
#[derive(Debug)]
struct Thumb {
    start: f32,
    length: f32,
    travel: f32,
}

fn thumb(viewport: f32, maximum: f32, offset: f32, track: f32) -> Option<Thumb> {
    if ![viewport, maximum, offset, track]
        .iter()
        .all(|value| value.is_finite())
        || viewport <= 0.
        || maximum <= 0.5
        || track <= 0.
    {
        return None;
    }
    let length = (track * viewport / (viewport + maximum)).clamp(24_f32.min(track), track);
    let travel = track - length;
    Some(Thumb {
        start: travel * (-offset / maximum).clamp(0., 1.),
        length,
        travel,
    })
}

impl ScrollState {
    fn measurements(&self, area: Area) -> (f32, f32, f32, f32) {
        let bounds = self.handle.bounds();
        let track = self.track.get();
        if area.horizontal() {
            (
                bounds.size.width / px(1.),
                self.handle.max_offset().width / px(1.),
                self.handle.offset().x / px(1.),
                (track.size.width / px(1.) - 4.).max(0.),
            )
        } else {
            (
                bounds.size.height / px(1.),
                self.handle.max_offset().height / px(1.),
                self.handle.offset().y / px(1.),
                (track.size.height / px(1.) - 4.).max(0.),
            )
        }
    }
    fn set(&self, area: Area, offset: f32) {
        self.motion.set(None);
        let mut position = self.handle.offset();
        if area.horizontal() {
            position.x = px(offset);
        } else {
            position.y = px(offset);
        }
        self.handle.set_offset(position);
    }
}

impl ScrollState {
    pub fn view(&self, ui: Theme, area: Area, content: Stateful<Div>) -> Div {
        let state = self;
        let handle = state.handle.clone();
        let reserve = !area.horizontal() && handle.max_offset().height > px(0.5);
        let observed = state.clone();
        let track = state.track.clone();
        let painted = state.clone();
        let bar_state = self.clone();
        let paint = canvas(
            move |bounds, _, _| {
                track.set(bounds);
            },
            move |bounds, _, window, _| {
                let state = painted;
                let (viewport, maximum, offset, length) = state.measurements(area);
                if let Some(thumb) = thumb(viewport, maximum, offset, length) {
                    let rail = if area.horizontal() {
                        Bounds::new(
                            bounds.origin + point(px(2.), px(3.)),
                            size(px(length), px(6.)),
                        )
                    } else {
                        Bounds::new(
                            bounds.origin + point(px(2.), px(2.)),
                            size(px(4.), px(length)),
                        )
                    };
                    let grip = if area.horizontal() {
                        Bounds::new(
                            rail.origin + point(px(thumb.start), px(0.)),
                            size(px(thumb.length), rail.size.height),
                        )
                    } else {
                        Bounds::new(
                            rail.origin + point(px(0.), px(thumb.start)),
                            size(rail.size.width, px(thumb.length)),
                        )
                    };
                    window.paint_quad(quad(
                        rail,
                        px(3.),
                        ui.rgb(SURFACE),
                        px(0.),
                        ui.rgb(SURFACE),
                        BorderStyle::default(),
                    ));
                    window.paint_quad(quad(
                        grip,
                        px(3.),
                        ui.rgb(0x777F90),
                        px(0.),
                        ui.rgb(0x777F90),
                        BorderStyle::default(),
                    ));
                }
            },
        )
        .size_full();
        let bar = div()
            .id(SharedString::from(format!("scrollbar-{}", area.name())))
            .flex_shrink_0()
            .when(area.horizontal(), |bar| bar.h(px(12.)).w_full())
            .when(!area.horizontal(), |bar| bar.w(px(8.)).h_full())
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                bar_state.begin(area, event);
                window.refresh();
                cx.stop_propagation();
            })
            .child(paint);
        div()
            .relative()
            .flex()
            .min_w_0()
            .min_h_0()
            .when(area.horizontal(), |wrapper| {
                wrapper.flex_col().h(px(96.)).flex_shrink_0()
            })
            .when(!area.horizontal(), |wrapper| wrapper.flex_1())
            .child(
                content
                    .track_scroll(&handle)
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .on_scroll_wheel(|_, window, _| window.refresh()),
            )
            .when(reserve, |wrapper| wrapper.gap_2())
            .when(area.horizontal() || reserve, |wrapper| wrapper.child(bar))
            // Overflow is only known after layout. Re-render once when the gutter changes,
            // including the first frame and when content/window dimensions change.
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                        move |_, hitbox, window, _| {
                            observed.watch_drag(area, window);
                            observed.smooth(area, hitbox, window);
                            if !area.horizontal()
                                && (observed.handle.max_offset().height > px(0.5)) != reserve
                            {
                                // refresh is ignored during paint; notify this rendered view on
                                // the next frame so the initial gutter appears without input.
                                window.request_animation_frame();
                            }
                        },
                    )
                    .size_full(),
                ),
            )
    }
}
#[cfg(test)]
mod tests {
    use super::thumb;
    #[test]
    fn scrollbar_tracks_content_ratio_and_endpoints() {
        let top = thumb(100., 300., 0., 100.).unwrap();
        let end = thumb(100., 300., -300., 100.).unwrap();
        assert_eq!(top.length, 25.);
        assert_eq!(top.start, 0.);
        assert_eq!(end.start + end.length, 100.);
        assert_eq!(thumb(100., 300., -9999., 100.).unwrap().start, end.start);
    }
    #[test]
    fn short_tracks_and_invalid_or_non_overflowing_content_are_safe() {
        assert!(thumb(100., 0., 0., 100.).is_none());
        assert!(thumb(0., 200., 0., 100.).is_none());
        assert!(thumb(100., f32::NAN, 0., 100.).is_none());
        let tiny = thumb(100., 300., -100., 12.).unwrap();
        assert_eq!(tiny.length, 12.);
        assert_eq!(tiny.travel, 0.);
    }
}

#[derive(Clone, Copy)]
struct Drag {
    pointer: f32,
    offset: f32,
}
impl Default for ScrollState {
    fn default() -> Self {
        Self::new()
    }
}
impl ScrollState {
    /// Vertical scroll offset and last measured viewport dimensions in logical pixels.
    pub fn vertical_viewport(&self) -> (f32, f32, f32) {
        let size = self.handle.bounds().size;
        (
            (-self.handle.offset().y / px(1.)).max(0.),
            size.height / px(1.),
            size.width / px(1.),
        )
    }
    pub fn has_vertical_overflow(&self) -> bool {
        self.handle.max_offset().height > px(0.5)
    }
    pub fn scroll_to_start(&self) {
        self.motion.set(None);
        self.handle.set_offset(point(px(0.), px(0.)));
    }
    pub fn scroll_to_end(&self) {
        self.motion.set(None);
        self.handle
            .set_offset(point(px(0.), -self.handle.max_offset().height));
    }
    fn begin(&self, area: Area, event: &MouseDownEvent) {
        self.motion.set(None);
        let (viewport, maximum, mut offset, length) = self.measurements(area);
        let Some(grip) = thumb(viewport, maximum, offset, length) else {
            return;
        };
        let bounds = self.track.get();
        let pointer = if area.horizontal() {
            event.position.x / px(1.)
        } else {
            event.position.y / px(1.)
        };
        let origin = if area.horizontal() {
            bounds.origin.x / px(1.)
        } else {
            bounds.origin.y / px(1.)
        };
        let local = pointer - origin - 2.;
        if (local < grip.start || local > grip.start + grip.length) && grip.travel > 0. {
            offset = -((local - grip.length / 2.) / grip.travel).clamp(0., 1.) * maximum;
            self.set(area, offset);
        }
        self.drag.set(Some(Drag { pointer, offset }));
    }
    fn watch_drag(&self, area: Area, window: &mut Window) {
        let state = self.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture {
                return;
            }
            let Some(drag) = state.drag.get() else {
                return;
            };
            if event.pressed_button != Some(MouseButton::Left) {
                state.drag.set(None);
                return;
            }
            let (viewport, maximum, offset, length) = state.measurements(area);
            if let Some(grip) =
                thumb(viewport, maximum, offset, length).filter(|grip| grip.travel > 0.)
            {
                let pointer = if area.horizontal() {
                    event.position.x / px(1.)
                } else {
                    event.position.y / px(1.)
                };
                state.set(
                    area,
                    (drag.offset - (pointer - drag.pointer) * maximum / grip.travel)
                        .clamp(-maximum, 0.),
                );
                window.refresh();
                cx.stop_propagation();
            }
        });
        let state = self.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, _| {
            if phase == DispatchPhase::Capture {
                state.drag.set(None);
            }
        });
    }
}
