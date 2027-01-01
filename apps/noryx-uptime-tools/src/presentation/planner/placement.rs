mod map;
mod source;
use super::*;
use crate::plan::rack::{Changes, Device, Order, Review, Target};
use anyhow::{Context as _, ensure};
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Step {
    #[default]
    Components,
    Permissions,
    Racks,
}
// Keep only display data once the reviewed copy has been consumed.
struct Receipt {
    name: String,
    path: PathBuf,
    balance: i64,
    remaining: i64,
    cost: i64,
    prices: BTreeMap<(u64, u8), i64>,
}
fn balance_text(units: i64) -> String {
    let cents = (i128::from(units) * 100 + i128::from(crate::editor::UNITS) / 2)
        / i128::from(crate::editor::UNITS);
    format!("{}.{:02}", money(Some((cents / 100) as f64)), cents % 100)
}
fn sidebar_width_for_map(window: &Window) -> f32 {
    let width = f32::from(window.viewport_size().width);
    (width * 0.34).clamp(490., 640.).min(width * 0.45)
}
#[derive(Default)]
pub(super) struct State {
    pub busy: bool,
    run: Option<String>,
    candidate: Option<PathBuf>,
    checked: Option<crate::plan::rack::SnapshotCheck>,
    convert_lua: bool,
    source_hash: Option<String>,
    engine: String,
    pub(super) source: Option<PathBuf>,
    focus_targets: bool,
    target_table: bool,
    hash: Option<String>,
    balance: Option<i64>,
    packs: Vec<Pack>,
    changes: Changes,
    approved: bool,
    allow_lua: bool,
    targets: Vec<Target>,
    floor: Option<map::FloorMap>,
    chosen: BTreeSet<u64>,
    step: Step,
    review: Option<Review>,
    message: String,
    receipt: Option<Receipt>,
    details: bool,
    retry: bool,
    save_failed: bool,
    excluded: BTreeSet<u8>,
}
impl State {
    fn highlighted(&self) -> Option<&PathBuf> {
        self.receipt
            .as_ref()
            .map(|r| &r.path)
            .or(self.source.as_ref())
            .or(self.candidate.as_ref())
    }
    fn components(&mut self, source: Option<PathBuf>) {
        *self = Self {
            run: self.run.clone(),
            engine: if self.source == source {
                std::mem::take(&mut self.engine)
            } else {
                String::new()
            },
            source_hash: if self.source == source {
                self.source_hash.take()
            } else {
                None
            },
            source,
            excluded: std::mem::take(&mut self.excluded),
            ..Default::default()
        };
    }
    pub(super) fn preview_visible(&self) -> bool {
        (self.source.is_none() && self.run.is_none())
            || (self.source.is_some() && self.step == Step::Components)
    }
    pub(super) fn skip(&self, start: u8, fixed: bool) -> bool {
        self.source.is_some() && (fixed || self.excluded.contains(&start))
    }
    fn consent(&self) -> bool {
        self.approved && (self.changes.scripts.is_empty() || self.allow_lua)
    }
}
impl Planner {
    pub(in crate::presentation) fn placement_entry<'a>(
        &self,
        saves: &'a [SaveEntry],
    ) -> Option<&'a SaveEntry> {
        let path = self
            .placement
            .candidate
            .as_ref()
            .or(self.placement.source.as_ref())?;
        saves.iter().find(|e| &e.path == path)
    }
    pub(in crate::presentation) fn invalidate_targets(&mut self) {
        self.placement = State::default();
    }
    pub(in crate::presentation) fn filter_placements(&mut self, branch: Option<bool>) {
        if self.placement.busy {
            return;
        }
        self.placement_beta = branch;
        if let Some(id) = &self.placement.run
            && branch.is_some_and(|b| id.starts_with("beta:") != b)
        {
            self.placement = State::default();
        }
        self.scroll[0].scroll_to_start();
    }
    pub(in crate::presentation) fn placing(&self) -> bool {
        self.placement.busy
    }
}
fn matches_run(g: &crate::library::RunGroup, query: &str) -> bool {
    query.is_empty() || {
        let terms = format!("{} {} {}", g.display_name(), g.scenario, g.site).to_lowercase();
        query.split_whitespace().all(|word| terms.contains(word))
    }
}
impl Manager {
    pub(in crate::presentation) fn filter_placement_search(&mut self, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        if s.stage != Stage::Placement || s.placement.busy || s.placement.source.is_some() {
            return;
        }
        let query = s.placement_search.read(cx).value().trim().to_lowercase();
        if let Some(id) = &s.placement.run
            && !crate::library::groups(&self.discovery.saves)
                .iter()
                .any(|g| &g.id == id && matches_run(g, &query))
        {
            s.placement.components(None);
            s.placement.run = None;
        }
        s.scroll[0].scroll_to_start();
        if s.placement.preview_visible() && !s.scene {
            self.show_rack_scene(cx);
        }
        cx.notify();
    }
    pub(in crate::presentation) fn placement_summary_header(&self) -> Div {
        let d = self.planner.book.current();
        let p = &self.planner.placement;
        let count = d
            .devices
            .iter()
            .filter(|v| !v.design_only() && !p.excluded.contains(&v.start))
            .count();
        self.ui
            .label(
                format!(
                    "{}   ·   {}U   ·   {} selected per rack",
                    d.name, d.size, count
                ),
                TEXT,
                FONT_BODY,
            )
            .font_weight(FontWeight::SEMIBOLD)
            .truncate()
    }
    fn select_placement_snapshot(&mut self, source: PathBuf, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        let s = &mut self.planner;
        s.scroll[1].scroll_to_start();
        s.placement.components(Some(source.clone()));
        cx.notify();
        let expected = s.placement.source_hash.clone();
        let engine = s.placement.engine.clone();
        let size = s.book.current().size;
        let devices = match self.order_devices() {
            Ok(d) => d,
            Err(e) => {
                self.planner.placement.message = e.to_string();
                return;
            }
        };
        let Some(game) = self.discovery.game.clone() else {
            self.planner.placement.message = "Choose your Uptime installation in Settings.".into();
            return;
        };
        let progress = self.begin_activity(loading::Operation::RackInspect, cx);
        let serial = self.activity_id;
        let index = self.mod_index.clone();
        let p = &mut self.planner.placement;
        p.busy = true;
        p.message = "Checking snapshot, package versions, hashes and rack space…".into();
        let task = cx.background_spawn(async move {
            let packs = index.read().packs();
            let check = crate::plan::rack::inspect_with_progress(
                &source,
                size,
                &packs,
                &game,
                &devices,
                &|msg| {
                    let _ = progress.try_send(msg.to_owned());
                },
            )
            .and_then(|check| {
                ensure!(
                    expected.as_ref() == Some(&check.hash),
                    "Snapshot changed. Go back and choose it again."
                );
                Ok((map::FloorMap::load(check.plan, &engine)?, check))
            });
            (source, index, packs, check)
        });
        cx.spawn(async move |this, cx| {
            let (source, index, packs, result) = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.activity_id != serial {
                    return;
                }
                this.operation = None;
                this.planner.scroll[1].scroll_to_start();
                let p = &mut this.planner.placement;
                p.busy = false;
                if !Arc::ptr_eq(&index, &this.mod_index) || p.source.as_ref() != Some(&source) {
                    p.message = "The mod list or snapshot changed. Select the snapshot again.".into();
                    cx.notify();
                    return;
                }
                match result {
                    Ok((floor,check)) => {
                        p.floor=Some(floor);
                        p.targets = check.targets;
                        p.step=Step::Permissions;
                        p.hash = Some(check.hash);
                        p.balance = Some(check.balance);
                        p.packs = packs;
                        p.approved = check.changes.lines.is_empty();
                        p.changes = check.changes;
                        p.message = if p.targets.is_empty() {
                            format!("No installed {size}U rack in this snapshot. Choose another snapshot or change the rack height.")
                        } else {
                            String::new()
                        };
                    }
                    Err(e) => p.message = format!("{e:#}"),
                }
                if p.step==Step::Permissions {this.close_rack_scene(cx);}
                cx.notify();
            });
        })
        .detach();
    }
    fn order_devices(&self) -> Result<Vec<Device>> {
        let s = &self.planner;
        let d = s.book.current();
        ensure!(
            s.ready && s.locked.is_none(),
            "Wait for the local hardware catalog."
        );
        ensure!(
            !d.devices.is_empty(),
            "Choose a populated rack design first."
        );
        ensure!(
            d.devices.iter().any(|slot| !slot.design_only()),
            "This design contains only items unavailable for purchase."
        );
        let devices = d
            .devices
            .iter()
            .filter(|slot| !slot.design_only() && !s.placement.excluded.contains(&slot.start))
            .map(|p| {
                let item=&s.resolve_product(&p.item).ok_or_else(||anyhow::anyhow!(
"{} has no unique catalog match. Check its source or exclude this product.",p.item.name))?.item;

                Ok(Device {
                    start: p.start,
                    height: item.height,
                    kind: item.kind.clone(),
                    name: item.name.clone(),
                    sku: item.id.clone(),
                    package: item.source.clone(),
                    version: item.version.clone(),
                    workshop: item.workshop.unwrap_or_default(),
                    cassettes: p.item.cassettes,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        ensure!(!devices.is_empty(), "Choose at least one component.");
        Ok(devices)
    }
    fn order(&self) -> Result<Order> {
        let s = &self.planner;
        let p = &s.placement;
        let d = s.book.current();
        ensure!(p.approved, "Confirm the required mods for this copy first.");
        ensure!(
            p.changes.scripts.is_empty() || p.allow_lua,
            "Allow the listed scripts before reviewing this placement."
        );
        ensure!(
            p.step == Step::Racks
                && !p.chosen.is_empty()
                && p.chosen
                    .iter()
                    .all(|id| p.targets.iter().any(|r| r.id == *id && r.blocked.is_none())),
            "Choose compatible racks"
        );
        Ok(Order {
            allow_lua: p.allow_lua,
            approved: p.changes.clone(),
            source: p.source.clone().context("Select a snapshot")?,
            hash: p.hash.clone().context("Check the snapshot again")?,
            game: self
                .discovery
                .game
                .clone()
                .context("Choose Uptime in Settings")?,
            installed: p.packs.clone(),
            #[cfg(test)]
            cache: self.discovery.saves_dir.join("placement-work"),
            #[cfg(not(test))]
            cache: crate::avatars::cache_directory()
                .context("No work directory")?
                .with_file_name("placement"),
            devices: self.order_devices()?,
            size: d.size,
            racks: p.chosen.clone(),
            title: format!("Rack Studio · {}", d.name),
        })
    }
    fn review_placement(&mut self, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        if !self.planner.placement.target_table {
            return;
        }
        self.planner.placement.focus_targets = false;
        self.planner.placement.target_table = false;
        let order = match self.order() {
            Ok(order) => order,
            Err(e) => {
                self.planner.placement.message = e.to_string();
                cx.notify();
                return;
            }
        };
        let progress = self.begin_activity(loading::Operation::RackReview, cx);
        let serial = self.activity_id;
        let p = &mut self.planner.placement;
        p.busy = true;
        p.allow_lua = false;
        p.message = "Simulating placement in a temporary copy…".into();
        p.details = false;
        p.save_failed = false;
        let task = cx.background_spawn(async move {
            order.review_with_progress(&|message| {
                let _ = progress.try_send(message.to_owned());
            })
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.activity_id != serial {
                    return;
                }
                this.operation = None;
                let p = &mut this.planner.placement;
                p.busy = false;
                match result {
                    Ok(r) => {
                        p.review = Some(r);
                        p.message.clear();
                    }
                    Err(e) => {
                        p.message = format!("{e:#}");
                        p.retry = true;
                    }
                }
                this.planner.scroll[1].scroll_to_start();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn save_placement(&mut self, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        let p = &mut self.planner.placement;
        let Some(review) = p.review.take() else {
            return;
        };
        p.busy = true;
        let (balance, remaining, cost, prices) = (
            review.balance,
            review.remaining,
            review.cost,
            review.prices.clone(),
        );
        p.message = "Creating a separate snapshot and verified backup…".into();
        let progress = self.begin_activity(loading::Operation::RackSave, cx);
        let serial = self.activity_id;
        let task = cx.background_spawn(async move {
            review.publish_with_progress(&|message| {
                let _ = progress.try_send(message.to_owned());
            })
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.activity_id != serial {
                    return;
                }
                this.operation = None;
                this.planner.scroll[1].scroll_to_start();
                let p = &mut this.planner.placement;
                p.busy = false;
                match result {
                    Ok(path) => {
                        let mut entry = discovery::external_save(path);
                        entry.modded = Some(true);
                        p.message.clear();
                        p.run = Some(entry.run_key());
                        p.receipt = Some(Receipt {
                            name: entry.name.clone(),
                            path: entry.path.clone(),
                            balance,
                            remaining,
                            cost,
                            prices,
                        });
                        this.discovery.saves.insert(0, entry);
                        this.planner.scroll[3].scroll_to_start();
                    }
                    Err(e) => {
                        p.message = format!("{e:#}");
                        p.retry = true;
                        p.save_failed = true;
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn placement_summary(&self, window: &Window, footer: Option<Div>, cx: &Context<Self>) -> Div {
        let s = &self.planner;
        let ui = self.ui;
        let design = s.book.current();
        let review = s.placement.review.as_ref();
        let height = f32::from(window.viewport_size().height);
        let pitch = 36.;
        let mut rows = div()
            .id("purchase-units")
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .w_full();
        let p = &s.placement;
        let editing = p.step == Step::Components && !p.busy && p.receipt.is_none();
        let mut subtotal = 0i64;
        let mut unpriced = 0;
        let mut products = std::collections::BTreeMap::new();
        for u in (1..=design.size).rev() {
            let slot = design.at(u);
            let start = slot.map_or(u, |entry| entry.start);
            if slot.is_some_and(|entry| start + entry.item.height - 1 != u) {
                continue;
            }
            let mut row = div()
                .flex()
                .flex_none()
                .w_full()
                .h(px(pitch * f32::from(u + 1 - start) - 3.))
                .mb(px(3.))
                .items_center()
                .rounded_sm()
                .bg(ui.rgb(SURFACE))
                .child(self.rack_scale(start, u, false, "order-left"));
            if let Some(slot) = slot {
                let item = &s.current_item(&slot.item).ordered();
                let skip = slot.design_only() || p.excluded.contains(&start);
                let mut record = |unit: Option<i64>, kept: bool, qty: i64| {
                    let reason = if kept {
                        Some("Already installed. No purchase needed.")
                    } else {
                        s.issue(slot).filter(|_| unit.is_none())
                    };
                    if !skip && !kept {
                        if let Some(price) = unit {
                            subtotal = subtotal.saturating_add(price.saturating_mul(qty));
                        } else {
                            unpriced += qty;
                        }
                    }
                    *products
                        .entry((item.clone(), slot.design_only(), unit, kept, reason, skip))
                        .or_insert(0i64) += qty;
                };
                if let Some(r) = review {
                    for &id in &p.chosen {
                        let price = r.prices.get(&(id, start)).copied();
                        let kept = p
                            .targets
                            .iter()
                            .any(|t| t.id == id && t.matched.contains(&start));
                        record(price, kept, 1);
                    }
                } else {
                    record(if skip { None } else { s.unit_cost(slot) }, false, 1);
                }
                let view = s
                    .front_image(item, s.find(item).is_some(), ui)
                    .id(("placement-device", start as usize))
                    .debug_selector(move || format!("placement-face-{start}"))
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .when(skip, |v| v.opacity(0.35))
                    .when(editing && !slot.design_only(), |v| {
                        v.cursor_pointer().on_click(cx.listener(move |v, _, _, cx| {
                            let state = &mut v.planner.placement;
                            if !state.excluded.remove(&start) {
                                state.excluded.insert(start);
                            }
                            state.message.clear();
                            v.show_rack_scene(cx);
                            cx.notify();
                        }))
                    })
                    .child(
                        div()
                            .absolute()
                            .left_1()
                            .top(px(7.))
                            .bg(rgba(0x000000cc))
                            .rounded_sm()
                            .px_1()
                            .child(ui.label(slot.label().to_owned(), TEXT, FONT_SMALL)),
                    );
                row = row.child(view);
            } else {
                row = row.child(div().flex_1());
            }
            rows = rows.child(row.child(self.rack_scale(start, u, false, "order-right")));
        }
        let rack = div()
            .flex()
            .flex_col()
            .flex_none()
            .debug_selector(|| "placement-rack".into())
            .w(px(if f32::from(window.viewport_size().width) < 1440. {
                300.
            } else {
                456.
            }))
            .when(editing, |v| v.flex_1().min_h_0())
            .when(!editing, |v| {
                v.h(px((height - 370.)
                    .max(216.)
                    .min(36. * f32::from(design.size) + 16.)))
            })
            .bg(ui.rgb(BG))
            .rounded_md()
            .p_2()
            .child(s.scroll[4].view(ui.0, scrollbars::Area::RecordFields, rows));
        let mut list = div()
            .flex()
            .flex_col()
            .min_w_0()
            .flex_1()
            .gap_1()
            .debug_selector(|| "placement-products".into())
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .pb_1()
                    .child(
                        ui.label("Products", TEXT, FONT_TITLE)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(ui.badge(products.len().to_string(), false))
                    .child(div().flex_1())
                    .child(ui.meta("Line total")),
            );
        for (i, ((item, design_only, unit, kept, reason, skip), count)) in
            products.into_iter().enumerate()
        {
            let line = unit.and_then(|v| v.checked_mul(count));
            let status = if kept {
                "Kept"
            } else if design_only {
                "Design only"
            } else if skip {
                "Excluded"
            } else {
                "Unpriced"
            };
            let source = if item.source == "Vanilla" {
                "Vanilla".into()
            } else {
                format!("{} v{}", pretty_id(&item.source), item.version)
            };
            let source = if item.tray() {
                format!(
                    "{source}   ·   {} × 8 LC (one included)",
                    item.cassettes.count_ones()
                )
            } else {
                source
            };
            let detail = match unit {
                Some(v) => format!("{source}   ·   {} each", cost_text(v)),
                None => format!("{source}   ·   {}", item.kind),
            };
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .p_2()
                    .rounded_md()
                    .bg(ui.rgb(SURFACE))
                    .debug_selector(move || format!("placement-product-{i}"))
                    .when(editing && !design_only, |v| {
                        let keys = design
                            .devices
                            .iter()
                            .filter(|slot| {
                                !slot.design_only()
                                    && s.current_item(&slot.item).ordered() == item
                                    && p.excluded.contains(&slot.start) == skip
                            })
                            .map(|d| d.start)
                            .collect::<Vec<_>>();
                        v.child(
                            noryx_ui::catalog::controls::checkbox::Checkbox::new((
                                "include-product",
                                i,
                            ))
                            .checked(!skip)
                            .debug_selector(move || format!("include-product-{i}"))
                            .on_click(cx.listener(
                                move |v, on, _, cx| {
                                    let state = &mut v.planner.placement;
                                    for u in &keys {
                                        if *on {
                                            state.excluded.remove(u);
                                        } else {
                                            state.excluded.insert(*u);
                                        }
                                    }
                                    state.message.clear();
                                    v.show_rack_scene(cx);
                                    cx.notify();
                                },
                            )),
                        )
                    })
                    .child(
                        div()
                            .flex_none()
                            .w(px(34.))
                            .child(ui.badge(format!("{count}×"), false)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                ui.label(item.name.clone(), TEXT, FONT_BODY)
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(ui.label(detail, MUTED, FONT_SMALL))
                            .when_some(reason, |v, why| {
                                v.child(ui.label(why, ACCENT_TEXT, FONT_SMALL))
                            }),
                    )
                    .child(
                        ui.label(
                            line.map_or_else(|| status.to_owned(), cost_text),
                            if line.is_some() { TEXT } else { ACCENT_TEXT },
                            FONT_BODY,
                        )
                        .flex_none(),
                    ),
            );
        }
        let amount = review.map_or_else(
            || {
                if unpriced == 0 {
                    format!("Estimate   ·   {}", cost_text(subtotal))
                } else {
                    format!(
                        "Estimate   ·   {}   ·   {unpriced} not priced",
                        cost_text(subtotal)
                    )
                }
            },
            |r| format!("Total   ·   {}", cost_text(r.cost)),
        );
        if editing {
            return div().flex().gap_2().min_h_0().flex_1()
                .child(div().debug_selector(||"placement-3d".into()).flex().flex_col().min_w_0().w(relative(0.28)).flex_none().child(self.rack_viewport(cx)))
                .child(ui.island().flex().flex_col().p_2().child(rack))
.child(div().flex().flex_col().gap_2().flex_1().min_w_0()
.child(ui.island().flex().flex_col().gap_2().flex_1().min_h_0().p_3()
.child(ui.label(amount,TEXT,FONT_TITLE).font_weight(FontWeight::SEMIBOLD))
.child(ui.meta("Select products or individual units in the layout. Design-only slots stay untouched."))
.child(s.scroll[1].view(ui.0,scrollbars::Area::RecordFields,div().id("purchase-products").overflow_y_scroll().child(list))))
.children(footer));
        }
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        ui.label(design.name.clone(), TEXT, FONT_TITLE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate(),
                    )
                    .child(ui.meta(format!(
                        "{} / {}U   ·   {} devices",
                        design.used(),
                        design.size,
                        design.devices.len()
                    )))
                    .child(div().flex_1())
                    .child(
                        ui.label(amount, TEXT, FONT_BODY)
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .when(f32::from(window.viewport_size().width) < 1300., |v| {
                        v.flex_col()
                    })
                    .child(rack)
                    .child(list),
            )
    }
    pub(super) fn placement_library(&self, window: &Window, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let p = &s.placement;
        if p.source.is_some() {
            return self.placement_view(window, cx);
        }
        let card = |key: String, entry: noryx_uptime_ui::EntryCard, selected: bool, beta: bool| {
            let title = entry.title.trim_start_matches("[BETA] ").to_string();
            ui.selection(SharedString::from(key), selected)
                .flex_none()
                .flex()
                .flex_col()
                .px_3()
                .py_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            ui.label(title, TEXT, FONT_BODY)
                                .font_weight(FontWeight::SEMIBOLD)
                                .min_w_0()
                                .flex_1(),
                        )
                        .when(beta, |v| v.child(ui.badge("Beta", true)))
                        .child(ui.label(entry.balance, TEXT, FONT_META).flex_none()),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .items_center()
                        .child(ui.meta(entry.subtitle).flex_1().truncate())
                        .when_some(entry.corner_badge, |v, b| v.child(ui.meta(b))),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .items_center()
                        .child(
                            ui.meta(entry.detail.unwrap_or_default())
                                .flex_1()
                                .truncate(),
                        )
                        .child(ui.label(
                            entry.badge,
                            if entry.badge_accent {
                                ACCENT_TEXT
                            } else {
                                MUTED
                            },
                            FONT_SMALL,
                        )),
                )
        };
        let mut runs = div()
            .id("purchase-runs")
            .debug_selector(|| "placement-runs".into())
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1();
        let query = s.placement_search.read(cx).value().trim().to_lowercase();
        let mut groups = crate::library::groups(&self.discovery.saves);
        groups.retain(|g| {
            s.placement_beta
                .is_none_or(|b| g.id.starts_with("beta:") == b)
                && matches_run(g, &query)
        });
        if groups.is_empty() {
            runs = runs.child(ui.meta(if query.is_empty() {
                "No savegames found."
            } else {
                "No matching savegames."
            }));
        }
        for (i, g) in groups.iter().enumerate() {
            let id = g.id.clone();
            runs = runs.child(
                card(
                    format!("rack-run-{i}"),
                    super::super::library_view::run_entry(g),
                    p.run.as_ref() == Some(&id),
                    id.starts_with("beta:"),
                )
                .debug_selector(move || format!("rack-run-{i}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.planner.placement.busy
                        && this.planner.placement.run.as_ref() != Some(&id)
                    {
                        this.close_rack_scene(cx);
                        this.planner.placement = State {
                            run: Some(id.clone()),
                            excluded: std::mem::take(&mut this.planner.placement.excluded),
                            ..Default::default()
                        };
                        this.planner.scroll[3].scroll_to_start();
                        this.planner.scroll[1].scroll_to_start();
                        cx.notify();
                    }
                })),
            );
        }
        let mut snapshots = div()
            .id("purchase-snapshots")
            .debug_selector(|| "placement-snapshots".into())
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1();
        let mut count = 0;
        for (i, e) in self
            .discovery
            .saves
            .iter()
            .enumerate()
            .filter(|(_, e)| p.run.as_ref() == Some(&e.run_key()))
        {
            let path = e.path.clone();
            count += 1;
            snapshots = snapshots.child(
                card(
                    format!("rack-snapshot-{i}"),
                    self.snapshot_card(e),
                    p.highlighted() == Some(&path),
                    false,
                )
                .debug_selector(move || format!("rack-snapshot-{i}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.check_placement_source(path.clone(), false, cx);
                })),
            );
        }
        let width = (f32::from(window.viewport_size().width) - 16.).min(1440.);
        let heading = |title| {
            ui.label(title, TEXT, FONT_TITLE)
                .font_weight(FontWeight::SEMIBOLD)
                .flex_none()
        };
        let panel = || {
            ui.island()
                .flex()
                .flex_col()
                .min_h_0()
                .min_w_0()
                .px_3()
                .pb_3()
        };
        let header = || div().flex().items_center().gap_2().flex_none().h(px(48.));
        let left = panel()
            .w(px((width * 0.34).clamp(320., 480.)))
            .flex_none()
            .child(
                header()
                    .child(heading("Savegames"))
                    .child(div().flex_1())
                    .child(div().w(px(196.)).child(self.branch_buttons(true, cx))),
            )
            .child(
                div()
                    .mb_2()
                    .h(px(32.))
                    .flex_none()
                    .debug_selector(|| "placement-search".into())
                    .child(s.placement_search.clone()),
            )
            .child(s.scroll[0].view(ui.0, scrollbars::Area::Summary, runs));
        let columns = div().flex().gap_2().min_h_0().flex_1().child(left);
        let Some(group) = groups.iter().find(|g| Some(&g.id) == p.run.as_ref()) else {
            let d = s.book.current();
            return columns.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .gap_2()
                    .debug_selector(|| "placement-overview".into())
                    .child(self.rack_viewport(cx))
                    .child(
                        ui.island()
                            .flex()
                            .items_center()
                            .p_3()
                            .gap_2()
                            .flex_none()
                            .child(
                                ui.label(d.name.clone(), TEXT, FONT_TITLE)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .min_w_0()
                                    .truncate(),
                            )
                            .child(
                                ui.meta(format!("{} / {}U occupied", d.used(), d.size))
                                    .flex_none(),
                            )
                            .child(div().flex_1())
                            .child(ui.meta("Choose a savegame to see its snapshots.")),
                    ),
            );
        };
        if count == 0 {
            snapshots = snapshots.child(ui.meta("No snapshots found for this savegame."));
        }
        let list = panel()
            .flex_1()
            .child(
                header()
                    .child(heading("Snapshots"))
                    .child(
                        ui.meta(group.name.trim_start_matches("[BETA] ").to_owned())
                            .flex_1()
                            .truncate(),
                    )
                    .child(ui.badge(count.to_string(), false)),
            )
            .child(s.scroll[3].view(ui.0, scrollbars::Area::Components, snapshots));
        columns.child(self.snapshot_picker(count, list, cx))
    }
    fn placement_bill(
        &self,
        balance: i64,
        remaining: i64,
        cost: i64,
        prices: &BTreeMap<(u64, u8), i64>,
        saved: bool,
    ) -> Div {
        let ui = self.ui;
        let p = &self.planner.placement;
        let mut rows = div().flex().flex_col().gap_1();
        let mut total = 0;
        for t in p.targets.iter().filter(|t| p.chosen.contains(&t.id)) {
            let mut count = 0;
            let mut amount = 0;
            for (&(_, start), price) in prices.range((t.id, 0)..=(t.id, u8::MAX)) {
                if !t.matched.contains(&start) {
                    count += 1;
                    amount += price;
                }
            }
            total += count;
            let mut detail = format!(
                "{count} new {}   ·   AZ {}   ·   {}U",
                if count == 1 { "device" } else { "devices" },
                t.az,
                t.size
            );
            if !t.kept.is_empty() {
                detail.push_str(&format!("   ·   {} kept", t.kept.len()));
            }
            rows = rows.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded_md()
                    .p_2()
                    .bg(ui.rgb(SURFACE))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                ui.label(format!("{}   #{}", t.name, t.id), TEXT, FONT_BODY)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate(),
                            )
                            .child(ui.meta(detail)),
                    )
                    .child(ui.label(cost_text(amount), TEXT, FONT_BODY)),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(ui.stat_panels([
                ("Available at checkout", balance_text(balance)),
                (
                    if saved { "Paid" } else { "Hardware cost" },
                    cost_text(cost),
                ),
                (
                    if saved {
                        "New balance"
                    } else {
                        "Balance after purchase"
                    },
                    balance_text(remaining),
                ),
            ]))
            .child(
                ui.label(
                    format!(
                        "{}   ·   {} {}   ·   {total} new {}",
                        if saved {
                            "Installed"
                        } else {
                            "Verified layout"
                        },
                        p.chosen.len(),
                        if p.chosen.len() == 1 { "rack" } else { "racks" },
                        if total == 1 { "device" } else { "devices" }
                    ),
                    TEXT,
                    FONT_TITLE,
                )
                .font_weight(FontWeight::SEMIBOLD)
                .mt_2(),
            )
            .child(rows)
            .when(!p.changes.lines.is_empty(), |v| {
                v.child(ui.meta(if saved {
                    "Mod changes applied"
                } else {
                    "Mod changes in the new snapshot"
                }))
                .children(
                    p.changes
                        .lines
                        .iter()
                        .map(|line| ui.label(line.clone(), TEXT, FONT_META)),
                )
            })
    }
    fn placement_consent(&self, retry: bool, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let p = &self.planner.placement;
        let heading = if retry {
            "Allow scripts for another check"
        } else {
            "Snapshot scripts"
        };
        let explanation = if retry {
            "Each check uses a fresh temporary copy. Your rack selection is still here."
        } else {
            "Uptime runs these Lua mods in a temporary copy to simulate placement and test reloading. Only allow mods you trust."
        };
        div()
            .flex()
            .flex_col()
            .p_3()
            .gap_1()
            .rounded_md()
            .bg(ui.rgb(SURFACE))
            .mb_2()
            .child(ui.label(heading, TEXT, FONT_TITLE))
            .child(ui.meta(explanation))
            .children(
                p.changes
                    .scripts
                    .iter()
                    .map(|line| ui.label(line.clone(), TEXT, FONT_BODY)),
            )
            .child(
                noryx_ui::catalog::controls::checkbox::Checkbox::new("placement-lua")
                    .debug_selector(|| "placement-lua".into())
                    .checked(p.allow_lua)
                    .label("Allow Lua for this check")
                    .on_click(cx.listener(|v, checked, _, cx| {
                        v.planner.placement.allow_lua = *checked;
                        cx.notify();
                    })),
            )
    }
    fn target_table(&self, summary: String, window: &Window, cx: &Context<Self>) -> Div {
        let p = &self.planner.placement;
        let ui = self.ui;
        let row = |az: String, name: String, position: String, height: String| {
            div()
                .flex()
                .items_center()
                .p_2()
                .gap_2()
                .child(ui.meta(az).w(px(60.)))
                .child(
                    ui.label(name, TEXT, FONT_BODY)
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                )
                .child(ui.meta(position).w(px(182.)))
                .child(ui.meta(height).w(px(52.)))
        };
        let mut rows = div()
            .id("rack-summary-rows")
            .overflow_y_scroll()
            .max_h(px(f32::from(window.viewport_size().height) * 0.43));
        if let Some(map) = &p.floor {
            for t in p.targets.iter().filter(|t| p.chosen.contains(&t.id)) {
                rows = rows.child(
                    row(
                        format!("AZ {}", t.az),
                        format!("{}  #{}", t.name, t.id),
                        map.position(t),
                        format!("{}U", t.size),
                    )
                    .bg(ui.rgb(SURFACE))
                    .rounded_sm()
                    .mb_1(),
                );
            }
        }
        div().child(Self::rack_modal(window,ui.island().w(px(710.)).max_w_full().p_4().flex().flex_col().gap_2().shadow_lg()
                .debug_selector(||"rack-summary".into())
                .child(ui.label("Review destination racks",TEXT,FONT_HEADING))
                .child(ui.meta("The next step simulates the purchase in a temporary copy. Nothing will be charged or saved."))
                .child(row("Zone".into(),"Rack".into(),"Position".into(),"Size".into()))
                .child(rows)
                .child(div().flex().items_center().gap_2().mt_2().child(ui.meta(summary).flex_1())
                    .child(ui.button("close-summary","Back to map",false,true).debug_selector(||"close-summary".into())
                        .on_click(cx.listener(|v,_,_,cx|{v.planner.placement.target_table=false;cx.notify();})))
                    .child(ui.button("review-placement","Check fit & cost",true,p.consent() && !p.chosen.is_empty())
                        .debug_selector(||"review-placement".into()).on_click(cx.listener(|v,_,_,cx|v.review_placement(cx)))))))
    }
    pub(super) fn placement_steps(&self, window: &Window) -> Div {
        let ui = self.ui;
        let p = &self.planner.placement;
        let mut steps = div().flex().items_center().gap_2().flex_none();
        let saved = p.receipt.is_some();
        let phase = if p.source.is_none() {
            0
        } else if saved || p.review.is_some() {
            4
        } else {
            match p.step {
                Step::Components => 1,
                Step::Permissions => 2,
                Step::Racks => 3,
            }
        };
        let compact = f32::from(window.viewport_size().width) < 1150.;
        for (n, title) in [
            "Snapshot",
            "Components",
            "Permissions",
            "Racks",
            if saved { "Saved" } else { "Confirm" },
        ]
        .into_iter()
        .enumerate()
        {
            if compact && n != phase {
                continue;
            }
            if compact {
                steps = steps.child(ui.meta(format!("{} of 5", phase + 1)));
            } else if n > 0 {
                steps = steps.child(ui.meta("›"));
            }
            let active = n == phase;
            let complete = n < phase || saved;
            let color = if active || complete {
                ACCENT_TEXT
            } else {
                MUTED
            };
            steps = steps.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .size(px(22.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(if active {
                                ui.rgb(ACCENT).opacity(0.20)
                            } else {
                                ui.rgb(SURFACE)
                            })
                            .when(complete, |v| {
                                v.child(
                                    svg()
                                        .path(noryx_ui::icons::IconName::Check.path())
                                        .size(px(14.))
                                        .text_color(ui.rgb(color)),
                                )
                            })
                            .when(!complete, |v| {
                                v.child(ui.label((n + 1).to_string(), color, FONT_SMALL))
                            }),
                    )
                    .child(
                        ui.label(title, if active { TEXT } else { MUTED }, FONT_META)
                            .font_weight(if active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            }),
                    ),
            );
        }
        if phase < 4
            && let Some(balance) = p.balance
        {
            steps = steps
                .child(div().flex_1())
                .child(ui.meta(format!("Available   ·   {}", balance_text(balance))));
        }
        steps
    }
    fn placement_view(&self, window: &Window, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let p = &s.placement;
        let page = div().flex().flex_col().min_h_0().min_w_0().flex_1().gap_2();
        let mut body = div().id("purchase-list");
        if !p.busy && !p.message.is_empty() {
            let (title, hint) = match p.step {
                Step::Components => (
                    "Snapshot check failed",
                    "Check the snapshot and required mods before continuing.",
                ),
                Step::Permissions => (
                    "No installed rack found",
                    "Choose another snapshot or adjust your rack design.",
                ),
                Step::Racks if p.save_failed => (
                    "Could not finish saving",
                    "Check the destination before retrying. Your original snapshot is unchanged.",
                ),
                Step::Racks => (
                    "Placement check failed",
                    "Nothing was charged or saved. The selected racks are unchanged.",
                ),
            };
            body = body.child(
                self.error_panel(title, &p.message, hint, cx)
                    .when(p.step == Step::Racks, |panel| {
                        panel.child(
                            div().flex().child(
                                ui.button(
                                    "restart-check",
                                    "Recheck snapshot & permissions",
                                    false,
                                    true,
                                )
                                .debug_selector(|| "restart-check".into())
                                .on_click(cx.listener(
                                    |v, _, _, cx| {
                                        if let Some(source) = v.planner.placement.source.clone() {
                                            v.select_placement_snapshot(source, cx);
                                        }
                                    },
                                )),
                            ),
                        )
                    })
                    .mb_3(),
            );
        }
        let mut footer = ui.island().flex().flex_none().items_center().p_3().gap_2();

        if p.busy {
            footer = footer.child(ui.meta("Your original snapshot stays unchanged."));
        } else if let Some(result) = &p.receipt {
            let path = result.path.clone();
            let filename = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let run = self
                .discovery
                .saves
                .iter()
                .find(|e| e.path == path)
                .map(|e| e.thread_name.clone())
                .unwrap_or_default();
            body=body.child(div().debug_selector(||"placement-complete".into()).flex().flex_col().gap_2()
                .child(div().flex().gap_2().items_center()
                    .child(svg().path(noryx_ui::icons::IconName::CheckmarkCircle02.path()).size(px(26.)).text_color(ui.rgb(ACCENT_TEXT)))
                    .child(ui.label("Snapshot created",TEXT,FONT_HEADING).font_weight(FontWeight::SEMIBOLD)))
                .child(ui.meta("The original is unchanged. Load the new snapshot in Uptime to use this layout."))
                .child(div().rounded_md().bg(ui.rgb(ACCENT).opacity(0.12)).p_3().flex().flex_col().gap_1()
                    .child(ui.meta(run))
                    .child(ui.label(result.name.clone(),TEXT,FONT_SECTION).font_weight(FontWeight::SEMIBOLD))
                    .child(ui.meta(filename)))
                .child(self.placement_bill(result.balance,result.remaining,result.cost,&result.prices,true))
                .child(ui.meta("Original backup verified   ·   Purchase receipt saved")));
            footer = footer
                .child(
                    ui.button("placement-reveal", "Show in folder", false, true)
                        .debug_selector(|| "placement-reveal".into())
                        .on_click(cx.listener(move |_, _, _, cx| cx.reveal_path(&path))),
                )
                .child(div().flex_1())
                .child(
                    ui.button("placement-finish", "Back to projects", true, true)
                        .debug_selector(|| "placement-finish".into())
                        .on_click(cx.listener(|v, _, _, cx| v.rack_stage(Stage::Projects, cx))),
                );
        } else if let Some(review) = &p.review {
            let source = s
                .placement_entry(&self.discovery.saves)
                .map(|e| e.name.as_str())
                .unwrap_or("Selected snapshot");
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .debug_selector(|| "placement-confirm".into())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                ui.label("Confirm placement", TEXT, FONT_HEADING)
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(ui.badge("Preview only", true)),
                    )
                    .child(ui.meta("Fit and prices verified. Nothing has been saved or charged."))
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .items_center()
                            .bg(ui.rgb(SURFACE))
                            .rounded_md()
                            .p_3()
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .child(ui.meta("Original · unchanged"))
                                    .child(ui.label(source.to_owned(), TEXT, FONT_BODY).truncate()),
                            )
                            .child(
                                svg()
                                    .path(noryx_ui::icons::IconName::ChevronRight.path())
                                    .size(px(16.))
                                    .text_color(ui.rgb(MUTED)),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .child(ui.meta("New modded snapshot"))
                                    .child(
                                        ui.label(review.title.clone(), TEXT, FONT_BODY).truncate(),
                                    ),
                            ),
                    )
                    .child(self.placement_bill(
                        review.balance,
                        review.remaining,
                        review.cost,
                        &review.prices,
                        false,
                    ))
                    .child(
                        div().flex().child(
                            ui.button(
                                "order-details",
                                if p.details {
                                    "Hide components"
                                } else {
                                    "Show components"
                                },
                                false,
                                true,
                            )
                            .debug_selector(|| "order-details".into())
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.planner.placement.details = !v.planner.placement.details;
                                cx.notify();
                            })),
                        ),
                    )
                    .when(p.details, |v| {
                        v.child(self.placement_summary(window, None, cx))
                    }),
            );
            footer = footer
                .child(
                    ui.button("cancel-order", "Back", false, true)
                        .debug_selector(|| "cancel-order".into())
                        .on_click(cx.listener(|v, _, _, cx| {
                            let p = &mut v.planner.placement;
                            p.review = None;
                            p.message.clear();
                            p.retry = true;
                            v.planner.scroll[1].scroll_to_start();
                            cx.notify();
                        })),
                )
                .child(div().flex_1())
                .child(
                    ui.button(
                        "buy-rack",
                        format!("Buy & create snapshot   ·   {}", cost_text(review.cost)),
                        true,
                        true,
                    )
                    .debug_selector(|| "buy-rack".into())
                    .on_click(cx.listener(|v, _, _, cx| v.save_placement(cx))),
                );
        } else if p.step == Step::Components {
            let count = s
                .book
                .current()
                .devices
                .iter()
                .filter(|d| !d.design_only() && !p.excluded.contains(&d.start))
                .count();
            footer = footer
                .child(
                    ui.button("source-back", "‹ Snapshot", false, true)
                        .debug_selector(|| "source-back".into())
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.close_rack_scene(cx);
                            v.planner.placement.components(None);
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .flex_1()
                        .when(f32::from(window.viewport_size().width) >= 1200., |v| {
                            v.child(ui.meta(format!("{count} devices per rack")))
                        }),
                )
                .child(
                    ui.button(
                        "purchase-scope",
                        "Next · Permissions",
                        true,
                        s.ready && p.source.is_some() && count > 0,
                    )
                    .debug_selector(|| "purchase-scope".into())
                    .on_click(cx.listener(|v, _, _, cx| {
                        if let Some(path) = v.planner.placement.source.clone() {
                            v.select_placement_snapshot(path, cx);
                        }
                    })),
                );
            return page
                .when(!p.message.is_empty(), |el| el.child(body))
                .child(self.placement_summary(window, Some(footer.h(px(56.))), cx));
        } else if p.step == Step::Permissions {
            body=body.child(ui.label("Permissions for the new snapshot",TEXT,FONT_HEADING).mb_2())
                .child(ui.meta("Changes apply to one new snapshot only. Your original and global mod selection stay unchanged.").mb_3());
            if p.changes.cable_advisories > 0 {
                body=body.child(noryx_ui::catalog::controls::alert::Alert::warning("cable-depth",format!("The SDK reports {} shallow cable guides in Rack Utilities. Some MPO cables may bend back on themselves. The package passed validation and placement can continue.",p.changes.cable_advisories)).title("Cable clearance").mb_2());
            }
            if p.changes.lines.is_empty() {
                body = body.child(ui.meta("No mod updates required.").mb_2());
            }
            if p.changes.scripts.is_empty() {
                body = body.child(ui.meta("No Lua scripts required.").mb_2());
            }
            if !p.changes.lines.is_empty() {
                body = body.child(
                    ui.label(
                        if p.approved {
                            "Mod changes approved for this copy"
                        } else {
                            "Required mod changes"
                        },
                        TEXT,
                        FONT_TITLE,
                    )
                    .mb_2(),
                );
                for line in &p.changes.lines {
                    body = body.child(ui.meta(line.clone()).mb_1());
                }
                if p.review.is_none() {
                    body = body.child(
                        ui.button(
                            "placement-mods",
                            if p.approved {
                                "Undo mod changes"
                            } else {
                                "Add / update mods in copy"
                            },
                            !p.approved,
                            true,
                        )
                        .debug_selector(|| "placement-mods".into())
                        .mb_3()
                        .on_click(cx.listener(|this, _, _, cx| {
                            let p = &mut this.planner.placement;
                            p.approved = !p.approved;
                            p.allow_lua = false;
                            cx.notify();
                        })),
                    );
                }
            }
            if !p.changes.scripts.is_empty() {
                body = body.child(self.placement_consent(false, cx));
            }

            footer = footer
                .child(
                    ui.button("components-back", "Back", false, true)
                        .debug_selector(|| "components-back".into())
                        .on_click(cx.listener(|v, _, _, cx| {
                            let p = &mut v.planner.placement;
                            p.components(p.source.clone());
                            v.show_rack_scene(cx);
                            v.planner.scroll[1].scroll_to_start();
                            cx.notify();
                        })),
                )
                .child(div().flex_1())
                .child(
                    ui.button("choose-racks", "Next · Choose racks", true, p.consent())
                        .debug_selector(|| "choose-racks".into())
                        .on_click(cx.listener(|v, _, _, cx| {
                            let p = &mut v.planner.placement;
                            if p.consent() {
                                p.step = Step::Racks;
                                p.retry = false;
                                p.message.clear();
                                v.planner.scroll[1].scroll_to_start();
                                cx.notify();
                            }
                        })),
                );
        } else {
            if !p.targets.is_empty() && p.targets.iter().all(|t| t.blocked.is_some()) {
                body=body.child(div().mb_2().child(noryx_ui::catalog::controls::alert::Alert::warning("no-fit","Hover over a red rack to see why it is blocked. Choose a different snapshot or adjust the design.").title("No compatible rack in this snapshot")));
            }
            let snapshot = s.placement_entry(&self.discovery.saves);
            let mut side = div()
                .id("map-side")
                .overflow_y_scroll()
                .child(ui.label("Destination", TEXT, FONT_TITLE).mb_1())
                .when_some(snapshot, |v, e| {
                    v.child(ui.meta(e.thread_name.clone()))
                        .child(ui.meta(e.name.clone()))
                })
                .child(
                    ui.label(format!("{} selected", p.chosen.len()), TEXT, FONT_SECTION)
                        .mt_4()
                        .mb_2(),
                )
                .when(p.retry && !p.changes.scripts.is_empty(), |el| {
                    el.child(self.placement_consent(true, cx))
                })
                .child(body);
            if let Some(map) = &p.floor {
                let missing = p.targets.iter().filter(|t| t.anchor.is_none()).count();
                if missing > 0 {
                    side = side.child(ui.meta(format!(
                        "{missing} racks have no verified position and cannot be selected."
                    )));
                }
                if p.chosen.is_empty() {
                    side = side.child(
                        ui.meta("Choose green racks on the map. Hover over any slot for details."),
                    );
                }
                for t in p.targets.iter().filter(|t| p.chosen.contains(&t.id)) {
                    side = side.child(
                        div()
                            .bg(ui.rgb(SURFACE))
                            .rounded_md()
                            .p_2()
                            .mb_1()
                            .child(ui.label(format!("{}  #{}", t.name, t.id), TEXT, FONT_BODY))
                            .child(ui.meta(format!(
                                "AZ {}   ·   {}   ·   {}U",
                                t.az,
                                map.position(t),
                                t.size
                            ))),
                    );
                }
            }
            let mut estimate = Some(0i64);
            for t in p.targets.iter().filter(|t| p.chosen.contains(&t.id)) {
                for slot in &s.book.current().devices {
                    if !slot.design_only()
                        && !p.excluded.contains(&slot.start)
                        && !t.matched.contains(&slot.start)
                    {
                        estimate = estimate.and_then(|total| total.checked_add(s.unit_cost(slot)?));
                    }
                }
            }
            let summary = if p.chosen.is_empty() {
                "Select one or more compatible racks.".into()
            } else {
                format!(
                    "{} selected   ·   {}",
                    p.chosen.len(),
                    estimate.map_or_else(
                        || "Total calculated during check".into(),
                        |n| format!("Estimate {}", cost_text(n))
                    )
                )
            };
            footer = footer
                .child(
                    ui.button(
                        "permissions-back",
                        if p.focus_targets {
                            "Edit selection"
                        } else {
                            "Back"
                        },
                        false,
                        true,
                    )
                    .debug_selector(|| "permissions-back".into())
                    .on_click(cx.listener(|v, _, _, cx| {
                        let p = &mut v.planner.placement;
                        if p.focus_targets {
                            p.focus_targets = false;
                            p.target_table = false;
                        } else {
                            p.step = Step::Permissions;
                            p.allow_lua = false;
                            p.message.clear();
                        }
                        v.planner.scroll[1].scroll_to_start();
                        cx.notify();
                    })),
                )
                .child(ui.meta(summary.clone()).flex_1())
                .child(
                    ui.button(
                        "target-next",
                        if p.focus_targets {
                            "Show rack summary"
                        } else {
                            "Review selected racks"
                        },
                        true,
                        s.ready && p.consent() && !p.chosen.is_empty(),
                    )
                    .debug_selector(|| "target-next".into())
                    .on_click(cx.listener(|v, _, _, cx| {
                        let p = &mut v.planner.placement;
                        if p.chosen.is_empty() || !p.consent() {
                            return;
                        }
                        if p.focus_targets {
                            p.target_table = true;
                        } else if let Some(m) = &mut p.floor {
                            m.focus();
                            p.focus_targets = true;
                        }
                        cx.notify();
                    })),
                );
            return page
                .relative()
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .gap_2()
                        .min_h_0()
                        .child(
                            ui.island()
                                .flex()
                                .flex_col()
                                .p_3()
                                .w(px(sidebar_width_for_map(window)))
                                .flex_none()
                                .child(s.scroll[1].view(
                                    ui.0,
                                    scrollbars::Area::RecordFields,
                                    side,
                                )),
                        )
                        .child(self.floor_picker(window, cx)),
                )
                .child(footer)
                .when(p.target_table, |v| {
                    v.child(self.target_table(summary, window, cx))
                });
        }
        page.child(
            ui.island()
                .p_3()
                .min_h_0()
                .flex_1()
                .flex()
                .flex_col()
                .child(s.scroll[1].view(
                    ui.0,
                    scrollbars::Area::RecordFields,
                    body.overflow_y_scroll(),
                )),
        )
        .child(footer)
    }
}
#[cfg(all(test, any(windows, target_os = "linux")))]
mod picker_test {
    use super::{Catalog, Item, Page, PathBuf, Product, Stage, discovery, mod_index};
    #[gpui::test]
    fn placement_responsive_layout(cx: &mut gpui::TestAppContext) {
        use gpui::{IntoElement, point, px, size};
        let (view, cx) = crate::presentation::editor_regression::fixture(cx);
        let mut entry = discovery::external_save("synthetic-layout-only.save".into());
        entry.thread_name = "Long save name with many hardware models and rack designs ".repeat(2);
        entry.name = "Before expansion".into();
        let run = entry.run_key();
        view.update(cx, |v, cx| {
            v.page = Page::Rack;
            v.planner.ready = true;
            v.planner.stage = Stage::Placement;
            v.discovery.saves = vec![entry];
            cx.notify();
        });
        for (width, height) in [(1093., 614.), (1366., 768.), (1920., 1080.), (2560., 1440.)] {
            let dimensions = size(px(width), px(height));
            cx.simulate_resize(dimensions);
            for selected in [false, true] {
                view.update(cx, |v, cx| {
                    v.planner.placement.run = selected.then(|| run.clone());
                    cx.notify();
                });
                for _ in 0..3 {
                    cx.draw(point(px(0.), px(0.)), dimensions, |_, _| {
                        view.clone().into_any_element()
                    });
                    cx.run_until_parked();
                }
                let left = cx.debug_bounds("rack-run-0").unwrap();
                let search = cx.debug_bounds("placement-search").unwrap();
                assert!(search.bottom() < left.top());
                assert!(
                    left.left() >= px(8.)
                        && left.size.width > px(280.)
                        && left.size.width < px(481.),
                    "{left:?}"
                );
                if !selected {
                    assert!(cx.debug_bounds("rack-viewer").is_some());
                    let overview = cx
                        .debug_bounds("placement-overview")
                        .expect("Rack summary before selection");
                    assert!(
                        overview.left() > left.right() && overview.right() <= px(width),
                        "{left:?} {overview:?}"
                    );
                }
                if selected {
                    let right = cx.debug_bounds("rack-snapshot-0").unwrap();
                    assert!(
                        left.right() < right.left()
                            && right.right() <= px(width)
                            && (right.top() - search.top()).abs() < px(2.),
                        "{left:?} {right:?}"
                    );
                }
                assert!(cx.debug_bounds("use-snapshot").is_none());
            }
        }
        view.update(cx, |v, cx| {
            v.planner
                .placement_search
                .update(cx, |input, cx| input.set_value("unmatched-query", cx))
        });
        cx.run_until_parked();
        view.read_with(cx, |v, _| assert!(v.planner.placement.run.is_none()));
    }

    #[gpui::test]
    #[ignore = "Installed catalog and in-memory MPO-T6 fronts"]
    fn tray_summary_cost_and_images(cx: &mut gpui::TestAppContext) {
        use crate::presentation::editor_regression::{draw, fixture};
        let (view, cx) = fixture(cx);
        let game = PathBuf::from(std::env::var("NORYX_TEST_GAME").unwrap());
        let temp = tempfile::tempdir_in(std::env::var("NORYX_TEST_ROOT").unwrap()).unwrap();
        let package = crate::explorer::products::read(&game, temp.path()).unwrap();
        let public = package.pack.manifest.version == "0.2.1";
        let mut installed =
            Catalog::scan(&[std::env::var("NORYX_PREVIEW_PACKS").unwrap().into()]).packages;
        let started = std::time::Instant::now();
        view.update(cx, |v, cx| {
            v.page = Page::Rack;
            v.discovery.game = Some(game);
            v.planner.preview_cache = Some(temp.path().join("previews"));
            v.explorer.catalog.packages.append(&mut installed);
            v.explorer.catalog.packages.push(package);
            v.prepare_racks(cx);
            let s = &mut v.planner;
            if public {
                assert!(!s.list.iter().any(|p| p.item.tray()));
            }
            let mut item = s
                .list
                .iter()
                .find(|p| {
                    if public {
                        p.item.name == "BP_Blank_1U" && p.item.source == "Vanilla"
                    } else {
                        p.item.tray()
                    }
                })
                .unwrap()
                .item
                .clone();
            for (i, bays) in [0, 1, 16, 10, 31].into_iter().enumerate() {
                item.cassettes = if public { 0 } else { bays };
                s.book
                    .edit()
                    .place(1 + i as u8, item.clone(), None)
                    .unwrap();
            }
            assert_eq!(s.estimate(), if public { "$25" } else { "$6,000" });
            v.rack_stage(Stage::Placement, cx);
            v.planner.placement.source = Some("test.save".into());
            assert_eq!(v.order_devices().unwrap().len(), 5);
        });
        draw(&view, cx);
        assert!(cx.debug_bounds("front-progress").is_some());
        assert!(cx.debug_bounds("placement-face-1").is_none());
        cx.run_until_parked();
        draw(&view, cx);
        let available = view.read_with(cx, |v, _| v.planner.backs.len());
        assert_eq!(
            std::fs::read_dir(temp.path().join("previews"))
                .unwrap()
                .count(),
            available
        );
        let warm = std::time::Instant::now();
        view.update(cx, |v, cx| {
            let s = &mut v.planner;
            s.fronts.clear();
            s.backs.clear();
            s.queue_fronts();
            v.rack_front(cx);
        });
        cx.run_until_parked();
        eprintln!(
            "Warm preview load: {:?}, including initial pass: {:?}",
            warm.elapsed(),
            started.elapsed()
        );
        view.read_with(cx, |v, _| {
            let s = &v.planner;
            assert_eq!(s.fronts.len(), s.preload_total);
            assert!(s.preload.is_empty() && !s.pending);
            for (key, image) in &s.fronts {
                if image.is_none() {
                    eprintln!("Missing preview: {}", key.name);
                }
            }
            assert!(
                s.list
                    .iter()
                    .all(|product| s.fronts.contains_key(&product.item))
            );
            let transparent = |img: &std::sync::Arc<gpui::RenderImage>| {
                img.as_bytes(0).unwrap().chunks_exact(4).any(|p| p[3] == 0)
            };
            let fronts = s
                .fronts
                .values()
                .flatten()
                .filter(|img| transparent(img))
                .count();
            let backs = s.backs.values().filter(|img| transparent(img)).count();
            eprintln!("{fronts} fronts and {backs} rear views have transparent pixels");
            assert!(fronts > 0 && backs > 0);
            assert_eq!(s.backs.len(), s.fronts.values().flatten().count());
            eprintln!(
                "{} catalog items, {} fronts, {} available, {} px, {:?}",
                s.list.len(),
                s.fronts.len(),
                s.fronts.values().flatten().count(),
                s.front_width,
                started.elapsed()
            );
            assert_eq!(s.book.current().at(1).unwrap().item.cassettes, 0);
            for d in &s.book.current().devices {
                assert!(s.fronts.get(&d.item.ordered()).is_some_and(Option::is_some));
            }
        });
        assert!(cx.debug_bounds("placement-face-1").unwrap().size.width >= gpui::px(146.));
        if public {
            assert!(cx.debug_bounds("placement-product-0").is_some());
            assert!(cx.debug_bounds("placement-product-1").is_none());
        } else {
            assert!(cx.debug_bounds("placement-product-3").is_some());
        }
        assert!(cx.debug_bounds("placement-product-4").is_none());
    }
    #[gpui::test]
    #[ignore = "Isolated snapshot selector and Workshop hardware validation"]
    fn rack_placement_picker(cx: &mut gpui::TestAppContext) {
        use crate::presentation::editor_regression::{draw, fixture};
        use serde_json::json;
        let (view, cx) = fixture(cx);
        let game = PathBuf::from(std::env::var("NORYX_TEST_GAME").unwrap());
        let root = PathBuf::from(std::env::var("NORYX_PREVIEW_PACKS").unwrap());
        let temp = tempfile::tempdir_in(std::env::var("NORYX_TEST_ROOT").unwrap()).unwrap();
        let mut session = crate::native::Session::start(&game, temp.path()).unwrap();
        session.boot(json!({"site":"small_colo","starting_cash_dollars":100000000.,"difficulty":"normal","lock_churn":false,"tuning":{}}),7).unwrap();
        for id in 3..=4 {
            session
                .send(json!({"Command":{"cmd":{"BuyRack":{"az_id":1}}}}))
                .unwrap();
            assert_eq!(session.take("CommandResult").unwrap()["result"]["ok"], true);
            assert!((0..32).any(|slot| {
                session
                    .send(json!({"Command":{"cmd":{"InstallRack":{"rack_id":id,"slot":slot}}}}))
                    .unwrap();
                session.take("CommandResult").unwrap()["result"]["ok"] == true
            }));
        }
        let file = temp.path().join("initial.save");
        session.save(&file).unwrap();
        drop(session);
        let before = std::fs::read(&file).unwrap();
        eprintln!("Native snapshot format CSIM {}", before[4]);
        let future = temp.path().join("newer.invalid");
        std::fs::write(&future, [b'C', b'S', b'I', b'M', before[4] + 1, 0xc0]).unwrap();
        let err =
            crate::plan::rack::SnapshotCheck::inspect(&game, &future, &[], temp.path(), &|_| {})
                .err()
                .unwrap();
        assert!(err.to_string().contains("Downgrades"));
        let check =
            crate::plan::rack::SnapshotCheck::inspect(&game, &file, &[], temp.path(), &|_| {})
                .unwrap();
        assert_eq!(check.version, check.runner);
        assert!(
            check
                .convert(&game, &file, &[], temp.path(), true, &|_| {})
                .is_err()
        );
        let beta = temp.path().join("branches/beta");
        std::fs::create_dir_all(&beta).unwrap();
        let other = beta.join("other.save");
        std::fs::write(&other, &before).unwrap();
        let bad = temp.path().join("bad.save");
        std::fs::write(&bad, b"bad").unwrap();
        let package = Catalog::scan(std::slice::from_ref(&root))
            .packages
            .into_iter()
            .find(|p| p.pack.manifest.id == "com.noryx.hardware.servers")
            .unwrap();
        let model = package
            .models
            .iter()
            .find(|m| m.category == "Server" && m.units == Some(1))
            .unwrap()
            .clone();
        let item = Item::from(&package, &model).unwrap();
        view.update(cx, |this, cx| {
            this.discovery.game = Some(game);
            this.discovery.mods = vec![root];
            this.discovery.saves_dir = temp.path().to_path_buf();
            this.mod_index = mod_index::CatalogIndex::new(&this.discovery);
            this.discovery.saves = vec![
                discovery::external_save(bad),
                discovery::external_save(file.clone()),
                discovery::external_save(other.clone()),
            ];
            this.page = Page::Rack;
            let s = &mut this.planner;
            s.ready = true;
            s.book.edit().resize(24).unwrap();
            s.book.edit().place(1, item.clone(), None).unwrap();
            s.list.push(Product {
                model,
                item,
                search: String::new(),
            });
            this.rack_stage(Stage::Placement, cx);
        });
        let click = |id: &'static str, cx: &mut gpui::VisualTestContext| {
            let at = cx
                .debug_bounds(id)
                .unwrap_or_else(|| panic!("missing {id}"))
                .center();
            cx.simulate_click(at, gpui::Modifiers::default());
            draw(&view, cx);
            cx.run_until_parked();
            draw(&view, cx);
        };
        draw(&view, cx);
        click("rack-run-0", cx);
        click("rack-snapshot-1", cx);
        assert!(
            view.read_with(cx, |v, _| v.planner.placement.checked.is_some()),
            "{}",
            view.read_with(cx, |v, _| v.planner.placement.message.clone())
        );
        assert!(view.read_with(cx, |v, _| v.planner.placement.source.is_none()));
        click("use-snapshot", cx);
        assert!(cx.debug_bounds("placement-3d").is_some());
        assert!(cx.debug_bounds("placement-target-0").is_none());
        click("include-product-0", cx);
        assert!(view.read_with(cx, |v, _| v.order_devices().is_err()));
        click("include-product-0", cx);
        click("purchase-scope", cx);
        view.read_with(cx, |v, _| {
            let p = &v.planner.placement;
            assert_eq!(
                p.targets.iter().filter(|t| t.blocked.is_none()).count(),
                2,
                "{}",
                p.message
            );
            assert!(p.chosen.is_empty() && p.targets[2].blocked.is_some() && !p.approved);
            assert_eq!(p.source.as_ref(), Some(&file));
        });
        click("placement-mods", cx);
        view.update(cx, |v, cx| {
            v.planner
                .placement
                .changes
                .scripts
                .push("synthetic v1".into());
            cx.notify();
        });
        draw(&view, cx);
        click("placement-lua", cx);
        click("choose-racks", cx);
        let rack = cx.debug_bounds("placement-target-0").unwrap();
        let map = cx.debug_bounds("rack-floor").unwrap();
        let at = rack.center();
        let mods = gpui::Modifiers::default();
        let left = gpui::MouseButton::Left;
        assert!(map.contains(&at) && rack.size.width < gpui::px(40.));
        cx.simulate_mouse_move(at, None, mods);
        cx.run_until_parked();
        draw(&view, cx);
        assert!(
            cx.debug_bounds("rack-map-tooltip").is_some(),
            "map {map:?} rack {rack:?}"
        );
        cx.simulate_event(gpui::ScrollWheelEvent {
            position: at,
            delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(120.))),
            ..Default::default()
        });
        draw(&view, cx);
        cx.run_until_parked();
        draw(&view, cx);
        let zoomed = cx.debug_bounds("placement-target-0").unwrap();
        assert_eq!(map.top(), cx.debug_bounds("rack-floor").unwrap().top());
        assert!(
            zoomed.size.width > rack.size.width && zoomed.contains(&at),
            "{zoomed:?} vs {rack:?}"
        );
        cx.simulate_mouse_down(at, left, mods);
        draw(&view, cx);
        assert!(view.read_with(cx, |v, _| v.planner.placement.chosen.is_empty()));
        let to = at + gpui::point(gpui::px(38.), gpui::px(-32.));
        cx.simulate_mouse_move(to, Some(left), mods);
        draw(&view, cx);
        cx.simulate_mouse_up(to, left, mods);
        draw(&view, cx);
        assert!(cx.debug_bounds("placement-target-0").unwrap().contains(&to));
        assert!(view.read_with(cx, |v, _| v.planner.placement.chosen.is_empty()));
        click("placement-target-0", cx);
        assert!(view.read_with(cx, |v, _| v.planner.placement.chosen.contains(&3)));
        click("placement-target-0", cx);
        click("floor-fit", cx);
        assert_eq!(rack, cx.debug_bounds("placement-target-0").unwrap());
        click("placement-target-2", cx);
        assert!(view.read_with(cx, |v, _| v.planner.placement.chosen.is_empty()));
        click("placement-target-0", cx);
        click("placement-target-1", cx);
        assert_eq!(
            view.read_with(cx, |v, _| v
                .order()
                .unwrap()
                .racks
                .into_iter()
                .collect::<Vec<_>>()),
            vec![3, 4]
        );
        click("placement-target-0", cx);
        assert!(view.read_with(cx, |v, _| v.order().unwrap().racks.len() == 1));
        click("target-next", cx);
        assert!(view.read_with(cx, |v, _| v.planner.placement.focus_targets
            && !v.planner.placement.target_table));
        click("placement-target-0", cx);
        assert!(view.read_with(cx, |v, _| v.planner.placement.chosen.len() == 1));
        click("target-next", cx);
        assert!(cx.debug_bounds("rack-summary").is_some());
        click("close-summary", cx);
        click("target-next", cx);
        click("review-placement", cx);
        view.read_with(cx, |v, _| {
            let p = &v.planner.placement;
            assert!(p.step == super::Step::Racks && p.retry && !p.allow_lua && !p.consent());
            assert!(p.message.contains("Required mod changes"), "{}", p.message);
            assert!(p.chosen.contains(&4) && p.review.is_none());
        });
        assert!(cx.debug_bounds("error-panel").unwrap().size.height > gpui::px(40.));
        click("placement-lua", cx);
        assert!(view.read_with(cx, |v, _| v.planner.placement.consent()));
        click("permissions-back", cx);
        assert!(view.read_with(cx, |v, _| !v.planner.placement.allow_lua));
        click("components-back", cx);
        click("source-back", cx);
        click("rack-snapshot-0", cx);
        view.read_with(cx, |v, _| {
            let p = &v.planner.placement;
            assert!(
                !p.allow_lua && !p.approved && !p.busy && p.hash.is_none() && !p.message.is_empty()
            );
            assert!(p.targets.is_empty() && p.chosen.is_empty() && p.changes.lines.is_empty());
            assert!(
                v.additions.contains("synthetic.pending")
                    && v.selected_save.as_deref() == Some(std::path::Path::new("synthetic.save"))
            );
        });
        assert!(cx.debug_bounds("error-panel").unwrap().size.height > gpui::px(40.));
        click("branch-true-Beta", cx);
        assert_eq!(
            view.read_with(cx, |v, _| v.planner.placement_beta),
            Some(true)
        );
        assert!(view.read_with(cx, |v, _| v.planner.placement.source.is_none()));
        click("rack-run-0", cx);
        click("rack-snapshot-2", cx);
        assert!(
            view.read_with(cx, |v, _| v.planner.placement.candidate.as_ref()
                == Some(&other))
        );
        click("branch-true-Stable", cx);
        assert_eq!(
            view.read_with(cx, |v, _| v.planner.placement_beta),
            Some(false)
        );
        click("rack-run-0", cx);
        click("rack-snapshot-1", cx);
        click("use-snapshot", cx);
        assert!(
            view.read_with(cx, |v, _| v.planner.placement.source.as_ref()
                == Some(&file))
        );
        click("purchase-scope", cx);
        click("placement-mods", cx);
        click("choose-racks", cx);
        click("placement-target-0", cx);
        click("placement-target-1", cx);
        click("target-next", cx);
        click("target-next", cx);
        click("review-placement", cx);
        let (cost, balance) = view.read_with(cx, |v, _| {
            let p = &v.planner.placement;
            let review = p.review.as_ref().unwrap_or_else(|| panic!("{}", p.message));
            assert_eq!(review.prices.len(), 2);
            assert_eq!(review.cost, review.prices.values().sum::<i64>());
            assert!(review.cost > 0 && !p.details && p.receipt.is_none());
            (review.cost, review.balance)
        });
        let check_layout =
            |page: &'static str, action: &'static str, cx: &mut gpui::VisualTestContext| {
                use gpui::{IntoElement, point, px, size};
                for width in [1120., 1920., 2560., 1600.] {
                    let bounds = size(px(width), px(900.));
                    cx.simulate_resize(bounds);
                    cx.draw(point(px(0.), px(0.)), bounds, |_, _| {
                        view.clone().into_any_element()
                    });
                    let content = cx.debug_bounds(page).unwrap();
                    let button = cx.debug_bounds(action).unwrap();
                    assert!(content.left() < px(100.) && content.size.width > bounds.width * 0.75);
                    assert!(button.right() <= bounds.width && button.bottom() <= bounds.height);
                    assert!(button.size.width > px(50.));
                }
            };
        check_layout("placement-confirm", "buy-rack", cx);
        click("order-details", cx);
        assert!(view.read_with(cx, |v, _| v.planner.placement.details));
        click("order-details", cx);
        click("cancel-order", cx);
        assert!(
            view.read_with(cx, |v, _| v.planner.placement.review.is_none()
                && v.planner.placement.chosen.len() == 2)
        );
        click("target-next", cx);
        click("target-next", cx);
        click("review-placement", cx);
        assert_eq!(std::fs::read(&file).unwrap(), before);
        assert_eq!(
            std::fs::read_dir(temp.path())
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|ext| ext == "save"))
                .count(),
            2
        );
        click("buy-rack", cx);
        view.read_with(cx, |v, _| {
            let p = &v.planner.placement;
            let result = p
                .receipt
                .as_ref()
                .unwrap_or_else(|| panic!("{}", p.message));
            assert!(p.review.is_none() && result.path.is_file() && result.path != file);
            assert_eq!(p.highlighted(), Some(&v.discovery.saves[0].path));
            assert_eq!(
                (result.cost, result.balance, result.prices.len()),
                (cost, balance, 2)
            );
            assert_eq!(
                crate::save::cash(&crate::save::read(&result.path).unwrap()).unwrap(),
                balance - cost
            );
        });
        check_layout("placement-complete", "placement-finish", cx);
        click("placement-finish", cx);
        assert!(view.read_with(cx, |v, _| !v.planner.placing()));
        assert_eq!(std::fs::read(file).unwrap(), before);
    }
}
