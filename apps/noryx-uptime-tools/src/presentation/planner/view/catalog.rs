use super::*;
use noryx_ui::icons::IconName;

const GROUP: f32 = 32.;
const BUFFER: f32 = 180.;

fn catalog_columns(viewport: f32, width: f32) -> usize {
    let cap = if viewport <= 2560. {
        2
    } else if viewport <= 3200. {
        3
    } else {
        4
    };
    (((width + 8.) / 230.).floor() as usize).clamp(1, cap)
}

impl Manager {
    pub(super) fn rack_catalog(&self, viewport: f32, cx: &Context<Self>) -> Div {
        self.hardware_catalog(viewport, None, cx)
    }
    pub(super) fn hardware_catalog(
        &self,
        viewport: f32,
        required: Option<u8>,
        cx: &Context<Self>,
    ) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let replace = required.is_some();
        let active = replace == matches!(s.batch.dialog, Some(Dialog::Replace));
        let state = s.filters(replace);
        let search = if replace { &s.batch_search } else { &s.search };
        let query = if replace {
            search.read(cx).value().trim().to_lowercase()
        } else {
            s.query.clone()
        };
        let scroll = &s.scroll[if replace { 5 } else { 2 }];
        let mut results = s.catalog_items(required, &query);
        let kinds = self.kind_filters(required, &results, cx);
        s.apply_category(&mut results, replace);
        let mut sources = std::collections::BTreeMap::new();
        for p in s
            .list
            .iter()
            .filter(|p| required.is_none_or(|h| p.item.height == h))
        {
            sources.entry(p.item.origin()).or_insert(&p.item);
        }
        let caption = match &state.source_filter {
            SourceFilter::All => "All sources".to_owned(),
            SourceFilter::Only(keys) if keys.is_empty() => "No sources".into(),
            SourceFilter::Only(keys) if keys.len() == 1 && keys.contains("Vanilla") => {
                "Vanilla".into()
            }
            SourceFilter::Only(keys)
                if !keys.contains("Vanilla")
                    && keys.len() == sources.keys().filter(|v| *v != "Vanilla").count() =>
            {
                "Modded".into()
            }
            SourceFilter::Only(keys) => format!("{} sources", keys.len()),
        };
        let open_sources = !s.sources_open;
        let filters = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .h(px(32.))
                    .debug_selector(|| "catalog-search".into())
                    .child(search.clone()),
            )
            .child(
                ui.select_trigger("rack-source-filter", caption, active && s.sources_open)
                    .w(px(118.))
                    .debug_selector(|| "rack-source-filter".into())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.planner.sources_open = open_sources;
                        this.planner.scroll[3].scroll_to_start();
                        cx.notify();
                    })),
            );
        let (offset, height, width) = scroll.vertical_viewport();
        let columns = catalog_columns(viewport, width);
        let card_width = (width + 8.) / columns as f32 - 8.;
        let rows = if !replace && s.template_catalog {
            self.template_rows(cx)
        } else {
            let mut rows = div()
                .id("rack-products")
                .debug_selector(|| "rack-products".into())
                .overflow_y_scroll();
            if results.is_empty() {
                rows = rows.child(ui.meta(if !s.ready {
                    "Reading hardware sources…"
                } else if s.list.is_empty() {
                    "No rack hardware found. Check the game and mod folders in Settings."
                } else {
                    "No matching hardware."
                }));
            }
            // All fronts are prepared. Keep only the visible rows in the layout.
            let mut y = 0.;
            let mut rendered = 0.;
            let mut index = 0;

            let visible = |top: f32, h: f32| {
                top + h >= offset - BUFFER && top <= offset + height.max(600.) + BUFFER
            };
            for group in results.chunk_by(|a, b| a.item.height == b.item.height) {
                let units = group[0].item.height;
                let closed = state.collapsed.contains(&units);
                if visible(y, GROUP) {
                    if y > rendered {
                        rows = rows.child(div().h(px(y - rendered)));
                    }
                    rows = rows.child(
                        div()
                            .id(("rack-group", units as usize))
                            .debug_selector(move || format!("rack-group-{units}"))
                            .flex()
                            .items_center()
                            .h(px(GROUP))
                            .gap_2()
                            .px_2()
                            .rounded_sm()
                            .bg(ui.rgb(SURFACE))
                            .cursor_pointer()
                            .hover(move |style| style.bg(ui.rgb(HOVER)))
                            .child(
                                svg()
                                    .path(
                                        if closed {
                                            IconName::ChevronRight
                                        } else {
                                            IconName::ChevronDown
                                        }
                                        .path(),
                                    )
                                    .size(px(16.))
                                    .text_color(ui.rgb(ACCENT_TEXT)),
                            )
                            .child(
                                ui.label(format!("{units}U"), TEXT, FONT_BODY)
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(div().flex_1())
                            .child(ui.badge(group.len().to_string(), false))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let s = this.planner.filters_mut(replace);
                                if !s.collapsed.remove(&units) {
                                    s.collapsed.insert(units);
                                }
                                cx.notify();
                            })),
                    );
                    rendered = y + GROUP;
                }
                y += GROUP;
                if closed {
                    continue;
                }
                // The orthographic front is about 10.6 times as wide as one rack unit.
                let row = ((card_width - 24.).max(1.) * 0.096 * f32::from(units))
                    .ceil()
                    .max(24.)
                    + 54.;
                for chunk in group.chunks(columns) {
                    if visible(y, row) {
                        if y > rendered {
                            rows = rows.child(div().h(px(y - rendered)));
                        }

                        let mut line = div().flex().h(px(row)).py_1().gap_2();
                        for (n, p) in chunk.iter().enumerate() {
                            line = line.child(div().flex_1().min_w_0().child(self.product_card(
                                p,
                                index + n,
                                row,
                                replace,
                                cx,
                            )));
                        }
                        for _ in chunk.len()..columns {
                            line = line.child(div().flex_1().min_w_0());
                        }
                        rows = rows.child(line);
                        rendered = y + row;
                    }
                    index += chunk.len();
                    y += row;
                }
            }
            if y > rendered {
                rows = rows.child(div().h(px(y - rendered)));
            }
            rows
        };
        ui.island()
            .relative()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .h(px(28.))
                    .flex_none()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        ui.label("Hardware catalog", TEXT, FONT_TITLE)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(div().flex_1())
                    .when(
                        !state.collapsed.is_empty()
                            || state.category != CatalogKind::All
                            || !query.is_empty()
                            || !matches!(state.source_filter, SourceFilter::All),
                        |row| {
                            row.child(
                                ui.button_variant(
                                    "catalog-reset",
                                    "Reset filters",
                                    ButtonVariant::Ghost,
                                    ControlSize::Small,
                                    true,
                                )
                                .on_click(cx.listener(
                                    move |v, _, _, cx| {
                                        *v.planner.filters_mut(replace) = Default::default();
                                        let input = if replace {
                                            &v.planner.batch_search
                                        } else {
                                            &v.planner.search
                                        };
                                        input.update(cx, |field, cx| field.set_value("", cx));
                                        v.reset_catalog_scroll(cx);
                                    },
                                )),
                            )
                        },
                    )
                    .when_some(required, |v, h| {
                        v.child(ui.badge(format!("{h}U · Replace {}", s.batch.picked.len()), true))
                    }),
            )
            .child(filters)
            .child(kinds)
            .child(scroll.view(ui.0, scrollbars::Area::RecordProperties, rows))
            .when(active && s.sources_open, |v| {
                v.child(self.source_picker(sources, required, cx))
            })
            .when_some(
                state.style.as_ref().filter(|_| active && !s.sources_open),
                |panel, key| {
                    let mut grid = div()
                        .id("catalog-finishes")
                        .overflow_y_scroll()
                        .max_h(px(252.))
                        .flex()
                        .flex_wrap();
                    for (i, item) in s
                        .finishes(key)
                        .into_iter()
                        .filter(|it| state.source_filter.contains(&it.origin()))
                        .enumerate()
                    {
                        let pick = item.clone();
                        let name = item.style().map_or("", |(_, name)| name);
                        grid = grid.child(
                            div().w(relative(0.5)).p_1().flex_none().child(
                                div()
                                    .id(("catalog-finish", i))
                                    .debug_selector(move || format!("pick-finish-{i}"))
                                    .p_1()
                                    .rounded(px(4.))
                                    .cursor_pointer()
                                    .bg(ui.rgb(if s.selected.as_ref() == Some(item) {
                                        ACCENT_BG
                                    } else {
                                        SURFACE
                                    }))
                                    .hover(move |style| style.bg(ui.rgb(HOVER)))
                                    .child(s.front_image(item, true, ui).h(px(38.)).w_full())
                                    .child(ui.meta(name))
                                    .on_click(cx.listener(move |v, _, window, cx| {
                                        cx.stop_propagation();
                                        v.planner.filters_mut(replace).style = None;
                                        if replace {
                                            v.focus.focus(window);
                                            let starts = v.planner.batch.picked.clone();
                                            v.edit_component(cx, |b| {
                                                b.edit().replace(&starts, &pick)
                                            });
                                        } else {
                                            v.planner.reset_pick();
                                            v.planner.selected = Some(pick.clone());
                                        }
                                        cx.notify();
                                    })),
                            ),
                        );
                    }
                    panel.child(
                        div()
                            .id("catalog-style-menu")
                            .absolute()
                            .top(px(84.))
                            .right_3()
                            .w(px(380.))
                            .max_w(relative(0.94))
                            .bg(ui.rgb(SURFACE))
                            .shadow_lg()
                            .rounded(px(8.))
                            .occlude()
                            .p_2()
                            .child(ui.label(key.catalog_name(), TEXT, FONT_BODY))
                            .child(grid)
                            .on_mouse_down_out(cx.listener(move |v, _, _, cx| {
                                v.planner.filters_mut(replace).style = None;
                                cx.notify();
                            })),
                    )
                },
            )
    }
    fn source_picker(
        &self,
        sources: std::collections::BTreeMap<String, &Item>,
        required: Option<u8>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let s = &self.planner;
        let ui = self.ui;
        let replace = required.is_some();
        let state = s.filters(replace);
        let mut quick = div().flex().flex_wrap().gap_1().items_center().flex_none();
        let mods = sources
            .keys()
            .filter(|k| *k != "Vanilla")
            .cloned()
            .collect::<BTreeSet<_>>();
        for (i, key) in ["All", "Vanilla", "Modded", "None"].into_iter().enumerate() {
            let filter = match i {
                0 => SourceFilter::All,
                1 => SourceFilter::Only(BTreeSet::from(["Vanilla".to_owned()])),
                2 => SourceFilter::Only(mods.clone()),
                _ => SourceFilter::Only(BTreeSet::new()),
            };
            quick = quick.child(
                ui.smooth_toggle(
                    ("scope", i),
                    key,
                    state.source_filter == filter,
                    ControlSize::XSmall,
                    true,
                )
                .flex_1()
                .min_w_0()
                .h(px(26.))
                .px_1()
                .text_size(px(12.5))
                .debug_selector(move || format!("rack-scope-{i}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.planner.filters_mut(replace).source_filter = filter.clone();
                    this.reset_catalog_scroll(cx);
                })),
            );
        }
        let mut list = div().id("source-options").overflow_y_scroll();
        let mut choices: Vec<_> = sources.into_iter().collect();
        choices.sort_by_cached_key(|(_, item)| (item.source != "Vanilla", pretty_id(&item.source)));
        for (i, (key, item)) in choices.iter().enumerate() {
            let label = if item.source == "Vanilla" {
                "Vanilla".to_string()
            } else {
                format!("{} (v{})", pretty_id(&item.source), item.version)
            };
            let duplicate = choices.iter().any(|(other, other_item)| {
                other != key
                    && item.source == other_item.source
                    && item.version == other_item.version
            });
            let chosen = state.source_filter.contains(key);
            let name = key.clone();
            let content = div()
                .flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .w_full()
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .debug_selector(move || format!("rack-mod-label-{i}"))
                        .child(label),
                )
                .when(duplicate, |v| {
                    v.child(
                        ui.meta(
                            item.workshop
                                .map_or_else(|| "Local".to_owned(), |id| format!("#{id}")),
                        ),
                    )
                })
                .child(
                    ui.meta(
                        s.list
                            .iter()
                            .filter(|p| {
                                required.is_none_or(|h| p.item.height == h)
                                    && p.item.origin() == *key
                            })
                            .count()
                            .to_string(),
                    )
                    .min_w(px(22.))
                    .text_right()
                    .debug_selector(move || format!("rack-count-{i}")),
                );

            let option = noryx_ui::catalog::controls::checkbox::Checkbox::new(("source", i))
                .checked(chosen)
                .w_full()
                .h(px(34.))
                .px_1()
                .debug_selector(move || format!("source-choice-{i}"))
                .child(content)
                .on_click(cx.listener(move |this, on, _, cx| {
                    let all = SourceFilter::Only(
                        this.planner
                            .list
                            .iter()
                            .filter(|p| required.is_none_or(|h| p.item.height == h))
                            .map(|p| p.item.origin())
                            .collect(),
                    );
                    let planner = this.planner.filters_mut(replace);
                    if matches!(planner.source_filter, SourceFilter::All) {
                        planner.source_filter = all;
                    }
                    if let SourceFilter::Only(keys) = &mut planner.source_filter {
                        if *on {
                            keys.insert(name.clone());
                        } else {
                            keys.remove(&name);
                        }
                    }
                    this.reset_catalog_scroll(cx);
                }));
            list = list.child(noryx_ui::tooltip::text(
                SharedString::from(format!("rack-source-tip-{i}")),
                key.clone(),
                option,
            ));
        }
        div()
            .id("rack-source-menu")
            .absolute()
            .top(px(86.))
            .right_3()
            .w(px(366.))
            .max_w(relative(0.94))
            .bg(ui.rgb(SURFACE))
            .shadow_lg()
            .rounded(px(5.))
            .border_1()
            .border_color(ui.rgb(BORDER))
            .occlude()
            .p_1()
            .flex()
            .flex_col()
            .gap_1()
            .child(quick)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .h(px((choices.len().clamp(1, 6) * 34) as f32))
                    .child(s.scroll[3].view(ui.0, scrollbars::Area::Components, list)),
            )
            .on_mouse_down_out(cx.listener(|this, e: &MouseDownEvent, _, cx| {
                if e.button == MouseButton::Left {
                    this.planner.sources_open = false;
                    cx.notify();
                }
            }))
    }
    fn product_card(
        &self,
        p: &Product,
        i: usize,
        row: f32,
        replace: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = self.ui;
        let s = &self.planner;
        let p = if !replace && p.item.family().is_some() {
            s.selected
                .as_ref()
                .filter(|it| {
                    it.family() == p.item.family()
                        && it.height == p.item.height
                        && s.filters.source_filter.contains(&it.origin())
                })
                .and_then(|it| s.resolve_product(it))
                .unwrap_or(p)
        } else {
            p
        };
        let style_key = p.item.clone();
        let item = &p.item;
        let selected = !replace && s.selected.as_ref() == Some(item) && s.moving.is_none();
        let pick = item.clone();
        let vanilla = item.source == "Vanilla";
        let icon = if vanilla {
            IconName::Cube
        } else {
            IconName::Package
        };
        let price = p.price();
        let mut tip = format!(
            "{} · {} · {}U\n{}\n{}",
            item.name,
            item.kind,
            item.height,
            item.origin(),
            if vanilla && item.id == "mpo_plate_tray_1u6" {
                "Preinstalled on Campus · unavailable in the store"
            } else if price.is_empty() {
                "No catalog price"
            } else {
                &price
            }
        );
        for (k, v) in p
            .model
            .specs
            .iter()
            .filter(|(k, _)| matches!(*k, "Power" | "vCPU" | "Memory" | "Depth" | "Port count"))
            .take(4)
        {
            tip.push_str(&format!("  ·  {k} {v}"));
        }
        let finishes: Vec<_> = s
            .finishes(item)
            .into_iter()
            .filter(|it| s.filters(replace).source_filter.contains(&it.origin()))
            .collect();
        let count = finishes.len();
        let swatches: Vec<_> = finishes
            .into_iter()
            .filter_map(Item::swatch)
            .take(7)
            .collect();
        if count > 1 {
            tip.push_str(&format!(
                "\n{count} styles · Click the color dots to choose a style"
            ));
        }
        let card = div()
            .id(("rack-sku", i))
            .debug_selector(move || {
                if replace {
                    format!("batch-choice-{i}")
                } else {
                    format!("catalog-card-{i}")
                }
            })
            .w_full()
            .h(px(row - 8.))
            .rounded(px(5.))
            .overflow_hidden()
            .flex()
            .flex_col()
            .bg(ui.rgb(if selected { ACCENT_BG } else { SURFACE }))
            .cursor_pointer()
            .hover(move |style| style.bg(ui.rgb(if selected { ACCENT_BG } else { HOVER })))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .h(px(23.))
                    .flex_none()
                    .child(
                        ui.label(
                            item.catalog_name(),
                            if selected { ACCENT_TEXT } else { TEXT },
                            12.5,
                        )
                        .font_weight(FontWeight::SEMIBOLD)
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                    )
                    .when(count > 1, |row| {
                        row.child(
                            div()
                                .id(("choose-finish", i))
                                .cursor_pointer()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(move |v, _, _, cx| {
                                    cx.stop_propagation();
                                    v.planner.filters_mut(replace).style = Some(style_key.clone());
                                    cx.notify();
                                }))
                                .py_0p5()
                                .flex()
                                .gap_1()
                                .items_center()
                                .px_1()
                                .debug_selector(move || format!("style-dots-{i}"))
                                .children(swatches.into_iter().map(|color| {
                                    div()
                                        .size(px(9.))
                                        .rounded_full()
                                        .bg(rgb(color))
                                        .border_1()
                                        .border_color(rgba(0xffffff44))
                                }))
                                .child(ui.label(count.to_string(), TEXT, FONT_SMALL)),
                        )
                    }),
            )
            .child(
                div()
                    .mx_3()
                    .h(px(row - 54.))
                    .flex_none()
                    .debug_selector(move || format!("catalog-front-{i}"))
                    .child(s.card_image(item, ui).size_full()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .h(px(23.))
                    .flex_none()
                    .child(
                        svg()
                            .path(icon.path())
                            .size(px(13.))
                            .text_color(ui.rgb(if vanilla { MUTED } else { ACCENT_TEXT })),
                    )
                    .child(ui.label(
                        if vanilla { "Vanilla" } else { "Modded" },
                        if vanilla { MUTED } else { ACCENT_TEXT },
                        11.5,
                    ))
                    .child(div().flex_1())
                    .when(s.backs.contains_key(item), |row| {
                        let key = item.clone();
                        row.child(
                            div()
                                .id(("flip-product", i))
                                .debug_selector(move || format!("flip-product-{i}"))
                                .flex_none()
                                .px_2()
                                .h(px(20.))
                                .line_height(px(20.))
                                .text_size(px(12.))
                                .rounded(px(4.))
                                .bg(ui.rgb(BG))
                                .text_color(ui.rgb(ACCENT_TEXT))
                                .hover(move |style| style.bg(ui.rgb(HOVER)))
                                .cursor_pointer()
                                .child(if s.flipped.contains(item) {
                                    "Flip back"
                                } else {
                                    "Other side"
                                })
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(move |v, _, _, cx| {
                                    cx.stop_propagation();
                                    if !v.planner.flipped.remove(&key) {
                                        v.planner.flipped.insert(key.clone());
                                    }
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .when(!replace, |card| {
                card.on_drag(Drag::new(s, item, None), Drag::begin)
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                if replace {
                    this.focus.focus(window);
                    let starts = this.planner.batch.picked.clone();
                    this.edit_component(cx, |b| b.edit().replace(&starts, &pick));
                } else {
                    this.planner.reset_pick();
                    if !selected {
                        this.planner.selected = Some(pick.clone());
                    }
                    cx.notify();
                }
            }));
        noryx_ui::tooltip::text(
            SharedString::from(format!("rack-tip-{i}-{}", p.item.id)),
            tip,
            card,
        )
    }
    fn select_catalog_kind(&mut self, kind: CatalogKind, replace: bool, cx: &mut Context<Self>) {
        if !replace && self.planner.template_catalog {
            self.planner.reset_pick();
            self.planner.template_catalog = false;
        }
        self.planner.filters_mut(replace).category = kind;
        self.reset_catalog_scroll(cx);
    }
    fn kind_filters(&self, required: Option<u8>, items: &[&Product], cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let replace = required.is_some();
        let mut kinds = div().flex().flex_wrap().gap_1();
        for (i, key) in std::iter::once(None)
            .chain(
                s.list
                    .iter()
                    .filter(|p| required.is_none_or(|h| h == p.item.height))
                    .map(|p| p.model.category)
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .map(Some),
            )
            .enumerate()
        {
            let kind = key.map_or(CatalogKind::All, CatalogKind::Type);
            let count = items
                .iter()
                .filter(|p| key.is_none_or(|k| k == p.model.category))
                .count();
            kinds = kinds.child(
                ui.catalog_filter(
                    ("rack-kind", i),
                    key.unwrap_or("All types"),
                    count,
                    (replace || !s.template_catalog) && s.filters(replace).category == kind,
                )
                .debug_selector(move || {
                    if i == 0 {
                        "hardware".into()
                    } else {
                        format!("kind-{i}")
                    }
                })
                .on_click(cx.listener(move |v, _, _, cx| v.select_catalog_kind(kind, replace, cx))),
            );
        }
        let count = items
            .iter()
            .filter(|p| s.has_colors(&p.item, replace))
            .count();
        kinds = kinds.child(
            ui.catalog_filter(
                "multi-color",
                "Multi Color",
                count,
                (replace || !s.template_catalog)
                    && s.filters(replace).category == CatalogKind::MultiColor,
            )
            .debug_selector(|| "multi-color".into())
            .on_click(cx.listener(move |v, _, _, cx| {
                v.select_catalog_kind(CatalogKind::MultiColor, replace, cx)
            })),
        );
        if !replace {
            let (id, label, n) = if s.template_edit.is_some() {
                (
                    "template-contents",
                    "Contents",
                    s.book.current().devices.len(),
                )
            } else {
                ("templates", "Templates", s.matching_templates().count())
            };
            kinds = kinds.child(
                ui.catalog_filter(id, label, n, s.template_catalog)
                    .debug_selector(move || id.into())
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.planner.reset_pick();
                        v.planner.filters.category = CatalogKind::All;
                        v.planner.template_catalog = true;
                        v.planner.scroll[2].scroll_to_start();
                        cx.notify();
                    })),
            );
        }
        kinds.flex_none()
    }
}
impl Planner {
    fn card_image(&self, item: &Item, ui: Ui) -> Div {
        let frame = if self.flipped.contains(item) {
            self.backs.get(item)
        } else {
            self.face(item).and_then(Option::as_ref)
        };
        if let Some(frame) = frame {
            return div().child(
                img(frame.clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            );
        }
        self.front_image(item, true, ui)
    }
    pub(in crate::presentation::planner) fn front_image(
        &self,
        item: &Item,
        available: bool,
        ui: Ui,
    ) -> Div {
        let base = div()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .overflow_hidden();
        if let Some(Some(frame)) = self.face(item) {
            return base.child(
                img(frame.clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            );
        }
        let info = if !available {
            "Missing source"
        } else if self.face(item).is_some() {
            "No model"
        } else {
            "Loading"
        };
        base.child(
            ui.label(format!("{info} · {}", item.name), TEXT, FONT_SMALL)
                .text_color(rgb(0xc3c8d3))
                .truncate(),
        )
    }
}
impl Product {
    pub(in crate::presentation::planner) fn price(&self) -> String {
        self.model
            .price_units
            .map(|price| {
                format!(
                    "${}",
                    crate::editor::display_amount(price).trim_end_matches(".00")
                )
            })
            .unwrap_or_default()
    }
}
