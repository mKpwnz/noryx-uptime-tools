//! Animate the actual interactive Div, using its own hover events and native styles.
use super::{Tween, *};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Copy)]
struct State {
    tween: Tween,
    hovered: bool,
}

impl State {
    fn retarget(&mut self, on: bool, now: Instant, duration: Duration) {
        let target = if on { 1. } else { 0. };
        if self.tween.to == target {
            return;
        }
        let (current, _) = self.tween.value(now);
        // Give fast pointer sweeps a visible first frame. The remaining tint
        // eases in, and the previous row fades quickly without leaving a trail.
        self.tween = Tween {
            from: if on { current.max(0.8) } else { current },
            to: target,
            start: now,
            duration: if on {
                duration
            } else {
                duration.min(OPTION_HOVER_DURATION)
            },
        };
    }
}

pub struct Control {
    element: Option<Stateful<Div>>,
    id: ElementId,
    base: Hsla,
    hover: Hsla,
    border: bool,
    forced_hover: bool,
    active_hover: bool,
    enabled: bool,
    duration: Duration,
    #[cfg(all(test, any(windows, target_os = "linux")))]
    probe: Option<Rc<RefCell<Probe>>>,
}
impl Control {
    pub fn new(element: Stateful<Div>, base: Hsla, hover: Hsla, border: bool) -> Self {
        let id = Element::id(&element).expect("Controls require stable IDs");
        Self {
            id,
            element: Some(element),
            base,
            hover,
            border,
            forced_hover: false,
            active_hover: false,
            enabled: true,
            duration: Duration::from_millis(120),
            #[cfg(all(test, any(windows, target_os = "linux")))]
            probe: None,
        }
    }
    /// Freeze the actual hover rendering for component-state galleries.
    pub fn preview_hover(mut self) -> Self {
        self.forced_hover = true;
        self
    }
    /// Share the short hover tween with keyboard/menu highlighting.
    pub fn active_hover(mut self, active: bool) -> Self {
        self.active_hover = active;
        self
    }
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    pub fn hover_duration(mut self, duration: Duration) -> Self {
        self.duration = duration.clamp(Duration::from_millis(20), Duration::from_millis(250));
        self
    }
    pub fn on_click(
        mut self,
        listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        if self.enabled {
            self.element = Some(
                self.element
                    .take()
                    .expect("Control root")
                    .on_click(listener),
            );
        }
        self
    }
    fn root(&mut self) -> &mut Stateful<Div> {
        self.element
            .as_mut()
            .expect("Control construction must precede layout")
    }
}
impl Styled for Control {
    fn style(&mut self) -> &mut StyleRefinement {
        self.root().style()
    }
}
impl ParentElement for Control {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.root().extend(children);
    }
}
impl InteractiveElement for Control {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.root().interactivity()
    }
}
impl StatefulInteractiveElement for Control {}
impl IntoElement for Control {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for Control {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        let root = self
            .element
            .take()
            .expect("Control layout runs once per render");
        let id = id.expect("Animated controls require a stable element ID");
        let duration = self.duration;
        let active_hover = self.active_hover && self.enabled;
        window.with_element_state(id, |state: Option<Rc<RefCell<State>>>, window| {
            let now = Instant::now();
            let state = state.unwrap_or_else(|| {
                Rc::new(RefCell::new(State {
                    tween: Tween {
                        from: 0.,
                        to: 0.,
                        start: now,
                        duration,
                    },
                    hovered: false,
                }))
            });
            {
                let mut state = state.borrow_mut();
                let on = self.enabled && (state.hovered || active_hover);
                state.retarget(on, now, duration);
            }
            let (amount, active) = state.borrow().tween.value(now);
            if !self.forced_hover && active && state.borrow().tween.from != state.borrow().tween.to
            {
                window.request_animation_frame();
            }
            let amount = if !self.enabled {
                0.
            } else if self.forced_hover {
                1.
            } else {
                amount
            };
            // GPUI blend preserves the base alpha until its overlay is opaque.
            // Interpolate premultiplied colors so transparent menu rows also
            // become visible on the first frame and fade smoothly on exit.
            let color = if amount <= 0. {
                self.base
            } else if amount >= 1. {
                self.hover
            } else {
                let weight = self.hover.a * amount;
                let alpha = self.base.a * (1. - amount) + weight;
                self.base
                    .blend(self.hover.alpha(weight / alpha.max(f32::EPSILON)))
                    .alpha(alpha)
            };
            #[cfg(all(test, any(windows, target_os = "linux")))]
            if let Some(probe) = &self.probe {
                let mut probe = probe.borrow_mut();
                probe.state = Some(state.clone());
                probe.applied = Some(color);
            }
            let enabled = self.enabled;
            let hover_state = state.clone();
            let root = if self.border {
                root.border_color(color)
            } else {
                root.bg(color)
            };
            let mut element = root
                .on_hover(move |hovered, window, _| {
                    let mut state = hover_state.borrow_mut();
                    if state.hovered != *hovered {
                        state.hovered = *hovered;
                        if !enabled {
                            return;
                        }
                        state.retarget(*hovered || active_hover, Instant::now(), duration);
                        window.refresh();
                    }
                })
                .into_any_element();
            ((element.request_layout(window, cx), element), state)
        })
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        element: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        element.prepaint(window, cx);
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        element: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
#[derive(Default)]
struct Probe {
    state: Option<Rc<RefCell<State>>>,
    applied: Option<Hsla>,
}
#[cfg(all(test, any(windows, target_os = "linux")))]
mod regression;
