use gpui::*;
#[derive(Default)]
pub struct HeaderGesture {
    origin: Option<Point<Pixels>>,
    pub dragged: bool,
}
impl HeaderGesture {
    pub fn hit_test(point: Point<Pixels>, width: f32) -> bool {
        let (x, y) = (point.x / px(1.), point.y / px(1.));
        width.is_finite()
            && (0. ..width).contains(&x)
            && (0. ..crate::HEADER_HEIGHT).contains(&y)
            && !((width - 114. ..width - 10.).contains(&x) && (18. ..46.).contains(&y))
    }
    pub fn press(&mut self, event: &MouseDownEvent, window: &mut Window) -> anyhow::Result<bool> {
        if event.button != MouseButton::Left
            || !Self::hit_test(event.position, window.viewport_size().width / px(1.))
        {
            return Ok(false);
        }
        self.dragged = false;
        if event.click_count > 0 && event.click_count.is_multiple_of(2) {
            self.origin = None;
            self.dragged = true;
            crate::window::request_action(window, crate::window::Action::ToggleMaximize)?;
            Ok(true)
        } else {
            self.origin = Some(event.position);
            Ok(false)
        }
    }
    pub fn move_pointer(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
    ) -> anyhow::Result<bool> {
        let Some(origin) = self.origin else {
            return Ok(false);
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.origin = None;
            return Ok(false);
        }
        let delta = event.position - origin;
        if (delta.x / px(1.)).powi(2) + (delta.y / px(1.)).powi(2) < 16. {
            return Ok(false);
        }
        self.origin = None;
        self.dragged = true;
        crate::window::request_move(window)?;
        Ok(true)
    }
    pub fn release(&mut self) {
        self.origin = None;
    }
}
