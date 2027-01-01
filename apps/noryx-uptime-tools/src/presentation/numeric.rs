//! Bind the shared NumberInput to validated domain ranges; no local control renderer.
use super::*;
use noryx_ui::catalog::controls::{
    Disableable,
    input::{InputState, NumberInput, NumberInputEvent, StepAction},
};
#[derive(Clone, Copy)]
pub(super) enum Rule {
    Integer(i128, i128),
    Decimal(f64, f64, f64),
    Money(bool),
}
impl Rule {
    fn allows(self, text: &str) -> bool {
        if text.len() > 128 {
            return false;
        }
        let negative = match self {
            Self::Integer(min, _) => min < 0,
            Self::Decimal(min, _, _) => min < 0.,
            Self::Money(signed) => signed,
        };
        if text.is_empty() || negative && text == "-" {
            return true;
        }
        let digits = if negative {
            text.strip_prefix('-').unwrap_or(text)
        } else {
            text
        };
        if !digits.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
            return false;
        }
        match self {
            Self::Integer(min, max) => text
                .parse::<i128>()
                .is_ok_and(|value| (min..=max).contains(&value)),
            Self::Decimal(min, max, _) => {
                digits == "."
                    || text
                        .parse::<f64>()
                        .is_ok_and(|value| value.is_finite() && value >= min && value <= max)
            }
            Self::Money(signed) => {
                digits == "."
                    || crate::editor::parse_amount(text).is_ok_and(|value| signed || value >= 0)
            }
        }
    }
    fn step(self, text: &str, up: bool) -> String {
        let direction = if up { 1 } else { -1 };
        match self {
            Self::Integer(min, max) => text
                .parse::<i128>()
                .unwrap_or(0)
                .saturating_add(direction)
                .clamp(min, max)
                .to_string(),
            Self::Decimal(min, max, step) => {
                let value =
                    (text.parse::<f64>().unwrap_or(0.) + direction as f64 * step).clamp(min, max);
                let result = format!("{value:.12}");
                result
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_owned()
            }
            Self::Money(signed) => {
                let min = if signed {
                    -1_000_000_000 * crate::editor::UNITS
                } else {
                    0
                };
                let next = crate::editor::parse_amount(text)
                    .unwrap_or(0)
                    .saturating_add(direction as i64 * crate::editor::UNITS)
                    .clamp(min, 1_000_000_000 * crate::editor::UNITS);
                crate::editor::display_amount(next)
            }
        }
    }
}
pub(super) fn new(
    value: &str,
    rule: Rule,
    window: &mut Window,
    cx: &mut Context<Manager>,
) -> Entity<InputState> {
    let input = cx.new(|cx| {
        InputState::new(window, cx)
            .default_value(value.to_owned())
            .validate(move |value, _| rule.allows(value))
    });
    cx.observe(&input, |_, _, cx| cx.notify()).detach();
    cx.subscribe_in(
        &input,
        window,
        move |_, state, event: &NumberInputEvent, window, cx| {
            let NumberInputEvent::Step(action) = event;
            let next = rule.step(&state.read(cx).value(), *action == StepAction::Increment);
            state.update(cx, |input, cx| input.set_value(next, window, cx));
        },
    )
    .detach();
    input
}
pub(super) fn view(input: &Entity<InputState>, enabled: bool) -> NumberInput {
    NumberInput::new(input).disabled(!enabled).w_full()
}
#[cfg(test)]
mod tests {
    use super::Rule;
    #[test]
    fn rejects_text_nonfinite_out_of_range_and_fractional_integers() {
        let integer = Rule::Integer(0, 100);
        for bad in ["abc", "1.5", "-1", "101", "NaN"] {
            assert!(!integer.allows(bad));
        }
        let decimal = Rule::Decimal(0., 2., 0.1);
        for bad in ["abc", "NaN", "inf", "2.1", "1..2"] {
            assert!(!decimal.allows(bad));
        }
        assert!(decimal.allows("1.25") && decimal.allows(""));
    }
    #[test]
    fn stepping_preserves_full_seed_and_fixed_point_money_precision() {
        let seed = Rule::Integer(0, u64::MAX as i128);
        assert_eq!(
            seed.step("18446744073709551614", true),
            "18446744073709551615"
        );
        assert_eq!(
            seed.step("18446744073709551615", true),
            "18446744073709551615"
        );
        let money = Rule::Money(true);
        assert_eq!(money.step("100.12345678", true), "101.12345678");
        assert!(!money.allows("100.123456789") && !Rule::Money(false).allows("-1"));
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod regression {
    use crate::{
        presentation::{Manager, beta_ui, editor_ui, theme},
        save,
    };
    use gpui::{IntoElement, TestAppContext, WindowAppearance, point, px, size};
    use noryx_ui::catalog::controls::input::{NumberInputEvent, StepAction};
    #[gpui::test]
    fn numeric_record_input_rejects_text_steps_and_only_stages_on_save(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|window, cx| {
            let mut manager = Manager::with_preferences(
                window,
                cx,
                WindowAppearance::Dark,
                theme::Preferences::default(),
            );
            manager.applied_caption =
                Some(manager.preferences.appearance.dark(window.appearance()));
            manager
        });
        let index = view.update(cx, |this, cx| {
            this.selected_save = Some("synthetic.save".into());
            this.loaded = Some(save::decode(save::analysis::tests::fixture()).unwrap());
            this.sync_editor(cx);
            this.editor.section = editor_ui::Section::Beta(save::analysis::Area::Hardware);
            this.editor
                .beta
                .fields
                .iter()
                .position(|f| f.definition.id == "components:1:health_pct")
                .unwrap()
        });
        cx.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.beta_action(index, beta_ui::Action::Edit, window, cx)
            })
        });
        for _ in 0..3 {
            cx.draw(point(px(0.), px(0.)), size(px(1600.), px(900.)), |_, _| {
                view.clone().into_any_element()
            });
        }
        cx.update(|window, cx| {
            view.update(cx, |this, cx| {
                let input = this.editor.beta.fields[index].number.as_ref().unwrap();
                input.update(cx, |input, cx| input.insert("oops", window, cx));
                assert_eq!(input.read(cx).value(), "95");
                input.update(cx, |_, cx| {
                    cx.emit(NumberInputEvent::Step(StepAction::Increment))
                });
            })
        });
        view.read_with(cx, |this, cx| {
            assert_eq!(
                this.editor.beta.fields[index]
                    .number
                    .as_ref()
                    .unwrap()
                    .read(cx)
                    .value(),
                "96"
            );
            assert!(this.editor.beta.edits().is_empty());
        });
        cx.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.beta_action(index, beta_ui::Action::Save, window, cx)
            })
        });
        view.read_with(cx, |this, _| {
            assert_eq!(this.editor.beta.edits()[0].value.as_i64(), Some(96));
            assert_eq!(
                save::analysis::Analysis::read(this.loaded.as_ref().unwrap())
                    .fields
                    .iter()
                    .find(|f| f.id == "components:1:health_pct")
                    .unwrap()
                    .original
                    .as_i64(),
                Some(95)
            );
        });
    }
}
