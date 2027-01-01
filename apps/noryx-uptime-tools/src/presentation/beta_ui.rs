//! Functional BETA pages use only the decoded selected snapshot and shared controls.
use super::*;
use crate::save::analysis::{Analysis, Area, FieldDef, FieldKind};
use rmpv::Value;
pub(super) struct FieldState {
    pub definition: FieldDef,
    pub accepted: Value,
    pub draft: String,
    pub editing: bool,
    pub input: Option<Entity<input::TextInput>>,
    pub choice: Option<Entity<select::ChoiceState>>,
    pub number: Option<Entity<noryx_ui::catalog::controls::input::InputState>>,
    error: Option<String>,
}
pub(super) struct State {
    pub(super) preview: inventory_ui::DevicePreview,
    pub(super) part_index: inventory_ui::PartsIndex,
    pub analysis: Analysis,
    pub fields: Vec<FieldState>,
    pub query: Entity<input::TextInput>,
    check_page: BTreeMap<String, usize>,
    pub(super) expanded: BTreeSet<String>,
    pub(super) history: Vec<super::inventory_ui::Location>,
    pub(super) detail_tab: usize,
    pub(super) workload_sources: [Option<usize>; 2],
    pub(super) detail: Option<usize>,
    pub(super) part_detail: Option<usize>,
    pub(super) detail_focus: FocusHandle,
    pub(super) tables: [Entity<noryx_ui::catalog::data_table::DataTable>; 6],
    pub(super) table_records: [Vec<String>; 6],
    pub(super) table_query: String,
}
impl State {
    pub fn new(window: &mut Window, cx: &mut Context<Manager>) -> Self {
        let query = cx.new(|cx| input::TextInput::new(cx, "").with_placeholder("Find a record…"));
        cx.observe(&query, |_, _, cx| cx.notify()).detach();
        Self {
            analysis: Analysis::default(),
            preview: Default::default(),
            part_index: Default::default(),
            fields: Vec::new(),
            query,
            check_page: BTreeMap::new(),
            expanded: BTreeSet::new(),
            history: Vec::new(),
            detail_tab: 0,
            workload_sources: [None; 2],
            detail: None,
            part_detail: None,
            detail_focus: cx.focus_handle(),
            tables: super::inventory_ui::tables(window, cx),
            table_records: std::array::from_fn(|_| Vec::new()),
            table_query: String::new(),
        }
    }
    pub fn reset(&mut self, analysis: Analysis, cx: &mut Context<Manager>) {
        self.fields = analysis
            .fields
            .iter()
            .map(|definition| FieldState {
                accepted: definition.original.clone(),
                draft: definition.input(&definition.original),
                definition: definition.clone(),
                editing: false,
                input: None,
                choice: None,
                number: None,
                error: None,
            })
            .collect();
        self.analysis = analysis;
        self.preview.clear(cx);
        self.populate_tables(cx);
        self.check_page.clear();
        self.expanded.clear();
        self.query.update(cx, |input, cx| input.set_value("", cx));
    }
    pub fn changed(&self) -> bool {
        self.fields
            .iter()
            .any(|field| field.accepted != field.definition.original)
    }
    pub fn pending(&self) -> bool {
        self.fields.iter().any(|field| field.editing)
    }
    pub fn edits(&self) -> Vec<save::editing::Edit> {
        self.fields
            .iter()
            .filter(|field| field.accepted != field.definition.original)
            .map(|field| save::editing::Edit {
                id: field.definition.id.clone(),
                value: field.accepted.clone(),
            })
            .collect()
    }
    pub fn labels(&self) -> Vec<String> {
        self.fields
            .iter()
            .filter(|field| field.accepted != field.definition.original)
            .map(|field| {
                format!(
                    "{}{}: {} → {}",
                    self.analysis
                        .records
                        .iter()
                        .find(
                            |r| r.area != Area::Services && r.fields.contains(&field.definition.id)
                        )
                        .map(|r| format!("{} · ", r.title))
                        .unwrap_or_default(),
                    field.definition.label,
                    field.definition.input(&field.definition.original),
                    field.definition.input(&field.accepted)
                )
            })
            .collect()
    }
}
#[derive(Clone, Copy)]
pub(super) enum Action {
    Edit,
    Reset,
    Save,
    Restore,
    Toggle,
}
impl Manager {
    pub(super) fn beta_action(
        &mut self,
        index: usize,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_busy() {
            return;
        }
        let after_edit_focus = if self.editor.beta.detail.is_some() {
            self.editor.beta.detail_focus.clone()
        } else {
            self.focus.clone()
        };
        let Some(field) = self.editor.beta.fields.get_mut(index) else {
            return;
        };
        if !matches!(action, Action::Edit | Action::Restore) && !field.editing {
            return;
        }
        self.plan = None;
        field.error = None;
        match action {
            Action::Edit => {
                field.editing = true;
                field.draft = field.definition.input(&field.accepted);
                let rule = match field.definition.kind {
                    FieldKind::Integer(min, max) => {
                        Some(numeric::Rule::Integer(min as i128, max as i128))
                    }
                    FieldKind::Decimal(min, max) => Some(numeric::Rule::Decimal(min, max, 0.1)),
                    _ => None,
                };
                if let Some(rule) = rule {
                    let input = numeric::new(&field.draft, rule, window, cx);
                    input.focus_handle(cx).focus(window);
                    field.number = Some(input);
                } else if matches!(field.definition.kind, FieldKind::Text) {
                    let value = field.draft.clone();
                    let input = cx.new(|cx| input::TextInput::new(cx, &value));
                    cx.observe(&input, |_, _, cx| cx.notify()).detach();
                    input.focus_handle(cx).focus(window);
                    field.input = Some(input);
                }
            }
            Action::Reset => {
                field.editing = false;
                field.input = None;
                field.number = None;
                after_edit_focus.focus(window);
            }
            Action::Restore => {
                field.accepted = field.definition.original.clone();
                field.editing = false;
                field.input = None;
                field.number = None;
                after_edit_focus.focus(window);
            }
            Action::Toggle => {
                field.draft = if field.draft == "true" {
                    "false"
                } else {
                    "true"
                }
                .into();
            }
            Action::Save => {
                let value = field
                    .number
                    .as_ref()
                    .map(|number| number.read(cx).value().to_string())
                    .or_else(|| {
                        field
                            .input
                            .as_ref()
                            .map(|input| input.read(cx).value().to_owned())
                    })
                    .unwrap_or_else(|| field.draft.clone());
                match field.definition.parse(&value) {
                    Ok(value) => {
                        if matches!(field.definition.kind, FieldKind::Unlock(_))
                            && field.definition.original.as_bool() == Some(true)
                            && value.as_bool() == Some(false)
                        {
                            field.error=Some("An existing service unlock cannot be removed while saved workload dependencies are unverified.".into());
                        } else {
                            field.accepted = value;
                            field.editing = false;
                            field.input = None;
                            field.number = None;
                            after_edit_focus.focus(window);
                        }
                    }
                    Err(error) => field.error = Some(error.to_string()),
                }
            }
        }
        if matches!(action, Action::Edit) {
            self.create_field_select(index, window, cx);
        }
        if !self.editor.beta.fields[index].editing {
            self.editor.beta.fields[index].choice = None;
        }
        cx.notify();
    }
    pub(super) fn beta_field(&self, index: usize, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        div()
            .px_3()
            .py_2()
            .min_h(px(54.))
            .mb(px(3.))
            .rounded(px(4.))
            .bg(ui.rgb(if ui.dark { 0x20242c } else { SURFACE }))
            .flex()
            .items_center()
            .child(self.beta_field_content(index, cx).flex_1())
    }
    pub(super) fn beta_field_content(&self, index: usize, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let field = &self.editor.beta.fields[index];
        let service = field.definition.area == Area::Services
            || (field.definition.area == Area::Customers && self.editor.beta.detail.is_none());
        let mut row = div()
            .flex()
            .min_w_0()
            .items_center()
            .gap_1()
            .when(service, |v| v.w(relative(0.39)).min_w(px(246.)))
            .when(!service, |v| v.flex_1());
        let contents = if field.editing {
            match &field.definition.kind {
                FieldKind::Integer(_, _) | FieldKind::Decimal(_, _) => div()
                    .flex_1()
                    .min_w_0()
                    .children(
                        field
                            .number
                            .as_ref()
                            .map(|input| numeric::view(input, !self.is_busy())),
                    )
                    .into_any_element(),
                FieldKind::Choice(_) | FieldKind::Bool | FieldKind::Unlock(_) => div()
                    .flex_1()
                    .child(self.select_button(select::Target::Beta(index), cx))
                    .into_any_element(),
                _ => div()
                    .flex_1()
                    .min_w_0()
                    .children(field.input.clone())
                    .into_any_element(),
            }
        } else {
            let boolean = field.accepted.as_bool();
            let caption = match (&field.definition.kind, boolean) {
                (FieldKind::Bool, Some(on)) => if on { "Enabled" } else { "Disabled" }.to_owned(),
                (FieldKind::Unlock(_), Some(on)) => if on { "Yes" } else { "No" }.to_owned(),
                _ => crate::save::analysis::text(&field.accepted),
            };
            div()
                .h(px(32.))
                .flex_1()
                .min_w_0()
                .px_2()
                .flex()
                .items_center()
                .rounded(px(4.))
                .border_1()
                .border_color(ui.rgb(BORDER).opacity(0.65))
                .bg(ui.rgb(if ui.dark { 0x12151a } else { SIDEBAR }))
                .debug_selector(move || format!("beta-value-{index}"))
                .child(ui.label(caption, MUTED, 14.).truncate().flex_1().min_w_0())
                .when(
                    boolean.is_some() || matches!(field.definition.kind, FieldKind::Choice(_)),
                    |v| {
                        v.child(
                            noryx_ui::icons::Icon::new(noryx_ui::icons::IconName::ChevronDown)
                                .size(14.),
                        )
                    },
                )
                .into_any_element()
        };
        row = row.child(contents);
        let actions = if field.editing {
            vec![
                (Action::Reset, "Reset", false),
                (Action::Save, "Apply", true),
            ]
        } else if field.accepted != field.definition.original {
            vec![
                (Action::Restore, "Restore original value", false),
                (Action::Edit, "Edit", false),
            ]
        } else {
            vec![(Action::Edit, "Edit", false)]
        };
        for (action, label, primary) in actions {
            use noryx_ui::icons::IconName;
            let icon = match action {
                Action::Edit => IconName::Edit02,
                Action::Restore => IconName::Undo02,
                Action::Reset => IconName::Cancel01,
                Action::Save => IconName::Tick02,
                Action::Toggle => unreachable!(),
            };
            let control = ui
                .glyph_action(
                    SharedString::from(format!("beta-{label}-{index}")),
                    icon,
                    !self.is_busy(),
                )
                .text_color(ui.rgb(if primary { ACCENT_TEXT } else { MUTED }))
                .debug_selector(move || format!("beta-action-{label}-{index}"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.beta_action(index, action, window, cx)
                }));
            row = row.child(noryx_ui::tooltip::text(
                SharedString::from(format!("beta-tip-{label}-{index}")),
                label,
                control,
            ));
        }
        let label = if field.definition.id.starts_with("unlock:") {
            "Service unlocked".to_owned()
        } else if field.definition.id.starts_with("replicas:") {
            "Control-plane replicas".to_owned()
        } else if service {
            field
                .definition
                .label
                .trim_start_matches("CDN ")
                .replace("compression", "Compression")
                .replace("Default cache TTL", "Default TTL")
        } else {
            match field.definition.label.as_str() {
                "Name" => "Local name",
                "Automatic Layer 3 configuration" => "Auto L3 (global)",
                "Built-in firewall" => "Firewall",
                other => other,
            }
            .to_owned()
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .w_full()
                    .items_center()
                    .gap_2()
                    .child(
                        ui.label(label, TEXT, if service { 14. } else { 13. })
                            .when(service, |v| {
                                v.flex_1().min_w_0().font_weight(FontWeight::SEMIBOLD)
                            })
                            .when(!service, |v| {
                                v.w(px((self.hardware_width() * 0.32).min(136.)))
                                    .flex_none()
                                    .whitespace_normal()
                                    .text_color(ui.rgb(MUTED))
                            }),
                    )
                    .child(row),
            )
            .when(field.definition.original != field.accepted, |row| {
                row.child(
                    ui.meta(format!(
                        "Original: {}",
                        save::analysis::text(&field.definition.original)
                    ))
                    .mt_1(),
                )
            })
            .when_some(field.error.as_ref(), |this, error| {
                this.child(ui.label(error.clone(), 0xF59290, FONT_META).mt_2())
            })
    }
    pub(super) fn beta_content(&self, area: Area, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let state = &self.editor.beta;
        let service = match self.editor.section {
            editor_ui::Section::Service(service) => Some(service),
            _ => None,
        };
        let (title, context) = match area {
            Area::Overview => ("Snapshot overview", "Snapshot"),
            Area::Services => ("Services", "Services"),
            Area::Hardware => ("Hardware & parts", "Infrastructure"),
            Area::Network => ("Network", "Infrastructure"),
            Area::Customers => ("Customers", "Business"),
            Area::Workloads => ("Workloads", "Business"),
            Area::Diagnostics => ("Snapshot diagnostics", "Diagnostics"),
        };
        let description = format!("{context} · {}", self.editor.original_title);
        let title = service.map_or(title, |service| service.label());
        if super::inventory_ui::table_index(area).is_some() {
            return div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(ui.page_title(title, description))
                .child(self.inventory_table(area, cx));
        }

        let mut body = div().w_full();
        if area == Area::Diagnostics || area == Area::Services {
            let extras = state
                .analysis
                .unavailable
                .keys()
                .filter(|key| key.starts_with("extra:"))
                .count();
            let show_extra = state.expanded.contains("compatibility-extras");
            if area == Area::Diagnostics && !state.analysis.unavailable.is_empty() {
                let count = state.analysis.unavailable.len();
                let label = format!(
                    "{} unsupported fields · {count}",
                    if show_extra { "Hide" } else { "Show" }
                );
                body = body.child(
                    ui.island().p_4().mb_2()
                    .child(ui.meta(format!("{count} fields cannot be edited and are preserved. {extras} are additional snapshot sections.")).mb_2()).child(
                        ui.button("toggle-extra-sections", label, false, true)
                            .debug_selector(|| "unsupported-fields".into())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let set = &mut this.editor.beta.expanded;
                                if !set.remove("compatibility-extras") {
                                    set.insert("compatibility-extras".into());
                                }
                                cx.notify();
                            })),
                    ),
                );
            }
            for (id, reason) in &state.analysis.unavailable {
                if (id.starts_with("extra:") || area == Area::Diagnostics) && !show_extra {
                    continue;
                }
                if service.is_some_and(|s| !s.contains_field(id)) {
                    continue;
                }
                body = body.child(
                    ui.island()
                        .p_3()
                        .mb_2()
                        .child(ui.label(id.clone(), TEXT, FONT_BODY))
                        .child(ui.meta(format!("Read only · {reason}"))),
                );
            }
        }
        if area == Area::Overview {
            body = body.child(self.overview(cx));
            if let Some(saved) = &self.loaded
                && let Ok(cash) = save::cash(saved)
            {
                body = body.child(ui.island().p_4().mb_2().child(ui.label(
                    format!("Saved balance: ${}", crate::editor::display_amount(cash)),
                    TEXT,
                    FONT_BODY,
                )));
            }
        }
        if area == Area::Diagnostics {
            use save::analysis::diagnostics::Status;
            let checks = &state.analysis.checks;
            let mut summary = div().flex().flex_wrap().gap_2();
            for (status, label, variant) in [
                (Status::Passed, "Passed", noryx_ui::BadgeVariant::Success),
                (
                    Status::Warning,
                    "Attention",
                    noryx_ui::BadgeVariant::Warning,
                ),
                (
                    Status::Unavailable,
                    "Not checked / unavailable",
                    noryx_ui::BadgeVariant::Neutral,
                ),
            ] {
                summary = summary.child(
                    ui.badge(
                        format!(
                            "{label}: {}",
                            checks.iter().filter(|check| check.status == status).count()
                        ),
                        false,
                    )
                    .variant(variant),
                );
            }
            body=body.child(ui.island().p_4().mb_2().child(summary).child(ui.meta("Offline evidence from the original selected snapshot. Staged edits are not a new simulation. A zero without recorded measurements is unavailable, not healthy.").mt_2()));
            let mut ordered: Vec<_> = checks.iter().collect();
            ordered.sort_by_key(|check| match check.status {
                Status::Warning => 0,
                Status::Unavailable => 1,
                Status::Passed => 2,
            });
            let by_id: BTreeMap<_, _> = state
                .analysis
                .records
                .iter()
                .enumerate()
                .map(|(i, r)| (r.id.as_str(), (i, r)))
                .collect();
            for check in ordered {
                let (label, variant) = match check.status {
                    Status::Passed => ("PASSED", noryx_ui::BadgeVariant::Success),
                    Status::Warning => ("ATTENTION", noryx_ui::BadgeVariant::Warning),
                    Status::Unavailable => ("UNAVAILABLE", noryx_ui::BadgeVariant::Neutral),
                };
                let mut panel = ui
                    .island()
                    .p_4()
                    .mb_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                ui.label(check.title.clone(), TEXT, FONT_BODY)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .flex_1(),
                            )
                            .child(ui.meta(format!("Inspected · {}", check.inspected)))
                            .child(ui.badge(label, false).variant(variant)),
                    )
                    .child(ui.meta(check.detail.clone()).mt_2());
                if !check.records.is_empty() {
                    let page = *state.check_page.get(&check.title).unwrap_or(&0);
                    let total = check.records.len();
                    let mut affected = div().mt_2().p_2().rounded(px(4.)).bg(ui.rgb(SURFACE));
                    if total > 8 {
                        let mut tools = div().flex().items_center().gap_2().child(
                            ui.meta(format!(
                                "Affected records · {}–{} of {total}",
                                page * 8 + 1,
                                ((page + 1) * 8).min(total)
                            ))
                            .flex_1(),
                        );
                        for (name, next, enabled) in [
                            ("Previous", page.saturating_sub(1), page > 0),
                            ("Next", page + 1, (page + 1) * 8 < total),
                        ] {
                            let title = check.title.clone();
                            tools = tools.child(
                                ui.button(
                                    SharedString::from(format!("diag-{name}-{title}")),
                                    name,
                                    false,
                                    enabled,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.editor.beta.check_page.insert(title.clone(), next);
                                        cx.notify();
                                    },
                                )),
                            );
                        }
                        affected = affected.child(tools);
                    }
                    for (ordinal, id) in check.records.iter().enumerate().skip(page * 8).take(8) {
                        if let Some(&(index, record)) = by_id.get(id.as_str()) {
                            affected = affected.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .mt_2()
                                    .child(
                                        ui.meta(format!("{} ({})", record.title, record.id))
                                            .flex_1()
                                            .min_w_0(),
                                    )
                                    .child(
                                        ui.button(
                                            SharedString::from(format!(
                                                "diagnostic-{}-{ordinal}",
                                                check.title
                                            )),
                                            "Details",
                                            false,
                                            true,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.open_record(index, window, cx);
                                            }),
                                        ),
                                    ),
                            );
                        }
                    }
                    panel = panel.child(affected);
                }
                body = body.child(panel);
            }
            body=body.child(ui.island().p_4().mb_2().child(ui.label("Saved findings and source evidence",TEXT,FONT_SECTION)).child(ui.meta("Detailed record-specific condition/power/reference/layout findings follow. Missing sections are explicitly listed; saved mod notices do not imply a dependency failure.").mt_2()));
        }
        if area == Area::Diagnostics {
            if state.analysis.findings.is_empty() {
                body=body.child(ui.island().p_4().child(ui.meta("The implemented checks found no findings. This does not certify complete health.")));
            }
            for finding in state.analysis.findings.iter().take(200) {
                body = body.child(
                    ui.island()
                        .p_4()
                        .mb_2()
                        .child(
                            ui.label(
                                finding.title.clone(),
                                if finding.warning { 0xF1C75B } else { TEXT },
                                FONT_BODY,
                            )
                            .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(ui.meta(finding.detail.clone()).mt_2()),
                );
            }
        } else if let Some(service) = service {
            body = body.child(
                ui.label(format!("{title} settings"), TEXT, 15.)
                    .font_weight(FontWeight::SEMIBOLD)
                    .mb_3(),
            );
            let record = state
                .analysis
                .records
                .iter()
                .find(|record| record.id == service.record_id());
            let unlock = state
                .fields
                .iter()
                .any(|field| field.definition.id == format!("unlock:{}", service.tag()));
            if !unlock && let Some(record) = record {
                let enabled = record
                    .facts
                    .iter()
                    .find(|(key, _)| key == "Enabled in snapshot")
                    .map(|(_, value)| value.as_str());
                body = body.child(
                    div()
                        .flex()
                        .h(px(54.))
                        .items_center()
                        .px_3()
                        .mb(px(3.))
                        .rounded(px(4.))
                        .bg(ui.rgb(if ui.dark { 0x20242c } else { SURFACE }))
                        .child(
                            ui.label("Service unlocked", TEXT, 14.)
                                .flex_1()
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .w(relative(0.39))
                                .min_w(px(246.))
                                .child(
                                    div()
                                        .flex()
                                        .gap_1()
                                        .items_center()
                                        .flex_1()
                                        .px_2()
                                        .h(px(32.))
                                        .rounded(px(4.))
                                        .border_1()
                                        .border_color(ui.rgb(BORDER))
                                        .bg(ui.rgb(if ui.dark { 0x12151a } else { SIDEBAR }))
                                        .child(
                                            ui.label(
                                                enabled.unwrap_or("Unavailable").to_owned(),
                                                MUTED,
                                                14.,
                                            )
                                            .flex_1(),
                                        )
                                        .child(
                                            noryx_ui::icons::Icon::new(
                                                noryx_ui::icons::IconName::ChevronDown,
                                            )
                                            .size(14.),
                                        ),
                                )
                                .child(
                                    div().w(px(28.)).child(
                                        noryx_ui::icons::Icon::new(
                                            noryx_ui::icons::IconName::Shield01,
                                        )
                                        .size(16.),
                                    ),
                                ),
                        ),
                );
            }
            // Access/unlock and replica targets are ordinary independently locked settings.
            for id in [
                format!("unlock:{}", service.tag()),
                format!("replicas:{}", service.tag()),
            ] {
                if let Some(index) = state
                    .fields
                    .iter()
                    .position(|field| field.definition.id == id)
                {
                    body = body.child(self.beta_field(index, cx));
                }
            }
            for (index, field) in state.fields.iter().enumerate().filter(|(_, field)| {
                field.definition.area == Area::Services
                    && service.contains_field(&field.definition.id)
                    && !field.definition.id.starts_with("unlock:")
                    && !field.definition.id.starts_with("replicas:")
            }) {
                let _ = field;
                body = body.child(self.beta_field(index, cx));
            }
            body=body.child(div().mt_6().mb_5().flex().p_3().gap_2().rounded(px(8.)).bg(ui.rgb(ACCENT_TEXT).opacity(0.06))
.child(noryx_ui::icons::Icon::new(noryx_ui::icons::IconName::InformationCircle).size(18.))
.child(div().flex_1().child(ui.label("Snapshot settings",TEXT,14.).font_weight(FontWeight::SEMIBOLD))
.child(ui.meta("Replica targets do not guarantee placement. Existing unlocks are protected."))))
.child(self.placement(service,cx))
.child(ui.icon_button("service-workloads",noryx_ui::icons::IconName::ListChecks,"View workloads",false,true).w(px(150.)).mt_5().on_click(cx.listener(|v,_,window,cx|v.editor_navigate(editor_ui::Section::Beta(Area::Workloads),window,cx))));
        }
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(ui.page_title(title, description))
            .child(
                ui.island()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .px_5()
                    .py_4()
                    .child(self.scroller(
                        scrollbars::Area::Settings,
                        div().id("beta-page-body").overflow_y_scroll().child(body),
                        cx,
                    )),
            )
    }
}

#[cfg(windows)]
impl Manager {
    pub(super) fn release_beta_stage(
        &mut self,
        stage: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_editor(cx);
        let area = match stage {
            "20-beta-overview" => Area::Overview,
            "24-beta-hardware" => Area::Hardware,
            "25-beta-network" => Area::Network,
            "26-beta-customers" => Area::Customers,
            "27-beta-diagnostics" => Area::Diagnostics,
            _ => Area::Services,
        };
        self.editor.section = if area == Area::Services {
            editor_ui::Section::Service(editor_ui::Service::Databases)
        } else {
            editor_ui::Section::Beta(area)
        };
        self.additions.clear();
        self.removals.clear();
        self.plan = None;
        self.editor
            .beta
            .query
            .update(cx, |input, cx| input.set_value("", cx));
        if let Some(index) = self
            .editor
            .beta
            .fields
            .iter()
            .position(|field| field.definition.id == "service:db:auto_failover_enabled")
        {
            if stage == "22-beta-editing" {
                self.beta_action(index, Action::Edit, window, cx);
                self.beta_action(index, Action::Toggle, window, cx);
            }
            if stage == "23-beta-confirmed" {
                self.beta_action(index, Action::Save, window, cx);
            }
        }
        if matches!(area, Area::Hardware | Area::Network | Area::Customers)
            && let Some(record) = self
                .editor
                .beta
                .analysis
                .records
                .iter()
                .find(|record| record.area == area)
        {
            self.editor.beta.expanded.insert(record.id.clone());
        }
        self.scroll_to_start(scrollbars::Area::Settings);
    }
}

#[cfg(windows)]
impl Manager {
    pub(super) fn release_service_stage(
        &mut self,
        stage: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let service = match stage {
            "40-service-cdn" => editor_ui::Service::Cdn,
            "41-service-databases" => editor_ui::Service::Databases,
            "42-service-functions" => editor_ui::Service::Functions,
            "43-service-kubernetes" => editor_ui::Service::Kubernetes,
            "44-service-load-balancers" => editor_ui::Service::LoadBalancers,
            "45-service-object-storage" => editor_ui::Service::ObjectStorage,
            _ => editor_ui::Service::VirtualMachines,
        };
        self.sync_editor(cx);
        self.editor_navigate(editor_ui::Section::Service(service), window, cx);
        self.scroll_to_start(scrollbars::Area::SettingsNav);
        assert!(
            self.editor
                .beta
                .fields
                .iter()
                .any(|field| service.contains_field(&field.definition.id)),
            "Synthetic populated fixture must expose this service"
        );
    }
}
