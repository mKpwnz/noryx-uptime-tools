use crate::*;
use gpui::{prelude::*, *};
use std::time::{Duration, Instant};
impl Theme {
    pub fn switch(&self, id: impl Into<ElementId>, on: bool, enabled: bool) -> Control {
        self.switch_sized(id, on, enabled, ControlSize::Default)
    }
    pub fn switch_sized(
        &self,
        id: impl Into<ElementId>,
        on: bool,
        enabled: bool,
        size: ControlSize,
    ) -> Control {
        let scale = size.height() / ControlSize::Default.height();
        let base = self.rgb(if on { ACCENT } else { BORDER });
        let hover = if self.islands && self.dark && self.accent == Accent::Blue {
            self.rgb(if on { 0x3dadf9 } else { 0x5b6d84 })
        } else {
            self.hover_fill(base)
        };
        motion::background(
            div()
                .id(id)
                .debug_selector(|| "noryx-switch-track".into())
                .w(px(30. * scale))
                .h(px(16. * scale))
                .px(px(3. * scale))
                .rounded_full()
                .flex()
                .items_center()
                .flex_shrink_0()
                .opacity(if enabled { 1. } else { 0.45 })
                .when(enabled, |element| element.cursor_pointer())
                .child(Thumb {
                    on,
                    scale,
                    color: self.rgb(if on || self.dark { 0xFFFFFF } else { MUTED }),
                }),
            base,
            if enabled { hover } else { base },
            0.,
        )
        .enabled(enabled)
    }
}
struct Thumb {
    on: bool,
    scale: f32,
    color: Hsla,
}
impl IntoElement for Thumb {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for Thumb {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        Some("switch-thumb".into())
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
        window.with_element_state(
            id.expect("Switch thumb ID"),
            |state: Option<motion::Tween>, window| {
                let now = Instant::now();
                let target = if self.on { 14. * self.scale } else { 0. };
                let mut tween = state.unwrap_or(motion::Tween {
                    from: target,
                    to: target,
                    start: now,
                    duration: Duration::from_millis(120),
                });
                let (current, _) = tween.value(now);
                if tween.to != target {
                    tween = motion::Tween {
                        from: current,
                        to: target,
                        start: now,
                        duration: Duration::from_millis(120),
                    };
                }
                let (position, active) = tween.value(now);
                if active && tween.from != tween.to {
                    window.request_animation_frame();
                }
                let mut element = div()
                    .relative()
                    .left(px(position))
                    .size(px(10. * self.scale))
                    .debug_selector(|| "noryx-switch-thumb".into())
                    .rounded_full()
                    .bg(self.color)
                    .flex_shrink_0()
                    .into_any_element();
                ((element.request_layout(window, cx), element), tween)
            },
        )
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

#[cfg(all(test, target_os = "linux"))]
mod regression {
    use crate::{Accent, Theme};
    use gpui::{
        Context, Modifiers, Render, TestAppContext, Window, div, point, prelude::*, px, size,
    };
    use std::{cell::Cell, rc::Rc};
    struct Fixture(Rc<Cell<bool>>);
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let on = self.0.clone();
            div().p(px(10.)).child(
                Theme::new(true, Accent::Lime)
                    .switch("switch-regression", on.get(), true)
                    .on_click(move |_, window, _| {
                        on.set(!on.get());
                        window.refresh();
                    }),
            )
        }
    }
    #[gpui::test]
    fn thumb_and_track_both_toggle_the_shared_switch(cx: &mut TestAppContext) {
        let state = Rc::new(Cell::new(false));
        let fixture = state.clone();
        let (view, cx) = cx.add_window_view(|_, _| Fixture(fixture));
        cx.draw(point(px(0.), px(0.)), size(px(200.), px(100.)), |_, _| {
            view.clone().into_any_element()
        });
        cx.simulate_click(point(px(20.), px(20.)), Modifiers::default());
        assert!(state.get());
        cx.draw(point(px(0.), px(0.)), size(px(200.), px(100.)), |_, _| {
            view.into_any_element()
        });
        cx.simulate_click(point(px(20.), px(20.)), Modifiers::default());
        assert!(!state.get());
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod border_regression {
    use crate::{Accent, Theme};
    use gpui::{Context, Render, TestAppContext, Window, div, point, prelude::*, px, size};
    struct Fixture(bool);
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .p(px(10.))
                .child(Theme::new(true, Accent::Blue).switch("bordered-switch", self.0, true))
        }
    }
    #[gpui::test]
    fn thumb_stays_inside_the_new_border_in_both_positions(cx: &mut TestAppContext) {
        for on in [false, true] {
            let (view, cx) = cx.add_window_view(|_, _| Fixture(on));
            cx.draw(point(px(0.), px(0.)), size(px(100.), px(70.)), |_, _| {
                view.into_any_element()
            });
            let track = cx.debug_bounds("noryx-switch-track").unwrap();
            let thumb = cx.debug_bounds("noryx-switch-thumb").unwrap();
            assert_eq!(track.size, size(px(30.), px(16.)));
            assert!(
                thumb.left() >= track.left() + px(3.) && thumb.right() <= track.right() - px(3.)
            );
            assert!(
                thumb.top() >= track.top() + px(3.) && thumb.bottom() <= track.bottom() - px(3.)
            );
        }
    }
}
