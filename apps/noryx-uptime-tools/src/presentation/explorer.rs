//! Independent, read-only browser. Never imports, installs or enables a pack.
use super::*;
use crate::explorer::{
    Catalog, Model, Package,
    studio::{Camera, Mesh},
};
use noryx_ui::sidebar::{Sidebar, SidebarItem};
use std::sync::Arc;
mod filters;
mod view;

/// Shared flat face for saved devices and browsed models.
pub(super) fn property_face(mesh: &Mesh, model: &Model) -> Option<Arc<RenderImage>> {
    let units = model.units.unwrap_or(1).clamp(1, 48);
    let mut image = mesh
        .property_front(units, model.category == "Server")
        .ok()?;
    for pixel in image.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(image)])))
}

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
    source_filter: Option<usize>,
    pub(super) source_picker: Option<Entity<select::ChoiceState>>,
    pub(super) property_tab: usize,
    search_collapsed: BTreeSet<usize>,
    search_hidden: BTreeSet<(usize, &'static str)>,
    expanded: BTreeSet<usize>,
    branches: BTreeSet<(usize, &'static str)>,
    pub(super) loaded: BTreeSet<usize>,
    reading: Option<usize>,
    epoch: u64,
    viewport: (u32, u32),
    scale_factor: f32,
    pub(super) fullscreen: bool,

    hq: bool,
    focus: FocusHandle,
    thumbnail: Option<Arc<RenderImage>>,
    sidebar: scrollbars::ScrollState,
    body: scrollbars::ScrollState,
    pub(super) camera: Camera,
    pub(super) displayed: Option<(Camera, (u32, u32))>,
    drag: Option<(Point<Pixels>, MouseButton)>,
    mesh: Option<Arc<Mesh>>,
    original: bool,
    pub(super) image: Option<Arc<RenderImage>>,
    message: Option<String>,
    pub(super) rendering: bool,
    revision: u64,
}
impl Explorer {
    pub(super) fn index_progress(&self) -> (String, f32) {
        let n = self.catalog.packages.len();
        if n == 0 {
            return ("Indexing hardware sources…".into(), 0.1);
        }
        (
            format!("Reading hardware sources   {} / {n}", self.loaded.len()),
            0.1 + 0.2 * self.loaded.len() as f32 / n as f32,
        )
    }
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
            source_filter: None,
            source_picker: None,
            property_tab: 0,
            search_hidden: Default::default(),
            expanded: Default::default(),
            branches: Default::default(),
            loaded: Default::default(),
            reading: None,
            epoch: 0,
            viewport: (0, 0),
            scale_factor: 1.,
            fullscreen: false,

            hq: true,
            focus: cx.focus_handle(),
            thumbnail: None,
            model: 0,
            search,
            query: String::new(),
            sidebar: scrollbars::ScrollState::new(),
            body: scrollbars::ScrollState::new(),
            camera: Default::default(),
            displayed: None,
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
            .filter(|(i, _)| self.source_filter.is_none_or(|f| f == *i))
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
    pub(super) fn selected_package(&self) -> Option<&Package> {
        self.catalog.packages.get(self.pack)
    }
    pub(super) fn selected(&self) -> Option<&Model> {
        self.selected_package()?.models.get(self.model)
    }
    pub(super) fn set_rack(&mut self, mesh: Arc<Mesh>) {
        self.revision += 1;
        self.message = None;
        self.mesh = Some(mesh);
        self.displayed = None;
    }
    pub(super) fn viewer_problem(&self) -> Option<&str> {
        self.message.as_deref()
    }
    fn clear_frame(&mut self, cx: &mut Context<Manager>) {
        self.displayed = None;
        if let Some(old) = self.image.take() {
            cx.drop_image(old, None);
        }
    }
}
impl Manager {
    pub(super) fn reset_explorer(&mut self, cx: &mut Context<Self>) {
        self.editor.beta.preview.clear(cx);
        self.reset_racks(cx);
        let s = &mut self.explorer;
        s.epoch += 1;
        s.roots = None;
        s.reading = None;
        s.loading = false;
        s.catalog = Catalog::default();
        s.source_filter = None;
        s.source_picker = None;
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
                s.source_filter = None;
                s.source_picker = None;
                s.sidebar.scroll_to_start();
                this.choose_model(usize::MAX, 0, cx);
                this.resume_model(cx);
                this.load_next_source(cx);
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn set_references(&mut self, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        self.editor.beta.preview.clear(cx);
        self.reset_racks(cx);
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
    // Read all metadata serially within the catalog budget. Expanded sources go first.
    // GLB files are opened only when their model is selected.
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
            .or_else(|| (0..s.catalog.packages.len()).find(|i| !s.loaded.contains(i)));
        let Some(i) = next else {
            self.prepare_racks(cx);
            if !self.planner.editor_loading {
                self.inventory_preview(cx);
            }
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
                this.resume_model(cx);
                this.load_next_source(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn resume_model(&mut self, cx: &mut Context<Self>) {
        let s = &mut self.explorer;
        if self.page != Page::Explorer || s.loading {
            return;
        }
        let Some(home::Target::Model {
            source,
            package,
            version,
            id,
            category,
        }) = self.home.pending_model.as_ref()
        else {
            return;
        };
        if let Some((i, p)) = s.catalog.packages.iter().enumerate().find(|(_, p)| {
            p.pack.path == *source
                && p.pack.manifest.id == *package
                && p.pack.manifest.version == *version
        }) {
            s.source_filter = None;
            s.source_picker = None;
            s.expanded.insert(i);
            if !s.loaded.contains(&i) {
                self.load_next_source(cx);
                return;
            }
            let mut rows = p
                .models
                .iter()
                .enumerate()
                .filter(|(_, m)| m.id == *id && m.category == *category);
            if let Some((j, _)) = rows.next()
                && rows.next().is_none()
            {
                s.branches.insert((i, p.models[j].category));
                self.choose_model(i, j, cx);
                return;
            }
        }
        self.home.pending_model = None;
        self.home_notice(
            "Model unavailable or source changed. Choose a model in Mod Explorer.",
            cx,
        );
    }

    pub(super) fn choose_model(&mut self, i: usize, j: usize, cx: &mut Context<Self>) {
        let s = &mut self.explorer;
        s.fullscreen = false;

        if let Some(old) = s.thumbnail.take() {
            cx.drop_image(old, None);
        }
        s.pack = i;
        s.property_tab = 0;
        s.model = j;
        if i != usize::MAX {
            self.home.pending_model = None;
            if let Some(model) = s.selected() {
                let pack = &s.catalog.packages[i].pack;
                self.home.record(
                    home::Target::Model {
                        source: pack.path.clone(),
                        package: pack.manifest.id.clone(),
                        version: pack.manifest.version.clone(),
                        id: model.id.clone(),
                        category: model.category.to_owned(),
                    },
                    model.name.clone(),
                    format!("{}  ·  {}", pretty_id(&pack.manifest.id), model.category),
                );
            }
        }
        s.drag = None;
        s.camera = Camera::default();
        s.body.scroll_to_start();
        s.clear_frame(cx);
        s.mesh = None;
        s.original = false;
        s.message = None;
        s.revision += 1;
        if self.page == Page::Explorer {
            self.rack_front(cx);
        }
        self.render_model(cx);
    }
    // One active worker per window. While dragging, only queue the latest camera.
    pub(super) fn render_model(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let shared_face = self.page == Page::Explorer && self.uses_catalog_face();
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
        let mut camera = s.camera;
        let product = model.is_some() && self.page == Page::Explorer;
        let hq = !product || s.hq;
        let output = if hq {
            viewport
        } else {
            ((viewport.0 / 2).max(1), (viewport.1 / 2).max(1))
        };
        let thumbnail_needed = product && !shared_face && s.thumbnail.is_none();
        camera.transparent = true;
        let quick = s.drag.is_some();
        let mesh = s.mesh.clone();
        let game = s.game.clone();
        let mut original = s.original;
        s.rendering = true;
        let task = cx.background_spawn(async move {
            let mesh = match mesh {
                Some(mesh) => mesh,
                None => {
                    let Some(model) = model.clone() else {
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
            let thumbnail = if thumbnail_needed {
                model.as_ref().and_then(|m| property_face(&mesh, m))
            } else {
                None
            };
            let mut pixels = mesh.render(camera, quick, output)?;
            for p in pixels.pixels_mut() {
                p.0.swap(0, 2);
            }
            Ok::<_, anyhow::Error>((
                mesh,
                Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])),
                original,
                thumbnail,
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
                    Ok((mesh, image, original, thumbnail)) => {
                        if thumbnail.is_some() {
                            s.thumbnail = thumbnail;
                        }
                        s.original = original;
                        s.mesh = Some(mesh);
                        s.message = None;
                        s.clear_frame(cx);
                        s.image = Some(image);
                        s.displayed = Some((camera, viewport));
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
                let mut current = s.camera;
                current.transparent = true;
                if (product && hq != s.hq)
                    || viewport != s.viewport
                    || camera != current
                    || quick != s.drag.is_some()
                {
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
        use noryx_ui::icons::{Icon, IconName};
        let count: usize = results
            .iter()
            .map(|(i, rows)| {
                if s.query.is_empty() {
                    s.catalog.packages[*i].models.len()
                } else {
                    rows.len()
                }
            })
            .sum();

        let mut mods = Sidebar::new("explorer-sidebar", &s.sidebar)
            .width(self.nav_width())
            .area(scrollbars::Area::Components)
            .header(
                ui.workspace_title(
                    IconName::Package,
                    "Sources",
                    if s.loading || s.reading.is_some() {
                        format!(
                            "Indexing models · {} / {} sources",
                            s.loaded.len(),
                            s.catalog.packages.len()
                        )
                    } else {
                        let sources = results.len();
                        let source_label = if sources == 1 { "source" } else { "sources" };
                        let model_label = if count == 1 { "model" } else { "models" };
                        format!("{count} {model_label} · {sources} {source_label}")
                    },
                )
                .child(noryx_ui::tooltip::text(
                    "explorer-toggle-tip",
                    "Expand or collapse sources",
                    ui.glyph_action("explorer-toggle", IconName::Layers01, true)
                        .debug_selector(|| "explorer-toggle".into())
                        .on_click(cx.listener(|mgr, _, _, cx| mgr.toggle_sources(cx))),
                )),
            )
            .toolbar(
                ui.island()
                    .px(px(14.))
                    .pt(px(2.))
                    .pb_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(s.search.clone())
                    .when_some(s.source_picker.as_ref(), |v, state| {
                        use noryx_ui::catalog::controls::{Sizable, Size, select::Select};
                        v.child(
                            div()
                                .w_full()
                                .h(px(32.))
                                .debug_selector(|| "explorer-source-select".into())
                                .child(
                                    Select::new(state)
                                        .islands(true)
                                        .placeholder("All sources")
                                        .menu_width(px(self.nav_width() - 28.))
                                        .with_size(Size::Medium),
                                ),
                        )
                    }),
            );
        let arrow = |open| {
            if open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            }
        };
        if s.reading.is_some() && !s.query.is_empty() {
            mods = mods.content(ui.meta("Indexing specifications…"));
        }
        if results.is_empty() && !s.query.is_empty() && s.reading.is_none() {
            mods = mods.content(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .py_4()
                    .child(ui.meta("No hardware matches this search."))
                    .child(
                        ui.button("reset-model-search", "Clear search", false, true)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.explorer
                                    .search
                                    .update(cx, |field, cx| field.set_value("", cx))
                            })),
                    ),
            );
        }
        for (i, rows) in results {
            let p = &s.catalog.packages[i];
            let searching = !s.query.is_empty();
            let open = if searching {
                !s.search_collapsed.contains(&i)
            } else {
                s.expanded.contains(&i)
            };
            let shown = if searching {
                rows.len()
            } else {
                p.models.len()
            };
            let label = if p.vanilla {
                "Vanilla".to_string()
            } else {
                format!(
                    "{} (v{})",
                    pretty_id(&p.pack.manifest.id),
                    p.pack.manifest.version
                )
            };
            let item = div()
                .id(("explore-pack", i))
                .w_full()
                .min_h(px(36.))
                .py_1()
                .rounded_sm()
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .text_color(ui.rgb(MUTED))
                .cursor_pointer()
                .hover(move |style| style.bg(ui.rgb(HOVER)))
                .child(Icon::new(arrow(open)).size(14.))
                .child(
                    ui.label(label, TEXT, 13.)
                        .line_height(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .flex_1()
                        .min_w_0(),
                )
                .child(ui.badge(
                    if s.loaded.contains(&i) {
                        shown.to_string()
                    } else {
                        "…".into()
                    },
                    false,
                ))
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
            mods = mods.content(
                div()
                    .w_full()
                    .flex_none()
                    .mt_1()
                    .child(noryx_ui::tooltip::text(
                        SharedString::from(format!("explore-source-{i}")),
                        filters::source_name(p),
                        item,
                    )),
            );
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
                    .compact()
                    .icon(arrow(show))
                    .badge(ui.label(group.len().to_string(), MUTED, 12.))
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
                mods = mods.content(div().w_full().pl_3().flex_none().child(kind));
                if !show {
                    continue;
                }
                for &leaf in group {
                    let model = &p.models[leaf];
                    let row =
                        SidebarItem::new(("explore-model", i * 8192 + leaf), model.name.clone())
                            .compact()
                            .icon(IconName::Cube)
                            .badge(ui.label(
                                model.units.map(|u| format!("{u}U")).unwrap_or_default(),
                                MUTED,
                                12.,
                            ))
                            .selected(i == s.pack && leaf == s.model)
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.choose_model(i, leaf, cx)),
                            );
                    mods = mods.content(div().w_full().pl_6().flex_none().child(row));
                }
            }
        }
        let list = div().min_h_0().flex_1().child(mods);
        div()
            .flex_none()
            .flex()
            .flex_col()
            .h_full()
            .min_h_0()
            .w(px(self.nav_width()))
            .child(list)
    }
    pub(super) fn explorer_page(&self, window: &Window, cx: &Context<Self>) -> Div {
        let s = &self.explorer;
        if let Some(model) = s.selected() {
            if s.fullscreen && model.has_viewer() {
                return self.product_view(model, cx);
            }
            let viewer = model.has_viewer();
            let stack = window.viewport_size().width < px(1060.);
            let mut center = div()
                .flex()
                .flex_1()
                .min_h_0()
                .gap_2()
                .when(stack, |v| v.flex_col());
            if viewer {
                center = center.child(self.product_view(model, cx));
            }
            center = center.child(
                self.model_properties(model, cx)
                    .when(stack, |v| v.w_full().h(relative(0.5)))
                    .when(!viewer, |v| v.w_full().h_full()),
            );
            return div()
                .flex()
                .size_full()
                .gap_2()
                .child(self.explorer_sidebar(cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .child(self.product_header(model))
                        .child(center),
                );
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
            if !p.models.is_empty() {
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
