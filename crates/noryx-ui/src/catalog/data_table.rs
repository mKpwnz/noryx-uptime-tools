//! A reusable typed data table with header filter popovers.
use super::{controls as c, table_model as model};
use crate::{ButtonVariant, ControlSize, Theme, tokens::*};
use c::{
    checkbox::Checkbox,
    input::{Input, InputState},
    popover::Popover,
    scroll::{Scrollbar, ScrollbarShow},
    table::{Column, ColumnSort, Table, TableDelegate, TableState},
};
use gpui::{prelude::*, *};
use std::collections::BTreeSet;
pub type CellFormatter = fn(&model::Column, &model::Value) -> String;
type RowIcon = fn(&model::Value) -> crate::icons::IconName;
pub struct DataTable {
    state: Entity<TableState<Delegate>>,
    _watch: Subscription,
    _events: Subscription,
    fill_column: Option<usize>,
    fill_width: f32,
    wide_rows: bool,
    distinct_filters: Vec<usize>,
}
#[derive(Clone, Debug)]
pub struct RowAction {
    pub source_row: usize,
}
impl EventEmitter<RowAction> for DataTable {}
struct Delegate {
    owner: WeakEntity<DataTable>,
    row_actions: bool,
    action_column: Column,
    model: model::Model,
    columns: Vec<Column>,
    editors: Vec<Entity<FilterEditor>>,
    formatter: CellFormatter,
    row_icon: Option<(usize, RowIcon)>,
}
struct FilterEditor {
    table: WeakEntity<TableState<Delegate>>,
    column: usize,
    kind: model::Kind,
    text: Entity<InputState>,
    reset_requested: bool,
    operation: usize,
    operation_open: bool,
    operation_highlight: usize,
    operation_focus: FocusHandle,
    selected: BTreeSet<String>,
    choice_scroll: UniformListScrollHandle,
    error: SharedString,
    _watch: Subscription,
}
impl DataTable {
    pub fn wide_rows(&self) -> bool {
        self.wide_rows
    }
    pub fn toggle_density(&mut self, cx: &mut Context<Self>) {
        self.wide_rows = !self.wide_rows;
        cx.notify();
    }
    pub fn visible_rows(&self, cx: &App) -> usize {
        self.state.read(cx).delegate().model.row_count()
    }
    pub fn type_picker(&self, cx: &App) -> impl IntoElement + use<> {
        use crate::icons::{Icon, IconName};
        let ui = Theme::get(cx);
        let delegate = self.state.read(cx).delegate();
        let col = delegate
            .model
            .columns
            .iter()
            .position(|c| c.id == "type" || c.id == "service");
        div().flex_none().when_some(col, |v, i| {
            let editor = delegate.editors[i].clone();
            let caption = match &delegate.model.filters[i] {
                model::Filter::Selected(set) if set.len() == 1 => {
                    set.first().cloned().unwrap_or_default()
                }
                model::Filter::Selected(set) => format!("{} types", set.len()),
                model::Filter::Any => "All types".to_string(),
                _ => "Filtered".to_string(),
            };
            v.child(
                Popover::new("table-types")
                    .trigger_element(
                        div()
                            .id("table-types-button")
                            .debug_selector(|| "table-types".into())
                            .h(px(32.))
                            .w(px(136.))
                            .px_2()
                            .flex()
                            .gap_1()
                            .items_center()
                            .cursor_pointer()
                            .border_1()
                            .border_color(ui.rgb(BORDER))
                            .bg(ui.rgb(SURFACE))
                            .rounded(px(4.))
                            .text_color(ui.rgb(MUTED))
                            .hover(move |h| h.border_color(ui.rgb(ACCENT)))
                            .child(ui.label(caption, TEXT, 14.).truncate().flex_1())
                            .child(Icon::new(IconName::ChevronDown).size(14.)),
                    )
                    .content(move |_, _, _| editor.clone()),
            )
        })
    }

    /// Resolve the visible selection through the current sort and filters.
    pub fn selected_source(&self, cx: &App) -> Option<usize> {
        let state = self.state.read(cx);
        state
            .delegate()
            .model
            .visible
            .get(state.selected_row()?)
            .copied()
    }
    /// Select a visible row, rejecting stale/out-of-range indices without mutation.
    pub fn select_row(&self, index: usize, cx: &mut App) -> bool {
        if index >= self.state.read(cx).delegate().model.row_count() {
            return false;
        }
        self.state
            .update(cx, |state, cx| state.set_selected_row(index, cx));
        true
    }
    /// Optional generic Details action and double-click event, always using original row identity.
    pub fn row_actions(self, cx: &mut App) -> Self {
        self.state.update(cx, |table, cx| {
            table.delegate_mut().row_actions = true;
            table.refresh(cx);
        });
        self
    }
    /// Decorate the leading cell using the type column from the same sorted row.
    pub fn row_icon(self, column: usize, icon: RowIcon, cx: &mut App) -> Self {
        self.state.update(cx, |table, _| {
            if column < table.delegate().model.columns.len() {
                table.delegate_mut().row_icon = Some((column, icon));
            }
        });
        self
    }
    /// Let one content column absorb available space while keeping actions compact.
    pub fn fill_column(mut self, index: usize, cx: &mut App) -> Self {
        assert!(index < self.state.read(cx).delegate().columns.len());
        self.fill_column = Some(index);
        self
    }
    fn fit_width(&mut self, available: f32, cx: &mut Context<Self>) {
        if !available.is_finite() || available < 1. || (available - self.fill_width).abs() < 1. {
            return;
        }
        let Some(index) = self.fill_column else {
            return;
        };
        self.fill_width = available;
        self.state.update(cx, |table, cx| {
            let delegate = table.delegate_mut();
            let occupied: f32 = delegate
                .columns
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != index)
                .map(|(_, column)| column.width / px(1.))
                .sum::<f32>()
                + if delegate.row_actions {
                    delegate.action_column.width / px(1.)
                } else {
                    0.
                };
            let width = px((available - occupied - 2.).clamp(144., 2048.));
            delegate.columns[index].width = width;
            assert!(
                table.set_column_width(index, width, cx),
                "Validated fill column"
            );
        });
    }
    /// Use a searchable multi-select derived from a text column's current data.
    pub fn distinct_filters(mut self, ids: &[&str], cx: &mut App) -> Self {
        self.state.update(cx, |table, cx| {
            let delegate = table.delegate_mut();
            self.distinct_filters = delegate
                .model
                .columns
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    ids.contains(&c.id.as_str()) && matches!(c.kind, model::Kind::Text)
                })
                .map(|(index, _)| index)
                .collect();
            delegate.refresh_choices(&self.distinct_filters, cx);
        });
        self
    }
    pub fn replace_rows(&self, rows: Vec<Vec<model::Value>>, cx: &mut App) -> anyhow::Result<()> {
        self.state.update(cx, |table, cx| {
            table.clear_selection(cx);
            let delegate = table.delegate_mut();
            delegate.model.replace_rows(rows)?;
            delegate.refresh_choices(&self.distinct_filters, cx);
            cx.notify();
            Ok(())
        })
    }
    pub fn reset_view(&self, cx: &mut App) {
        self.state.update(cx, |table, cx| {
            table.clear_selection(cx);
            let delegate = table.delegate_mut();
            delegate.model.reset_view();
            for column in &mut delegate.columns {
                column.sort = Some(ColumnSort::Default);
            }
            let editors = delegate.editors.clone();
            for editor in editors {
                editor.update(cx, |editor, cx| {
                    editor.reset_requested = true;
                    cx.notify();
                });
            }
            table.refresh(cx);
            table.scroll_to_row(0, cx);
            cx.notify();
        });
    }
    pub fn search(&self, query: &str, cx: &mut App) {
        self.state.update(cx, |table, cx| {
            let selected = table
                .selected_row()
                .and_then(|row| table.delegate().row_identity(row));
            table.delegate_mut().model.search(query);
            if let Some(id) = selected {
                match table.delegate().index_for_identity(id) {
                    Some(row) => table.set_selected_row(row, cx),
                    None => table.clear_selection(cx),
                }
            }
            cx.notify();
        });
    }
    pub fn new(model: model::Model, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let widths = vec![180.; model.columns.len()];
        Self::new_with_columns(model, &widths, |_, value| value.display(), window, cx)
    }
    pub fn new_with_columns(
        model: model::Model,
        widths: &[f32],
        formatter: CellFormatter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        assert_eq!(
            widths.len(),
            model.columns.len(),
            "Widths must match model columns"
        );
        assert!(
            widths
                .iter()
                .all(|width| width.is_finite() && (48. ..=2048.).contains(width)),
            "Invalid column width"
        );
        let columns = model
            .columns
            .iter()
            .zip(widths)
            .map(|(column, width)| {
                Column::new(column.id.clone(), column.label.clone())
                    .width(*width)
                    .paddings(Edges {
                        left: px(if column.id == "ordinal" { 4. } else { 10. }),
                        right: px(if column.id == "ordinal" { 4. } else { 10. }),
                        top: px(4.),
                        bottom: px(4.),
                    })
                    .sortable()
            })
            .collect();
        let specs = model.columns.clone();
        let owner = cx.entity().downgrade();
        let state = cx.new(|cx| {
            TableState::new(
                Delegate {
                    owner,
                    row_actions: false,
                    action_column: Column::new("row-actions", "Actions")
                        .width(76.)
                        .resizable(false),
                    model,
                    columns,
                    editors: Vec::new(),
                    formatter,
                    row_icon: None,
                },
                window,
                cx,
            )
            .col_movable(false)
            .sortable(false)
        });
        let editors = specs
            .into_iter()
            .enumerate()
            .map(|(index, col)| {
                cx.new(|cx| FilterEditor::new(state.downgrade(), index, col.kind, window, cx))
            })
            .collect();
        state.update(cx, |state, _| state.delegate_mut().editors = editors);
        let watch = cx.observe(&state, |_, _, cx| cx.notify());
        let events = cx.subscribe(&state, |_, table, event: &c::table::TableEvent, cx| {
            if let c::table::TableEvent::DoubleClickedRow(visible) = event {
                let delegate = table.read(cx).delegate();
                if let Some(&source_row) = delegate.model.visible.get(*visible) {
                    cx.emit(RowAction { source_row });
                }
            }
        });
        Self {
            state,
            _watch: watch,
            _events: events,
            fill_column: None,
            fill_width: 0.,
            wide_rows: false,
            distinct_filters: Vec::new(),
        }
    }
}
impl Delegate {
    fn refresh_choices(&mut self, columns: &[usize], cx: &mut App) {
        for &col in columns {
            let options = self
                .model
                .distinct_text(col)
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>();
            let filter = &self.model.filters[col];
            self.editors[col].update(cx, |editor, cx| {
                editor.selected = match filter {
                    model::Filter::Selected(selected) => selected.clone(),
                    _ => options.iter().cloned().collect(),
                };
                editor.kind = model::Kind::Choices(options);
                editor
                    .choice_scroll
                    .scroll_to_item_strict(0, ScrollStrategy::Top);
                cx.notify();
            });
        }
    }
}
impl Render for DataTable {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use c::{Sizable, Size};
        let available = self.state.read(cx).viewport_width() / px(1.);
        self.fit_width(available, cx);
        let density = if self.wide_rows {
            Size::Large
        } else {
            Size::Small
        };
        let rows = self.visible_rows(cx);
        // Keep the striped area to the header and actual rows, even after filtering.
        div()
            .relative()
            .size_full()
            .min_w_0()
            .when(rows > 0, |v| {
                v.max_h(density.table_row_height() * rows as f32 + px(34.))
            })
            .child(
                Table::new(&self.state)
                    .bordered(false)
                    .stripe(true)
                    .with_size(density),
            )
    }
}
#[cfg(all(test, any(windows, target_os = "linux")))]
mod regression {
    use super::{DataTable, model};
    use gpui::{IntoElement, Modifiers, TestAppContext, point, px, size};
    #[gpui::test]
    fn sort_and_search_follow_the_selected_record(cx: &mut TestAppContext) {
        cx.update(crate::catalog::init);
        let (view, cx) = cx.add_window_view(|window, cx| {
            let model = model::Model::new(
                vec![model::Column {
                    id: "name".into(),
                    label: "Device".into(),
                    kind: model::Kind::Text,
                }],
                ["Alpha", "Beta", "Gamma"]
                    .map(|v| vec![model::Value::Text(v.into())])
                    .to_vec(),
            )
            .unwrap();
            DataTable::new(model, window, cx)
        });
        let bounds = size(px(620.), px(360.));
        cx.simulate_resize(bounds);
        cx.draw(point(px(0.), px(0.)), bounds, |_, _| {
            view.clone().into_any_element()
        });
        view.update(cx, |v, cx| assert!(v.select_row(0, cx)));
        let sort = cx.debug_bounds("table-sort-0").unwrap();
        cx.simulate_click(sort.center(), Modifiers::default());
        assert_eq!(
            view.read_with(cx, |v, cx| v.state.read(cx).delegate().model.order),
            Some((0, true))
        );
        cx.draw(point(px(0.), px(0.)), bounds, |_, _| {
            view.clone().into_any_element()
        });
        cx.simulate_click(sort.center(), Modifiers::default());
        view.update(cx, |v, cx| {
            assert_eq!(v.state.read(cx).selected_row(), Some(2));
            assert_eq!(v.selected_source(cx), Some(0));
            v.search("Alpha", cx);
            assert_eq!(v.selected_source(cx), Some(0));
            v.search("Gamma", cx);
            assert_eq!(v.selected_source(cx), None);
        });
    }
}
impl TableDelegate for Delegate {
    fn row_identity(&self, index: usize) -> Option<usize> {
        self.model.visible.get(index).copied()
    }
    fn index_for_identity(&self, source: usize) -> Option<usize> {
        self.model.visible.iter().position(|row| *row == source)
    }
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len() + usize::from(self.row_actions)
    }
    fn rows_count(&self, _: &App) -> usize {
        self.model.row_count()
    }
    fn column(&self, index: usize, _: &App) -> &Column {
        self.columns.get(index).unwrap_or(&self.action_column)
    }
    fn render_th(
        &mut self,
        index: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let ui = Theme::get(cx);
        if index == self.columns.len() {
            return ui.label("Actions", TEXT, 13.).into_any_element();
        }
        let editor = self.editors[index].clone();
        let filtered = self.model.filters[index] != model::Filter::Any;
        let empty = self.model.row_count() == 0;
        div()
            .w_full()
            .h_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap_1()
            .child({
                use crate::icons::{Icon, IconName};
                let active = self
                    .model
                    .order
                    .filter(|(i, _)| *i == index)
                    .map(|(_, asc)| asc);
                let glyph = match active {
                    Some(true) => IconName::ArrowUp01,
                    Some(false) => IconName::ArrowDown01,
                    None => IconName::Sorting01,
                };
                div()
                    .id(("sort-head", index))
                    .debug_selector(move || format!("table-sort-{index}"))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap_1()
                    .cursor_pointer()
                    .text_color(ui.rgb(if active.is_some() { ACCENT_TEXT } else { MUTED }))
                    .hover(move |v| v.text_color(ui.rgb(ACCENT_TEXT)))
                    .child(
                        ui.label(self.columns[index].name.clone(), MUTED, 13.)
                            .font_weight(FontWeight::MEDIUM)
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .child(Icon::new(glyph).size(14.))
                    .on_click(cx.listener(move |state, _, window, cx| {
                        cx.stop_propagation();
                        let selected = state
                            .selected_row()
                            .and_then(|row| state.delegate().row_identity(row));
                        let order = match active {
                            None => ColumnSort::Ascending,
                            Some(true) => ColumnSort::Descending,
                            Some(false) => ColumnSort::Default,
                        };
                        state.delegate_mut().perform_sort(index, order, window, cx);
                        if let Some(row) =
                            selected.and_then(|id| state.delegate().index_for_identity(id))
                        {
                            state.set_selected_row(row, cx);
                        } else {
                            state.scroll_to_row(0, cx);
                        }
                    }))
            })
            .child(
                Popover::new(("column-filter", index))
                    .trigger_element(
                        div()
                            .id(("filter-trigger", index))
                            .size(px(16.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.))
                            .cursor_pointer()
                            .debug_selector(move || {
                                format!("table-{}column-{index}", if empty { "empty-" } else { "" })
                            })
                            .hover(move |style| style.bg(ui.rgb(HOVER)))
                            .child(
                                svg()
                                    .path("filter.svg")
                                    .size(px(14.))
                                    .text_color(ui.rgb(if filtered { ACCENT_TEXT } else { MUTED })),
                            ),
                    )
                    .content(move |_, _, _| editor.clone())
                    .text_color(ui.rgb(TEXT)),
            )
            .into_any_element()
    }
    fn render_last_empty_col(
        &mut self,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        Empty
    }
    fn perform_sort(
        &mut self,
        index: usize,
        order: ColumnSort,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) {
        for (column_index, column) in self.columns.iter_mut().enumerate() {
            column.sort = Some(if column_index == index {
                order
            } else {
                ColumnSort::Default
            });
        }
        match order {
            ColumnSort::Default => self.model.clear_sort(),
            ColumnSort::Ascending | ColumnSort::Descending => {
                self.model
                    .sort(index, order == ColumnSort::Ascending)
                    .expect("Valid visible sort column");
            }
        }
        cx.notify();
    }

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let ui = Theme::get(cx);
        if col == self.columns.len() {
            let source_row = self.model.visible[row];
            let owner = self.owner.clone();
            return div()
                .h_full()
                .flex()
                .items_center()
                .child(
                    ui.button_variant(
                        ("table-row-details", source_row),
                        "Open",
                        ButtonVariant::Ghost,
                        ControlSize::XSmall,
                        true,
                    )
                    .px_0()
                    .child(
                        svg()
                            .path("chevron-right.svg")
                            .size(px(12.))
                            .text_color(ui.rgb(ACCENT_TEXT)),
                    )
                    .debug_selector(move || format!("table-row-action-{source_row}"))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        let _ = owner.update(cx, |_, cx| cx.emit(RowAction { source_row }));
                    }),
                )
                .into_any_element();
        }
        let glyph = self
            .row_icon
            .filter(|_| self.model.columns[col].id == "name")
            .map(|(key, icon)| icon(self.model.cell(row, key)));
        let text = (self.formatter)(&self.model.columns[col], self.model.cell(row, col));
        div()
            .h_full()
            .w_full()
            .text_color(ui.rgb(TEXT))
            .flex()
            .items_center()
            .gap_2()
            .when_some(glyph, |cell, g| {
                cell.child(
                    svg()
                        .path(g.path())
                        .size(px(16.))
                        .flex_none()
                        .text_color(ui.rgb(MUTED)),
                )
            })
            .child(
                ui.label(
                    text,
                    if self.model.columns[col].id == "name" {
                        TEXT
                    } else {
                        MUTED
                    },
                    14.,
                )
                .when(self.model.columns[col].id == "name", |v| {
                    v.font_weight(FontWeight::MEDIUM)
                })
                .when(self.model.columns[col].id == "ordinal", |v| v.text_right())
                .flex_1()
                .min_w_0()
                .truncate(),
            )
            .into_any_element()
    }
}
impl FilterEditor {
    fn new(
        table: WeakEntity<TableState<Delegate>>,
        column: usize,
        kind: model::Kind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let selected = match &kind {
            model::Kind::Choices(options) => options.iter().cloned().collect(),
            _ => BTreeSet::new(),
        };
        let text = cx.new(|cx| InputState::new(window, cx).placeholder("Filter or search values…"));
        let watch = cx.observe(&text, |this, _, cx| {
            this.choice_scroll
                .scroll_to_item_strict(0, ScrollStrategy::Top);
            cx.notify();
        });
        Self {
            table,
            column,
            kind,
            selected,
            choice_scroll: UniformListScrollHandle::new(),
            error: "".into(),
            text,
            _watch: watch,
            reset_requested: false,
            operation: 0,
            operation_open: false,
            operation_highlight: 0,
            operation_focus: cx.focus_handle(),
        }
    }
    fn operations(&self) -> &'static [&'static str] {
        if matches!(self.kind, model::Kind::Number) {
            &["Equals", "At least", "At most"]
        } else {
            &["Contains", "Equals"]
        }
    }
    fn operation_picker(&self, ui: Theme, cx: &Context<Self>) -> impl IntoElement {
        let labels = self.operations();
        assert!(self.operation < labels.len() && labels.len() <= 3);
        let mut picker = div()
            .id("filter-operation-picker")
            .w_full()
            .flex()
            .flex_col()
            .gap_1()
            .track_focus(&self.operation_focus)
            .debug_selector(|| "table-filter-operation".into())
            .on_key_down(cx.listener(Self::operation_key))
            .child(
                ui.select_trigger_state(
                    "filter-operation-trigger",
                    labels[self.operation],
                    self.operation_open,
                    true,
                )
                .w_full()
                .on_click(cx.listener(|this, _, window, cx| {
                    this.operation_focus.focus(window);
                    this.operation_open = !this.operation_open;
                    this.operation_highlight = this.operation;
                    cx.notify();
                })),
            );
        if self.operation_open {
            let mut options = div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .p_1()
                .rounded(px(CONTROL_RADIUS))
                .bg(ui.rgb(SURFACE));
            for (index, label) in labels.iter().enumerate() {
                options = options.child(
                    ui.select_option(
                        ("filter-operation-option", index),
                        *label,
                        self.operation == index,
                        self.operation_highlight == index,
                    )
                    .debug_selector(move || format!("filter-operation-option-{index}"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.operation = index;
                        this.operation_highlight = index;
                        this.operation_open = false;
                        this.operation_focus.focus(window);
                        cx.notify();
                    })),
                );
            }
            picker = picker
                .child(crate::motion::popup_fade("filter-options-appear", options))
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.operation_open = false;
                    cx.notify();
                }));
        }
        picker
    }
    fn operation_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.operations().len();
        match event.keystroke.key.as_str() {
            "up" | "down" => {
                if self.operation_open {
                    self.operation_highlight = if event.keystroke.key == "up" {
                        (self.operation_highlight + count - 1) % count
                    } else {
                        (self.operation_highlight + 1) % count
                    };
                } else {
                    self.operation_highlight = self.operation;
                }
                self.operation_open = true;
            }
            "enter" | "space" => {
                if self.operation_open {
                    self.operation = self.operation_highlight;
                }
                self.operation_open = !self.operation_open;
            }
            "escape" if self.operation_open => self.operation_open = false,
            _ => return,
        }
        window.prevent_default();
        cx.stop_propagation();
        cx.notify();
    }
    fn apply(&mut self, clear: bool, cx: &mut Context<Self>) {
        let text = self.text.read(cx).value().to_string();
        let op = self.operations()[self.operation];
        let filter = if clear {
            Ok(model::Filter::Any)
        } else {
            match &self.kind {
                model::Kind::Choices(options)
                    if options.iter().all(|v| self.selected.contains(v)) =>
                {
                    Ok(model::Filter::Any)
                }
                model::Kind::Choices(_) => Ok(model::Filter::Selected(self.selected.clone())),
                model::Kind::Number => text
                    .parse::<f64>()
                    .map_err(|_| "Enter a finite number".to_owned())
                    .and_then(|value| {
                        if !value.is_finite() {
                            return Err("Enter a finite number".into());
                        }
                        Ok(match op {
                            "At least" => model::Filter::AtLeast(value),
                            "At most" => model::Filter::AtMost(value),
                            _ => model::Filter::Equals(text.clone()),
                        })
                    }),
                model::Kind::Text => Ok(if text.is_empty() {
                    model::Filter::Any
                } else if op == "Equals" {
                    model::Filter::Equals(text.clone())
                } else {
                    model::Filter::Contains(text.clone())
                }),
            }
        };
        if clear {
            self.reset_requested = true;
        }
        let result = filter.and_then(|filter| {
            self.table
                .update(cx, |state, cx| {
                    let result = state
                        .delegate_mut()
                        .model
                        .filter(self.column, filter)
                        .map_err(|e| e.to_string());
                    if result.is_ok() {
                        state.clear_selection(cx);
                        state.scroll_to_row(0, cx);
                        state.refresh(cx);
                        cx.notify();
                    }
                    result
                })
                .map_err(|_| "Table is closed".to_owned())
                .and_then(|v| v)
        });
        self.error = result
            .err()
            .unwrap_or_else(|| "Filter applied".into())
            .into();
        cx.notify();
    }
    fn choices(&self, options: &[String], cx: &Context<Self>) -> Div {
        let search = self.text.read(cx).value().to_lowercase();
        let matching = options
            .iter()
            .enumerate()
            .filter(|(_, v)| search.is_empty() || v.to_lowercase().contains(&search))
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        if matching.is_empty() {
            return div()
                .py_2()
                .child(Theme::get(cx).meta("No matching values"));
        }
        const CHOICE_HEIGHT: f32 = 32.;
        const VISIBLE_ROWS: usize = 6;
        let count = matching.len();
        let list = uniform_list(
            "column-values",
            matching.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                let model::Kind::Choices(options) = &this.kind else {
                    return Vec::new();
                };
                range
                    .filter_map(|row| {
                        let index = *matching.get(row)?;
                        let value = options.get(index)?.clone();
                        let selector = value.clone();
                        Some(
                            div()
                                .h(px(CHOICE_HEIGHT))
                                .flex()
                                .items_center()
                                .overflow_hidden()
                                .child(
                                    Checkbox::new(("column-choice", index))
                                        .debug_selector(move || format!("filter-choice-{selector}"))
                                        .checked(this.selected.contains(&value))
                                        .child(div().truncate().child(value.clone()))
                                        .on_click(cx.listener(move |this, checked, _, cx| {
                                            if *checked {
                                                this.selected.insert(value.clone());
                                            } else {
                                                this.selected.remove(&value);
                                            }
                                            cx.notify();
                                        })),
                                ),
                        )
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.choice_scroll.clone())
        .size_full()
        .pr_3();
        div()
            .relative()
            .flex_none()
            .h(px(CHOICE_HEIGHT * count.min(VISIBLE_ROWS) as f32))
            .w_full()
            .overflow_hidden()
            .child(list)
            .when(count > VISIBLE_ROWS, |panel| {
                panel.child(
                    Scrollbar::vertical(&self.choice_scroll).scrollbar_show(ScrollbarShow::Always),
                )
            })
    }
}
impl Render for FilterEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.reset_requested {
            self.reset_requested = false;
            self.operation = 0;
            self.operation_highlight = 0;
            self.operation_open = false;
            self.error = "".into();
            self.selected = match &self.kind {
                model::Kind::Choices(options) => options.iter().cloned().collect(),
                _ => BTreeSet::new(),
            };
            self.text
                .update(cx, |text, cx| text.set_value("", window, cx));
        }
        let ui = Theme::get(cx);
        let mut body = div()
            .w(px(272.))
            .debug_selector(|| "table-filter-editor".into())
            .p_1()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                ui.label(
                    self.table.upgrade().map_or_else(
                        || "Filter".to_owned(),
                        |table| {
                            format!(
                                "Filter · {}",
                                table.read(cx).delegate().columns[self.column].name
                            )
                        },
                    ),
                    TEXT,
                    15.,
                )
                .font_weight(FontWeight::SEMIBOLD),
            );
        if !matches!(self.kind, model::Kind::Choices(_)) {
            body = body.child(self.operation_picker(ui, cx));
        }
        body = body.child(
            div()
                .debug_selector(|| "table-filter-text".into())
                .child(Input::new(&self.text)),
        );
        if let model::Kind::Choices(options) = &self.kind {
            let selected_count = self.selected.len();
            body = body
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            ui.button_variant(
                                "all-values",
                                "All",
                                ButtonVariant::Secondary,
                                ControlSize::Small,
                                true,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if let model::Kind::Choices(options) = &this.kind {
                                        this.selected = options.iter().cloned().collect();
                                    }
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            ui.button_variant(
                                "no-values",
                                "None",
                                ButtonVariant::Secondary,
                                ControlSize::Small,
                                true,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.selected.clear();
                                cx.notify();
                            })),
                        ),
                )
                .child(ui.meta(format!("{selected_count} of {} selected", options.len())))
                .child(self.choices(options, cx));
        }
        body.child(
            div()
                .flex()
                .gap_2()
                .child(
                    ui.button("apply-filter", "Apply", true, true)
                        .debug_selector(|| "table-apply-filter".into())
                        .on_click(cx.listener(|this, _, _, cx| this.apply(false, cx))),
                )
                .child(
                    ui.button("clear-filter", "Clear", false, true)
                        .on_click(cx.listener(|this, _, _, cx| this.apply(true, cx))),
                ),
        )
        .when(!self.error.is_empty(), |body| {
            body.child(ui.meta(self.error.clone()))
        })
    }
}
