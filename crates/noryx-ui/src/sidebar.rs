//! Flat and grouped sidebars. Consumers own navigation, search and persistent scroll state.
use crate::{
    icons::IconName,
    scroll::{Area, ScrollState},
    *,
};
use gpui::{prelude::*, *};
use std::rc::Rc;

#[derive(IntoElement)]
pub struct Sidebar {
    id: ElementId,
    scroll: ScrollState,
    width: f32,
    area: Area,
    header: Option<AnyElement>,
    toolbar: Option<AnyElement>,
    footer: Option<AnyElement>,
    children: Vec<AnyElement>,
}
impl Sidebar {
    pub fn new(id: impl Into<ElementId>, scroll: &ScrollState) -> Self {
        Self {
            id: id.into(),
            scroll: scroll.clone(),
            width: SIDEBAR_WIDTH,
            area: Area::SettingsNav,
            header: None,
            toolbar: None,
            footer: None,
            children: Vec::new(),
        }
    }
    /// Keep a consumer's independently owned viewport identity for custom card lists.
    pub fn area(mut self, area: Area) -> Self {
        self.area = area;
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = if width.is_finite() {
            width.clamp(200., 640.)
        } else {
            SIDEBAR_WIDTH
        };
        self
    }
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }
    pub fn toolbar(mut self, toolbar: impl IntoElement) -> Self {
        self.toolbar = Some(toolbar.into_any_element());
        self
    }
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }
    pub fn item(mut self, item: SidebarItem) -> Self {
        self.children.push(item.into_any_element());
        self
    }
    pub fn group(mut self, group: SidebarGroup) -> Self {
        let separated = !self.children.is_empty();
        self.children.push(
            div()
                .w_full()
                .min_w_0()
                .when(separated, |group| group.mt_1())
                .child(group)
                .into_any_element(),
        );
        self
    }
    /// Escape hatch for existing card rows and custom content, using the same scroll viewport.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.children.push(content.into_any_element());
        self
    }
}
impl RenderOnce for Sidebar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ui = Theme::get(cx);
        div()
            .id(self.id)
            .debug_selector(|| "noryx-sidebar-frame".into())
            .h_full()
            .w(px(self.width))
            .flex_none()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(ui.rgb(BG))
            .rounded(px(8.))
            .overflow_hidden()
            .children(self.header)
            .children(self.toolbar)
            .child(
                self.scroll
                    .view(
                        ui,
                        self.area,
                        div()
                            .id("sidebar-content")
                            .w_full()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(self.children),
                    )
                    .px(px(10.))
                    .pb_2(),
            )
            .children(self.footer)
    }
}

/// A labeled section of sidebar items; navigation state remains with the consumer.
#[derive(IntoElement)]
pub struct SidebarGroup {
    id: ElementId,
    title: SharedString,
    children: Vec<AnyElement>,
}
impl SidebarGroup {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            children: Vec::new(),
        }
    }
    pub fn item(mut self, item: SidebarItem) -> Self {
        self.children.push(item.into_any_element());
        self
    }
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.children.push(content.into_any_element());
        self
    }
}
impl RenderOnce for SidebarGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ui = Theme::get(cx);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| false);
        let collapsed = *state.read(cx);
        div()
            .id(self.id)
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .id("collapse-group")
                    .w_full()
                    .flex()
                    .items_center()
                    .h(px(28.))
                    .mb(px(3.))
                    .px_2()
                    .cursor_pointer()
                    .rounded_sm()
                    .hover(move |style| style.bg(ui.rgb(0x30313B)))
                    .child(
                        ui.navigation_label(self.title.to_uppercase(), MUTED, 11.5)
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        svg()
                            .path(if collapsed {
                                "chevron-right.svg"
                            } else {
                                "chevron-down.svg"
                            })
                            .size(px(13.))
                            .text_color(ui.rgb(MUTED)),
                    )
                    .on_click(move |_, window, cx| {
                        state.update(cx, |v, _| *v = !*v);
                        window.refresh();
                    }),
            )
            .when(!collapsed, |group| group.children(self.children))
    }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
#[derive(IntoElement)]
pub struct SidebarItem {
    id: ElementId,
    label: SharedString,
    icon: Option<SharedString>,
    description: Option<SharedString>,
    badges: Vec<AnyElement>,
    compact: bool,
    selected: bool,
    enabled: bool,
    on_click: Option<ClickHandler>,
}
impl SidebarItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            description: None,
            badges: Vec::new(),
            compact: false,
            selected: false,
            enabled: true,
            on_click: None,
        }
    }
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon.path());
        self
    }
    /// Compatibility for existing internal SVG aliases and custom AssetSource paths.
    pub fn icon_path(mut self, path: impl Into<SharedString>) -> Self {
        self.icon = Some(path.into());
        self
    }
    /// A right-aligned slot for the shared badge renderer (e.g. counts).
    pub fn badge(mut self, badge: impl IntoElement) -> Self {
        let mut badge = badge.into_any_element();
        if let Some(badge) = badge.downcast_mut::<crate::Badge>() {
            badge.make_compact();
        } else if let Some(badge) = badge.downcast_mut::<Stateful<crate::Badge>>() {
            crate::badge::compact_style(badge.style());
        }
        self.badges.push(badge);
        self
    }
    /// Append several badges, retaining their order in the right-hand compact slot.
    pub fn badges<I, B>(mut self, badges: I) -> Self
    where
        I: IntoIterator<Item = B>,
        B: IntoElement,
    {
        for badge in badges {
            self = self.badge(badge);
        }
        self
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.enabled = !disabled;
        self
    }
    pub fn on_click(
        mut self,
        action: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(action));
        self
    }
}
impl SidebarItem {
    pub(crate) fn control(self, ui: Theme) -> crate::Control {
        let selected = self.selected;
        let debug_name = self.label.clone();
        let enabled = self.enabled;
        let base = ui.rgb(if selected && ui.dark {
            0x303845
        } else if selected {
            HOVER
        } else {
            BG
        });
        crate::motion::background(
            div()
                .id(self.id)
                .debug_selector(move || format!("sidebar-row-{debug_name}"))
                .when(self.description.is_none(), |row| {
                    row.h(px(if self.compact { 30. } else { 36. }))
                })
                .when(self.description.is_some(), |row| row.py(px(7.)))
                .flex_none()
                .w_full()
                .min_w_0()
                .px(px(11.))
                .rounded(px(4.))
                .flex()
                .items_center()
                .gap(px(10.))
                .bg(base)
                .opacity(if enabled { 1. } else { 0.5 })
                .when(enabled, |row| row.cursor_pointer())
                .when_some(self.icon, |row, icon| {
                    row.child(
                        svg()
                            .path(icon)
                            .size(px(16.))
                            .flex_none()
                            .text_color(ui.rgb(if selected && enabled {
                                ACCENT_TEXT
                            } else {
                                MUTED
                            })),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .child(
                            ui.navigation_label(self.label, TEXT, FONT_META)
                                .when(self.description.is_none(), |label| label.truncate())
                                .font_weight(if selected {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                }),
                        )
                        .when_some(self.description, |col, line| {
                            col.child(ui.label(line, MUTED, 12.).line_height(px(16.)))
                        }),
                )
                .when(!self.badges.is_empty(), |row| {
                    row.child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .children(self.badges),
                    )
                }),
            base,
            if enabled && !selected {
                ui.rgb(if ui.dark { 0x282f39 } else { HOVER })
            } else {
                base
            },
            0.,
        )
        .enabled(enabled)
        .when(enabled, |row| {
            row.when_some(self.on_click, |row, action| {
                row.on_click(move |event, window, cx| action(event, window, cx))
            })
        })
    }
}

impl RenderOnce for SidebarItem {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        self.control(Theme::get(cx))
    }
}

impl Theme {
    pub fn compact_sidebar_item(
        &self,
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        icon: &'static str,
        selected: bool,
    ) -> Control {
        crate::sidebar::SidebarItem::new(id, name)
            .icon_path(icon)
            .selected(selected)
            .control(*self)
            .debug_selector(|| "noryx-compact-sidebar-row".into())
    }
    pub fn sidebar_item(
        &self,
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        description: impl Into<SharedString>,
        icon: &'static str,
        selected: bool,
    ) -> Control {
        self.selection(id, selected)
            .p_3()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_3()
            .child(
                svg()
                    .path(icon)
                    .size(px(18.))
                    .flex_shrink_0()
                    .text_color(self.rgb(if selected { ACCENT_TEXT } else { MUTED })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        self.navigation_label(title, TEXT, FONT_BODY)
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .child(self.navigation_label(description, MUTED, FONT_META).mt_1()),
            )
    }
}

#[cfg(all(test, target_os = "linux"))]
mod regression {
    use super::{Sidebar, SidebarItem};
    use crate::{Accent, Theme, scroll::ScrollState};
    use gpui::{Context, Render, TestAppContext, Window, div, point, prelude::*, px, size};
    struct Fixture(ScrollState);
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let ui = Theme::get(cx);
            let mut sidebar = Sidebar::new("bounded-sidebar", &self.0)
                .header(ui.section_title("Navigation", 30, None))
                .footer(
                    ui.island()
                        .h(px(32.))
                        .debug_selector(|| "sidebar-test-footer".into()),
                );
            for index in 0..30 {
                sidebar = sidebar.item(SidebarItem::new(
                    gpui::SharedString::from(format!("row-{index}")),
                    format!("Row {index}"),
                ));
            }
            div().w(px(320.)).h(px(300.)).child(sidebar)
        }
    }
    #[gpui::test]
    fn bounded_frame_keeps_header_and_footer_inside_while_content_scrolls(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(Theme::new(true, Accent::Blue)));
        let (view, cx) = cx.add_window_view(|_, _| Fixture(ScrollState::new()));
        for _ in 0..2 {
            cx.draw(point(px(0.), px(0.)), size(px(320.), px(300.)), |_, _| {
                view.clone().into_any_element()
            });
        }
        let frame = cx
            .debug_bounds("noryx-sidebar-frame")
            .expect("Sidebar frame");
        let footer = cx
            .debug_bounds("sidebar-test-footer")
            .expect("Sidebar footer");
        assert_eq!(frame.size.height, px(300.));
        assert!(footer.bottom() <= frame.bottom());
        assert!(view.read_with(cx, |fixture, _| fixture.0.has_vertical_overflow()));
    }
}

#[cfg(all(test, target_os = "linux"))]
mod row_regression {
    use super::{Sidebar, SidebarGroup, SidebarItem};
    use crate::{Accent, Theme, icons::IconName, scroll::ScrollState};
    use gpui::{Context, Render, TestAppContext, Window, div, point, prelude::*, px, size};
    struct Fixture([ScrollState; 2]);
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let ui = Theme::get(cx);
            let flat = Sidebar::new("flat-test", &self.0[0])
                .item(
                    SidebarItem::new("f1", "Flat first")
                        .icon(IconName::Folder01)
                        .selected(true)
                        .badge(
                            ui.badge("120", false)
                                .py(px(1.))
                                .line_height(px(16.))
                                .debug_selector(|| "flat-test-badge".into()),
                        ),
                )
                .item(
                    SidebarItem::new("f2", "Flat second")
                        .badge(
                            ui.badge("BETA", false)
                                .debug_selector(|| "flat-second-badge".into()),
                        )
                        .badge(
                            ui.badge("2", true)
                                .id("count-badge")
                                .debug_selector(|| "flat-last-badge".into()),
                        ),
                );
            let grouped = Sidebar::new("group-test", &self.0[1]).group(
                SidebarGroup::new("section-test", "Group")
                    .item(SidebarItem::new("g1", "Group first"))
                    .item(SidebarItem::new("g2", "Group second")),
            );
            div()
                .w(px(660.))
                .h(px(320.))
                .flex()
                .gap_2()
                .child(flat)
                .child(grouped)
        }
    }
    #[gpui::test]
    fn flat_and_grouped_rows_share_spacing_and_keep_badges_at_the_right(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(Theme::new(true, Accent::Blue)));
        let (view, cx) =
            cx.add_window_view(|_, _| Fixture(std::array::from_fn(|_| ScrollState::new())));
        cx.draw(point(px(0.), px(0.)), size(px(660.), px(320.)), |_, _| {
            view.clone().into_any_element()
        });
        let flat1 = cx.debug_bounds("sidebar-row-Flat first").expect("Flat row");
        let flat2 = cx
            .debug_bounds("sidebar-row-Flat second")
            .expect("Next flat row");
        let group1 = cx
            .debug_bounds("sidebar-row-Group first")
            .expect("Grouped row");
        let group2 = cx
            .debug_bounds("sidebar-row-Group second")
            .expect("Next grouped row");
        assert_eq!(flat2.top() - flat1.bottom(), px(4.));
        assert_eq!(group2.top() - group1.bottom(), px(4.));
        assert_eq!(flat1.size.height, group1.size.height);
        for row in [flat1, flat2, group1, group2] {
            assert_eq!(
                row.size.width,
                px(304.),
                "Every navigation row fills its viewport"
            );
        }
        let second = cx.debug_bounds("flat-second-badge").unwrap();
        let last = cx.debug_bounds("flat-last-badge").unwrap();
        assert_eq!(second.size.height, px(18.));
        assert_eq!(
            last.size.height,
            px(18.),
            "ID-assigned badges also use the compact preset"
        );
        assert_eq!(last.left() - second.right(), px(4.));
        assert_eq!(last.right(), flat2.right() - px(8.));

        let badge = cx.debug_bounds("flat-test-badge").expect("Right badge");
        assert!((flat1.right() - px(8.) - badge.right()).abs() <= px(0.5));
        assert!((flat1.center().y - badge.center().y).abs() <= px(0.5));
    }
}
