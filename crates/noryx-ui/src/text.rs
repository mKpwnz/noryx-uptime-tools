//! Shared text labels and opt-in layout evidence. Recording is explicitly enabled only.
use crate::*;
use gpui::*;
use serde::Serialize;
use std::{cell::RefCell, collections::BTreeMap};
#[derive(Serialize)]
pub struct TextRecord {
    pub text: String,
    pub wrapped: String,
    pub width: f32,
    pub height: f32,
    pub font_size: f32,
    pub font_family: String,
}
#[derive(Default)]
pub struct TextAudit(RefCell<BTreeMap<(SharedString, u32), TextRecord>>);
impl Global for TextAudit {}
impl TextAudit {
    pub fn enable(cx: &mut App) {
        cx.set_global(Self::default());
    }
    pub fn clear(cx: &App) {
        if let Some(audit) = cx.try_global::<Self>() {
            audit.0.borrow_mut().clear();
        }
    }
    pub fn take(cx: &App) -> Vec<TextRecord> {
        cx.try_global::<Self>()
            .map(|audit| {
                std::mem::take(&mut *audit.0.borrow_mut())
                    .into_values()
                    .collect()
            })
            .unwrap_or_default()
    }
}
// Keep measurement probes independent. Always shape paint lines from final bounds;
// a speculative zero-width layout must never become the displayed soft-wrap cache.
pub(crate) struct LabelText(pub SharedString);
pub(crate) struct PaintText {
    lines: Vec<WrappedLine>,
    line_height: Pixels,
}
fn shape(
    text: &SharedString,
    style: &TextStyle,
    width: Option<Pixels>,
    window: &mut Window,
) -> Vec<WrappedLine> {
    let font_size = style.font_size.to_pixels(window.rem_size());
    let width = if style.white_space == WhiteSpace::Normal {
        width
    } else {
        None
    };
    match window.text_system().shape_text(
        text.clone(),
        font_size,
        &[style.to_run(text.len())],
        width,
        style.line_clamp,
    ) {
        Ok(lines) => lines.into_iter().collect(),
        Err(error) => {
            eprintln!("NORYX label shaping failed: {error:#}");
            Vec::new()
        }
    }
}
fn soft_wrapped(lines: &[WrappedLine]) -> String {
    let mut result = String::new();
    for (line_index, line) in lines.iter().enumerate() {
        if line_index > 0 {
            result.push('\n');
        }
        let mut start = 0;
        for boundary in &line.wrap_boundaries {
            let end = line.unwrapped_layout.runs[boundary.run_ix].glyphs[boundary.glyph_ix].index;
            result.push_str(&line.text[start..end]);
            result.push('\n');
            start = end;
        }
        result.push_str(&line.text[start..]);
    }
    result
}
impl IntoElement for LabelText {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for LabelText {
    type RequestLayoutState = ();
    type PrepaintState = PaintText;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        let text = self.0.clone();
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = style
            .line_height
            .to_pixels(font_size.into(), window.rem_size());
        let layout = window.request_measured_layout(
            Default::default(),
            move |known, available, window, _| {
                let width = known.width.or(match available.width {
                    AvailableSpace::Definite(width) => Some(width),
                    _ => None,
                });
                let lines = shape(&text, &style, width, window);
                let mut extent = size(px(0.), px(0.));
                for line in &lines {
                    let size = line.size(line_height);
                    extent.width = extent.width.max(size.width).ceil();
                    extent.height += size.height;
                }
                extent
            },
        );
        (layout, ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> PaintText {
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = style
            .line_height
            .to_pixels(font_size.into(), window.rem_size());
        let lines = shape(&self.0, &style, Some(bounds.size.width), window);
        if let Some(audit) = cx.try_global::<TextAudit>() {
            let mut records = audit.0.borrow_mut();
            // The same word can be a heading, sidebar entry and footer caption.
            let key = (self.0.clone(), (font_size / px(1.)).to_bits());
            if self.0.len() <= 2048 && (records.len() < 512 || records.contains_key(&key)) {
                records.insert(
                    key,
                    TextRecord {
                        text: self.0.to_string(),
                        wrapped: soft_wrapped(&lines),
                        width: bounds.size.width / px(1.),
                        height: bounds.size.height / px(1.),
                        font_size: font_size / px(1.),
                        font_family: style.font().family.to_string(),
                    },
                );
            }
        }
        PaintText { lines, line_height }
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        state: &mut PaintText,
        window: &mut Window,
        cx: &mut App,
    ) {
        let align = window.text_style().text_align;
        let mut origin = bounds.origin;
        for line in &state.lines {
            if let Err(error) = line
                .paint_background(origin, state.line_height, align, Some(bounds), window, cx)
                .and_then(|_| {
                    line.paint(origin, state.line_height, align, Some(bounds), window, cx)
                })
            {
                eprintln!("NORYX label painting failed: {error:#}");
            }
            origin.y += line.size(state.line_height).height;
        }
    }
}

impl Theme {
    pub fn meta(&self, text: impl Into<SharedString>) -> Div {
        let ui = *self;
        ui.label(text, MUTED, FONT_META)
    }
    pub fn label(&self, text: impl Into<SharedString>, color: u32, size: f32) -> Div {
        let ui = *self;
        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .min_w_0()
            .text_size(px(size))
            .text_color(ui.color(color))
            .child(crate::text::LabelText(text.into()))
    }
}
