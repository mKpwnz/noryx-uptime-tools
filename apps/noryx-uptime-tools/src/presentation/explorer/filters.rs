//! Scope the tree by catalog index. Discard old selections on every catalog replacement.
use super::*;
use noryx_ui::catalog::controls::{
    IndexPath,
    select::{SelectEvent, SelectState},
};

pub(in crate::presentation) fn memory_label(raw: &str) -> String {
    if let Some(mib) = raw.strip_suffix(" MiB").and_then(|n| n.parse::<u64>().ok())
        && mib >= 1024
    {
        return format!("{} GiB", mib as f64 / 1024.);
    }
    raw.to_owned()
}
fn port_fact(port: &str) -> (&str, String) {
    if let Some((speed, media)) = port.split_once("G ") {
        (media, format!("{speed} Gb/s"))
    } else {
        ("Ports", port.to_owned())
    }
}
pub(super) fn source_name(p: &Package) -> String {
    if p.vanilla {
        return "Vanilla".into();
    }
    let manifest = &p.pack.manifest;
    format!(
        "{} · v{} · {}",
        pretty_id(&manifest.id),
        manifest.version,
        if p.workshop.is_some() {
            "Workshop"
        } else {
            "Local"
        }
    )
}
impl Manager {
    pub(in crate::presentation) fn sync_catalog_source(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let s = &self.explorer;
        if self.page != Page::Explorer || s.source_picker.is_some() || s.loading {
            return;
        }
        let mut choices = vec![SharedString::from("All sources")];
        let mut seen = BTreeSet::new();
        for (i, p) in s.catalog.packages.iter().enumerate() {
            let name = source_name(p);
            choices.push(if seen.insert(name.clone()) {
                name.into()
            } else {
                format!("{name} · #{}", i + 1).into()
            });
        }
        let menu = choices.clone();
        let selected = s.source_filter.map_or(0, |i| i + 1);
        let picker =
            cx.new(|cx| SelectState::new(menu, Some(IndexPath::new(selected)), window, cx));
        cx.subscribe_in(
            &picker,
            window,
            move |mgr, state, event: &SelectEvent<Vec<SharedString>>, _, cx| {
                if mgr.explorer.source_picker.as_ref() != Some(state) {
                    return;
                }
                if let SelectEvent::Confirm(Some(choice)) = event
                    && let Some(i) = choices.iter().position(|v| v == choice)
                {
                    mgr.filter_source(i.checked_sub(1), cx);
                }
            },
        )
        .detach();
        self.explorer.source_picker = Some(picker);
    }
    fn filter_source(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let s = &mut self.explorer;
        s.source_filter = index;
        s.search_collapsed.clear();
        s.search_hidden.clear();
        s.sidebar.scroll_to_start();
        if let Some(i) = index {
            s.expanded.insert(i);
            if i != s.pack {
                self.choose_model(i, usize::MAX, cx);
            }
            self.load_next_source(cx);
        }
        cx.notify();
    }
    pub(super) fn toggle_sources(&mut self, cx: &mut Context<Self>) {
        let s = &mut self.explorer;
        let sources = s.results();
        if s.query.is_empty() {
            let all = sources.iter().all(|(i, _)| s.expanded.contains(i));
            for (i, _) in sources {
                if all {
                    s.expanded.remove(&i);
                } else {
                    s.expanded.insert(i);
                }
            }
        } else if s.search_collapsed.is_empty() {
            s.search_collapsed
                .extend(sources.into_iter().map(|(i, _)| i));
        } else {
            s.search_collapsed.clear();
        }
        self.load_next_source(cx);
        cx.notify();
    }
}

impl Manager {
    pub(super) fn model_properties(&self, m: &Model, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.explorer;
        let tab = s.property_tab;
        let width = self.inspector_width();
        let mut tabs = ui.segment_track().w_full();
        for (i, title) in ["Specifications", "Ports", "Details"]
            .into_iter()
            .enumerate()
        {
            tabs = tabs.child(
                ui.segment(("property-tab", i), title, i == tab, true)
                    .flex_grow()
                    .px_1()
                    .debug_selector(move || format!("property-tab-{i}"))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.explorer.property_tab = i;
                        cx.notify();
                    })),
            );
        }
        let mut rows = div()
            .id(("model-facts", tab))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        let fact = |key: &str, value: String| {
            div()
                .flex()
                .min_h(px(32.))
                .items_center()
                .gap_2()
                .py_1()
                .child(
                    ui.label(key.to_owned(), MUTED, 13.)
                        .w(relative(0.43))
                        .line_height(px(18.)),
                )
                .child(
                    ui.label(value, TEXT, 13.)
                        .line_height(px(18.))
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight::MEDIUM),
                )
        };
        let package = &s.catalog.packages[s.pack];
        match tab {
            0 => {
                let source = if package.vanilla {
                    "Vanilla".to_owned()
                } else {
                    format!(
                        "{} (v{})",
                        pretty_id(&package.pack.manifest.id),
                        package.pack.manifest.version
                    )
                };
                for key in [
                    "Height",
                    "Source",
                    "Price",
                    "Depth",
                    "Architecture",
                    "vCPU",
                    "Memory",
                    "Storage",
                    "Power",
                ] {
                    let raw = m
                        .specs
                        .iter()
                        .find(|(k, _)| *k == key)
                        .map(|(_, v)| v.as_str());
                    let value = match key {
                        "Source" => Some(source.clone()),
                        "Price" if m.price_units.is_some() => m.price_units.map(|v| {
                            if v % crate::editor::UNITS == 0 {
                                money(Some((v / crate::editor::UNITS) as f64))
                            } else {
                                format!("${}", crate::editor::display_amount(v))
                            }
                        }),
                        "Memory" => raw.map(memory_label),
                        _ => raw.map(str::to_owned),
                    };
                    if let Some(value) = value {
                        rows = rows.child(fact(key, value));
                    }
                }
                if !m.description.is_empty() {
                    rows = rows.child(
                        ui.label(m.description.clone(), MUTED, 13.)
                            .line_height(px(19.))
                            .mt_3(),
                    );
                }
            }
            1 => {
                if let Some((_, ports)) = m.specs.iter().find(|(k, _)| *k == "Ports") {
                    for port in ports.split('·').map(str::trim).filter(|v| !v.is_empty()) {
                        let (key, value) = port_fact(port);
                        rows = rows.child(fact(key, value));
                    }
                } else {
                    rows = rows.child(ui.meta("No port groups reported for this model."));
                }
            }
            _ => {
                let manifest = &package.pack.manifest;
                let copies = s
                    .catalog
                    .packages
                    .iter()
                    .filter(|p| p.pack.manifest.id == manifest.id)
                    .count();
                rows = rows
                    .child(fact("Model ID", m.id.clone()))
                    .child(fact("Type", m.category.to_string()))
                    .child(fact("Version", manifest.version.clone()))
                    .child(fact(
                        "Dependencies",
                        if manifest.dependencies.is_empty() {
                            "None".into()
                        } else {
                            manifest.dependencies.len().to_string()
                        },
                    ))
                    .child(fact(
                        "Conflicts",
                        if copies > 1 {
                            format!("{copies} copies")
                        } else {
                            "None".into()
                        },
                    ))
                    .child(fact(
                        "In snapshot",
                        self.loaded.as_ref().map_or_else(
                            || "Not selected".to_owned(),
                            |save| {
                                if package.vanilla {
                                    "Base game".into()
                                } else {
                                    save.active
                                        .iter()
                                        .find(|p| p.id == manifest.id)
                                        .map_or_else(
                                            || "Not registered".to_owned(),
                                            |p| format!("v{}", p.version),
                                        )
                                }
                            },
                        ),
                    ));
                for (key, value) in &m.specs {
                    if !matches!(
                        *key,
                        "Height"
                            | "Source"
                            | "Price"
                            | "Depth"
                            | "Architecture"
                            | "vCPU"
                            | "Memory"
                            | "Storage"
                            | "Power"
                            | "Ports"
                    ) {
                        rows = rows.child(fact(key, value.clone()));
                    }
                }
                rows = rows.child(self.package_info(package, cx).p_0().mt_3());
            }
        }
        let count = s.mesh.as_ref().map_or(0, |mesh| mesh.marker_count());
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .mt_4()
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .child(
                            ui.label("Markers", TEXT, 14.)
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(ui.label(
                            if count == 0 {
                                "No saved positions".into()
                            } else {
                                format!("{count} saved indicator positions")
                            },
                            MUTED,
                            12.,
                        )),
                )
                .child(
                    ui.switch("viewer-markers", s.camera.markers, count > 0)
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.explorer.camera.markers = !v.explorer.camera.markers;
                            v.render_model(cx);
                        })),
                ),
        );
        ui.island()
            .w(px(width))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .p_4()
            .gap_3()
            .debug_selector(|| "explorer-properties".into())
            .child(
                ui.label("Properties", TEXT, FONT_TITLE)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .when_some(
                self.explorer_face().or_else(|| s.thumbnail.clone()),
                |panel, frame| panel.child(Self::property_thumbnail(frame, width - 32.)),
            )
            .child(tabs)
            .child(s.body.view(ui.0, scrollbars::Area::RecordProperties, rows))
    }
}
#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    use crate::presentation::{
        Page,
        editor_regression::{draw, fixture},
    };
    use gpui::{IntoElement, Modifiers, TestAppContext, point, px, size};

    #[test]
    fn inspector_units_keep_unrecognized_values_intact() {
        assert_eq!(super::memory_label("1048576 MiB"), "1024 GiB");
        assert_eq!(super::memory_label("256 MiB"), "256 MiB");
        assert_eq!(
            super::port_fact("4 × 100G QSFP"),
            ("QSFP", "4 × 100 Gb/s".into())
        );
        assert_eq!(super::port_fact("1 MPO").1, "1 MPO");
    }

    #[gpui::test]
    fn model_panels_keep_their_gutters_and_property_tabs(cx: &mut TestAppContext) {
        let (view, cx) = fixture(cx);
        view.update(cx, |v, cx| {
            v.page = Page::Explorer;
            let mut p = crate::explorer::products::source(std::path::Path::new("fixture"));
            let mut model = crate::explorer::Model::from_row(
                &serde_json::json!({"id":"fixture","rack_units":1}),
                "Server",
                None,
            )
            .unwrap();
            model.specs.push(("Test", "Synthetic".into()));
            // Hold the viewer in its pending state without accessing files or a GPU.
            v.explorer.rendering = true;
            model.path = Some("synthetic.glb".into());
            p.models.push(model);
            v.explorer.catalog.packages.push(p);
            v.explorer.loaded.insert(0);
            v.explorer.pack = 0;
            cx.notify();
        });
        for (width, height, expected) in [
            (1366., 768., 286.),
            (1920., 1080., 374.),
            (2560., 1440., 420.),
        ] {
            let bounds = size(px(width), px(height));
            cx.simulate_resize(bounds);
            cx.draw(point(px(0.), px(0.)), bounds, |_, _| {
                view.clone().into_any_element()
            });
            let title = cx.debug_bounds("model-title").unwrap();
            let viewport = cx.debug_bounds("model-viewport").unwrap();
            let props = cx.debug_bounds("explorer-properties").unwrap();
            assert_eq!(title.size.height, px(68.));
            assert_eq!(viewport.top() - title.bottom(), px(8.));
            assert_eq!(props.left() - viewport.right(), px(8.));
            assert_eq!(title.right(), props.right());
            assert_eq!(viewport.top(), props.top());
            assert_eq!(props.size.width, px(expected));
            assert_eq!(viewport.top(), px(140.));
            assert!(cx.debug_bounds("property-tab-2").unwrap().right() <= props.right());
        }
        let ports = cx.debug_bounds("property-tab-1").unwrap();
        cx.simulate_click(ports.center(), Modifiers::default());
        assert_eq!(view.read_with(cx, |v, _| v.explorer.property_tab), 1);
    }
    #[gpui::test]
    fn catalog_scope_counts_models_and_restores_all(cx: &mut TestAppContext) {
        let (view, cx) = fixture(cx);
        view.update(cx, |v, cx| {
            v.page = Page::Explorer;
            for i in 0..2 {
                let mut p = crate::explorer::products::source(std::path::Path::new("fixture"));
                p.models.push(
                    crate::explorer::Model::from_row(
                        &serde_json::json!({"id":"demo","rack_units":1}),
                        "Server",
                        None,
                    )
                    .unwrap(),
                );
                v.explorer.catalog.packages.push(p);
                v.explorer.loaded.insert(i);
            }
            cx.notify();
        });
        draw(&view, cx);
        assert!(cx.debug_bounds("explorer-source-select").is_some());
        let target = cx.debug_bounds("explorer-toggle").unwrap().center();
        cx.simulate_click(target, Modifiers::default());
        view.update(cx, |v, cx| {
            assert_eq!(v.explorer.expanded.len(), 2);
            v.filter_source(Some(1), cx);
            assert_eq!(v.explorer.results(), vec![(1, vec![0])]);
            v.filter_source(None, cx);
            assert_eq!(v.explorer.results().len(), 2);
        });
    }
}
