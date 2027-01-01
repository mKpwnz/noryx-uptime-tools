//! Uptime-specific presentation components. No discovery, save mutation or SDK access.
use std::ops::Deref;
struct Renderer(Theme);
impl Deref for Renderer {
    type Target = Theme;
    fn deref(&self) -> &Theme {
        &self.0
    }
}
use gpui::{prelude::*, *};
use noryx_ui::*;
impl Renderer {
    pub fn mod_card(
        &self,
        title: String,
        version: &str,
        note: String,
        tone: Tone,
        action: Control,
        avatar: AnyElement,
    ) -> Div {
        let ui = self.0;
        let (_, foreground) = tone.colors();
        if ui.islands {
            let state = match tone {
                Tone::Success => "Pending addition · ",
                Tone::Removal => "Pending removal · ",
                _ => "",
            };
            let background = match tone {
                Tone::Success => 0x042113,
                Tone::Removal => 0x290404,
                _ => BG,
            };
            return div()
                .w_full()
                .min_w_0()
                .flex_none()
                .flex()
                .items_center()
                .gap_3()
                .py_2()
                .px_2()
                .rounded(px(4.))
                .bg(ui.rgb(background))
                .hover(move |style| style.bg(ui.rgb(0x30313B)))
                .child(avatar)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            ui.label(title, TEXT, 14.)
                                .font_weight(FontWeight::SEMIBOLD)
                                .whitespace_normal(),
                        )
                        .child(
                            ui.label(format!("{state}v{version} · {note}"), foreground, 13.)
                                .whitespace_normal(),
                        ),
                )
                .child(action.flex_none());
        }
        div()
            .w_full()
            .min_w_0()
            .p_3()
            .rounded(px(4.))
            .bg(ui.rgb(match tone {
                Tone::Success => 0x042113,
                Tone::Removal => 0x290404,
                _ => SURFACE,
            }))
            .flex_shrink_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().size(px(40.)).flex_shrink_0().child(avatar))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                ui.label(title, TEXT, FONT_BODY)
                                    .line_height(px(20.))
                                    .w_full()
                                    .whitespace_normal()
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                ui.label(format!("v{version}"), MUTED, 13.)
                                    .line_height(px(16.))
                                    .mt_1(),
                            ),
                    )
                    .child(action.flex_shrink_0()),
            )
            .child({
                let (state, explanation, status_tone) =
                    if let Some(text) = note.strip_prefix("In use · ") {
                        ("In use", text, Tone::Warning)
                    } else if let Some(text) = note.strip_prefix("Unused hardware · ") {
                        ("Unused hardware", text, Tone::Neutral)
                    } else if matches!(tone, Tone::Success) {
                        ("Pending addition", note.as_str(), Tone::Success)
                    } else if matches!(tone, Tone::Removal) {
                        ("Pending removal", note.as_str(), Tone::Removal)
                    } else {
                        ("", note.as_str(), Tone::Neutral)
                    };
                let variant = match status_tone {
                    Tone::Success => BadgeVariant::Success,
                    Tone::Removal => BadgeVariant::Danger,
                    Tone::Warning => BadgeVariant::Warning,
                    _ => BadgeVariant::Neutral,
                };
                div()
                    .w_full()
                    .min_w_0()
                    .mt_3()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_2()
                    .when(!state.is_empty(), |row| {
                        row.child(ui.badge(state, false).variant(variant))
                    })
                    .when(explanation != state, |row| {
                        row.child(
                            ui.label(
                                explanation.to_owned(),
                                if matches!(tone, Tone::Success | Tone::Removal) {
                                    foreground
                                } else {
                                    MUTED
                                },
                                FONT_META,
                            )
                            .line_height(px(24.))
                            .flex_1()
                            .min_w(px(140.))
                            .max_w_full()
                            .whitespace_normal(),
                        )
                    })
            })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Savegame,
    Snapshot,
}
pub struct EntryCard {
    pub kind: EntryKind,
    pub corner_badge: Option<SharedString>,
    pub title: SharedString,
    pub subtitle: SharedString,
    pub detail: Option<SharedString>,
    pub balance: SharedString,
    pub badge: SharedString,
    pub badge_accent: bool,
}
impl Renderer {
    fn entry_badge(&self, entry: &EntryCard) -> Div {
        self.label(
            entry.badge.clone(),
            if entry.badge_accent {
                ACCENT_TEXT
            } else {
                MUTED
            },
            12.,
        )
        .line_height(px(22.))
        .flex_shrink_0()
        .debug_selector(|| "noryx-entry-badge".into())
    }
    fn entry_facts(&self, entry: &EntryCard) -> Div {
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_2()
            .gap_y_1()
            .debug_selector(|| "noryx-entry-subtitle".into())
            .when(entry.kind == EntryKind::Snapshot, |row| {
                row.child(self.entry_badge(entry))
            })
            .when(entry.kind == EntryKind::Savegame, |row| {
                row.child(
                    self.meta(entry.detail.clone().unwrap_or_default())
                        .line_height(px(22.))
                        .flex_1()
                        .min_w(px(64.))
                        .whitespace_normal(),
                )
            })
            .child(
                self.label(entry.balance.clone(), TEXT, FONT_META)
                    .line_height(px(22.))
                    .flex_shrink_0()
                    .ml_auto()
                    .debug_selector(|| "noryx-entry-balance".into()),
            )
            .when(entry.kind == EntryKind::Savegame, |row| {
                row.child(self.entry_badge(entry))
            })
    }
    fn entry_title(&self, entry: &EntryCard, selected: bool) -> Div {
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_start()
            .gap_2()
            .child(
                self.label(
                    entry.title.clone(),
                    if selected { ACCENT_TEXT } else { TEXT },
                    FONT_BODY,
                )
                .flex_1()
                .min_w(px(128.))
                .line_height(px(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .whitespace_normal()
                .debug_selector(|| "noryx-entry-title".into()),
            )
            .children(entry.corner_badge.as_ref().map(|text| {
                self.label(text.clone(), MUTED, 12.)
                    .h(px(22.))
                    .line_height(px(22.))
                    .flex_shrink_0()
                    .ml_auto()
                    .debug_selector(|| "noryx-entry-day".into())
            }))
    }
    fn entry_content(&self, entry: &EntryCard, selected: bool, compact: bool) -> Div {
        let show_scenario = (!compact || entry.kind == EntryKind::Savegame)
            && !entry.subtitle.is_empty()
            && !entry
                .subtitle
                .trim()
                .eq_ignore_ascii_case(entry.title.trim());
        div()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .child(self.entry_title(entry, selected))
            .when(entry.kind == EntryKind::Snapshot, |content| {
                content.when_some(entry.detail.as_ref(), |content, detail| {
                    content.child(
                        self.meta(detail.clone())
                            .w_full()
                            .whitespace_normal()
                            .mt_1()
                            .debug_selector(|| "noryx-entry-metadata".into()),
                    )
                })
            })
            .when(show_scenario, |content| {
                content.child(
                    self.meta(entry.subtitle.clone())
                        .w_full()
                        .line_height(px(22.))
                        .whitespace_normal()
                        .mt_1(),
                )
            })
            .child(self.entry_facts(entry).mt(px(6.)))
    }
    pub fn entry_summary(&self, entry: &EntryCard, selected: bool) -> Div {
        self.entry_content(entry, selected, false)
    }
    pub fn entry_card(
        &self,
        id: impl Into<ElementId>,
        entry: &EntryCard,
        selected: bool,
    ) -> Control {
        self.selection(id, selected)
            .flex()
            .flex_col()
            .p(px(10.))
            .flex_shrink_0()
            .debug_selector(|| "noryx-entry-card".into())
            .child(self.entry_content(entry, selected, true))
    }
}

pub trait UptimeComponents {
    fn mod_card(
        &self,
        title: String,
        version: &str,
        note: String,
        tone: Tone,
        action: Control,
        avatar: AnyElement,
    ) -> Div;
    fn entry_summary(&self, entry: &EntryCard, selected: bool) -> Div;
    fn entry_card(&self, id: impl Into<ElementId>, entry: &EntryCard, selected: bool) -> Control;
}
impl UptimeComponents for Theme {
    fn mod_card(
        &self,
        title: String,
        version: &str,
        note: String,
        tone: Tone,
        action: Control,
        avatar: AnyElement,
    ) -> Div {
        Renderer(*self).mod_card(title, version, note, tone, action, avatar)
    }
    fn entry_summary(&self, entry: &EntryCard, selected: bool) -> Div {
        Renderer(*self).entry_summary(entry, selected)
    }
    fn entry_card(&self, id: impl Into<ElementId>, entry: &EntryCard, selected: bool) -> Control {
        Renderer(*self).entry_card(id, entry, selected)
    }
}

#[cfg(all(test, target_os = "linux"))]
mod regression;
