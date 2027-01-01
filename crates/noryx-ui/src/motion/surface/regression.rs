//! Exercise full control hover regions on GPUI's in-memory platform, including opaque children.
use super::{Control, Probe};
use crate::{ACCENT, BORDER, SURFACE, Theme as Ui, motion};
use gpui::{
    Context, Entity, Modifiers, Render, TestAppContext, VisualTestContext, Window, div, point,
    prelude::*, px, size,
};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

struct Fixture {
    probe: Rc<RefCell<Probe>>,
    bordered: bool,
    primary: bool,
    forced: bool,
}
impl Render for Fixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let ui = Ui::new(true, crate::Accent::Blue);
        let mut control: Control = if self.bordered {
            motion::border(
                div()
                    .id("bordered-input-select")
                    .w(px(180.))
                    .h(px(36.))
                    .border_1()
                    .border_color(ui.rgb(BORDER))
                    .bg(ui.rgb(SURFACE))
                    .rounded(px(4.))
                    .child(
                        div()
                            .size_full()
                            .bg(ui.rgb(SURFACE))
                            .child("Opaque input content"),
                    ),
                ui.rgb(BORDER),
                ui.rgb(ACCENT),
            )
        } else {
            ui.button("review-or-toggle", "Review changes", self.primary, true)
                .w(px(180.))
                .h(px(32.))
        };
        if self.forced {
            control = control.preview_hover();
        }
        control.probe = Some(self.probe.clone());
        div().p(px(10.)).child(control)
    }
}
fn redraw(cx: &mut VisualTestContext, view: &Entity<Fixture>) {
    cx.draw(point(px(0.), px(0.)), size(px(240.), px(100.)), |_, _| {
        view.clone().into_any_element()
    });
}
#[gpui::test]
fn hover_covers_controls_from_every_side_and_survives_opaque_children(cx: &mut TestAppContext) {
    for (bordered, primary) in [(true, false), (false, false), (false, true)] {
        let probe = Rc::new(RefCell::new(Probe::default()));
        let fixture_probe = probe.clone();
        let (view, cx) = cx.add_window_view(|_, _| Fixture {
            probe: fixture_probe,
            bordered,
            primary,
            forced: false,
        });
        redraw(cx, &view);
        for (x, y) in [(11., 25.), (188., 25.), (100., 11.), (100., 40.)] {
            cx.simulate_mouse_move(point(px(220.), px(80.)), None, Modifiers::default());
            redraw(cx, &view);
            cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::default());
            redraw(cx, &view);
            let state = probe.borrow().state.clone().unwrap();
            assert!(
                state.borrow().hovered,
                "Missing hover bordered={bordered} primary={primary} at {x},{y}"
            );
            assert!(state.borrow().tween.from >= 0.8);
            state.borrow_mut().tween.start = Instant::now() - Duration::from_secs(1);
            redraw(cx, &view);
            if bordered {
                assert_eq!(
                    probe.borrow().applied,
                    Some(Ui::new(true, crate::Accent::Blue).rgb(ACCENT))
                );
            }
        }
        cx.simulate_mouse_move(point(px(220.), px(80.)), None, Modifiers::default());
        redraw(cx, &view);
        assert!(!probe.borrow().state.as_ref().unwrap().borrow().hovered);
    }
}

struct SelectFixture {
    probe: Rc<RefCell<Probe>>,
    ui: Ui,
    selected: bool,
}
impl Render for SelectFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut option =
            self.ui
                .select_option("real-select-option", "Current option", self.selected, false);
        option.probe = Some(self.probe.clone());
        div().p(px(10.)).w(px(200.)).child(option)
    }
}
#[gpui::test]
fn actual_select_options_tint_selection_and_only_fill_other_rows_on_hover(cx: &mut TestAppContext) {
    for (dark, accent) in [
        (true, crate::Accent::Blue),
        (false, crate::Accent::Blue),
        (true, crate::Accent::Lime),
        (false, crate::Accent::Lime),
    ] {
        for selected in [false, true] {
            let ui = Ui::new(dark, accent);
            let probe = Rc::new(RefCell::new(Probe::default()));
            let fixture = probe.clone();
            let (view, cx) = cx.add_window_view(|_, _| SelectFixture {
                probe: fixture,
                ui,
                selected,
            });
            cx.simulate_mouse_move(point(px(220.), px(80.)), None, Modifiers::default());
            cx.draw(point(px(0.), px(0.)), size(px(240.), px(100.)), |_, _| {
                view.clone().into_any_element()
            });
            let resting = probe.borrow().applied.unwrap();
            if selected {
                assert_eq!(
                    resting,
                    ui.rgb(crate::HOVER),
                    "Selection must retain its neutral fill without hover"
                );
            } else {
                assert_eq!(
                    resting.a, 0.,
                    "Unselected resting option must be transparent"
                );
            }
            cx.simulate_mouse_move(point(px(100.), px(25.)), None, Modifiers::default());
            let state = probe.borrow().state.clone().unwrap();
            assert!(
                state.borrow().hovered,
                "Option text must not block full-row hover"
            );
            cx.draw(point(px(0.), px(0.)), size(px(240.), px(100.)), |_, _| {
                view.clone().into_any_element()
            });
            assert!(probe.borrow().applied.unwrap().a >= 0.79);
            state.borrow_mut().tween.start = Instant::now() - Duration::from_secs(1);
            cx.draw(point(px(0.), px(0.)), size(px(240.), px(100.)), |_, _| {
                view.clone().into_any_element()
            });
            assert_eq!(
                probe.borrow().applied,
                Some(ui.rgb(crate::HOVER)),
                "Hover must preserve the selected fill and remain neutral for other rows"
            );
            cx.simulate_mouse_move(point(px(220.), px(80.)), None, Modifiers::default());
            assert!(!state.borrow().hovered);
            assert!(state.borrow().tween.duration <= motion::OPTION_HOVER_DURATION);
            if !selected {
                state.borrow_mut().tween.start = Instant::now() - Duration::from_secs(1);
                cx.draw(point(px(0.), px(0.)), size(px(240.), px(100.)), |_, _| {
                    view.into_any_element()
                });
                assert_eq!(probe.borrow().applied.unwrap().a, 0.);
            }
        }
    }
}

#[gpui::test]
fn gallery_hover_uses_the_production_border_without_pointer_input(cx: &mut TestAppContext) {
    let probe = Rc::new(RefCell::new(Probe::default()));
    let fixture = probe.clone();
    let (view, cx) = cx.add_window_view(|_, _| Fixture {
        probe: fixture,
        bordered: true,
        primary: false,
        forced: true,
    });
    redraw(cx, &view);
    assert_eq!(
        probe.borrow().applied,
        Some(Ui::new(true, crate::Accent::Blue).rgb(ACCENT))
    );
    assert!(!probe.borrow().state.as_ref().unwrap().borrow().hovered);
}
#[test]
fn top_navigation_keeps_the_selected_surface_neutral_for_both_accents() {
    for accent in [crate::Accent::Blue, crate::Accent::Lime] {
        let ui = Ui::new(true, accent);
        let selected = ui.navigation_item("selected-nav-test", "Tools", "mods.svg", true);
        let inactive = ui.navigation_item("inactive-nav-test", "Tools", "mods.svg", false);
        assert_eq!(inactive.base, ui.rgb(crate::SIDEBAR));
        assert_eq!(selected.base, ui.rgb(crate::HOVER));
        assert_ne!(selected.base, inactive.base);
        assert_ne!(selected.base, ui.rgb(crate::ACCENT_BG));
    }
}
