use super::*;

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
    (((width + 8.) / 336.).floor() as usize).clamp(1, cap)
}

impl Manager {
    pub(super) fn rack_catalog(&self, viewport: f32, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let results = s.results();
        let total = results.len();
        let mut sources = std::collections::BTreeMap::new();
        for p in &s.list {
            sources.entry(p.item.origin()).or_insert(&p.item);
        }
        let caption = match &s.source_filter {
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
            .child(div().min_w_0().flex_1().h(px(32.)).child(s.search.clone()))
            .child(
                ui.select_trigger("rack-source-filter", caption, s.sources_open)
                    .debug_selector(|| "rack-source-filter".into())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.planner.sources_open = open_sources;
                        this.planner.scroll[3].scroll_to_start();
                        cx.notify();
                    })),
            );
        let (offset, height, width) = s.scroll[2].vertical_viewport();
        let columns = catalog_columns(viewport, width);
        let card_width = (width + 8.) / columns as f32 - 8.;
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
            let closed = s.collapsed.contains(&units);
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
                        .child(ui.label(if closed { "›" } else { "⌄" }, ACCENT_TEXT, FONT_BODY))
                        .child(
                            ui.label(format!("{units}U"), TEXT, FONT_BODY)
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(ui.meta(format!("{} devices", group.len())))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let s = &mut this.planner;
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
            let row = (card_width * 0.096 * f32::from(units)).ceil().max(48.) + 26.;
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
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        ui.label("Hardware catalog", TEXT, FONT_TITLE)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(ui.badge(total.to_string(), false))
                    .child(div().flex_1())
                    .when(self.planner.owner.is_none(), |v| {
                        v.child(self.refresh_mod_button("refresh-planner", cx))
                    }),
            )
            .child(filters)
            .child(self.kind_filters(cx))
            .child(s.scroll[2].view(ui.0, scrollbars::Area::RecordProperties, rows))
            .when(s.sources_open, |v| v.child(self.source_picker(sources, cx)))
    }
    fn source_picker(
        &self,
        sources: std::collections::BTreeMap<String, &Item>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let s = &self.planner;
        let ui = self.ui;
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
                ui.button_variant(
                    ("scope", i),
                    key,
                    ButtonVariant::Secondary,
                    ControlSize::XSmall,
                    true,
                )
                .debug_selector(move || format!("rack-scope-{i}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.planner.source_filter = filter.clone();
                    this.reset_catalog_scroll(cx);
                })),
            );
        }
        let mut list = div().id("source-options").overflow_y_scroll();
        let mut choices: Vec<_> = sources.into_iter().collect();
        choices.sort_by_cached_key(|(_, item)| (item.source != "Vanilla", pretty_id(&item.source)));
        for (i, (key, item)) in choices.iter().enumerate() {
            let label = pretty_id(&item.source);
            let duplicate = choices.iter().any(|(other, other_item)| {
                other != key
                    && item.source == other_item.source
                    && item.version == other_item.version
            });
            let chosen = s.source_filter.contains(key);
            let name = key.clone();
            let option = ui
                .select_option(("source", i), "", chosen, false)
                .h(px(32.))
                .debug_selector(move || format!("source-choice-{i}"))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .debug_selector(move || format!("rack-mod-label-{i}"))
                        .child(label),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let planner = &mut this.planner;
                    if matches!(planner.source_filter, SourceFilter::All) {
                        planner.source_filter = SourceFilter::Only(
                            planner.list.iter().map(|p| p.item.origin()).collect(),
                        );
                    }
                    if let SourceFilter::Only(keys) = &mut planner.source_filter {
                        if !chosen {
                            keys.insert(name.clone());
                        } else {
                            keys.remove(&name);
                        }
                    }
                    this.reset_catalog_scroll(cx);
                }))
                .when(duplicate, |v| {
                    v.child(
                        ui.meta(
                            item.workshop
                                .map_or_else(|| "Local".to_owned(), |id| format!("#{id}")),
                        ),
                    )
                })
                .when(!item.version.is_empty(), |v| {
                    v.child(
                        div()
                            .flex_none()
                            .debug_selector(move || format!("rack-version-{i}"))
                            .child(ui.badge(
                                format!("v{}", item.version.trim_start_matches('v')),
                                false,
                            )),
                    )
                });
            list = list.child(noryx_ui::tooltip::text(
                SharedString::from(format!("rack-source-tip-{i}")),
                key.clone(),
                option,
            ));
        }
        div()
            .id("rack-source-menu")
            .absolute()
            .top(px(94.))
            .right_3()
            .w(px(394.))
            .max_w(relative(0.94))
            .bg(ui.rgb(SURFACE))
            .shadow_lg()
            .rounded(px(8.))
            .occlude()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(quick)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .h(px((choices.len().clamp(1, 6) * 32) as f32))
                    .child(s.scroll[3].view(ui.0, scrollbars::Area::Components, list)),
            )
            .child(
                ui.button("sources-done", "Done", true, true)
                    .w_full()
                    .debug_selector(|| "sources-done".into())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.planner.sources_open = false;
                        cx.notify();
                    })),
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
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        use noryx_ui::icons::IconName;
        let ui = self.ui;
        let s = &self.planner;
        let item = &p.item;
        let selected = s.selected.as_ref() == Some(item) && s.moving.is_none();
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
        let card = div()
            .id(("rack-sku", i))
            .debug_selector(move || format!("catalog-card-{i}"))
            .w_full()
            .h(px(row - 8.))
            .rounded(px(7.))
            .relative()
            .p(px(3.))
            .border_1()
            .border_color(ui.rgb(if selected { ACCENT } else { SURFACE }))
            .bg(ui.rgb(if selected { ACCENT_BG } else { SURFACE }))
            .cursor_pointer()
            .hover(move |style| {
                style
                    .bg(ui.rgb(if selected { ACCENT_BG } else { HOVER }))
                    .border_color(ui.rgb(ACCENT))
            })
            .child(
                s.front_image(item, true, ui)
                    .size_full()
                    .debug_selector(move || format!("catalog-front-{i}")),
            )
            .child(
                div()
                    .absolute()
                    .left(px(7.))
                    .bottom(px(6.))
                    .right(px(7.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .bg(rgba(0x080a10dc))
                            .rounded(px(4.))
                            .px_2()
                            .h(px(20.))
                            .line_height(px(20.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xfafafa))
                            .child(item.name.clone()),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(20.))
                            .rounded(px(4.))
                            .bg(rgba(0x080a10dc))
                            .child(
                                svg()
                                    .path(icon.path())
                                    .size(px(14.))
                                    .text_color(rgb(if vanilla { 0xc3c8d3 } else { 0x49b8ff })),
                            ),
                    ),
            )
            .on_drag(Drag::new(s, item, None), Drag::begin)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.planner.reset_pick();
                if !selected {
                    this.planner.selected = Some(pick.clone());
                }
                cx.notify();
            }));
        noryx_ui::tooltip::text(
            SharedString::from(format!("rack-tip-{i}-{}", p.item.id)),
            tip,
            card,
        )
    }
    fn kind_filters(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let mut kinds = div().flex().flex_wrap().gap_1();
        for (i, key) in std::iter::once(None)
            .chain(
                s.list
                    .iter()
                    .map(|p| p.model.category)
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .map(Some),
            )
            .enumerate()
        {
            kinds = kinds.child(
                ui.button_variant(
                    ("rack-kind", i),
                    key.unwrap_or("All types"),
                    if s.category == key {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    },
                    ControlSize::XSmall,
                    true,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.planner.category = key;
                    this.reset_catalog_scroll(cx);
                })),
            );
        }
        kinds.flex_none()
    }
}
impl Planner {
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
            .overflow_hidden()
            .bg(rgb(0x121214));
        if let Some(Some(frame)) = self.fronts.get(item) {
            return base.child(
                img(frame.clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            );
        }
        let info = if !available {
            "Missing source"
        } else if self.fronts.contains_key(item) {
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
