//! Snapshot-scoped settings share the actual library controls and variant writer.
use super::*;
mod fields;
mod navigation;
use fields::Field;
pub(super) use navigation::Service;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Section {
    Mods,
    General,
    Service(Service),
    Beta(save::analysis::Area),
}
pub(super) struct Editor {
    pub source: Option<PathBuf>,
    pub section: Section,
    fields: [fields::FieldState; 2],
    original_cash: Option<i64>,
    original_title: String,
    pub(super) beta: beta_ui::State,
}
impl Editor {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Manager>) -> Self {
        Self {
            source: None,
            section: Section::General,
            fields: std::array::from_fn(|_| fields::FieldState::new(cx)),
            original_cash: None,
            original_title: String::new(),
            beta: beta_ui::State::new(window, cx),
        }
    }
}
impl Manager {
    pub(super) fn sync_editor(&mut self, cx: &mut Context<Self>) {
        let Some(saved) = &self.loaded else {
            self.editor.beta.clear_detail();
            return;
        };
        if self.editor.source == self.selected_save {
            return;
        }
        self.initialize_editor(save::analysis::Analysis::read(saved), cx);
    }
    pub(super) fn initialize_editor(
        &mut self,
        analysis: save::analysis::Analysis,
        cx: &mut Context<Self>,
    ) {
        let Some(saved) = &self.loaded else {
            return;
        };
        let title = self
            .discovery
            .saves
            .iter()
            .find(|entry| Some(&entry.path) == self.selected_save.as_ref())
            .map(save_name)
            .unwrap_or_else(|| "Snapshot".into());
        let amount = save::cash(saved).ok();
        self.editor.beta.reset(analysis, cx);
        for (index, value) in [
            title.clone(),
            amount
                .map(crate::editor::display_amount)
                .unwrap_or_default(),
        ]
        .into_iter()
        .enumerate()
        {
            self.editor.fields[index].reset_source(value, cx);
        }
        self.editor.section = Section::General;
        self.editor.original_title = title;
        self.editor.original_cash = amount;
        self.editor.source = self.selected_save.clone();
    }
    pub(super) fn choose_another_snapshot(&mut self, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        self.selected_save = None;
        self.pending_save = None;
        self.legacy_source = None;
        self.loaded = None;
        self.plan = None;
        self.additions.clear();
        self.removals.clear();
        self.installed.clear();
        self.removal_blocks.clear();
        self.dependency_blocks.clear();
        self.editor.source = None;
        self.editor.section = Section::General;
        self.browse_library(layout::LibraryPage::Snapshots, cx);
        cx.notify();
    }
    pub(super) fn editor_content(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        if let Some(index) = self.editor.beta.detail {
            return self.detail_page(index, cx);
        }
        match self.editor.section {
            Section::Beta(area) => return self.beta_content(area, cx),
            Section::Service(_) => return self.beta_content(save::analysis::Area::Services, cx),
            _ => {}
        }
        let body = self.general_editor(cx);
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                ui.island()
                    .p_4()
                    .child(ui.heading("General", "Settings for the selected snapshot")),
            )
            .child(
                self.scroller(
                    scrollbars::Area::Settings,
                    div()
                        .id("snapshot-editor-content")
                        .overflow_y_scroll()
                        .child(body),
                    cx,
                ),
            )
    }

    fn general_editor(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let mut content = div().w_full().tab_group();
        if let Some(saved) = &self.loaded
            && saved.raw[4] > 70
        {
            content=content.child(ui.island().p_4().mb_2()
                .child(ui.label(format!("CSIM {} · Compatibility mode",saved.raw[4]), TEXT, FONT_BODY))
                .child(ui.meta("Only validated settings are editable. Snapshot diagnostics lists unavailable and additional fields.")));
        }
        for field in [Field::Title, Field::Cash] {
            content = content.child(self.editor_field(field, cx));
        }
        content.child(ui.island().p_4()
            .child(ui.label("One snapshot for all changes", TEXT, FONT_BODY).font_weight(FontWeight::SEMIBOLD))
            .child(ui.meta("Apply stages an edit. Review changes checks all pages together. Save snapshot creates a new copy and a backup. Your original stays unchanged.").mt_2()))
    }
}
