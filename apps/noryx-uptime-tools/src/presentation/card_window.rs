//! Keep variable-height mod cards intact. Reserve space above and below the
//! viewport and replace estimates with actual row heights after layout.
use super::*;
use std::{cell::RefCell, ops::Range, rc::Rc};
const GAP: f32 = 8.;
const ESTIMATE: f32 = 128.;
#[derive(Default)]
pub(super) struct CardWindow(Rc<RefCell<Heights>>);
#[derive(Default)]
struct Heights {
    width: f32,
    sizes: Vec<f32>,
}
impl Heights {
    fn visible(
        &mut self,
        len: usize,
        (offset, height, width): (f32, f32, f32),
    ) -> (Range<usize>, f32, f32) {
        if self.sizes.len() != len || self.width != width {
            self.sizes = vec![ESTIMATE; len];
            self.width = width;
        }
        let total: f32 = self.sizes.iter().sum();
        let offset = offset.min((total - height).max(0.));
        let top = (offset - 2. * ESTIMATE).max(0.);
        let bottom = offset + if height > 0. { height } else { 900. } + 2. * ESTIMATE;
        let mut start = 0;
        let mut end = 0;
        let mut y = 0.;
        let mut before = 0.;
        let mut after = 0.;
        for (i, stride) in self.sizes.iter().enumerate() {
            if y + stride <= top && i + 1 < len {
                start = i + 1;
                before += stride;
            }
            if y < bottom || i == start {
                end = i + 1;
            } else {
                after += stride;
            }
            y += stride;
        }
        (start..end, before, after)
    }
}
impl CardWindow {
    pub fn render(
        &self,
        id: &'static str,
        scroll: &scrollbars::ScrollState,
        len: usize,
        mut card: impl FnMut(usize) -> Div,
    ) -> Stateful<Div> {
        let (range, before, after) = self.0.borrow_mut().visible(len, scroll.vertical_viewport());
        let mut list = div()
            .id(id)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(GAP));
        if before > GAP {
            list = list.child(div().flex_none().h(px(before - GAP)));
        }
        for i in range {
            let heights = self.0.clone();
            let measure = canvas(
                move |bounds, _, _| {
                    if let Some(size) = heights.borrow_mut().sizes.get_mut(i) {
                        *size = (bounds.size.height / px(1.) + GAP).max(GAP);
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0();
            list = list.child(
                div()
                    .relative()
                    .flex_none()
                    .w_full()
                    .child(card(i))
                    .child(measure),
            );
        }
        if after > GAP {
            list = list.child(div().flex_none().h(px(after - GAP)));
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::{Heights, IntoElement, ParentElement, Range, Ui, UptimeComponents, div};
    #[test]
    fn layout_preserves_gaps_and_mixed_heights() {
        let mut h = Heights {
            width: 500.,
            sizes: (0..256)
                .map(|i| if i % 3 == 0 { 164. } else { 112. })
                .collect(),
        };
        let total: f32 = h.sizes.iter().sum();
        for top in (0..total as usize).step_by(64) {
            let (range, before, after) = h.visible(256, (top as f32, 620., 500.));
            assert!(range.len() <= 12 && before <= top as f32);
            assert_eq!(before + h.sizes[range].iter().sum::<f32>() + after, total);
            assert!(total - after >= (top as f32 + 620.).min(total));
        }
        let (range, _, _) = h.visible(0, (0., 0., 0.));
        assert!(range.is_empty());
    }
    #[test]
    fn measure_mod_cards() {
        use noryx_ui::Tone;
        let ui = Ui::new(true);
        let sample = |range: Range<usize>| {
            let mut list = div();
            for index in range {
                let button =
                    ui.action(format!("add-example.{index}"), "+ Add", Tone::Primary, true);
                list = list.child(ui.0.mod_card(
                    format!("Example {index}"),
                    "1.0.0",
                    format!("Hardware only · Local · example-{index}"),
                    Tone::Neutral,
                    button,
                    ui.fallback().into_any_element(),
                ));
            }
            std::hint::black_box(list);
        };
        let mut heights = Heights::default();
        let start = std::time::Instant::now();
        for _ in 0..20 {
            sample(0..256);
        }
        let full = start.elapsed();
        let start = std::time::Instant::now();
        let mut count = 0;
        for i in 0..20 {
            let (range, _, _) = heights.visible(256, (i as f32 * 64., 620., 500.));
            count += range.len();
            sample(range);
        }
        eprintln!(
            "20 passes with 256 cards: 5120 built in {full:?} vs {count} in {:?}",
            start.elapsed()
        );
        assert!(count < 220);
    }
}
