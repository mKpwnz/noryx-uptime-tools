//! Independent, read-only browser. Never imports, installs or enables a pack.
use super::*;
use crate::explorer::{
    Catalog, Model, Package,
    studio::{Camera, Mesh},
};
use noryx_ui::sidebar::{Sidebar, SidebarGroup, SidebarItem};
use std::sync::Arc;
mod view;

pub(super) struct Explorer {
    pub(super) catalog: Catalog,
    roots: Option<Vec<PathBuf>>,
    loading: bool,
    pack: usize,
    model: usize,
    pub(super) search: Entity<input::TextInput>,
    query: String,
    pub(super) hardware_search: Entity<input::TextInput>,
    hardware_query: String,
    viewport: (u32, u32),
    scale_factor: f32,
    pub(super) details: bool,
    devices: scrollbars::ScrollState,
    sidebar: scrollbars::ScrollState,
    body: scrollbars::ScrollState,
    pub(super) camera: Camera,
    drag: Option<(Point<Pixels>, MouseButton)>,
    mesh: Option<Arc<Mesh>>,
    pub(super) image: Option<Arc<RenderImage>>,
    message: Option<String>,
    pub(super) rendering: bool,
    revision: u64,
}
impl Explorer {
    pub(super) fn new(cx: &mut Context<Manager>) -> Self {
        let search = cx.new(|cx| {
            input::TextInput::new(cx, "").with_placeholder("Search mods, models or ports…")
        });
        cx.observe(&search, |this, search, cx| {
            let query = search
                .read(cx)
                .value()
                .trim()
                .chars()
                .take(128)
                .collect::<String>()
                .to_lowercase();
            if query == this.explorer.query {
                return;
            }
            this.explorer.query = query;
            this.explorer.sidebar.scroll_to_start();
            cx.notify();
        })
        .detach();
        let hardware_search = cx
            .new(|cx| input::TextInput::new(cx, "").with_placeholder("Search hardware or ports…"));
        cx.observe(&hardware_search, |this, search, cx| {
            let s = &mut this.explorer;
            let query = search
                .read(cx)
                .value()
                .trim()
                .chars()
                .take(128)
                .collect::<String>()
                .to_lowercase();
            if s.hardware_query == query {
                return;
            }
            s.hardware_query = query;
            s.devices.scroll_to_start();
            if let Some(pack) = s.catalog.packages.get(s.pack) {
                let j = pack
                    .models
                    .iter()
                    .position(|m| m.matches(&s.hardware_query))
                    .unwrap_or(usize::MAX);
                if s.model != j {
                    let i = s.pack;
                    this.choose_model(i, j, cx);
                }
            }
            cx.notify();
        })
        .detach();
        Self {
            catalog: Default::default(),
            roots: None,
            loading: false,
            pack: usize::MAX,
            hardware_search,
            hardware_query: String::new(),
            viewport: (0, 0),
            scale_factor: 1.,
            details: false,
            model: 0,
            search,
            query: String::new(),
            devices: scrollbars::ScrollState::new(),
            sidebar: scrollbars::ScrollState::new(),
            body: scrollbars::ScrollState::new(),
            camera: Default::default(),
            drag: None,
            mesh: None,
            image: None,
            message: None,
            rendering: false,
            revision: 0,
        }
    }
    fn results(&self) -> Vec<(usize, Vec<usize>)> {
        self.catalog
            .packages
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let m = &p.pack.manifest;
                let name = format!(
                    "{} {} {} {}",
                    pretty_id(&m.id),
                    m.id,
                    m.version,
                    m.content.join(" ")
                )
                .to_lowercase();
                let terms = self
                    .query
                    .split_whitespace()
                    .filter(|s| !name.contains(s))
                    .collect::<Vec<_>>()
                    .join(" ");
                let rows = p
                    .models
                    .iter()
                    .enumerate()
                    .filter_map(|(j, model)| model.matches(&terms).then_some(j))
                    .collect::<Vec<_>>();
                (terms.is_empty() || !rows.is_empty()).then_some((i, rows))
            })
            .collect()
    }
    pub(super) fn selected(&self) -> Option<&Model> {
        self.catalog.packages.get(self.pack)?.models.get(self.model)
    }
    fn clear_frame(&mut self, cx: &mut Context<Manager>) {
        if let Some(old) = self.image.take() {
            cx.drop_image(old, None);
        }
    }
}
impl Manager {
    pub(super) fn scan_explorer(&mut self, force: bool, cx: &mut Context<Self>) {
        let roots = self.discovery.mods.clone();
        let state = &mut self.explorer;
        if state.loading || (!force && state.roots.as_ref() == Some(&roots)) {
            return;
        }
        state.loading = true;
        state.roots = Some(roots.clone());
        let task = cx.background_spawn(async move { Catalog::scan(&roots) });
        cx.spawn(async move |this, cx| {
            let catalog = task.await;
            let _ = this.update(cx, |this, cx| {
                let s = &mut this.explorer;
                s.loading = false;
                if s.roots.as_ref() != Some(&this.discovery.mods) {
                    this.scan_explorer(true, cx);
                    return;
                }
                s.catalog = catalog;
                s.sidebar.scroll_to_start();
                this.choose_model(usize::MAX, 0, cx);
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn choose_model(&mut self, i: usize, j: usize, cx: &mut Context<Self>) {
        let s = &mut self.explorer;
        if s.pack != i {
            s.hardware_query.clear();
            s.hardware_search
                .update(cx, |field, cx| field.set_value("", cx));
            s.devices.scroll_to_start();
        }
        s.details = false;
        s.pack = i;
        s.model = j;
        s.drag = None;
        s.camera = Camera::default();
        s.body.scroll_to_start();
        s.clear_frame(cx);
        s.mesh = None;
        s.message = None;
        s.revision += 1;
        self.render_model(cx);
    }
    // One active worker per window. While dragging, only queue the latest camera.
    pub(super) fn render_model(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let s = &mut self.explorer;
        let viewport = s.viewport;
        if s.rendering || viewport.0 == 0 || viewport.1 == 0 {
            return;
        }
        let Some(path) = s.selected().and_then(|m| m.path.clone()) else {
            return;
        };
        let revision = s.revision;
        let camera = s.camera;
        let quick = s.drag.is_some();
        let mesh = s.mesh.clone();
        s.rendering = true;
        let task = cx.background_spawn(async move {
            let mesh = match mesh {
                Some(mesh) => mesh,
                None => Arc::new(Mesh::load(&path)?),
            };
            let mut pixels = mesh.render(camera, quick, viewport)?;
            for p in pixels.pixels_mut() {
                p.0.swap(0, 2);
            }
            Ok::<_, anyhow::Error>((
                mesh,
                Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])),
            ))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                let s = &mut this.explorer;
                s.rendering = false;
                if revision != s.revision {
                    this.render_model(cx);
                    return;
                }
                match result {
                    Ok((mesh, image)) => {
                        s.mesh = Some(mesh);
                        s.message = None;
                        s.clear_frame(cx);
                        s.image = Some(image);
                    }
                    Err(e) => {
                        s.message = Some(format!("Preview unavailable · {e}"));
                        cx.notify();
                        return;
                    }
                }
                if viewport != s.viewport || camera != s.camera || quick != s.drag.is_some() {
                    this.render_model(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn explorer_sidebar(&self, cx: &Context<Self>) -> Div {
        let s = &self.explorer;
        let ui = self.ui;
        if let Some(pack) = s.catalog.packages.get(s.pack) {
            let i = s.pack;
            let mut rows = SidebarGroup::new("mod-devices", "Hardware");
            let mut count = 0;
            for (j, m) in pack
                .models
                .iter()
                .enumerate()
                .filter(|(_, m)| m.matches(&s.hardware_query))
            {
                count += 1;
                rows = rows.item(
                    SidebarItem::new(("explore-model", j), m.name.clone())
                        .selected(j == s.model)
                        .on_click(cx.listener(move |this, _, _, cx| this.choose_model(i, j, cx))),
                );
            }
            let mut toolbar = div().flex().flex_col().gap_2().child(
                ui.button("explorer-back", "‹  Back to mods", false, true)
                    .w_full()
                    .on_click(cx.listener(|this, _, _, cx| this.choose_model(usize::MAX, 0, cx))),
            );
            if !pack.models.is_empty() {
                toolbar = toolbar.child(ui.island().p_2().child(s.hardware_search.clone()));
            }
            let header = ui
                .island()
                .p_3()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    ui.label(pretty_id(&pack.pack.manifest.id), TEXT, FONT_BODY)
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(ui.meta(format!(
                    "v{}  ·  {count} models",
                    pack.pack.manifest.version
                )));
            let sidebar = Sidebar::new("explorer-devices", &s.devices)
                .area(scrollbars::Area::Maps)
                .header(header)
                .toolbar(toolbar)
                .group(rows);
            return div()
                .w(px(layout::SIDEBAR_WIDTH))
                .h_full()
                .min_h_0()
                .flex_none()
                .child(sidebar);
        }
        let results = s.results();
        let refresh = ui
            .refresh_button("refresh-explorer", !s.loading)
            .on_click(cx.listener(|this, _, _, cx| this.scan_explorer(true, cx)));
        let sidebar = Sidebar::new("explorer-sidebar", &s.sidebar)
            .area(scrollbars::Area::Components)
            .header(ui.section_title("Installed mods", results.len(), Some(refresh)))
            .toolbar(ui.island().p_2().child(s.search.clone()));
        let mut mods = SidebarGroup::new("mod-packages", "Packages");
        for (i, rows) in results {
            let p = &s.catalog.packages[i];
            let j = rows.first().copied().unwrap_or_default();
            let mut item = SidebarItem::new(("explore-pack", i), pretty_id(&p.pack.manifest.id))
                .icon_path("mods.svg")
                .on_click(cx.listener(move |this, _, _, cx| this.choose_model(i, j, cx)));
            if !p.warnings.is_empty() {
                item = item.badge(
                    ui.badge("!", false)
                        .variant(noryx_ui::BadgeVariant::Warning),
                );
            }
            if !rows.is_empty() {
                item = item.badge(ui.badge(rows.len().to_string(), false));
            }
            mods = mods.item(item);
        }
        let list = div().min_h_0().flex_1().child(sidebar.group(mods));
        let mut url = http::Url::parse("https://steamcommunity.com/workshop/browse/?appid=4813880")
            .expect("fixed Steam URL");
        if !s.query.is_empty() {
            url.query_pairs_mut().append_pair("searchtext", &s.query);
        }
        div()
            .flex_none()
            .flex()
            .flex_col()
            .h_full()
            .min_h_0()
            .w(px(layout::SIDEBAR_WIDTH))
            .gap_2()
            .child(list)
            .child(
                ui.button("browse-workshop", "Browse Steam Workshop", false, true)
                    .w_full()
                    .on_click(cx.listener(move |_, _, _, cx| cx.open_url(url.as_str()))),
            )
    }
    pub(super) fn explorer_page(&self, cx: &Context<Self>) -> Div {
        let s = &self.explorer;
        if let Some(model) = s.selected().filter(|_| !s.details) {
            let mut main = div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .h_full()
                .flex()
                .flex_col()
                .gap_2()
                .child(self.product_view(model, cx));
            if !model.specs.is_empty() {
                main = main.child(self.spec_summary(model));
            }
            return div()
                .flex()
                .size_full()
                .gap_2()
                .child(self.explorer_sidebar(cx))
                .child(main);
        }
        let mut body = div()
            .id("explorer-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        if s.loading {
            body = body.child(
                self.ui
                    .island()
                    .p_3()
                    .mb_2()
                    .child(self.ui.meta("Reading local packages…")),
            );
        }
        if let Some(p) = s.catalog.packages.get(s.pack) {
            if let Some(model) = s.selected() {
                body = body
                    .child(
                        self.ui
                            .island()
                            .p_3()
                            .mb_2()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                self.ui
                                    .button("return-studio", "‹  Back to viewer", false, true)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.explorer.details = false;
                                        cx.notify();
                                    })),
                            )
                            .child(self.ui.label(model.name.clone(), TEXT, FONT_SECTION)),
                    )
                    .when(!model.description.is_empty(), |body| {
                        body.child(
                            self.ui
                                .island()
                                .p_3()
                                .mb_2()
                                .child(self.ui.meta(model.description.clone())),
                        )
                    })
                    .child(self.specifications(model).mb_2());
            } else if !p.models.is_empty() {
                body = body.child(
                    self.ui.island().p_4().mb_2().child(
                        self.ui
                            .meta("No matching hardware. Try another model or port speed."),
                    ),
                );
            }
            body = body.child(self.package_info(p, cx));
        } else if !s.loading {
            let message = if !s.results().is_empty() {
                "Choose a mod to inspect its hardware, dependencies and installation details."
            } else if s.query.is_empty() {
                "No installed mods found. Check your mod locations in Settings."
            } else {
                "No results. Try a package name, model or port speed."
            };
            body = body.child(self.ui.island().p_5().child(self.ui.meta(message)));
        }
        for issue in s.catalog.warnings.iter().take(12) {
            body = body.child(
                self.ui
                    .island()
                    .p_3()
                    .mt_2()
                    .child(self.ui.meta(issue.clone())),
            );
        }
        div()
            .flex()
            .size_full()
            .gap_2()
            .child(self.explorer_sidebar(cx))
            .child(s.body.view(self.ui.0, scrollbars::Area::Dashboard, body))
    }
}
