//! Independent, read-only browser. Never imports, installs or enables a pack.
use super::*;
use crate::explorer::{
    Catalog, Model, Package,
    studio::{Camera, Mesh},
};
use noryx_ui::sidebar::{Sidebar, SidebarItem};
use std::sync::Arc;
mod view;

pub(super) struct Explorer {
    pub(super) catalog: Catalog,
    roots: Option<Vec<PathBuf>>,
    game: Option<PathBuf>,
    references: Option<PathBuf>,
    loading: bool,
    pack: usize,
    model: usize,
    pub(super) search: Entity<input::TextInput>,
    query: String,
    sources_closed: bool,
    search_collapsed: BTreeSet<usize>,
    search_hidden: BTreeSet<(usize, &'static str)>,
    expanded: BTreeSet<usize>,
    branches: BTreeSet<(usize, &'static str)>,
    loaded: BTreeSet<usize>,
    reading: Option<usize>,
    epoch: u64,
    viewport: (u32, u32),
    scale_factor: f32,
    pub(super) details: bool,
    sidebar: scrollbars::ScrollState,
    body: scrollbars::ScrollState,
    pub(super) camera: Camera,
    drag: Option<(Point<Pixels>, MouseButton)>,
    mesh: Option<Arc<Mesh>>,
    original: bool,
    pub(super) image: Option<Arc<RenderImage>>,
    message: Option<String>,
    pub(super) rendering: bool,
    revision: u64,
}
impl Explorer {
    pub(super) fn rack_aspect(&self) -> f32 {
        if self.viewport.0 == 0 || self.viewport.1 == 0 {
            return 1.;
        }
        (self.viewport.0 as f32 / self.viewport.1 as f32).clamp(0.25, 4.)
    }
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
            this.explorer.search_collapsed.clear();
            this.explorer.sources_closed = false;
            this.explorer.search_hidden.clear();
            this.load_next_source(cx);
            this.explorer.sidebar.scroll_to_start();
            cx.notify();
        })
        .detach();
        Self {
            catalog: Default::default(),
            roots: None,
            game: None,
            references: None,
            loading: false,
            pack: usize::MAX,
            search_collapsed: Default::default(),
            sources_closed: false,
            search_hidden: Default::default(),
            expanded: Default::default(),
            branches: Default::default(),
            loaded: Default::default(),
            reading: None,
            epoch: 0,
            viewport: (0, 0),
            scale_factor: 1.,
            details: false,
            model: 0,
            search,
            query: String::new(),
            sidebar: scrollbars::ScrollState::new(),
            body: scrollbars::ScrollState::new(),
            camera: Default::default(),
            drag: None,
            mesh: None,
            original: false,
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
                if self.query.is_empty() {
                    let rows = if self.expanded.contains(&i) {
                        (0..p.models.len()).collect()
                    } else {
                        vec![]
                    };
                    return Some((i, rows));
                }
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
    pub(super) fn set_rack(&mut self, mesh: Arc<Mesh>) {
        self.revision += 1;
        self.message = None;
        self.mesh = Some(mesh);
    }
    pub(super) fn viewer_problem(&self) -> Option<&str> {
        self.message.as_deref()
    }
    fn clear_frame(&mut self, cx: &mut Context<Manager>) {
        if let Some(old) = self.image.take() {
            cx.drop_image(old, None);
        }
    }
}
impl Manager {
    pub(super) fn reset_explorer(&mut self, cx: &mut Context<Self>) {
        self.reset_racks(cx);
        let s = &mut self.explorer;
        s.epoch += 1;
        s.roots = None;
        s.reading = None;
        s.loading = false;
        s.catalog = Catalog::default();
        self.choose_model(usize::MAX, 0, cx);
    }
    pub(super) fn scan_explorer(&mut self, cx: &mut Context<Self>) {
        let index = self.ensure_index(cx);
        let roots = self.discovery.mods.clone();
        let game = self.discovery.game.clone();
        let state = &mut self.explorer;
        if state.loading || (state.game == game && state.roots.as_ref() == Some(&roots)) {
            return;
        }
        self.reset_racks(cx);
        let state = &mut self.explorer;
        state.loading = true;
        state.epoch += 1;
        state.reading = None;
        state.loaded.clear();
        state.expanded.clear();
        state.search_hidden.clear();
        state.search_collapsed.clear();
        state.branches.clear();
        state.roots = Some(roots.clone());
        state.game = game.clone();
        let epoch = state.epoch;
        let task = cx.background_spawn(async move {
            let mut catalog = index.read().catalog.clone();
            if let Some(game) = game {
                catalog
                    .packages
                    .insert(0, crate::explorer::products::source(&game));
            } else {
                catalog.warnings.insert(
                    0,
                    "Choose Uptime in Settings to include Vanilla products.".into(),
                );
            }
            catalog
        });
        cx.spawn(async move |this, cx| {
            let catalog = task.await;
            let _ = this.update(cx, |this, cx| {
                let s = &mut this.explorer;
                if s.epoch != epoch {
                    return;
                }
                s.loading = false;
                if s.game != this.discovery.game || s.roots.as_ref() != Some(&this.discovery.mods) {
                    this.scan_explorer(cx);
                    return;
                }
                s.catalog = catalog;
                s.sidebar.scroll_to_start();
                this.choose_model(usize::MAX, 0, cx);
                this.load_next_source(cx);
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn set_references(&mut self, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        let s = &mut self.explorer;
        s.references = folder;
        if let Some(i) = s.catalog.packages.iter().position(|p| p.vanilla) {
            s.epoch += 1;
            s.reading = None;
            s.loaded.remove(&i);
            s.expanded.insert(i);
            let path = s.catalog.packages[i].pack.path.clone();
            s.catalog.packages[i] = crate::explorer::products::source(&path);
            self.choose_model(i, usize::MAX, cx);
            self.load_next_source(cx);
        }
        cx.notify();
    }
    fn choose_references(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if cfg!(target_os = "linux") {
            self.open_folder_picker(false, window, cx);
            if let Some(picker) = &mut self.folder_picker {
                picker.references = true;
            }
            return;
        }
        let dialog = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose Vanilla reference models".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = dialog.await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.first() {
                        this.set_references(Some(path.clone()), cx);
                    }
                }
                Ok(Ok(None)) => {}
                _ => {
                    this.fail(anyhow::anyhow!("Could not open the model folder dialog"));
                    cx.notify();
                }
            });
        })
        .detach();
    }
    // Metadata first. A search may index remaining sources, one at a time.
    // Always prioritize expanded nodes, and never preload a GLB.
    pub(super) fn load_next_source(&mut self, cx: &mut Context<Self>) {
        let s = &mut self.explorer;
        if s.loading || s.reading.is_some() {
            return;
        }
        let next = s
            .expanded
            .iter()
            .copied()
            .find(|i| !s.loaded.contains(i))
            .or_else(|| {
                (self.page == Page::Rack || !s.query.is_empty())
                    .then(|| (0..s.catalog.packages.len()).find(|i| !s.loaded.contains(i)))
                    .flatten()
            });
        let Some(i) = next else {
            self.prepare_racks(cx);
            return;
        };
        let Some(p) = s.catalog.packages.get(i) else {
            return;
        };
        let epoch = s.epoch;
        let path = p.pack.path.clone();
        let vanilla = p.vanilla;
        let references = s.references.clone();
        let mut budget = 4096usize.saturating_sub(
            s.catalog
                .packages
                .iter()
                .filter(|p| !p.vanilla)
                .map(|p| p.models.len())
                .sum::<usize>(),
        );
        s.reading = Some(i);
        let task = cx.background_spawn(async move {
            if vanilla {
                crate::avatars::cache_directory()
                    .ok_or_else(|| anyhow::anyhow!("No local cache available"))
                    .and_then(|root| {
                        crate::explorer::products::read(&path, &root.with_file_name("catalog")).map(
                            |mut package| {
                                if let Some(folder) = references
                                    && let Err(e) =
                                        crate::explorer::references::attach(&mut package, &folder)
                                {
                                    package
                                        .warnings
                                        .push(format!("Cannot use reference folder · {e}"));
                                }
                                package
                            },
                        )
                    })
            } else {
                Package::read(path, &mut budget)
            }
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                let s = &mut this.explorer;
                if s.epoch != epoch || s.reading != Some(i) {
                    return;
                }
                s.reading = None;
                s.loaded.insert(i);
                if let Some(p) = s.catalog.packages.get_mut(i) {
                    match result {
                        Ok(mut loaded)
                            if loaded.vanilla
                                || (p.pack.manifest.id == loaded.pack.manifest.id
                                    && p.pack.manifest.version == loaded.pack.manifest.version) =>
                        {
                            loaded.warnings.append(&mut p.warnings);
                            *p = loaded;
                        }
                        Ok(_) => p
                            .warnings
                            .push("Source changed. Refresh the catalog.".into()),
                        Err(e) => p.warnings.push(format!("Catalog unavailable · {e}")),
                    }
                }
                this.load_next_source(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn choose_model(&mut self, i: usize, j: usize, cx: &mut Context<Self>) {
        let s = &mut self.explorer;
        s.details = false;
        s.pack = i;
        s.model = j;
        s.drag = None;
        s.camera = Camera::default();
        s.body.scroll_to_start();
        s.clear_frame(cx);
        s.mesh = None;
        s.original = false;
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
        let model = s.selected().filter(|m| m.has_viewer()).cloned();
        if model.is_none() && (self.page != Page::Rack || s.mesh.is_none()) {
            return;
        }
        let revision = s.revision;
        let camera = s.camera;
        let quick = s.drag.is_some();
        let mesh = s.mesh.clone();
        let game = s.game.clone();
        let mut original = s.original;
        s.rendering = true;
        let task = cx.background_spawn(async move {
            let mesh = match mesh {
                Some(mesh) => mesh,
                None => {
                    let Some(model) = model else {
                        anyhow::bail!("No model")
                    };
                    Arc::new(if let Some(path) = model.path {
                        Mesh::load(&path)?
                    } else if let Some(preview) = model.preview()
                        && let Some(game) = game
                        && let Ok(mesh) = Mesh::vanilla(&game, preview)
                    {
                        original = true;
                        mesh
                    } else if let Some(base) = model.chassis {
                        Mesh::schematic(&base)
                    } else {
                        anyhow::bail!("No preview")
                    })
                }
            };
            let mut pixels = mesh.render(camera, quick, viewport)?;
            for p in pixels.pixels_mut() {
                p.0.swap(0, 2);
            }
            Ok::<_, anyhow::Error>((
                mesh,
                Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])),
                original,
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
                    Ok((mesh, image, original)) => {
                        s.original = original;
                        s.mesh = Some(mesh);
                        s.message = None;
                        s.clear_frame(cx);
                        s.image = Some(image);
                    }
                    Err(e) => {
                        if let Some(p) = s.catalog.packages.get_mut(s.pack)
                            && p.vanilla
                            && let Some(model) = p.models.get_mut(s.model)
                            && model.disable_product_preview()
                        {
                            s.mesh = None;
                            s.clear_frame(cx);
                            s.message = None;
                            cx.notify();
                            return;
                        }
                        // A broken external reference must not hide the SDK preview.
                        if let Some(p) = s.catalog.packages.get_mut(s.pack)
                            && p.vanilla
                            && let Some(model) = p.models.get_mut(s.model)
                            && model.chassis.is_some()
                            && model.path.take().is_some()
                        {
                            p.warnings.push(format!(
                                "{} · Reference unavailable ({e}). Using built-in preview.",
                                model.name
                            ));
                            s.mesh = None;
                            this.render_model(cx);
                            return;
                        }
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
        let results = s.results();
        let refresh = self.refresh_mod_button("refresh-explorer", cx);
        let sidebar = Sidebar::new("explorer-sidebar", &s.sidebar)
            .area(scrollbars::Area::Components)
            .header(ui.section_title("SKU catalog", results.len(), None))
            .toolbar(
                ui.island()
                    .p_2()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(s.search.clone())
                    .child(refresh.w_full()),
            );
        use noryx_ui::icons::IconName;
        let arrow = |open| {
            if open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            }
        };
        let mut mods = sidebar.item(
            SidebarItem::new("source-root", "Sources")
                .icon(arrow(!s.sources_closed))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.explorer.sources_closed = !this.explorer.sources_closed;
                    cx.notify();
                })),
        );
        if s.reading.is_some() && !s.query.is_empty() {
            mods = mods.content(ui.meta("Indexing specifications…"));
        }
        for (i, rows) in results.into_iter().take_while(|_| !s.sources_closed) {
            let p = &s.catalog.packages[i];
            let searching = !s.query.is_empty();
            let open = if searching {
                !s.search_collapsed.contains(&i)
            } else {
                s.expanded.contains(&i)
            };
            let mut item = SidebarItem::new(("explore-pack", i), pretty_id(&p.pack.manifest.id))
                .icon(arrow(open))
                .selected(s.pack == i && s.selected().is_none())
                .on_click(cx.listener(move |this, _, _, cx| {
                    if searching {
                        if !this.explorer.search_collapsed.remove(&i) {
                            this.explorer.search_collapsed.insert(i);
                        }
                    } else if !this.explorer.expanded.remove(&i) {
                        this.explorer.expanded.insert(i);
                        this.choose_model(i, usize::MAX, cx);
                        this.load_next_source(cx);
                    }
                    cx.notify();
                }));
            if !p.vanilla {
                item = item
                    .badge(ui.badge(
                        if p.workshop.is_some() {
                            "Steam"
                        } else {
                            "Local"
                        },
                        false,
                    ))
                    .badge(ui.badge(p.pack.manifest.version.clone(), false));
            }
            mods = mods.content(div().w_full().pl_2().flex_none().child(item));
            if !open {
                continue;
            }
            if rows.is_empty() {
                let status = if !s.loaded.contains(&i) {
                    "Loading…"
                } else if !p.warnings.is_empty() {
                    "Check source details"
                } else {
                    "No hardware"
                };
                mods = mods.content(div().pl_5().child(ui.meta(status)));
            }
            for group in rows.chunk_by(|a, b| p.models[*a].category == p.models[*b].category) {
                let j = group[0];
                let category = p.models[j].category;
                let branch = (i, category);
                let show = if searching {
                    !s.search_hidden.contains(&branch)
                } else {
                    s.branches.contains(&branch)
                };
                let kind = SidebarItem::new(("explore-type", i * 8192 + j), category)
                    .icon(arrow(show))
                    .badge(ui.badge(group.len().to_string(), false))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if searching {
                            if !this.explorer.search_hidden.remove(&branch) {
                                this.explorer.search_hidden.insert(branch);
                            }
                        } else if !this.explorer.branches.remove(&branch) {
                            this.explorer.branches.insert(branch);
                        }
                        cx.notify();
                    }));
                mods = mods.content(div().w_full().pl_6().flex_none().child(kind));
                if !show {
                    continue;
                }
                for &leaf in group {
                    let model = &p.models[leaf];
                    let row =
                        SidebarItem::new(("explore-model", i * 8192 + leaf), model.name.clone())
                            .selected(i == s.pack && leaf == s.model)
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.choose_model(i, leaf, cx)),
                            );
                    mods = mods.content(div().w_full().pl_10().flex_none().child(row));
                }
            }
        }
        let list = div().min_h_0().flex_1().child(mods);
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
        if let Some(model) = s.selected().filter(|m| !s.details && m.has_viewer()) {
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
                            .when(!model.has_viewer(), |row| {
                                row.child(self.ui.badge(model.category, true))
                            })
                            .when(model.has_viewer(), |row| {
                                row.child(
                                    self.ui
                                        .button("return-studio", "‹  Back to viewer", false, true)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.explorer.details = false;
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(self.ui.label(model.name.clone(), TEXT, FONT_SECTION))
                            .when(!model.has_viewer(), |row| {
                                row.child(self.ui.meta("Technical preview · 3D model unavailable"))
                            }),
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
                            .meta("Expand a category and select a product to preview it."),
                    ),
                );
            }
            body = body.child(self.package_info(p, cx));
        } else if !s.loading {
            let message = if !s.results().is_empty() {
                "Choose Vanilla or an installed mod to browse SKUs. Search by model, category or specification."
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
