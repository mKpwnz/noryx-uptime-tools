//! Bounded typed table data and deterministic Excel-style filtering.
use std::collections::BTreeSet;
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Missing,
    Text(String),
    Number(f64),
    Choice(String),
    Choices(Vec<String>),
}
impl Value {
    pub fn display(&self) -> String {
        match self {
            Self::Text(v) | Self::Choice(v) => v.clone(),
            Self::Missing => "—".into(),
            Self::Number(v) => format!("{v}"),
            Self::Choices(v) => v.join(", "),
        }
    }
}
#[derive(Clone, Debug)]
pub enum Kind {
    Text,
    Number,
    Choices(Vec<String>),
}
#[derive(Clone, Debug)]
pub struct Column {
    pub id: String,
    pub label: String,
    pub kind: Kind,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Filter {
    #[default]
    Any,
    Contains(String),
    Equals(String),
    AtLeast(f64),
    AtMost(f64),
    Selected(BTreeSet<String>),
}
#[derive(Clone)]
pub struct Model {
    pub columns: Vec<Column>,
    rows: Vec<Vec<Value>>,
    pub filters: Vec<Filter>,
    pub visible: Vec<usize>,
    pub order: Option<(usize, bool)>,
    search: String,
}
impl Model {
    pub fn new(columns: Vec<Column>, rows: Vec<Vec<Value>>) -> anyhow::Result<Self> {
        anyhow::ensure!(
            !columns.is_empty() && columns.len() <= 32 && rows.len() <= 10000,
            "Table size exceeds limits"
        );
        let mut ids = BTreeSet::new();
        for col in &columns {
            anyhow::ensure!(
                !col.id.is_empty() && ids.insert(col.id.clone()),
                "Column IDs must be unique"
            );
            if let Kind::Choices(values) = &col.kind {
                anyhow::ensure!(values.len() <= 128, "Too many choices");
            }
        }
        for row in &rows {
            anyhow::ensure!(row.len() == columns.len(), "Row/column mismatch");
            for (value, col) in row.iter().zip(&columns) {
                let valid = match (value, &col.kind) {
                    (Value::Missing, Kind::Number) => true,
                    (Value::Number(v), Kind::Number) => v.is_finite(),
                    (Value::Text(v), Kind::Text) => v.len() <= 4096,
                    (Value::Choice(v), Kind::Choices(options)) => options.contains(v),
                    (Value::Choices(v), Kind::Choices(options)) => {
                        v.len() <= 128 && v.iter().all(|v| options.contains(v))
                    }
                    _ => false,
                };
                anyhow::ensure!(valid, "Invalid cell type/value");
            }
        }
        let mut model = Self {
            filters: vec![Filter::Any; columns.len()],
            columns,
            rows,
            visible: Vec::new(),
            order: None,
            search: String::new(),
        };
        model.refresh();
        Ok(model)
    }
    pub fn replace_rows(&mut self, rows: Vec<Vec<Value>>) -> anyhow::Result<()> {
        let mut next = Self::new(self.columns.clone(), rows)?;
        next.filters = self.filters.clone();
        next.order = self.order;
        next.search = self.search.clone();
        next.refresh();
        *self = next;
        Ok(())
    }
    pub fn reset_view(&mut self) {
        self.filters.fill(Filter::Any);
        self.order = None;
        self.search.clear();
        self.refresh();
    }
    pub fn row_count(&self) -> usize {
        self.visible.len()
    }
    pub fn cell(&self, row: usize, col: usize) -> &Value {
        &self.rows[self.visible[row]][col]
    }
    /// Derive the complete value list before filtering or searching, including hidden rows.
    pub(super) fn distinct_text(&self, col: usize) -> BTreeSet<&str> {
        self.rows
            .iter()
            .filter_map(|row| match row.get(col) {
                Some(Value::Text(text)) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }
    pub fn filter(&mut self, col: usize, filter: Filter) -> anyhow::Result<()> {
        let column = self
            .columns
            .get(col)
            .ok_or_else(|| anyhow::anyhow!("Unknown column"))?;
        let valid = match (&filter, &column.kind) {
            (Filter::Any, _) => true,
            (Filter::Contains(v) | Filter::Equals(v), Kind::Text) => v.len() <= 256,
            (Filter::AtLeast(v) | Filter::AtMost(v), Kind::Number) => v.is_finite(),
            (Filter::Equals(v), Kind::Number) => v.parse::<f64>().is_ok_and(f64::is_finite),
            (Filter::Selected(v), Kind::Text) => {
                let allowed = self.distinct_text(col);
                v.iter().all(|value| allowed.contains(value.as_str()))
            }
            (Filter::Selected(v), Kind::Choices(options)) => v.iter().all(|v| options.contains(v)),
            _ => false,
        };
        anyhow::ensure!(valid, "Filter does not match column type");
        self.filters[col] = filter;
        self.refresh();
        Ok(())
    }
    pub fn sort(&mut self, col: usize, ascending: bool) -> anyhow::Result<()> {
        anyhow::ensure!(col < self.columns.len(), "Unknown column");
        self.order = Some((col, ascending));
        self.refresh();
        Ok(())
    }
    pub fn clear_sort(&mut self) {
        self.order = None;
        self.refresh();
    }
    pub fn search(&mut self, query: &str) {
        self.search = query
            .chars()
            .take(256)
            .flat_map(char::to_lowercase)
            .collect();
        self.refresh();
    }
    pub(super) fn refresh(&mut self) {
        self.visible = (0..self.rows.len())
            .filter(|row| {
                (self.search.is_empty()
                    || self.rows[*row]
                        .iter()
                        .any(|value| value.display().to_lowercase().contains(&self.search)))
                    && self.rows[*row]
                        .iter()
                        .zip(&self.filters)
                        .all(|(value, filter)| matches_filter(value, filter))
            })
            .collect();
        if let Some((col, ascending)) = self.order {
            self.visible.sort_by(|a, b| {
                let order = match (&self.rows[*a][col], &self.rows[*b][col]) {
                    (Value::Missing, Value::Number(_)) => return std::cmp::Ordering::Greater,
                    (Value::Number(_), Value::Missing) => return std::cmp::Ordering::Less,
                    (Value::Number(a), Value::Number(b)) => a.total_cmp(b),
                    (a, b) => a.display().cmp(&b.display()),
                };
                if ascending { order } else { order.reverse() }
            });
        }
    }
}
fn matches_filter(value: &Value, filter: &Filter) -> bool {
    match filter {
        Filter::Any => true,
        Filter::Contains(text) => value
            .display()
            .to_lowercase()
            .contains(&text.to_lowercase()),
        Filter::Equals(text) => match value {
            Value::Number(v) => text.parse::<f64>().is_ok_and(|n| *v == n),
            _ => value.display().eq_ignore_ascii_case(text),
        },
        Filter::AtLeast(n) => matches!(value,Value::Number(v) if v>=n),
        Filter::AtMost(n) => matches!(value,Value::Number(v) if v<=n),
        Filter::Selected(selected) => match value {
            Value::Choice(v) | Value::Text(v) => selected.contains(v),
            Value::Choices(values) => values.iter().any(|v| selected.contains(v)),
            _ => false,
        },
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_selections_use_unique_source_values_and_combine_across_columns() {
        let columns = ["customer", "server", "type"].map(|id| Column {
            id: id.into(),
            label: id.into(),
            kind: Kind::Text,
        });
        let mut rows = (0..512)
            .map(|i| {
                vec![
                    Value::Text(format!("Customer {i}")),
                    Value::Text(format!("Server {}", i % 4)),
                    Value::Text(if i % 2 == 0 { "VM" } else { "Database" }.into()),
                ]
            })
            .collect::<Vec<_>>();
        rows.push(rows[1].clone());
        let mut m = Model::new(columns.to_vec(), rows).unwrap();
        assert_eq!(m.distinct_text(0).len(), 512);
        let pick =
            |values: &[&str]| Filter::Selected(values.iter().map(|s| s.to_string()).collect());
        m.filter(0, pick(&["Customer 1", "Customer 2", "Customer 3"]))
            .unwrap();
        m.filter(1, pick(&["Server 1", "Server 2"])).unwrap();
        m.filter(2, pick(&["Database"])).unwrap();
        assert_eq!(m.visible, [1, 512]);
        assert_eq!(m.distinct_text(1).len(), 4);
        assert!(m.filter(1, pick(&["Absent"])).is_err());
        m.reset_view();
        assert_eq!(m.row_count(), 513);
    }
    fn model() -> Model {
        Model::new(
            vec![
                Column {
                    id: "n".into(),
                    label: "Name".into(),
                    kind: Kind::Text,
                },
                Column {
                    id: "v".into(),
                    label: "Value".into(),
                    kind: Kind::Number,
                },
                Column {
                    id: "s".into(),
                    label: "State".into(),
                    kind: Kind::Choices(vec!["Ready".into(), "Offline".into()]),
                },
            ],
            vec![
                vec![
                    Value::Text("Beta".into()),
                    Value::Number(12.),
                    Value::Choice("Ready".into()),
                ],
                vec![
                    Value::Text("Alpha".into()),
                    Value::Number(2.),
                    Value::Choices(vec!["Offline".into()]),
                ],
            ],
        )
        .unwrap()
    }
    #[test]
    fn missing_is_never_zero_and_sorts_last_in_either_direction() {
        let mut m = model();
        m.rows[0][1] = Value::Missing;
        for asc in [true, false] {
            m.sort(1, asc).unwrap();
            assert_eq!(m.cell(1, 1), &Value::Missing);
        }
        m.filter(1, Filter::AtMost(3.)).unwrap();
        assert_eq!(m.row_count(), 1);
    }
    #[test]
    fn filters_compose_and_numeric_sort_is_not_lexical() {
        let mut m = model();
        m.sort(1, true).unwrap();
        assert_eq!(m.cell(0, 1), &Value::Number(2.));
        m.filter(2, Filter::Selected(["Ready".into()].into()))
            .unwrap();
        assert_eq!(m.row_count(), 1);
        m.filter(0, Filter::Contains("ALP".into())).unwrap();
        assert_eq!(m.row_count(), 0);
        m.filter(2, Filter::Any).unwrap();
        assert_eq!(m.row_count(), 1);
    }
    #[test]
    fn invalid_filters_do_not_mutate_a_model() {
        let mut m = model();
        let before = m.visible.clone();
        assert!(m.filter(1, Filter::Contains("bad".into())).is_err());
        assert!(m.filter(1, Filter::AtLeast(f64::NAN)).is_err());
        assert!(
            m.filter(2, Filter::Selected(["Unknown".into()].into()))
                .is_err()
        );
        assert_eq!(m.visible, before);
    }
    #[test]
    fn empty_selected_set_matches_nothing_and_clear_restores_rows() {
        let mut m = model();
        m.filter(2, Filter::Selected(BTreeSet::new())).unwrap();
        assert_eq!(m.row_count(), 0);
        m.filter(2, Filter::Any).unwrap();
        assert_eq!(m.row_count(), 2);
    }
    #[test]
    fn original_row_identity_survives_sort_filter_search_and_data_refresh() {
        let mut m = model();
        m.sort(1, true).unwrap();
        assert_eq!(m.visible, vec![1, 0]);
        m.search("alpha");
        assert_eq!(m.visible, vec![1]);
        let rows = m.rows.clone();
        m.replace_rows(rows).unwrap();
        assert_eq!(m.visible, vec![1]);
        assert!(
            m.replace_rows(vec![vec![Value::Text("invalid".into())]])
                .is_err()
        );
        assert_eq!(m.visible, vec![1]);
        m.search("");
        assert_eq!(m.visible, vec![1, 0]);
    }
}
