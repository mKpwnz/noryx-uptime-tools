//! Per-field staging; locked fields contain no editable input handler.
use super::*;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Field {
    Title,
    Cash,
}
impl Field {
    pub(super) fn index(self) -> usize {
        match self {
            Self::Title => 0,
            Self::Cash => 1,
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Cash => "cash",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Title => "Snapshot title",
            Self::Cash => "Balance (USD)",
        }
    }
    fn validate(self, text: &str) -> Result<String> {
        match self {
            Self::Title => crate::editor::title(text),
            Self::Cash => crate::editor::parse_amount(text).map(crate::editor::display_amount),
        }
    }
}
#[derive(Clone, Copy)]
pub(super) enum FieldAction {
    Edit,
    Reset,
    Save,
    Restore,
}
pub(super) struct FieldState {
    pub(super) input: Entity<input::TextInput>,
    pub(super) number: Option<Entity<noryx_ui::catalog::controls::input::InputState>>,
    pub(super) original: String,
    pub(super) accepted: String,
    pub(super) editing: bool,
    error: Option<String>,
}
impl FieldState {
    pub(super) fn new(cx: &mut Context<Manager>) -> Self {
        let input = cx.new(|cx| input::TextInput::new(cx, ""));
        cx.observe(&input, |_, _, cx| cx.notify()).detach();
        Self {
            input,
            number: None,
            original: String::new(),
            accepted: String::new(),
            editing: false,
            error: None,
        }
    }
    pub(super) fn reset_source(&mut self, value: String, cx: &mut Context<Manager>) {
        self.original = value.clone();
        self.accepted = value.clone();
        self.editing = false;
        self.number = None;
        self.error = None;
        self.input
            .update(cx, |input, cx| input.set_value(&value, cx));
    }
    pub(super) fn changed(&self) -> bool {
        self.original != self.accepted
    }
}
impl Manager {
    pub(super) fn field_action(
        &mut self,
        field: Field,
        action: FieldAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_busy() || (field == Field::Cash && self.editor.original_cash.is_none()) {
            return;
        }
        let state = &mut self.editor.fields[field.index()];
        if !matches!(action, FieldAction::Edit | FieldAction::Restore) && !state.editing {
            return;
        }
        state.error = None;
        self.plan = None;
        match action {
            FieldAction::Edit => {
                state.editing = true;
                state
                    .input
                    .update(cx, |input, cx| input.set_value(&state.accepted, cx));
                if field == Field::Cash {
                    let number =
                        numeric::new(&state.accepted, numeric::Rule::Money(true), window, cx);
                    number.focus_handle(cx).focus(window);
                    state.number = Some(number);
                } else {
                    state.input.focus_handle(cx).focus(window);
                }
            }
            FieldAction::Reset => {
                state.editing = false;
                state
                    .input
                    .update(cx, |input, cx| input.set_value(&state.accepted, cx));
                self.focus.focus(window);
            }
            FieldAction::Save => match field.validate(
                &state
                    .number
                    .as_ref()
                    .map(|input| input.read(cx).value().to_string())
                    .unwrap_or_else(|| state.input.read(cx).value().to_owned()),
            ) {
                Ok(value) => {
                    state.accepted = value;
                    state.editing = false;
                    self.focus.focus(window);
                }
                Err(error) => state.error = Some(error.to_string()),
            },
            FieldAction::Restore => {
                state.accepted = state.original.clone();
                state.editing = false;
                state
                    .input
                    .update(cx, |input, cx| input.set_value(&state.original, cx));
                self.focus.focus(window);
            }
        }
        cx.notify();
    }
    pub(super) fn editor_field(&self, field: Field, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let state = &self.editor.fields[field.index()];
        let mut row = div()
            .flex()
            .flex_1()
            .min_w_0()
            .max_w(px(560.))
            .items_center()
            .gap_1();
        row = row.child(
            if state.editing
                && let Some(number) = &state.number
            {
                div()
                    .flex_1()
                    .min_w_0()
                    .child(numeric::view(number, !self.is_busy()))
                    .into_any_element()
            } else if state.editing {
                div()
                    .flex_1()
                    .min_w_0()
                    .child(state.input.clone())
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .px_3()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(ui.rgb(BORDER).opacity(0.65))
                    .bg(ui.rgb(if ui.dark { 0x12151a } else { SIDEBAR }))
                    .child(ui.label(state.accepted.clone(), MUTED, 14.).truncate())
                    .into_any_element()
            },
        );
        let buttons: Vec<_> = if state.editing {
            vec![
                (FieldAction::Reset, "Reset", false),
                (FieldAction::Save, "Apply", true),
            ]
        } else if state.changed() {
            vec![
                (FieldAction::Restore, "Restore original value", false),
                (FieldAction::Edit, "Edit", false),
            ]
        } else {
            vec![(FieldAction::Edit, "Edit", false)]
        };
        for (action, label, primary) in buttons {
            let tag = match action {
                FieldAction::Edit => "edit",
                FieldAction::Reset => "reset",
                FieldAction::Save => "save",
                FieldAction::Restore => "restore",
            };
            let id = SharedString::from(format!("field-{tag}-{}", field.id()));
            use noryx_ui::icons::IconName;
            let glyph = match action {
                FieldAction::Edit => IconName::Edit02,
                FieldAction::Reset => IconName::Cancel01,
                FieldAction::Save => IconName::Tick02,
                FieldAction::Restore => IconName::Undo02,
            };
            let enabled =
                !self.is_busy() && (field != Field::Cash || self.editor.original_cash.is_some());
            let tip = SharedString::from(format!("tip-{id}"));
            let control = ui
                .glyph_action(id.clone(), glyph, enabled)
                .text_color(ui.rgb(if primary { ACCENT_TEXT } else { MUTED }))
                .debug_selector(move || id.to_string())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.field_action(field, action, window, cx)
                }));
            row = row.child(noryx_ui::tooltip::text(
                tip,
                format!("{label} · {}", field.label()),
                control,
            ));
        }
        div()
            .rounded_md()
            .bg(ui.rgb(BG).blend(ui.rgb(SURFACE).opacity(0.55)))
            .px_3()
            .py(px(11.))
            .mb(px(3.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        ui.label(field.label(), TEXT, 14.)
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_1()
                            .min_w(px(120.)),
                    )
                    .child(row),
            )
            .when(state.editing && field == Field::Cash, |body| {
                body.child(
                    ui.meta("-1,000,000,000 to +1,000,000,000 USD · native precision preserved")
                        .mt_1(),
                )
            })
            .when(state.changed(), |body| {
                body.child(ui.meta(format!("Original: {}", state.original)).mt_1())
            })
            .when_some(state.error.as_ref(), |this, error| {
                this.child(ui.label(error.clone(), 0xF59290, FONT_META).mt_2())
            })
    }
    #[cfg(windows)]
    pub(in crate::presentation) fn editor_demo_editing(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.field_action(Field::Cash, FieldAction::Edit, window, cx);
        self.editor.fields[Field::Cash.index()]
            .number
            .as_ref()
            .unwrap()
            .update(cx, |input, cx| input.set_value("2500000.25", window, cx));
    }
    #[cfg(windows)]
    pub(in crate::presentation) fn editor_demo_values(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for (field, value) in [
            (Field::Title, "Before the expansion — Edited"),
            (Field::Cash, "2500000.25"),
        ] {
            self.field_action(field, FieldAction::Edit, window, cx);
            if let Some(number) = &self.editor.fields[field.index()].number {
                number.update(cx, |input, cx| {
                    input.set_value(value.to_owned(), window, cx)
                });
            } else {
                self.editor.fields[field.index()]
                    .input
                    .update(cx, |input, cx| input.set_value(value, cx));
            }
            self.field_action(field, FieldAction::Save, window, cx);
        }
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod regression;

impl Manager {
    pub(in crate::presentation) fn has_editor_changes(&self) -> bool {
        !self.additions.is_empty()
            || !self.removals.is_empty()
            || self
                .editor
                .fields
                .iter()
                .any(|field| field.editing || field.changed())
            || self.editor.beta.pending()
            || self.editor.beta.changed()
    }

    pub(in crate::presentation) fn has_pending_fields(&self) -> bool {
        self.editor.fields.iter().any(|field| field.editing) || self.editor.beta.pending()
    }
    pub(in crate::presentation) fn editor_ready(&self) -> bool {
        self.dependency_conflict().is_none()
            && self.loaded.is_some()
            && self.selected_save.is_some()
            && !self.has_pending_fields()
            && self.has_editor_changes()
    }
    pub(in crate::presentation) fn editor_draft(&self) -> Result<(String, Option<i64>)> {
        anyhow::ensure!(
            self.editor_ready(),
            "Confirm every edited field with Apply before reviewing"
        );
        let title = crate::editor::title(&self.editor.fields[Field::Title.index()].accepted)?;
        let cash = &self.editor.fields[Field::Cash.index()];
        let amount = if cash.changed() {
            Some(crate::editor::parse_amount(&cash.accepted)?)
        } else {
            None
        };
        Ok((title, amount))
    }
    pub(in crate::presentation) fn editor_change_labels(&self) -> Vec<String> {
        let mut labels: Vec<_> = [Field::Title, Field::Cash]
            .into_iter()
            .filter_map(|field| {
                let state = &self.editor.fields[field.index()];
                state
                    .changed()
                    .then(|| format!("{}: {} → {}", field.label(), state.original, state.accepted))
            })
            .collect();
        labels.extend(self.editor.beta.labels());
        labels
    }
}
