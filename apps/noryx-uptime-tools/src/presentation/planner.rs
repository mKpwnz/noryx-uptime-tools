//! A design library independent from saves and the enabled mod set.
use super::*;
use crate::explorer::{Catalog, Model, studio::Mesh};
use data::{Book, Item};
use std::sync::Arc;
mod data;
mod export;
mod placement;
mod projects;
mod session;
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
}
#[derive(Clone, Default)]
enum SourceFilter {
    #[default]
    All,
    Only(BTreeSet<String>),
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
pub(super) struct Planner {
    book: Book,
    stage: Stage,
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
    project: Option<usize>,
    folder: Option<usize>,
    creating: Option<Create>,
    default_pending: bool,
    sources_open: bool,
    pub(super) placement_beta: Option<bool>,
    placement: placement::State,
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
    category: Option<&'static str>,
    preload: Vec<Item>,
    front_width: u32,
    source_filter: SourceFilter,
    collapsed: BTreeSet<u8>,
    live: bool,
    settings: Option<u8>,
    last_placed: Option<u8>,
    list: Vec<Product>,
    cassette_price: Option<i64>,
    ready: bool,
    pending: bool,
    preload_total: usize,
    epoch: u64,
    scene_ticket: Arc<()>,
    fronts: BTreeMap<Item, Option<Arc<RenderImage>>>,
    selected: Option<Item>,
    moving: Option<u8>,
    presets: bool,
    confirm: bool,
    error: Option<String>,
    locked: Option<String>,
    scene: bool,
    labels: bool,
    scroll: [scrollbars::ScrollState; 5],
}
impl Planner {
    pub fn new(cx: &mut Context<Manager>) -> Self {
        let search = cx.new(|cx| {
            input::TextInput::new(cx, "").with_placeholder("Search devices, mods or ports…")
        });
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
            book: Book::default(),
            stage: Stage::Projects,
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
            folder_name: cx
                .new(|cx| input::TextInput::new(cx, "").with_placeholder("Project or folder name")),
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
            category: None,
            preload: Vec::new(),
            front_width: 896,
            source_filter: SourceFilter::All,
            collapsed: Default::default(),
            live: false,
            settings: None,
            last_placed: None,
            list: vec![],
            cassette_price: None,
            ready: false,
            pending: false,
            preload_total: 0,
            epoch: 0,
            scene_ticket: Arc::new(()),
            fronts: Default::default(),
            selected: None,
            moving: None,
            presets: false,
            confirm: false,
            error: None,
            locked: None,
            scene: false,
            labels: true,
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
                "Matching source or version missing. Refresh the catalog or restore the original pack.",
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
    fn results(&self) -> Vec<&Product> {
        self.list
            .iter()
            .filter(|p| {
                self.source_filter.contains(&p.item.origin())
                    && self.category.is_none_or(|k| k == p.model.category)
                    && self.query.split_whitespace().all(|q| p.search.contains(q))
            })
            .collect()
    }
    fn find(&self, key: &Item) -> Option<&Model> {
        let mut base = key.clone();
        base.cassettes = 0;
        self.list.iter().find(|p| p.item == base).map(|p| &p.model)
    }
    fn clear(&mut self, cx: &mut Context<Manager>) {
        self.epoch += 1;
        self.pending = false;
        self.preload.clear();
        self.preload_total = 0;
        for image in std::mem::take(&mut self.fronts).into_values().flatten() {
            cx.drop_image(image, None);
        }
    }
    fn reset_pick(&mut self) {
        self.project_menu = None;
        self.creating = None;
        self.issues = false;
        self.export_dialog = false;
        self.sources_open = false;
        self.settings = None;
        self.last_placed = None;
        self.menu = None;
        self.selected = None;
        self.moving = None;
        self.presets = false;
        self.confirm = false;
        self.error = None;
    }
    fn change(&mut self, f: impl FnOnce(&mut Book) -> Result<()>) -> Result<()> {
        anyhow::ensure!(self.locked.is_none(), "The design library is read-only");
        let mut next = self.book.clone();
        f(&mut next)?;
        if self.book != next {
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
            .map(|item| f64::from(item.height))
            .sum::<f64>();
        self.front_width = (FRONT_PIXELS / (0.104 * units.max(1.)))
            .sqrt()
            .clamp(48., 896.) as u32;
    }
}

impl Manager {
    pub(super) fn open_racks(&mut self, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        if s.path.is_none() {
            let path = crate::platform::data_home().join("NORYX/UptimeTools/rack-designs.json");
            match Book::load(&path) {
                Ok(book) => s.book = book,
                Err(e) => s.locked = Some(format!("Cannot open designs. File preserved. {e}")),
            }
            s.path = Some(path);
            s.title
                .update(cx, |v, cx| v.set_value(&s.book.current().name, cx));
        }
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

        s.source_filter = SourceFilter::All;
        s.collapsed.clear();
        s.scroll[2].scroll_to_start();
        s.category = None;
        s.sources_open = false;
        s.placement = Default::default();
    }
    pub(super) fn prepare_racks(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Rack || self.planner.ready {
            return;
        }
        let Catalog { packages, .. } = &self.explorer.catalog;
        let s = &mut self.planner;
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
        if (s.default_pending || s.resume.is_some()) && s.stage == Stage::Designer {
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
        let mode = s.resume.take().unwrap_or(self.preferences.rack_view);
        if mode != theme::RackView::Layout {
            s.live = mode == theme::RackView::Live;
            self.show_rack_scene(cx);
        }
    }
    fn reset_catalog_scroll(&mut self, cx: &mut Context<Self>) {
        self.planner.collapsed.clear();
        self.planner.scroll[2].scroll_to_start();
        self.rack_front(cx);
        cx.notify();
    }
    fn rack_front(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let s = &mut self.planner;
        if self.page != Page::Rack || !s.ready || s.pending || s.preload.is_empty() {
            return;
        }
        let epoch = s.epoch;
        let width = s.front_width;
        let mut jobs = Vec::new();
        // Submit bounded batches. GPU meshes are discarded after rendering.
        for _ in 0..3 {
            let Some(key) = s.preload.pop() else {
                break;
            };
            let model = s.find(&key).cloned();
            let game = self.discovery.game.clone();
            jobs.push(cx.background_spawn(async move {
                let frame = model.and_then(|m| {
                    let mesh = Mesh::hardware(&m, game.as_deref(), true, key.cassettes).ok()?;
                    let mut frame = mesh.front_at(key.height, width).ok()?;
                    for pixel in frame.pixels_mut() {
                        pixel.0.swap(0, 2);
                    }
                    Some(Arc::new(RenderImage::new(vec![image::Frame::new(frame)])))
                });
                (key, frame)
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
                s.fronts.extend(batch);
                v.rack_front(cx);
            });
        })
        .detach();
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

    fn place_rack(&mut self, u: u8, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        if s.book.current().at(u).is_some_and(|p| p.fixed) {
            s.error = Some(format!("U{u} is fixed by the preset."));
            cx.notify();
            return;
        }
        if let Some(item) = s.selected.clone() {
            let old = s.moving;
            let Some(u) = s.book.current().target(u, item.height, old) else {
                s.error = Some(format!("No free {}U span at U{u}.", item.height));
                cx.notify();
                return;
            };
            self.design_change(cx, |b| b.edit().place(u, item.clone(), old));
            if self.planner.error.is_none() {
                self.planner.last_placed = Some(u);
            }
            if item.tray() && self.planner.error.is_none() {
                self.planner.selected = Some(item);
                self.planner.moving = Some(u);
            } else if old.is_none() {
                self.planner.selected = Some(item);
            }
        } else if let Some(d) = s.book.current().at(u) {
            s.selected = Some(d.item.clone());
            s.moving = Some(d.start);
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

    fn show_rack_scene(&mut self, cx: &mut Context<Self>) {
        if !self.planner.scene {
            self.choose_model(usize::MAX, 0, cx);
        }
        let s = &mut self.planner;
        s.scene_ticket = Arc::new(());
        let ticket = Arc::downgrade(&s.scene_ticket);
        let work = ticket.clone();
        s.scene = true;
        let mut parts: BTreeMap<Item, Vec<u8>> = BTreeMap::new();
        let plan = s
            .preview
            .filter(|_| s.stage == Stage::Projects)
            .and_then(|i| s.book.plans.get(i))
            .unwrap_or_else(|| s.book.current());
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
        let hq = true;
        let game = self.discovery.game.clone();
        let task = cx.background_spawn(async move {
            anyhow::ensure!(work.strong_count() > 0, "Closed preview");
            let game = game.as_deref().ok_or_else(|| {
                anyhow::anyhow!("Choose your Uptime installation in Settings for 3D.")
            })?;
            let mut scene = Mesh::rack(game, size, hq)?;
            let mut missing = 0;
            for (model, slots, mask, height) in parts {
                anyhow::ensure!(work.strong_count() > 0, "Closed preview");
                if let Some(m) = model
                    && let Ok(mesh) = Mesh::hardware(&m, Some(game), hq, mask)
                {
                    scene.mount(mesh, slots, size, height)?;
                } else {
                    missing += slots.len();
                }
            }
            Ok::<_, anyhow::Error>((Arc::new(scene), missing))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if ticket.strong_count() == 0 || this.page != Page::Rack {
                    return;
                }
                match result {
                    Ok((mesh, missing)) => {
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
