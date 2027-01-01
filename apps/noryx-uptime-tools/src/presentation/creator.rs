use super::input::TextInput;
use super::*;
use crate::sandbox;
use anyhow::Context as _;

pub(super) struct Creator {
    options: Option<sandbox::Options>,
    site: String,
    edd: String,
    title: Entity<TextInput>,
    cash: Entity<noryx_ui::catalog::controls::input::InputState>,
    seed: Entity<noryx_ui::catalog::controls::input::InputState>,
    created: Option<PathBuf>,
}

impl Creator {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Manager>) -> Self {
        Self {
            options: None,
            site: String::new(),
            edd: String::new(),
            created: None,
            title: cx.new(|cx| TextInput::new(cx, "My Sandbox")),
            cash: numeric::new("100000", numeric::Rule::Money(false), window, cx),
            seed: numeric::new(
                "42",
                numeric::Rule::Integer(0, u64::MAX as i128),
                window,
                cx,
            ),
        }
    }
    #[cfg(windows)]
    pub(super) fn release_demo(&mut self, options: sandbox::Options) {
        self.site = "small_campus".into();
        self.edd = "Metro EDD".into();
        self.options = Some(options);
    }
    #[cfg(windows)]
    pub(super) fn release_demo_version(&self) -> &str {
        self.options
            .as_ref()
            .map_or("unknown", |options| options.game_version.as_str())
    }
    pub(super) fn is_loaded(&self) -> bool {
        self.options.is_some()
    }
    pub(super) fn invalidate(&mut self) {
        self.options = None;
    }
}

fn cache() -> Result<PathBuf> {
    crate::avatars::cache_directory()
        .map(|directory| directory.with_file_name("sandbox"))
        .ok_or_else(|| anyhow::anyhow!("LOCALAPPDATA is unavailable"))
}

impl Manager {
    pub(super) fn load_sandbox_options(&mut self, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        let Some(game) = self.discovery.game.clone() else {
            self.fail(anyhow::anyhow!(
                "Choose the Uptime installation in Settings first"
            ));
            cx.notify();
            return;
        };
        let cache = match cache() {
            Ok(cache) => cache,
            Err(error) => {
                self.fail(error);
                cx.notify();
                return;
            }
        };
        let sender = self.begin_activity(loading::Operation::Options, cx);
        let activity_id = self.activity_id;
        let minimum_display = cx.background_executor().timer(loading::MINIMUM_DISPLAY);
        self.error = false;
        let task = cx.background_spawn(async move {
            sandbox::options(&game, &cache, &|message| {
                drop(sender.try_send(message.to_owned()));
            })
        });
        cx.spawn(async move |this, cx| {
            let result = loading::present_activity(task, minimum_display).await;
            drop(this.update(cx, |this, cx| {
                if this.activity_id != activity_id
                    || !matches!(this.operation, Some(loading::Operation::Options))
                {
                    return;
                }
                this.operation = None;
                match result {
                    Ok(options) => {
                        if let Some(site) = options
                            .sites
                            .iter()
                            .find(|site| site.id == this.creator.site)
                            .or_else(|| options.sites.first())
                        {
                            this.creator.site = site.id.clone();
                            if !options.edds.iter().any(|e| {
                                e.name == this.creator.edd
                                    && e.chassis_depth_m <= site.rack_depth_m + 0.00001
                                    && e.rack_units <= site.rack_capacity_u
                            }) {
                                this.creator.edd = site.default_edd.clone();
                            }
                        }
                        this.status = format!(
                            "Read {} maps and {} EDD profiles from Uptime {}",
                            options.sites.len(),
                            options.edds.len(),
                            options.game_version
                        );
                        this.creator.options = Some(options);
                    }
                    Err(error) => this.fail(error),
                }
                cx.notify();
            }));
        })
        .detach();
        cx.notify();
    }

    pub(super) fn create_sandbox(&mut self, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        self.creator.created = None;
        let request = (|| -> Result<_> {
            let game = self
                .discovery
                .game
                .clone()
                .context("Choose Uptime in Settings")?;
            let options = self
                .creator
                .options
                .clone()
                .context("Read native sandbox options first")?;
            let request = sandbox::Request {
                title: self.creator.title.read(cx).value().trim().to_owned(),
                site: self.creator.site.clone(),
                edd: self.creator.edd.clone(),
                cash: self
                    .creator
                    .cash
                    .read(cx)
                    .value()
                    .trim()
                    .parse()
                    .context("Enter a starting cash amount, for example 100000")?,
                seed: self
                    .creator
                    .seed
                    .read(cx)
                    .value()
                    .trim()
                    .parse()
                    .context("Seed must be a whole non-negative number")?,
            };
            Ok((game, options, request, cache()?))
        })();
        let (game, options, request, cache) = match request {
            Ok(value) => value,
            Err(error) => {
                self.fail(error);
                cx.notify();
                return;
            }
        };
        let output = self.discovery.saves_dir.clone();
        let sender = self.begin_activity(loading::Operation::Create, cx);
        drop(sender.try_send(format!(
            "{} · {} · {} · ${}",
            request.title, request.site, request.edd, request.cash
        )));
        self.error = false;
        let task = cx.background_spawn(async move {
            sandbox::create(&game, &cache, &output, &options, &request, &|message| {
                drop(sender.try_send(message.to_owned()));
            })
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            drop(this.update(cx, |this, cx| {
                this.operation = None;
                match result {
                    Ok(path) => {
                        let mut entry = discovery::external_save(path.clone());
                        entry.modded = Some(true);
                        this.discovery.saves.insert(0, entry);
                        this.creator.created = Some(path.clone());
                        this.status = format!(
                            "Sandbox created and natively verified: {}",
                            crate::platform::display_path(&path)
                        );
                    }
                    Err(error) => this.fail(error),
                }
                cx.notify();
            }));
        })
        .detach();
        cx.notify();
    }

    fn creator_maps(&self, cx: &Context<Self>) -> Div {
        use noryx_ui::sidebar::{Sidebar, SidebarItem};
        let count = self
            .creator
            .options
            .as_ref()
            .map_or(0, |options| options.sites.len());
        let mut sidebar = Sidebar::new(
            "sandbox-maps",
            &self.scrolls[scrollbars::Area::Maps as usize],
        )
        .width(self.nav_width())
        .area(scrollbars::Area::Maps)
        .header(self.run_modes(true, format!("Custom sandbox · {count} maps"), cx));
        if let Some(options) = &self.creator.options {
            for (index, site) in options.sites.iter().take(32).enumerate() {
                let id = site.id.clone();
                let edd = site.default_edd.clone();
                sidebar = sidebar.item(
                    SidebarItem::new(
                        SharedString::from(format!("sandbox-map-{index}")),
                        site.name.clone(),
                    )
                    .icon_path(map_icon(&site.id))
                    .selected(self.creator.site == site.id)
                    .disabled(self.is_busy())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.is_busy() {
                            this.creator.site = id.clone();
                            this.creator.edd = edd.clone();
                            this.creator.created = None;
                            cx.notify();
                        }
                    })),
                );
            }
        } else {
            sidebar = sidebar.content(self.ui.meta("Read native options to choose a map.").p_3());
        }
        div().h_full().min_h_0().flex_none().child(sidebar)
    }

    fn creator_options(&self, options: &sandbox::Options, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let mut edds = div().id("edd-row").flex().gap_2().overflow_x_scroll();
        let mut choices: Vec<_> = options.edds.iter().take(32).collect();
        choices.sort_by_key(|edd| (edd.max_gbps, edd.wan_ports, &edd.name));
        for (index, edd) in choices.into_iter().enumerate() {
            let name = edd.name.clone();
            let fits = options
                .sites
                .iter()
                .find(|site| site.id == self.creator.site)
                .is_some_and(|site| {
                    edd.chassis_depth_m <= site.rack_depth_m + 0.00001
                        && edd.rack_units <= site.rack_capacity_u
                });
            edds = edds.child(
                ui.choice(
                    format!("sandbox-edd-{index}"),
                    name.clone(),
                    format!(
                        "{} × {}G · {}U{}",
                        edd.wan_ports,
                        edd.max_gbps,
                        edd.rack_units,
                        if fits { "" } else { " · Deep rack" }
                    ),
                    self.creator.edd == name,
                )
                .w(px(160.))
                .h(px(80.))
                .p_3()
                .flex_shrink_0()
                .opacity(if fits { 1. } else { 0.5 })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.is_busy() && fits {
                        this.creator.edd = name.clone();
                        cx.notify();
                    }
                })),
            );
        }
        let mut lines = div().p_4().rounded(px(4.)).bg(ui.rgb(SURFACE));
        if let Some(edd) = options.edds.iter().find(|edd| edd.name == self.creator.edd) {
            lines = lines
                .child(
                    ui.label(
                        format!(
                            "Start line: {} · {} Gb/s",
                            edd.starting_line, edd.starting_gbps
                        ),
                        TEXT,
                        noryx_ui::FONT_BODY,
                    )
                    .font_weight(FontWeight::SEMIBOLD),
                )
                .child(
                    ui.meta("Selected automatically from the EDD profile")
                        .mt_2(),
                )
                .child(
                    ui.label("Available line upgrades", TEXT, noryx_ui::FONT_META)
                        .mt_4()
                        .font_weight(FontWeight::MEDIUM),
                );
            if edd.upgrades.is_empty() {
                lines = lines.child(ui.meta("No faster native line fits this EDD. Extra lines remain limited by its WAN ports.").mt_2());
            }
            for line in edd.upgrades.iter().take(128) {
                lines = lines.child(
                    ui.meta(format!(
                        "{} · {} Gb/s · ${}/month",
                        line.name, line.gbps, line.monthly_dollars
                    ))
                    .mt_2(),
                );
            }
        }
        div().tab_group()
            .when_some(options.profile_warning.clone(), |body, message| body.child(ui.label(message, 0xF5C579, noryx_ui::FONT_META).mb_2()))
            .when_some(options.sites.iter().find(|site|site.id==self.creator.site),|body,site|body.child(ui.site_summary(&site.id,self.viewport_width,[
                ("Map",site.name.clone()),("Capacity",format!("{}U",site.rack_capacity_u)),
                ("Depth",format!("{:.0} mm",site.rack_depth_m*1000.)),("EDD",self.creator.edd.clone())]).mb_4()))
            .child(div().flex().gap_4()
                .child(ui.input_field("Save title", "A new run is created; existing worlds are untouched.", self.creator.title.clone()))
                .child(ui.input_field("Starting cash (USD)", "0–1000000000 · use digits and an optional decimal point", numeric::view(&self.creator.cash,!self.is_busy())))
                .child(ui.input_field("Seed", "Use the same seed for repeatable starts.", numeric::view(&self.creator.seed,!self.is_busy()))))
            .child(ui.label("EDD", TEXT, 15.).font_weight(FontWeight::SEMIBOLD).mt_6().mb_3())
            .child(self.scroller(scrollbars::Area::Edds, edds, cx))
            .child(div().mt_4().child(lines))
            .child(ui.meta("Empty sandbox: no customers, servers or switches. Fixed map fixtures and the EDD remain. Custom worlds are marked modded.").mt_5())
    }
    pub(super) fn creator_page(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let mut content = div().w_full().px_5().py_4();
        if let Some(options) = &self.creator.options {
            content = content.child(self.creator_options(options, cx));
        } else {
            content = content.child(
                ui.button(
                    "read-sandbox-options",
                    "Read options from Uptime",
                    true,
                    !self.is_busy(),
                )
                .on_click(cx.listener(|this, _, _, cx| this.load_sandbox_options(cx))),
            );
        }
        if self.creator.created.is_some() {
            content = content.child(
                ui.label(
                    "Your new sandbox is available in Mod manager and in Uptime's save list.",
                    0x5BEBA3,
                    noryx_ui::FONT_META,
                )
                .mt_5(),
            );
        }
        let workspace = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(ui.page_title(
                "New sandbox",
                "Choose an EDD. Start line and compatible upgrades are filled automatically.",
            ))
            .child(
                self.scroller(
                    scrollbars::Area::Creator,
                    div()
                        .id("creator-scroll")
                        .rounded(px(8.))
                        .bg(ui.rgb(BG))
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(content),
                    cx,
                )
                .rounded(px(8.))
                .bg(ui.rgb(BG)),
            )
            .child(
                ui.island()
                    .flex_shrink_0()
                    .debug_selector(|| "sandbox-actions".into())
                    .h(px(48.))
                    .px_4()
                    .py_2()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        ui.label(
                            self.status.clone(),
                            if self.error { 0xF59290 } else { MUTED },
                            noryx_ui::FONT_SMALL,
                        )
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                    )
                    .when(self.creator.created.is_some(), |footer| {
                        let path = self.creator.created.clone().unwrap_or_default();
                        footer.child(
                            ui.button(
                                "manage-created-sandbox",
                                "Manage its mods",
                                false,
                                !self.is_busy(),
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if !this.is_busy() {
                                        this.open_page(Page::ModManager);
                                        this.open_editor_assets(cx);
                                        this.select(path.clone(), cx);
                                    }
                                },
                            )),
                        )
                    })
                    .child(
                        ui.button(
                            "create-sandbox",
                            "Create sandbox",
                            true,
                            !self.is_busy() && self.creator.options.is_some(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.create_sandbox(cx))),
                    ),
            );
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .gap_2()
            .child(self.creator_maps(cx))
            .child(workspace)
    }
}

pub(super) fn map_icon(id: &str) -> &'static str {
    match id {
        "garage" => "map-garage.svg",
        "basement" => "map-basement.svg",
        "datacenter" | "data_center" | "colocation" | "small_colo" => "map-colocation.svg",
        "campus" | "small_campus" => "map-campus.svg",
        _ => "mods.svg",
    }
}
