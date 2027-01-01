//! Application value binding only. The toolkit Select owns its popup, keyboard and focus behavior.
use super::*;
use noryx_ui::catalog::controls::{
    IndexPath, Sizable,
    select::{Select, SelectEvent, SelectState},
};
pub(super) type ChoiceState = SelectState<Vec<SharedString>>;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Appearance,
    RackView,
    ProjectSort,
    Beta(usize),
}
pub(super) struct State {
    pub appearance: Entity<ChoiceState>,
    rack_view: Entity<ChoiceState>,
    project_sort: Entity<ChoiceState>,
    pub dismiss: bool,
}
impl State {
    pub fn new(
        mode: theme::Mode,
        default_view: theme::RackView,
        window: &mut Window,
        cx: &mut Context<Manager>,
    ) -> Self {
        let values: Vec<SharedString> = ["System", "Light", "Dark"]
            .into_iter()
            .map(SharedString::from)
            .collect();
        let selected = match mode {
            theme::Mode::System => 0,
            theme::Mode::Light => 1,
            theme::Mode::Dark => 2,
        };
        let appearance =
            cx.new(|cx| SelectState::new(values, Some(IndexPath::new(selected)), window, cx));
        cx.subscribe_in(
            &appearance,
            window,
            |this, _, event: &SelectEvent<Vec<SharedString>>, window, cx| {
                if this.is_busy() {
                    return;
                }
                if let SelectEvent::Confirm(Some(value)) = event {
                    this.preferences.appearance = match value.as_ref() {
                        "Light" => theme::Mode::Light,
                        "Dark" => theme::Mode::Dark,
                        _ => theme::Mode::System,
                    };
                    this.sync_theme(window, cx);
                    this.remember_preferences();
                    cx.notify();
                }
            },
        )
        .detach();
        let choices = theme::RackView::OPTIONS;
        let selected = choices
            .iter()
            .position(|(_, v)| *v == default_view)
            .map(IndexPath::new);
        let labels = choices
            .iter()
            .map(|(label, _)| SharedString::from(*label))
            .collect::<Vec<_>>();
        let rack_view = cx.new(|cx| SelectState::new(labels, selected, window, cx));
        cx.subscribe_in(
            &rack_view,
            window,
            |this, _, event: &SelectEvent<Vec<SharedString>>, _, cx| {
                if !this.is_busy()
                    && let SelectEvent::Confirm(Some(label)) = event
                    && let Some((_, mode)) = theme::RackView::OPTIONS
                        .iter()
                        .find(|(s, _)| *s == label.as_ref())
                {
                    this.preferences.set_designer_view(*mode);
                    this.update_rack_defaults();
                    this.remember_preferences();
                    cx.notify();
                }
            },
        )
        .detach();
        let names = ["Name", "Capacity", "Cost"]
            .into_iter()
            .map(SharedString::from)
            .collect::<Vec<_>>();
        let project_sort =
            cx.new(|cx| SelectState::new(names, Some(IndexPath::new(0)), window, cx));
        cx.subscribe_in(
            &project_sort,
            window,
            |this, _, event: &SelectEvent<Vec<SharedString>>, _, cx| {
                if let SelectEvent::Confirm(Some(name)) = event {
                    this.planner.project_sort = name.to_string();
                    cx.notify();
                }
            },
        )
        .detach();
        Self {
            project_sort,
            rack_view,
            appearance,
            dismiss: false,
        }
    }
}
impl Manager {
    pub(super) fn create_field_select(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(field) = self.editor.beta.fields.get(index) else {
            return;
        };
        use save::analysis::FieldKind;
        let (values, selected): (Vec<SharedString>, _) = match &field.definition.kind {
            FieldKind::Choice(choices) => (
                choices.iter().cloned().map(Into::into).collect(),
                choices
                    .iter()
                    .position(|choice| choice == &field.draft)
                    .map(IndexPath::new),
            ),
            FieldKind::Bool | FieldKind::Unlock(_) => {
                let options = if matches!(field.definition.kind, FieldKind::Bool) {
                    ["Disabled", "Enabled"]
                } else {
                    ["No", "Yes"]
                };
                (
                    options.into_iter().map(Into::into).collect(),
                    Some(IndexPath::new(usize::from(field.draft == "true"))),
                )
            }
            _ => return,
        };
        let state = cx.new(|cx| SelectState::new(values, selected, window, cx));
        cx.subscribe_in(&state, window, move |this, _, event, window, cx| {
            if this.is_busy() {
                return;
            }
            if let SelectEvent::Confirm(Some(value)) = event
                && let Some(field) = this
                    .editor
                    .beta
                    .fields
                    .get_mut(index)
                    .filter(|field| field.editing)
            {
                if matches!(
                    field.definition.kind,
                    FieldKind::Bool | FieldKind::Unlock(_)
                ) {
                    if (field.draft == "true") != matches!(value.as_ref(), "Yes" | "Enabled") {
                        this.beta_action(index, beta_ui::Action::Toggle, window, cx);
                    }
                    return;
                }
                field.draft = value.to_string();
                this.plan = None;
                cx.notify();
            }
        })
        .detach();
        self.editor.beta.fields[index].choice = Some(state);
    }
    pub(super) fn sync_designer_select(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mode = self.preferences.designer_view();
        let index = theme::RackView::OPTIONS
            .iter()
            .position(|(_, v)| *v == mode)
            .map(IndexPath::new);
        self.select
            .rack_view
            .update(cx, |state, cx| state.set_selected_index(index, window, cx));
    }
    pub(super) fn sync_select_controls(&mut self, cx: &mut Context<Self>) {
        if !self.select.dismiss {
            return;
        }
        self.select.dismiss = false;
        if let Some(state) = &self.explorer.source_picker {
            state.update(cx, |v, cx| v.dismiss(cx));
        }
        self.select
            .project_sort
            .update(cx, |state, cx| state.dismiss(cx));
        self.select
            .rack_view
            .update(cx, |state, cx| state.dismiss(cx));
        self.select
            .appearance
            .update(cx, |state, cx| state.dismiss(cx));
        for field in &self.editor.beta.fields {
            if let Some(state) = &field.choice {
                state.update(cx, |state, cx| state.dismiss(cx));
            }
        }
    }
    pub(super) fn select_button(&self, target: Target, _: &Context<Self>) -> Stateful<Div> {
        let (state, label, id) = match target {
            Target::ProjectSort => (
                Some(&self.select.project_sort),
                "Name".to_owned(),
                "project-sort".to_owned(),
            ),
            Target::RackView => (
                Some(&self.select.rack_view),
                "Live 3D".to_owned(),
                "rack-view-select".to_owned(),
            ),
            Target::Appearance => (
                Some(&self.select.appearance),
                "System".to_owned(),
                "appearance-select".to_owned(),
            ),
            Target::Beta(index) => {
                let field = &self.editor.beta.fields[index];
                (
                    field.choice.as_ref(),
                    field.draft.clone(),
                    format!("beta-select-{index}"),
                )
            }
        };
        let frame = div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id.clone())
            .w(px(match target {
                Target::Appearance => 148.,
                Target::ProjectSort => 144.,
                Target::RackView => 188.,
                Target::Beta(_) => 220.,
            }))
            .when(matches!(target, Target::Beta(_)), |v| v.w_full())
            .h(px(noryx_ui::ControlSize::Default.height()))
            .flex_none();
        match state {
            Some(state) => frame.child(
                Select::new(state)
                    .islands(true)
                    .placeholder(label)
                    .text_size(px(14.))
                    .px_2()
                    .h(px(32.))
                    .rounded(px(4.))
                    .menu_width(px(240.))
                    .with_size(noryx_ui::catalog::controls::Size::Medium)
                    .disabled(self.is_busy()),
            ),
            None => frame.child(self.ui.meta("Unavailable")),
        }
    }
}
