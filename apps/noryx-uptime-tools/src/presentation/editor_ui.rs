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
    pub(super) original_title: String,
    pub(super) inspector_width: Option<f32>,
    pub(super) inspector_drag: Option<(Pixels, f32)>,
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
            inspector_width: None,
            inspector_drag: None,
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
            .child(ui.page_title(
                "General",
                format!("Snapshot · {}", self.editor.original_title),
            ))
            .child(
                ui.island().flex_1().min_h_0().flex().px_5().py_4().child(
                    self.scroller(
                        scrollbars::Area::Settings,
                        div()
                            .id("snapshot-editor-content")
                            .overflow_y_scroll()
                            .child(body),
                        cx,
                    ),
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
        if let Some(entry) = self
            .discovery
            .saves
            .iter()
            .find(|e| Some(&e.path) == self.selected_save.as_ref())
            && let Some(saved) = &self.loaded
        {
            content = content.child(
                ui.site_summary(
                    &entry.site,
                    self.viewport_width,
                    [
                        ("Map", entry.site.clone()),
                        (
                            "Progress",
                            entry
                                .day
                                .map_or_else(|| "Unknown".into(), |day| format!("Day {day}")),
                        ),
                        ("Format", format!("CSIM {}", saved.raw[4])),
                        (
                            "Last saved",
                            self.save_date_label(Some(entry.modified_secs))
                                .trim_start_matches("Last saved: ")
                                .to_owned(),
                        ),
                    ],
                )
                .mb_4(),
            );
        }
        content = content.child(
            ui.label("Snapshot settings", TEXT, FONT_TITLE)
                .font_weight(FontWeight::SEMIBOLD)
                .my_2(),
        );
        for field in [Field::Title, Field::Cash] {
            content = content.child(self.editor_field(field, cx));
        }
        let mut jumps = div().flex().flex_wrap().gap_2();
        for (i, (label, target)) in [
            ("Overview", Section::Beta(save::analysis::Area::Overview)),
            ("Mods", Section::Mods),
            (
                "Hardware & parts",
                Section::Beta(save::analysis::Area::Hardware),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            use noryx_ui::icons::{Icon, IconName};
            let (glyph, description) = match target {
                Section::Mods => (
                    IconName::Package,
                    format!(
                        "{} selected packages",
                        self.loaded.as_ref().map_or(0, |save| save
                            .active
                            .len()
                            .saturating_sub(self.removals.len())
                            + self.additions.len())
                    ),
                ),
                Section::Beta(save::analysis::Area::Hardware) => {
                    (IconName::Server, "Inspect racks and devices".to_owned())
                }
                _ => (
                    IconName::DashboardSquare01,
                    "Review activity and incidents".to_owned(),
                ),
            };
            let base = ui.rgb(BG).blend(ui.rgb(SURFACE).opacity(0.55));
            jumps = jumps.child(
                noryx_ui::motion::background(
                    div()
                        .id(("snapshot-jump", i))
                        .flex_1()
                        .min_w(px(210.))
                        .h(px(68.))
                        .px_3()
                        .flex()
                        .items_center()
                        .gap_3()
                        .rounded_md()
                        .text_color(ui.rgb(MUTED))
                        .when(!self.is_busy(), |row| row.cursor_pointer())
                        .child(Icon::new(glyph).size(16.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(ui.label(label, TEXT, 14.).font_weight(FontWeight::SEMIBOLD))
                                .child(ui.label(description, MUTED, 13.).truncate()),
                        )
                        .child(Icon::new(IconName::ChevronRight).size(14.)),
                    base,
                    ui.rgb(HOVER),
                    0.,
                )
                .enabled(!self.is_busy())
                .on_click(cx.listener(move |v, _, w, cx| v.editor_navigate(target, w, cx))),
            );
        }
        content
            .child(
                ui.label("Explore snapshot", TEXT, FONT_TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .mt_6()
                    .mb_3(),
            )
            .child(jumps)
            .pb_4()
    }
}
