//! A design library independent from saves and the enabled mod set.
use super::*;
use crate::explorer::{Catalog, Model, studio::Mesh};
use data::{Book, Item};
use std::sync::Arc;
mod batch;
mod data;
mod export;
mod files;
mod placement;
mod previews;
mod projects;

fn device_count(count: usize) -> String {
    if count == 1 {
        "1 device".into()
    } else {
        format!("{count} devices")
    }
}
mod session;
mod sharing;
pub(super) mod storage;
mod view;
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Projects,
    Designer,
    Placement,
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod regression;

// Keep full-size fronts for normal libraries. Bound the total pixel budget
// per window on very large hardware collections, including every tray variant.
const FRONT_PIXELS: f64 = 96. * 1024. * 1024.;
#[derive(Clone, Copy, PartialEq)]
enum Create {
    Project,
    Folder,
    RenameLocation,
    RenameRack(usize),
    ProjectSettings,
    Template(Option<usize>),
}
#[derive(Clone, Default, PartialEq)]
enum SourceFilter {
    #[default]
    All,
    Only(BTreeSet<String>),
}
#[derive(Clone, Copy, PartialEq, Default)]
enum CatalogKind {
    #[default]
    All,
    Type(&'static str),
    MultiColor,
}

#[derive(Default)]
struct CatalogFilters {
    style: Option<Item>,
    category: CatalogKind,
    source_filter: SourceFilter,
    collapsed: BTreeSet<u8>,
}
impl SourceFilter {
    fn contains(&self, source: &str) -> bool {
        match self {
            Self::All => true,
            Self::Only(keys) => keys.contains(source),
        }
    }
}
fn cost_text(total: i64) -> String {
    if total % crate::editor::UNITS == 0 {
        money(Some((total / crate::editor::UNITS) as f64))
    } else {
        format!("${}", crate::editor::display_amount(total))
    }
}
impl data::Placement {
    fn design_only(&self) -> bool {
        self.fixed
            || (self.item.cassettes != 0 && !self.item.tray())
            || !crate::plan::rack::purchasable(&self.item.kind)
            || (self.item.source == "Vanilla" && self.item.id == "mpo_plate_tray_1u6")
    }
}
#[derive(Clone)]
struct Product {
    item: Item,
    model: Model,
    search: String,
}
fn same_hardware(a: &Item, b: &Item) -> bool {
    a.source == b.source
        && a.workshop == b.workshop
        && a.id == b.id
        && a.kind == b.kind
        && a.height == b.height
}

pub(super) struct Planner {
    ambiguous: BTreeSet<Item>,
    book: Book,
    stage: Stage,
    placement_search: Entity<input::TextInput>,
    project_search: Entity<input::TextInput>,
    pub(super) project_sort: String,
    expanded: BTreeSet<(usize, Option<usize>)>,
    project_menu: Option<(Point<Pixels>, projects::Entry)>,
    preview_devices: bool,
    preview_labels: bool,
    preview: Option<usize>,
    pub(in crate::presentation) owner: Option<gpui::WeakEntity<Manager>>,
    folder_name: Entity<input::TextInput>,
    local_name: Entity<input::TextInput>,
    menu: Option<(u8, Point<Pixels>)>,
    group_window: std::rc::Rc<std::cell::Cell<view::GroupWindow>>,
    project: Option<usize>,
    folder: Option<usize>,
    creating: Option<Create>,
    default_pending: bool,
    pub(super) sources_open: bool,
    pub(super) placement_beta: Option<bool>,
    placement: placement::State,
    setup: storage::Setup,
    sources: sharing::Sources,
    importing: Option<files::Document>,
    path: Option<PathBuf>,
    export_dialog: bool,
    output: BTreeSet<export::View>,
    issues: bool,
    exporting: bool,
    original: Option<Book>,
    exit: Option<session::Exit>,
    save_error: Option<String>,
    resume: Option<theme::RackView>,
    previous: Option<Book>,
    search: Entity<input::TextInput>,
    title: Entity<input::TextInput>,
    query: String,
    filters: CatalogFilters,
    preload: Vec<Item>,
    preview_cache: Option<PathBuf>,
    front_width: u32,

    pub(in crate::presentation) open_sides: bool,
    live: bool,
    spatial: view::Spatial,
    settings: Option<u8>,
    last_placed: Option<u8>,
    flash: Option<gpui::Task<()>>,
    batch: batch::State,
    batch_search: Entity<input::TextInput>,
    batch_name: Entity<input::TextInput>,
    list: Vec<Product>,
    cassette_price: Option<i64>,
    ready: bool,
    pub(super) editor_loading: bool,
    pending: bool,
    preload_total: usize,
    epoch: u64,
    scene_ticket: Arc<()>,
    backs: BTreeMap<Item, Arc<RenderImage>>,
    flipped: BTreeSet<Item>,
    fronts: BTreeMap<Item, Option<Arc<RenderImage>>>,
    selected: Option<Item>,
    moving: Option<u8>,
    presets: bool,
    library_dialog: Option<projects::LibraryDialog>,
    library_page: projects::LibraryPage,
    template_edit: Option<projects::TemplateEdit>,
    error: Option<String>,
    locked: Option<String>,
    scene: bool,
    labels: bool,
    labels_3d: bool,
    copied_style: Option<Item>,
    template_catalog: bool,
    views: view::Views,
    scroll: [scrollbars::ScrollState; 7],
}
impl Planner {
    pub(in crate::presentation) fn preview_progress(&self) -> Option<(String, f32)> {
        self.ready.then(|| {
            let done = self.fronts.len().min(self.preload_total);
            (
                format!(
                    "Preparing hardware previews   {done} / {}",
                    self.preload_total
                ),
                0.3 + 0.7 * done as f32 / self.preload_total.max(1) as f32,
            )
        })
    }
    pub(super) fn draft_name(&self) -> Option<&str> {
        self.original
            .as_ref()
            .map(|_| self.book.current().name.as_str())
    }
    pub fn new(cx: &mut Context<Manager>) -> Self {
        let search = cx.new(|cx| {
            input::TextInput::new(cx, "").with_placeholder("Search devices, mods or ports…")
        });
        let batch_search = cx.new(|cx| {
            input::TextInput::new(cx, "").with_placeholder("Search devices, mods or ports…")
        });
        cx.observe(&batch_search, |this, _, cx| {
            this.planner.scroll[5].scroll_to_start();
            cx.notify();
        })
        .detach();
        let placement_search = cx.new(|cx| {
            input::TextInput::new(cx, "").with_placeholder("Search savegames, scenarios or maps…")
        });
        cx.observe(&placement_search, |this, _, cx| {
            this.filter_placement_search(cx);
        })
        .detach();
        let project_search = cx.new(|cx| {
            input::TextInput::new(cx, "").with_placeholder("Search all projects, racks or models")
        });
        cx.observe(&project_search, |this, _, cx| {
            this.planner.scroll[1].scroll_to_start();
            cx.notify();
        })
        .detach();
        let title =
            cx.new(|cx| input::TextInput::new(cx, "Rack 01").with_placeholder("Design name"));
        cx.observe(&search, |this, search, cx| {
            let query = search
                .read(cx)
                .value()
                .trim()
                .chars()
                .take(128)
                .collect::<String>()
                .to_lowercase();
            if query != this.planner.query {
                this.planner.query = query;
                this.reset_catalog_scroll(cx);
            }
        })
        .detach();
        Self {
            ambiguous: Default::default(),
            book: Book::default(),
            stage: Stage::Projects,
            placement_search,
            project_search,
            project_sort: "Name".into(),
            expanded: Default::default(),
            project_menu: None,
            preview_devices: false,
            preview_labels: true,
            owner: None,
            preview: None,
            project: None,
            folder: None,
            creating: None,
            default_pending: false,
            sources_open: false,
            placement: Default::default(),
            placement_beta: None,
            local_name: cx.new(|cx| {
                input::TextInput::new(cx, "")
                    .with_size(noryx_ui::ControlSize::Small)
                    .with_placeholder("Use original name")
            }),
            menu: None,
            group_window: Default::default(),
            folder_name: cx
                .new(|cx| input::TextInput::new(cx, "").with_placeholder("Project or folder name")),
            setup: Default::default(),
            sources: Default::default(),
            importing: None,
            path: None,
            export_dialog: false,
            output: BTreeSet::from([export::View::Designer]),
            issues: false,
            exporting: false,
            original: None,
            exit: None,
            save_error: None,
            resume: None,
            previous: None,
            search,
            title,
            query: String::new(),
            filters: Default::default(),
            preload: Vec::new(),
            preview_cache: None,
            front_width: 896,

            open_sides: false,
            live: false,
            spatial: Default::default(),
            settings: None,
            last_placed: None,
            flash: None,
            batch: Default::default(),
            batch_search,
            batch_name: cx.new(|cx| input::TextInput::new(cx, "").with_placeholder("Name")),
            list: vec![],
            cassette_price: None,
            ready: false,
            editor_loading: false,
            pending: false,
            preload_total: 0,
            epoch: 0,
            scene_ticket: Arc::new(()),
            backs: Default::default(),
            flipped: Default::default(),
            fronts: Default::default(),
            selected: None,
            moving: None,
            presets: false,
            library_dialog: None,
            library_page: projects::LibraryPage::Projects,
            template_edit: None,
            error: None,
            locked: None,
            scene: false,
            labels: true,
            labels_3d: true,
            copied_style: None,
            template_catalog: false,
            views: Default::default(),
            scroll: std::array::from_fn(|_| scrollbars::ScrollState::new()),
        }
    }
    fn unit_cost(&self, slot: &data::Placement) -> Option<i64> {
        if slot.design_only() {
            return None;
        }
        let base = self.find(&slot.item)?.price_units?;
        let extra = slot.item.cassettes.count_ones().saturating_sub(1);
        if extra == 0 {
            return Some(base);
        }
        base.checked_add(self.cassette_price?.checked_mul(extra.into())?)
    }
    fn issue(&self, d: &data::Placement) -> Option<&'static str> {
        if d.item.id == "mpo_plate_tray_1u6" && d.item.source == "Vanilla" {
            return Some(
                "MPO-P6 comes with the rack. Keep the existing panel or leave its slot empty.",
            );
        }
        if d.fixed || d.item.kind == "EDD" {
            return Some(
                "Preinstalled equipment. Placement keeps existing hardware and skips this purchase.",
            );
        }
        if self.find(&d.item).is_none() {
            return Some(
                "No unique match for this model, source and height. Refresh Mods or check for conflicting copies.",
            );
        }
        if d.design_only() {
            return Some("The game has no supported purchase command for this product.");
        }
        if self.unit_cost(d).is_none() {
            return Some(
                "No verified unit price in the local catalog. Check the in-game quote during review.",
            );
        }
        if d.item.tray() && d.item.cassettes == 0 {
            return Some("The included cassette will stay in bay 1.");
        }
        None
    }
    fn estimate(&self) -> String {
        self.estimate_for(self.book.current())
    }
    fn estimate_for(&self, design: &data::Design) -> String {
        let mut total = 0i64;
        let mut unavailable = 0;
        for slot in &design.devices {
            if let Some(price) = self.unit_cost(slot) {
                let Some(sum) = total.checked_add(price) else {
                    return "Total exceeds limit".into();
                };
                total = sum;
            } else {
                unavailable += 1;
            }
        }
        let formatted = cost_text(total);
        if unavailable > 0 {
            format!("{formatted} · {unavailable} not priced")
        } else {
            formatted
        }
    }
    fn finishes<'a>(&'a self, key: &Item) -> Vec<&'a Item> {
        let Some(family) = key.family() else {
            return Vec::new();
        };
        self.list
            .iter()
            .map(|p| &p.item)
            .filter(|item| item.family() == Some(family) && item.height == key.height)
            .collect()
    }
    fn filters(&self, replace: bool) -> &CatalogFilters {
        if replace {
            &self.batch.filters
        } else {
            &self.filters
        }
    }
    fn filters_mut(&mut self, replace: bool) -> &mut CatalogFilters {
        if replace {
            &mut self.batch.filters
        } else {
            &mut self.filters
        }
    }
    #[cfg(all(test, any(windows, target_os = "linux")))]
    fn results(&self, height: Option<u8>, query: &str) -> Vec<&Product> {
        let mut items = self.catalog_items(height, query);
        self.apply_category(&mut items, height.is_some());
        items
    }
    fn has_colors(&self, item: &Item, replace: bool) -> bool {
        let Some(family) = item.family() else {
            return false;
        };
        let filter = &self.filters(replace).source_filter;
        self.list.iter().any(|other| {
            other.item != *item
                && other.item.height == item.height
                && other.item.family() == Some(family)
                && filter.contains(&other.item.origin())
        })
    }
    fn apply_category(&self, items: &mut Vec<&Product>, replace: bool) {
        match self.filters(replace).category {
            CatalogKind::All => {}
            CatalogKind::Type(kind) => items.retain(|p| p.model.category == kind),
            CatalogKind::MultiColor => items.retain(|p| self.has_colors(&p.item, replace)),
        }
    }
    fn catalog_items(&self, height: Option<u8>, query: &str) -> Vec<&Product> {
        let filters = self.filters(height.is_some());
        let mut seen = BTreeSet::new();
        self.list
            .iter()
            .filter(|p| {
                height.is_none_or(|u| p.item.height == u)
                    && filters.source_filter.contains(&p.item.origin())
                    && query.split_whitespace().all(|q| p.search.contains(q))
                    && p.item
                        .family()
                        .is_none_or(|i| seen.insert((i, p.item.height)))
            })
            .collect()
    }
    // A saved name and package version describe the original product.
    // Match updates only within a single, unambiguous source and physical SKU.
    fn resolve_product(&self, key: &Item) -> Option<&Product> {
        let mut candidates = self.list.iter().filter(|p| same_hardware(&p.item, key));
        let product = candidates.next()?;
        if candidates.next().is_some() || self.ambiguous.iter().any(|a| same_hardware(a, key)) {
            return None;
        }
        Some(product)
    }
    fn find(&self, key: &Item) -> Option<&Model> {
        self.resolve_product(key).map(|p| &p.model)
    }
    fn current_item(&self, key: &Item) -> Item {
        let mut item = self.resolve_product(key).map_or(key, |p| &p.item).clone();
        item.cassettes = key.cassettes;
        item
    }
    fn face(&self, key: &Item) -> Option<&Option<Arc<RenderImage>>> {
        self.fronts
            .get(key)
            .or_else(|| self.fronts.get(&self.current_item(key)))
    }
    fn clear(&mut self, cx: &mut Context<Manager>) {
        self.epoch += 1;
        self.pending = false;
        self.flipped.clear();
        self.editor_loading = false;
        for image in std::mem::take(&mut self.backs).into_values() {
            cx.drop_image(image, None);
        }
        self.preload.clear();
        self.preload_total = 0;
        for image in std::mem::take(&mut self.fronts).into_values().flatten() {
            cx.drop_image(image, None);
        }
    }
    pub(in crate::presentation) fn live_template_preview(&self) -> bool {
        self.template_edit.is_some() && self.live
    }

    pub(in crate::presentation) fn template_stack(&self) -> bool {
        self.template_edit.is_some()
            && !self.spatial.enabled
            && !self.book.current().devices.is_empty()
    }

    fn scene_design(&self) -> &data::Design {
        self.preview
            .filter(|_| self.stage == Stage::Projects)
            .and_then(|i| self.book.plans.get(i))
            .unwrap_or_else(|| self.book.current())
    }
    fn marked(&self, start: u8) -> bool {
        if self.menu.is_some() && self.batch.picked.len() == 1 {
            return self.batch.picked.contains(&start);
        }
        if self.batch.picked.contains(&start) {
            return true;
        }
        let d = self.book.current();
        self.menu
            .map(|m| m.0)
            .or_else(|| {
                if self.batch.picked.len() == 1 {
                    self.batch.picked.first().copied()
                } else {
                    None
                }
            })
            .or(self.moving)
            .or(self.last_placed)
            .is_some_and(|u| {
                u == start
                    || d.at(u).is_some_and(|p| {
                        p.link != 0 && d.at(start).is_some_and(|other| p.link == other.link)
                    })
            })
    }
    fn group_menu(&self) -> Option<(u8, Point<Pixels>)> {
        let (u, position) = self.menu?;
        let p = self.book.current().at(u)?;
        (p.start == u && p.link != 0).then_some((u, position))
    }

    fn reset_pick(&mut self) {
        self.filters.style = None;
        self.flash = None;
        self.batch = Default::default();
        self.views.menu = false;
        self.project_menu = None;
        self.creating = None;
        self.issues = false;
        self.export_dialog = false;
        self.sources_open = false;
        self.settings = None;
        self.spatial.clear_pointer();
        self.last_placed = None;
        self.menu = None;
        self.group_window.take();
        self.selected = None;
        self.moving = None;
        self.presets = false;
        self.library_dialog = None;
        self.importing = None;
        self.error = None;
    }
    fn change(&mut self, f: impl FnOnce(&mut Book) -> Result<()>) -> Result<()> {
        anyhow::ensure!(self.locked.is_none(), "The design library is read-only");
        let mut next = self.book.clone();
        f(&mut next)?;
        if self.book != next {
            if self.stage == Stage::Projects {
                for project in &mut next.projects {
                    if project.uptime.is_empty() {
                        project.uptime = self.sources.uptime.clone();
                    }
                }
            }
            for (current, old) in [
                (&mut next.plans, &self.book.plans),
                (&mut next.templates, &self.book.templates),
            ] {
                for (i, d) in current.iter_mut().enumerate() {
                    if (d.requirements.is_none()
                        && (self.stage == Stage::Projects || old.get(i) != Some(d)))
                        || old.get(i).is_some_and(|prior| {
                            prior.devices != d.devices && prior.requirements == d.requirements
                        })
                    {
                        self.sources.stamp(d);
                    }
                }
            }
            let path = self
                .path
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("No local design folder"))?;
            if self.stage == Stage::Projects {
                next.commit_edit(path, &self.book)?;
            } else {
                next.validate()?;
                if self.original.as_ref() == Some(&next) {
                    self.original = None;
                } else if self.original.is_none() {
                    self.original = Some(self.book.clone());
                }
            }
            self.previous = Some(std::mem::replace(&mut self.book, next));
        }
        Ok(())
    }
    fn queue_fronts(&mut self) {
        self.preload = self
            .list
            .iter()
            .flat_map(|p| {
                let masks = if p.item.tray() { 32 } else { 1 };
                (0..masks).map(|mask| Item {
                    cassettes: mask,
                    ..p.item.clone()
                })
            })
            .collect();
        self.preload_total = self.preload.len();
        let units = self
            .preload
            .iter()
            .map(|item| f64::from(item.height) * 2.)
            .sum::<f64>();
        self.front_width = (FRONT_PIXELS / (0.104 * units.max(1.)))
            .sqrt()
            .clamp(48., 896.) as u32;
    }
}

impl Manager {
    pub(super) fn home_preview(&self, target: &home::Target) -> Option<Arc<RenderImage>> {
        let home::Target::Model {
            source,
            package,
            version,
            id,
            category,
        } = target
        else {
            return None;
        };
        let p = self.explorer.catalog.packages.iter().find(|p| {
            p.pack.path == *source
                && p.pack.manifest.id == *package
                && p.pack.manifest.version == *version
        })?;
        let mut models = p
            .models
            .iter()
            .filter(|m| m.id == *id && m.category == *category);
        let item = Item::from(p, models.next()?)?;
        if models.next().is_some() {
            return None;
        }
        self.planner.fronts.get(&item)?.clone()
    }

    pub(super) fn open_editor_assets(&mut self, cx: &mut Context<Self>) {
        if self.discovery.game.is_none() && self.discovery.mods.is_empty() {
            self.planner.editor_loading = false;
            return;
        }
        self.scan_explorer(cx);
        self.planner.editor_loading = true;
        self.load_next_source(cx);
        self.rack_front(cx);
    }
    fn explorer_item(&self) -> Option<Item> {
        let explorer = &self.explorer;
        let pack = explorer.selected_package()?;
        Item::from(pack, explorer.selected()?).filter(|item| item.kind != "Rack")
    }

    pub(super) fn explorer_face(&self) -> Option<Arc<RenderImage>> {
        self.planner.fronts.get(&self.explorer_item()?)?.clone()
    }

    pub(super) fn uses_catalog_face(&self) -> bool {
        self.explorer_item().is_some_and(|item| {
            !self.planner.ambiguous.contains(&item)
                && !matches!(self.planner.fronts.get(&item), Some(None))
        })
    }

    pub(super) fn cached_face(
        &self,
        pack: &crate::explorer::Package,
        model: &crate::explorer::Model,
    ) -> Option<Arc<RenderImage>> {
        let item = Item::from(pack, model)?;
        if item.kind == "Server" {
            self.planner.backs.get(&item).cloned()
        } else {
            self.planner.fronts.get(&item)?.clone()
        }
    }
    pub(super) fn open_racks(&mut self, cx: &mut Context<Self>) {
        self.scan_explorer(cx);
        self.load_next_source(cx);
        if self.planner.stage == Stage::Designer && self.planner.resume.is_some() {
            self.start_default_view(cx);
        } else if self.planner.stage == Stage::Placement
            && self.planner.placement.preview_visible()
            && !self.planner.scene
        {
            self.show_rack_scene(cx);
        }
        self.rack_front(cx);
    }
    pub(super) fn close_rack_scene(&mut self, cx: &mut Context<Self>) {
        self.planner.default_pending = false;
        self.planner.live = false;
        self.planner.spatial.invalidate(cx);
        self.planner.scene_ticket = Arc::new(());
        if self.planner.scene {
            self.planner.scene = false;
            self.choose_model(usize::MAX, 0, cx);
        }
    }
    pub(super) fn reset_racks(&mut self, cx: &mut Context<Self>) {
        if self.planner.stage == Stage::Designer && self.planner.ready {
            self.pause_racks(cx);
        } else {
            self.close_rack_scene(cx);
        }
        let s = &mut self.planner;
        s.clear(cx);
        s.ready = false;
        s.reset_pick();
        s.list.clear();
        s.ambiguous.clear();

        s.filters = Default::default();
        s.scroll[2].scroll_to_start();
        s.sources_open = false;
        s.placement = Default::default();
    }
    #[cfg(all(windows, feature = "dev-build"))]
    pub(super) fn audit_rack(&mut self, designer: bool, cx: &mut Context<Self>) -> Result<()> {
        self.page = Page::Rack;
        self.prepare_racks(cx);
        let s = &mut self.planner;
        if designer {
            s.stage = Stage::Designer;
            s.preview = None;
            s.live = std::env::var_os("NORYX_AUDIT_GAME").is_some();
            s.scene = false;
            s.batch.picked = [s.book.current().devices[0].start].into();
            if s.live {
                self.discovery.game =
                    std::env::var_os("NORYX_AUDIT_GAME").map(std::path::PathBuf::from);
                self.show_rack_scene(cx);
            }
        } else {
            s.book = Book::default();
            s.project = Some(0);
            s.preview = Some(0);
            let item = s
                .list
                .iter()
                .find(|p| p.item.id == "nx-ring-1u-champagne")
                .or_else(|| s.list.first())
                .ok_or_else(|| anyhow::anyhow!("Synthetic catalog empty"))?
                .item
                .clone();
            let height = item.height;
            for n in 1..=4 {
                s.book.edit().place(43 - n * height, item.clone(), None)?;
            }
        }
        Ok(())
    }
    #[cfg(all(windows, feature = "dev-build"))]
    pub(super) fn audit_context(&mut self, stage: &str) {
        let s = &mut self.planner;
        let u = *s.batch.picked.first().unwrap();
        s.sources_open = false;
        s.menu = Some((u, point(px(720.), px(280.))));
        s.batch.styles_open = stage == "styles";
        s.batch.dialog = (stage == "replace").then_some(batch::Dialog::Replace);
    }
    #[cfg(all(windows, feature = "dev-build"))]
    pub(super) fn audit_group(&mut self) -> Result<()> {
        let s = &mut self.planner;
        s.sources_open = false;
        s.batch.dialog = None;
        let members: BTreeSet<_> = s
            .book
            .current()
            .devices
            .iter()
            .filter(|device| !device.fixed)
            .take(2)
            .map(|device| device.start)
            .collect();
        s.book.edit().group_devices(&members, true)?;
        let u = *members
            .first()
            .expect("group_devices validated two members");
        s.batch.picked = members;
        s.menu = Some((u, point(px(720.), px(280.))));
        Ok(())
    }
    #[cfg(all(windows, feature = "dev-build"))]
    pub(super) fn audit_rack_ready(&self) -> bool {
        self.page != Page::Rack
            || (!self.planner.pending
                && self.planner.preload.is_empty()
                && (!self.planner.live || self.explorer.image.is_some()))
    }
    pub(super) fn prepare_racks(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.page, Page::Rack | Page::ModManager | Page::Explorer)
            || self.planner.ready
        {
            return;
        }
        let Catalog { packages, .. } = &self.explorer.catalog;
        let s = &mut self.planner;
        s.sources = sharing::Sources::from_catalog(&self.explorer.catalog);
        let mut cassettes = packages
            .iter()
            .filter(|p| p.vanilla)
            .flat_map(|p| &p.models)
            .filter(|m| {
                m.category == "Module"
                    && m.id == "mpo_cassette_16f"
                    && m.name == "MPO Cassette 8xLC"
            });
        s.cassette_price = cassettes
            .next()
            .and_then(|m| m.price_units)
            .filter(|_| cassettes.next().is_none());
        let mut seen = BTreeSet::new();
        let mut duplicate = BTreeSet::new();
        for p in packages {
            for m in &p.models {
                let Some(item) = Item::from(p, m) else {
                    continue;
                };
                if item.kind == "Rack" {
                    continue;
                }
                if !seen.insert(item.clone()) {
                    duplicate.insert(item);
                    continue;
                }
                let search = format!(
                    "{} {} {} {} {} {:?}",
                    pretty_id(&item.source),
                    item.origin(),
                    item.name,
                    item.kind,
                    item.id,
                    m.specs
                )
                .to_lowercase();
                s.list.push(Product {
                    item,
                    model: m.clone(),
                    search,
                });
            }
        }
        s.list.retain(|p| !duplicate.contains(&p.item));
        s.ambiguous = duplicate.clone();
        s.list.sort_by_key(|p| {
            (
                p.item.height,
                p.model.category,
                p.item.source != "Vanilla",
                p.item.source.clone(),
                p.item.name.clone(),
            )
        });
        s.queue_fronts();
        s.ready = true;
        if !duplicate.is_empty() {
            s.error = Some(format!(
                "{} ambiguous products hidden. Check installed copies.",
                duplicate.len()
            ));
        }
        if self.page == Page::Rack
            && (s.default_pending || s.resume.is_some())
            && s.stage == Stage::Designer
        {
            self.start_default_view(cx);
        }
        self.rack_front(cx);
    }
    fn start_default_view(&mut self, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        s.default_pending = !s.ready;
        if !s.ready {
            return;
        }
        let mode = s
            .resume
            .take()
            .unwrap_or_else(|| self.preferences.designer_view());
        self.apply_rack_view(mode, cx);
    }
    fn apply_rack_view(&mut self, mode: theme::RackView, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        s.views.menu = false;
        s.menu = None;
        s.sources_open = false;
        let was_stack = s.template_stack();
        s.spatial.enabled = mode == theme::RackView::Design;
        s.spatial.clear_pointer();
        if mode == theme::RackView::Layout {
            self.close_rack_scene(cx);
        } else {
            s.live = mode == theme::RackView::Live;
            if !s.scene || was_stack != s.template_stack() {
                self.show_rack_scene(cx);
            }
        }
        self.rack_front(cx);
    }
    fn reset_catalog_scroll(&mut self, cx: &mut Context<Self>) {
        let replace = matches!(self.planner.batch.dialog, Some(batch::Dialog::Replace));
        self.planner.filters_mut(replace).style = None;
        self.planner.filters_mut(replace).collapsed.clear();
        if replace {
            self.planner.scroll[5].scroll_to_start();
            cx.notify();
            return;
        }
        self.planner.scroll[2].scroll_to_start();
        self.rack_front(cx);
        cx.notify();
    }
    pub(super) fn rack_front(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        // Browsing loads only the selected product. The two editors drain the
        // remaining queue using the exact same cache, width and image handles.
        let selected = if self.page == Page::Explorer {
            let Some(item) = self.explorer_item() else {
                return;
            };
            Some(item)
        } else {
            None
        };
        let s = &mut self.planner;
        if self.page == Page::ModManager && s.ready && !s.pending && s.preload.is_empty() {
            s.editor_loading = false;
            self.inventory_preview(cx);
            return;
        }
        if !matches!(self.page, Page::Rack | Page::ModManager | Page::Explorer)
            || !s.ready
            || s.pending
            || s.preload.is_empty()
        {
            return;
        }
        let epoch = s.epoch;
        let width = s.front_width;
        let mut jobs = Vec::new();
        // Submit bounded batches. GPU meshes are discarded after rendering.
        let batch_size = if let Some(selected) = selected {
            let Some(index) = s.preload.iter().position(|key| key == &selected) else {
                return;
            };
            let last = s.preload.len() - 1;
            s.preload.swap(index, last);
            1
        } else {
            3
        };
        for _ in 0..batch_size {
            let Some(key) = s.preload.pop() else {
                break;
            };
            let model = s.find(&key).cloned();
            let game = self.discovery.game.clone();
            let cache = s.preview_cache.clone();
            jobs.push(cx.background_spawn(async move {
                let image = |mut frame: image::RgbaImage| {
                    for pixel in frame.pixels_mut() {
                        pixel.0.swap(0, 2);
                    }
                    Arc::new(RenderImage::new(vec![image::Frame::new(frame)]))
                };
                let pair = model.and_then(|m| {
                    previews::sides(cache.as_deref(), &m, game.as_deref(), &key, width).ok()
                });
                let (front, back) =
                    pair.map_or((None, None), |(a, b)| (Some(image(a)), Some(image(b))));
                (key, front, back)
            }));
        }
        s.pending = true;
        cx.spawn(async move |this, cx| {
            let mut batch = Vec::new();
            for job in jobs {
                batch.push(job.await);
            }
            let _ = this.update(cx, |v, cx| {
                let s = &mut v.planner;
                if epoch != s.epoch {
                    return;
                }
                s.pending = false;
                for (key, front, back) in batch {
                    if let Some(back) = back {
                        s.backs.insert(key.clone(), back);
                    }
                    s.fronts.insert(key, front);
                }
                if v.page == Page::Explorer
                    && !v.uses_catalog_face()
                    && v.explorer.selected().is_some()
                    && v.explorer.image.is_some()
                {
                    v.render_model(cx);
                }
                v.rack_front(cx);
            });
        })
        .detach();
    }
    // Content edits may rebuild the 3D scene, but the menu belongs to the
    // selected group. Never carry it across structural operations or racks.
    fn edit_component(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Book) -> Result<()>) {
        let s = &self.planner;
        let context = s.menu.map(|anchor| {
            (
                anchor,
                s.book.active,
                s.book.current().members(anchor.0),
                s.group_window.get(),
                s.batch.picked.clone(),
            )
        });
        self.design_change(cx, f);
        let s = &mut self.planner;
        if let Some((anchor, rack, members, window, picked)) = context
            && s.error.is_none()
            && rack == s.book.active
            && s.book.current().members(anchor.0) == members
        {
            s.menu = Some(anchor);
            s.group_window.set(window);
            s.batch.picked = picked;
        }
    }

    fn design_change(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Book) -> Result<()>) {
        let s = &mut self.planner;
        let previous_geometry = s.scene.then(|| {
            (
                s.book.current().size,
                s.book
                    .current()
                    .devices
                    .iter()
                    .map(|d| (d.start, d.item.clone()))
                    .collect::<Vec<_>>(),
            )
        });
        let previous_name = s.book.current().name.clone();
        let active = s.book.active;
        if let Err(e) = s.change(f) {
            s.error = Some(e.to_string());
            cx.notify();
            return;
        }
        s.reset_pick();
        s.placement = Default::default();
        if previous_name != s.book.current().name || active != s.book.active {
            s.title
                .update(cx, |t, cx| t.set_value(&s.book.current().name, cx));
            s.scroll[1].scroll_to_start();
        }
        if let Some((size, parts)) = previous_geometry
            && (size != s.book.current().size
                || !s
                    .book
                    .current()
                    .devices
                    .iter()
                    .map(|d| (d.start, &d.item))
                    .eq(parts.iter().map(|(start, item)| (*start, item))))
        {
            self.show_rack_scene(cx);
        }
        self.rack_front(cx);
    }

    fn flash_placement(&mut self, u: u8, cx: &mut Context<Self>) {
        self.planner.last_placed = Some(u);
        self.planner.flash = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1600))
                .await;
            let _ = this.update(cx, |v, cx| {
                v.planner.last_placed = None;
                v.planner.selected = None;
                v.planner.moving = None;
                cx.notify();
            });
        }));
    }
    fn place_rack(&mut self, u: u8, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        if s.book.current().at(u).is_some_and(|p| p.fixed) {
            s.error = Some(format!("U{u} is fixed by the preset."));
            cx.notify();
            return;
        }
        if let Some(i) = s.batch.template {
            let template = s.book.templates[i].clone();
            let mut first = 0;
            self.design_change(cx, |b| {
                first = b.edit().insert_template(&template, u)?;
                Ok(())
            });
            if self.planner.error.is_none() {
                self.flash_placement(first, cx);
            }
            return;
        }
        if let Some(item) = s.selected.clone() {
            let old = s.moving;
            let height = s.book.current().moving_height(old, &item);
            let Some(u) = s.book.current().target(u, height, old) else {
                s.error = Some(format!("No free {height}U span at U{u}."));
                cx.notify();
                return;
            };
            self.design_change(cx, |b| b.edit().place(u, item.clone(), old));
            if self.planner.error.is_none() {
                self.flash_placement(u, cx);
            }
            if old.is_none() && self.planner.error.is_none() {
                self.planner.selected = Some(item);
            }
        } else if let Some(d) = s.book.current().at(u) {
            let base = s.book.current().stack(u).map_or(d, |g| g.base);
            s.selected = Some(base.item.clone());
            s.moving = Some(base.start);
            s.error = None;
        } else {
            s.error = Some("Choose hardware from the catalog first.".into());
        }
        cx.notify();
    }

    fn set_cassettes(&mut self, u: u8, mask: u8, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        match s.change(|b| b.edit().configure(u, mask)) {
            Ok(()) => {
                if s.menu.is_none() {
                    s.selected = s.book.current().at(u).map(|d| d.item.clone());
                }
                s.error = None;
                if s.scene {
                    self.show_rack_scene(cx);
                }
                self.rack_front(cx);
            }
            Err(e) => {
                s.error = Some(e.to_string());
                cx.notify();
            }
        }
    }

    pub(in crate::presentation) fn toggle_sides(&mut self, cx: &mut Context<Self>) {
        self.planner.open_sides = !self.planner.open_sides;
        self.show_rack_scene(cx);
        cx.notify();
    }
    fn show_rack_scene(&mut self, cx: &mut Context<Self>) {
        if !self.planner.scene {
            self.choose_model(usize::MAX, 0, cx);
            self.explorer.camera.zoom = 0.76;
        }
        let s = &mut self.planner;
        s.spatial.invalidate(cx);
        s.scene_ticket = Arc::new(());
        let ticket = Arc::downgrade(&s.scene_ticket);
        let work = ticket.clone();
        s.scene = true;
        let mut parts: BTreeMap<Item, Vec<u8>> = BTreeMap::new();
        let plan = s.scene_design();
        for device in &plan.devices {
            if s.stage == Stage::Placement && s.placement.skip(device.start, device.design_only()) {
                continue;
            }
            parts
                .entry(device.item.clone())
                .or_default()
                .push(device.start - 1);
        }
        let parts = parts
            .into_iter()
            .map(|(key, slots)| (s.find(&key).cloned(), slots, key.cassettes, key.height))
            .collect::<Vec<_>>();
        let size = plan.size;
        let stack = s.template_stack();
        let open_sides = !stack && s.open_sides;
        let hq = true;
        let game = self.discovery.game.clone();
        let task = cx.background_spawn(async move {
            anyhow::ensure!(work.strong_count() > 0, "Closed preview");
            let game = game.as_deref().ok_or_else(|| {
                anyhow::anyhow!("Choose your Uptime installation in Settings for 3D.")
            })?;
            let mut scene = if stack {
                Mesh::template()
            } else {
                Mesh::rack(game, size, hq)?
            };
            if open_sides {
                scene.open_sides(size)?;
            }
            let mut missing = BTreeSet::new();
            for (model, slots, mask, height) in parts {
                anyhow::ensure!(work.strong_count() > 0, "Closed preview");
                if let Some(m) = model
                    && let Ok(mesh) = Mesh::hardware(&m, Some(game), hq, mask)
                {
                    scene.mount(mesh, slots, size, height)?;
                } else {
                    missing.extend(slots.into_iter().map(|slot| slot + 1));
                }
            }
            let geometry = scene.rack_geometry().map_err(|e| {
                if stack && !missing.is_empty() {
                    anyhow::anyhow!(
                        "No models available for this template. Check the hardware sources."
                    )
                } else {
                    e
                }
            })?;
            Ok::<_, anyhow::Error>((Arc::new(scene), missing, geometry))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if ticket.strong_count() == 0 || this.page != Page::Rack {
                    return;
                }
                match result {
                    Ok((mesh, missing, geometry)) => {
                        this.planner.spatial.geometry = Some(geometry);
                        this.planner.spatial.missing = missing;
                        let missing = this.planner.spatial.missing.len();
                        if missing > 0 {
                            this.planner.error = Some(format!(
                                "{missing} devices have no matching model and are omitted in 3D."
                            ));
                        }
                        this.explorer.set_rack(mesh);
                        this.render_model(cx);
                    }
                    Err(e) => {
                        this.close_rack_scene(cx);
                        this.rack_front(cx);
                        this.planner.error = Some(format!("3D unavailable · {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
