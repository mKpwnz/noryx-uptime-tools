use crate::*;
// SPDX-License-Identifier: Apache-2.0
// Adapted from GPUI 0.2.2 examples/input.rs, Zed Industries and contributors.
use gpui::{prelude::*, *};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

actions!(
    text_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        ShowCharacterPalette,
        Paste,
        Cut,
        Copy,
        NextInput,
        PreviousInput,
    ]
);

pub struct TextInput {
    size: crate::ControlSize,
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    is_selecting: bool,
    word_selection: Option<Range<usize>>,
}

impl TextInput {
    fn next_input(&mut self, _: &NextInput, window: &mut Window, _: &mut Context<Self>) {
        window.focus_next();
    }

    fn previous_input(&mut self, _: &PreviousInput, window: &mut Window, _: &mut Context<Self>) {
        window.focus_prev();
    }

    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), cx);
        } else {
            self.move_to(self.selected_range.start, cx)
        }
    }

    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), cx);
        } else {
            self.move_to(self.selected_range.end, cx)
        }
    }

    fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), cx);
    }

    fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), cx);
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
        self.select_to(self.content.len(), cx)
    }

    fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
    }

    fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.previous_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.next_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_selecting = true;
        self.word_selection = None;
        let offset = self.index_for_mouse_position(event.position);
        if event.click_count >= 3 {
            self.selected_range = 0..self.content.len();
            self.selection_reversed = false;
            self.is_selecting = false;
            cx.notify();
        } else if event.click_count == 2 {
            let range = word_range(&self.content, offset);
            self.selected_range = range.clone();
            self.selection_reversed = false;
            self.word_selection = Some(range);
            cx.notify();
        } else if event.modifiers.shift {
            self.select_to(offset, cx);
        } else {
            self.move_to(offset, cx);
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
        self.word_selection = None;
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !self.is_selecting {
            return;
        }
        let offset = self.index_for_mouse_position(event.position);
        if let Some(anchor) = &self.word_selection {
            let range = word_range(&self.content, offset);
            self.selection_reversed = offset < anchor.start;
            self.selected_range = if self.selection_reversed {
                range.start..anchor.end
            } else {
                anchor.start..range.end
            };
            cx.notify();
        } else {
            self.select_to(offset, cx);
        }
    }

    fn show_character_palette(
        &mut self,
        _: &ShowCharacterPalette,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        window.show_character_palette();
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_text_in_range(None, &text.replace("\n", " "), window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }
    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx)
        }
    }

    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        cx.notify()
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }

        let (Some(bounds), Some(line)) = (self.last_bounds.as_ref(), self.last_layout.as_ref())
        else {
            return 0;
        };
        if position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.content.len();
        }
        line.closest_index_for_x(position.x - bounds.left())
    }

    fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset
        } else {
            self.selected_range.end = offset
        };
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        cx.notify()
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;

        for ch in self.content.chars().take(128) {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }

        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;

        for ch in self.content.chars().take(128) {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }

        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .char_indices()
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .char_indices()
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        if new_text.chars().any(char::is_control)
            || self.content.chars().count() - self.content[range.clone()].chars().count()
                + new_text.chars().count()
                > 128
        {
            return;
        }
        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.marked_range.take();
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        if new_text.chars().any(char::is_control)
            || self.content.chars().count() - self.content[range.clone()].chars().count()
                + new_text.chars().count()
                > 128
        {
            return;
        }
        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        if !new_text.is_empty() {
            self.marked_range = Some(range.start..range.start + new_text.len());
        } else {
            self.marked_range = None;
        }
        self.selected_range = new_selected_range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .map(|new_range| new_range.start + range.start..new_range.end + range.end)
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());

        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let last_layout = self.last_layout.as_ref()?;
        let range = self.range_from_utf16(&range_utf16);
        Some(Bounds::from_corners(
            point(
                bounds.left() + last_layout.x_for_index(range.start),
                bounds.top(),
            ),
            point(
                bounds.left() + last_layout.x_for_index(range.end),
                bounds.bottom(),
            ),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let line_point = self.last_bounds?.localize(&point)?;
        let last_layout = self.last_layout.as_ref()?;

        assert_eq!(last_layout.text, self.content);
        let utf8_index = last_layout.index_for_x(point.x - line_point.x)?;
        Some(self.offset_to_utf16(utf8_index))
    }
}

struct TextElement {
    input: Entity<TextInput>,
}

struct PrepaintState {
    line: Option<ShapedLine>,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
}

impl IntoElement for TextElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let ui = crate::Theme::get(cx);
        let input = self.input.read(cx);
        let content = input.content.clone();
        let selected_range = input.selected_range.clone();
        let cursor = input.cursor_offset();
        let style = window.text_style();

        let (display_text, text_color) = if content.is_empty() {
            (input.placeholder.clone(), ui.rgb(crate::MUTED))
        } else {
            (content, style.color)
        };

        let run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if let Some(marked_range) = input.marked_range.as_ref() {
            vec![
                TextRun {
                    len: marked_range.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked_range.end - marked_range.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: display_text.len() - marked_range.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        } else {
            vec![run]
        };

        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(display_text, font_size, &runs, None);

        let cursor_pos = line.x_for_index(cursor);
        let (selection, cursor) = if selected_range.is_empty() {
            (
                None,
                Some(fill(
                    Bounds::new(
                        point(bounds.left() + cursor_pos, bounds.top()),
                        size(px(2.), bounds.bottom() - bounds.top()),
                    ),
                    ui.rgb(0x0792F1),
                )),
            )
        } else {
            (
                Some(fill(
                    Bounds::from_corners(
                        point(
                            bounds.left() + line.x_for_index(selected_range.start),
                            bounds.top(),
                        ),
                        point(
                            bounds.left() + line.x_for_index(selected_range.end),
                            bounds.bottom(),
                        ),
                    ),
                    rgba(0x0792F140),
                )),
                None,
            )
        };
        PrepaintState {
            line: Some(line),
            cursor,
            selection,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        if let Some(selection) = prepaint.selection.take() {
            window.paint_quad(selection)
        }
        let line = prepaint.line.take().unwrap();
        line.paint(bounds.origin, window.line_height(), window, cx)
            .unwrap();

        if focus_handle.is_focused(window)
            && let Some(cursor) = prepaint.cursor.take()
        {
            window.paint_quad(cursor);
        }

        self.input.update(cx, |input, _cx| {
            input.last_layout = Some(line);
            input.last_bounds = Some(bounds);
        });
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = crate::Theme::get(cx);
        let size = self.size;
        div()
            .id("text-field")
            .debug_selector(move || format!("noryx-text-input-{}", size.name()))
            .key_context("TextInput")
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::show_character_palette))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::next_input))
            .on_action(cx.listener(Self::previous_input))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .child({
                let search = ["Search", "Find ", "Filter"]
                    .iter()
                    .any(|prefix| self.placeholder.starts_with(prefix));
                let text = TextElement { input: cx.entity() };
                if search {
                    ui.input_contents_sized(
                        div()
                            .flex()
                            .w_full()
                            .h_full()
                            .items_center()
                            .gap_2()
                            .child(
                                svg()
                                    .path("noryx-icons/search-01.svg")
                                    .size(px(16.))
                                    .flex_none()
                                    .text_color(ui.rgb(MUTED)),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .flex()
                                    .items_center()
                                    .h_full()
                                    .overflow_hidden()
                                    .child(text),
                            )
                            .when(!self.value().is_empty(), |row| {
                                row.child(
                                    div()
                                        .id("clear-search")
                                        .flex_none()
                                        .cursor_pointer()
                                        .rounded_sm()
                                        .p_1()
                                        .hover(|style| style.bg(ui.rgb(HOVER)))
                                        .child(
                                            svg()
                                                .path("close.svg")
                                                .size(px(12.))
                                                .text_color(ui.rgb(MUTED)),
                                        )
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation()
                                        })
                                        .on_click(cx.listener(|input, _, window, cx| {
                                            cx.stop_propagation();
                                            input.set_value("", cx);
                                            input.focus_handle(cx).focus(window);
                                        })),
                                )
                            }),
                        self.size,
                    )
                } else {
                    ui.input_contents_sized(text, self.size)
                }
            })
            .map(|element| {
                ui.input_frame_sized(
                    element,
                    self.focus_handle.is_focused(window),
                    true,
                    self.size,
                )
            })
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TextInput {
    pub fn new(cx: &mut Context<Self>, initial: &str) -> Self {
        Self {
            size: crate::ControlSize::Default,
            focus_handle: cx.focus_handle().tab_index(0).tab_stop(true),
            content: initial.to_owned().into(),
            placeholder: "".into(),
            selected_range: initial.len()..initial.len(),
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            is_selecting: false,
            word_selection: None,
        }
    }

    /// Placeholder uses the active shared theme; it never becomes the input value.
    pub fn with_size(mut self, size: crate::ControlSize) -> Self {
        self.size = size;
        self
    }
    pub fn with_placeholder(mut self, placeholder: &str) -> Self {
        self.placeholder = placeholder.chars().take(256).collect::<String>().into();
        self
    }

    pub fn set_value(&mut self, value: &str, cx: &mut Context<Self>) {
        self.content = value.to_owned().into();
        self.selected_range = value.len()..value.len();
        self.marked_range = None;
        self.last_layout = None;
        self.last_bounds = None;
        cx.notify();
    }

    pub fn value(&self) -> &str {
        self.content.as_ref()
    }
}

pub fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", NextInput, Some("TextInput")),
        KeyBinding::new("shift-tab", PreviousInput, Some("TextInput")),
        KeyBinding::new("backspace", Backspace, Some("TextInput")),
        KeyBinding::new("delete", Delete, Some("TextInput")),
        KeyBinding::new("left", Left, Some("TextInput")),
        KeyBinding::new("right", Right, Some("TextInput")),
        KeyBinding::new("shift-left", SelectLeft, Some("TextInput")),
        KeyBinding::new("shift-right", SelectRight, Some("TextInput")),
        KeyBinding::new("ctrl-a", SelectAll, Some("TextInput")),
        KeyBinding::new("ctrl-v", Paste, Some("TextInput")),
        KeyBinding::new("ctrl-c", Copy, Some("TextInput")),
        KeyBinding::new("ctrl-x", Cut, Some("TextInput")),
        KeyBinding::new("home", Home, Some("TextInput")),
        KeyBinding::new("end", End, Some("TextInput")),
    ]);
}

impl Theme {
    pub fn input_contents(&self, child: impl IntoElement) -> Div {
        self.input_contents_sized(child, ControlSize::Default)
    }
    pub fn input_contents_sized(&self, child: impl IntoElement, size: ControlSize) -> Div {
        div()
            .h_full()
            .w_full()
            .px(px(if self.islands {
                9.
            } else {
                size.horizontal_padding()
            }))
            .flex()
            .items_center()
            .bg(self.rgb(self.input()))
            .child(child)
    }
    pub fn input_frame(&self, root: Stateful<Div>, focused: bool, enabled: bool) -> Control {
        self.input_frame_sized(root, focused, enabled, ControlSize::Default)
    }
    pub fn input_frame_sized(
        &self,
        root: Stateful<Div>,
        focused: bool,
        enabled: bool,
        size: ControlSize,
    ) -> Control {
        let base = self.rgb(if focused { ACCENT } else { BORDER });
        motion::border(
            root.h(px(size.height()))
                .flex_shrink_0()
                .border_1()
                .flex()
                .bg(self.rgb(if self.islands && self.dark && !enabled {
                    0x12151a
                } else {
                    self.input()
                }))
                .text_color(self.rgb(TEXT))
                .rounded(px(CONTROL_RADIUS))
                .overflow_hidden()
                .line_height(px(size.line_height()))
                .text_size(px(size.font()))
                .opacity(if enabled { 1. } else { 0.65 }),
            base,
            if enabled && !focused {
                self.rgb(if self.islands { ACCENT } else { 0x535566 })
            } else {
                base
            },
        )
    }
    pub fn input_field(&self, title: &str, hint: &str, field: impl IntoElement) -> Div {
        let ui = *self;
        div()
            .flex_1()
            .min_w_0()
            .child(
                ui.label(SharedString::from(title.to_owned()), TEXT, FONT_META)
                    .font_weight(FontWeight::MEDIUM),
            )
            .child(div().mt_2().child(field))
            .child(
                ui.meta(SharedString::from(hint.to_owned()))
                    .mt_2()
                    .text_size(px(FONT_SMALL)),
            )
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod frame_regression {
    use super::TextInput;
    use gpui::{
        Context, Entity, Modifiers, Render, TestAppContext, Window, div, point, prelude::*, px,
        size,
    };
    struct Fixture(Entity<TextInput>);
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().p(px(10.)).w(px(300.)).child(self.0.clone())
        }
    }
    #[gpui::test]
    fn editable_line_is_centered_in_every_control_size(cx: &mut TestAppContext) {
        for (control_size, selector) in crate::ControlSize::ALL.into_iter().zip([
            "noryx-text-input-XS",
            "noryx-text-input-SM",
            "noryx-text-input-Normal",
            "noryx-text-input-LG",
            "noryx-text-input-XL",
        ]) {
            let (view, cx) = cx.add_window_view(|_, cx| {
                Fixture(cx.new(|cx| TextInput::new(cx, "Example title").with_size(control_size)))
            });
            cx.draw(point(px(0.), px(0.)), size(px(320.), px(90.)), |_, _| {
                view.clone().into_any_element()
            });
            let frame = cx.debug_bounds(selector).expect("Input control bounds");
            let line = view.read_with(cx, |this, cx| {
                this.0.read(cx).last_bounds.expect("Editable line bounds")
            });
            assert!(
                (line.center().y - frame.center().y).abs() <= px(0.01),
                "Input line must share the control center: {control_size:?}: {line:?} vs {frame:?}"
            );
        }
    }
    #[gpui::test]
    fn search_placeholder_and_caret_stay_centered_after_typing(cx: &mut TestAppContext) {
        cx.update(super::bind);
        for hint in ["Search recent work", "Filter items", "Find device"] {
            let (view, cx) = cx.add_window_view(|_, cx| {
                Fixture(cx.new(|cx| TextInput::new(cx, "").with_placeholder(hint)))
            });
            for typed in [false, true] {
                if typed {
                    cx.simulate_click(point(px(64.), px(25.)), Modifiers::default());
                    cx.simulate_input("Campus");
                }
                cx.draw(point(px(0.), px(0.)), size(px(320.), px(90.)), |_, _| {
                    view.clone().into_any_element()
                });
                let frame = cx.debug_bounds("noryx-text-input-Normal").unwrap();
                view.read_with(cx, |this, cx| {
                    let field = this.0.read(cx);
                    let line = field.last_bounds.unwrap();
                    assert_eq!(field.value(), if typed { "Campus" } else { "" });
                    assert_eq!(frame.center().y, line.center().y);
                    assert_eq!(line.size.height, px(20.));
                    assert!(line.left() >= frame.left() + px(34.));
                });
            }
        }
    }

    #[gpui::test]
    fn shared_input_frame_preserves_editing_and_selection(cx: &mut TestAppContext) {
        cx.update(super::bind);
        let (view, cx) =
            cx.add_window_view(|_, cx| Fixture(cx.new(|cx| TextInput::new(cx, "Original"))));
        cx.draw(point(px(0.), px(0.)), size(px(320.), px(90.)), |_, _| {
            view.clone().into_any_element()
        });
        cx.simulate_click(point(px(30.), px(25.)), Modifiers::default());
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("Reviewed input");
        let actual = view.read_with(cx, |this, cx| this.0.read(cx).value().to_owned());
        assert_eq!(actual, "Reviewed input");
    }
}

fn word_range(text: &str, offset: usize) -> Range<usize> {
    let graphemes: Vec<_> = text.grapheme_indices(true).collect();
    let offset = offset.min(text.len().saturating_sub(1));
    let Some(index) = graphemes
        .iter()
        .position(|(start, value)| *start <= offset && offset < start + value.len())
    else {
        return 0..0;
    };
    let class = |value: &str| {
        let first = value.chars().next().unwrap_or(' ');
        if first.is_whitespace() {
            0
        } else if first.is_alphanumeric() || first == '_' {
            1
        } else {
            2
        }
    };
    let kind = class(graphemes[index].1);
    let mut start = graphemes[index].0;
    let mut end = start + graphemes[index].1.len();
    for (position, value) in graphemes[..index].iter().rev() {
        if class(value) != kind {
            break;
        }
        start = *position;
    }
    for (position, value) in &graphemes[index + 1..] {
        if class(value) != kind {
            break;
        }
        end = position + value.len();
    }
    start..end
}

#[cfg(test)]
mod word_selection_tests {
    use super::word_range;
    #[test]
    fn unicode_words_spaces_and_punctuation_use_valid_utf8_boundaries() {
        for (text, offset, expected) in [
            ("one two", 5, "two"),
            ("one two", 7, "two"),
            ("café_42 Straße", 3, "café_42"),
            ("cafe\u{301} next", 4, "cafe\u{301}"),
            ("one   two", 4, "   "),
            ("name.json", 4, "."),
            ("", 0, ""),
        ] {
            let range = word_range(text, offset);
            assert!(text.is_char_boundary(range.start) && text.is_char_boundary(range.end));
            assert_eq!(&text[range], expected);
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod double_click_regression {
    use super::TextInput;
    use crate::{Accent, Theme};
    use gpui::{
        Context, Entity, IntoElement, MouseButton, MouseDownEvent, MouseUpEvent, Render,
        TestAppContext, Window, div, point, prelude::*, px, size,
    };
    struct Fixture(Entity<TextInput>);
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(500.)).p(px(10.)).child(self.0.clone())
        }
    }
    #[gpui::test]
    fn actual_double_click_selects_the_unicode_word_under_the_pointer(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(Theme::new(true, Accent::Blue)));
        let text = "NORYX café_42 Straße";
        let (fixture, cx) =
            cx.add_window_view(|_, cx| Fixture(cx.new(|cx| TextInput::new(cx, text))));
        let input = fixture.read_with(cx, |fixture, _| fixture.0.clone());
        cx.simulate_resize(size(px(500.), px(80.)));
        cx.draw(point(px(0.), px(0.)), size(px(500.), px(80.)), |_, _| {
            fixture.clone().into_any_element()
        });
        let frame = cx
            .debug_bounds("noryx-text-input-Normal")
            .expect("Input frame");
        cx.simulate_click(frame.center(), Default::default());
        cx.draw(point(px(0.), px(0.)), size(px(500.), px(80.)), |_, _| {
            fixture.clone().into_any_element()
        });
        let position = input.read_with(cx, |input, _| {
            let bounds = input.last_bounds.expect("Painted input");
            let x = input
                .last_layout
                .as_ref()
                .expect("Shaped input")
                .x_for_index(text.find("café").unwrap() + 1);
            point(bounds.left() + x, bounds.center().y)
        });
        cx.simulate_event(MouseDownEvent {
            position,
            button: MouseButton::Left,
            click_count: 2,
            modifiers: Default::default(),
            first_mouse: false,
        });
        assert!(!input.read_with(cx, |input, _| input.selected_range.is_empty()));
        cx.simulate_event(MouseUpEvent {
            position,
            button: MouseButton::Left,
            click_count: 2,
            modifiers: Default::default(),
        });
        assert_eq!(
            input.read_with(cx, |input, _| input.content[input.selected_range.clone()]
                .to_owned()),
            "café_42"
        );
    }
}
