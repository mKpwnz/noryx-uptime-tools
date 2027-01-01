use super::*;
use noryx_ui::icons::IconName;
use std::{cell::Cell, rc::Rc};

#[derive(Default, Clone, Copy)]
pub(in crate::presentation::planner) struct GroupWindow {
    pub(super) position: Option<Point<Pixels>>,
    grab: Option<Point<Pixels>>,
}

// Track the real post-snap bounds. Capture continues outside the title bar
// without starting a hardware drag or passing pointer events to the 3D scene.
fn track_drag(state: Rc<Cell<GroupWindow>>, bounds: Bounds<Pixels>, window: &mut Window) {
    let drag = state.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture {
            return;
        }
        let mut next = drag.get();
        let Some(grab) = next.grab else {
            return;
        };
        if event.pressed_button == Some(MouseButton::Left) {
            let at = event.position - grab;
            let max = window.viewport_size() - bounds.size;
            next.position = Some(point(
                at.x.max(px(8.)).min((max.width - px(8.)).max(px(8.))),
                at.y.max(px(8.)).min((max.height - px(8.)).max(px(8.))),
            ));
            cx.stop_propagation();
        } else {
            next.grab = None;
        }
        drag.set(next);
        window.refresh();
    });
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture
            && event.button == MouseButton::Left
            && state.get().grab.is_some()
        {
            state.set(GroupWindow {
                grab: None,
                ..state.get()
            });
            window.refresh();
            cx.stop_propagation();
        }
    });
}

impl Manager {
    pub(super) fn close_device_menu(&self, cx: &Context<Self>) -> noryx_ui::Control {
        self.ui
            .button_variant(
                "close-device-menu",
                "×",
                ButtonVariant::Secondary,
                ControlSize::XSmall,
                true,
            )
            .debug_selector(|| "close-device-menu".into())
            .on_click(cx.listener(|v, _, window, cx| {
                let s = &mut v.planner;
                s.menu = None;
                s.batch.prompt = None;
                s.batch.dialog = None;
                s.batch.styles_open = false;
                s.group_window.take();
                v.focus.focus(window);
                cx.notify();
            }))
    }

    pub(super) fn group_window(&self, u: u8, body: Div, cx: &Context<Self>) -> Div {
        let s = &self.planner;
        let ui = self.ui;
        let d = s.book.current();
        let link = d.at(u).expect("linked selection").link;
        let units: u8 = d
            .devices
            .iter()
            .filter(|p| p.link == link)
            .map(|p| p.item.height)
            .sum();
        let state = s.group_window.clone();
        let motion = state.clone();
        let origin = Rc::new(Cell::new(Point::default()));
        let measured = origin.clone();
        let title = div()
            .id("group-title")
            .debug_selector(|| "group-title".into())
            .flex()
            .items_center()
            .gap_2()
            .flex_1()
            .h_full()
            .cursor(if state.get().grab.is_some() {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            })
            .child(
                svg()
                    .path(IconName::GripVertical.path())
                    .size(px(16.))
                    .text_color(ui.rgb(MUTED)),
            )
            .child(
                ui.label(format!("Group G{link}"), TEXT, FONT_TITLE)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(ui.meta(format!("{units}U occupied")))
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                state.set(GroupWindow {
                    position: Some(origin.get()),
                    grab: Some(event.position - origin.get()),
                });
                window.refresh();
                cx.stop_propagation();
            });
        ui.island()
            .relative()
            .flex()
            .flex_col()
            .border_1()
            .border_color(ui.rgb(BORDER))
            .shadow_lg()
            .debug_selector(|| "group-window".into())
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        measured.set(bounds.origin - point(px(1.), px(1.)));
                        track_drag(motion, bounds, window);
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(42.))
                    .px_3()
                    .border_b_1()
                    .border_color(ui.rgb(BORDER))
                    .child(title)
                    .child(self.close_device_menu(cx)),
            )
            .child(body)
    }
}
