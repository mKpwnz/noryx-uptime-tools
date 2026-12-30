use super::*;
use data::Design;
use noryx_ui::icons::IconName;

#[derive(Clone)]
struct RackDrag {
    index: usize,
    project: usize,
    name: String,
}
impl Render for RackDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .p_2()
            .bg(rgb(0x103850))
            .text_color(rgb(0xffffff))
            .rounded_md()
            .child(self.name.clone())
    }
}
#[derive(Clone, Copy)]
pub(super) enum Entry {
    Home,
    Location(usize, Option<usize>),
    Rack(usize),
}
fn location(b: &Book, p: usize, f: Option<usize>) -> String {
    let project = &b.projects[p];
    f.map(|i| &project.folders[i])
        .unwrap_or(&project.name)
        .clone()
}
fn trail(b: &Book, p: usize, mut f: Option<usize>) -> Vec<Option<usize>> {
    let mut path = vec![];
    while let Some(i) = f {
        path.push(f);
        f = b.projects[p].parents.get(i).copied().flatten();
    }
    path.push(None);
    path.reverse();
    path
}
fn path_label(b: &Book, p: usize, f: Option<usize>) -> String {
    trail(b, p, f)
        .into_iter()
        .map(|i| location(b, p, i))
        .collect::<Vec<_>>()
        .join(" / ")
}
impl Manager {
    pub(super) fn refresh_projects(&mut self, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        if s.stage != Stage::Projects || s.original.is_some() {
            return;
        }
        if let Some(path) = &s.path {
            match Book::load(path) {
                Ok(book) => {
                    if s.project.is_some_and(|i| i >= book.projects.len()) {
                        s.project = None;
                        s.folder = None;
                    }
                    if s.folder.is_some_and(|f| {
                        s.project
                            .is_none_or(|i| f >= book.projects[i].folders.len())
                    }) {
                        s.folder = None;
                    }
                    s.book = book;
                    s.previous = None;
                    s.preview = None;
                    s.project_menu = None;
                    self.close_rack_scene(cx);
                    self.rack_front(cx);
                }
                Err(err) => {
                    s.error = Some(err.to_string());
                    cx.notify();
                }
            }
        }
    }
    fn open_detached(&mut self, i: usize, cx: &mut Context<Self>) {
        let s = &self.planner;
        let mut book = s.book.clone();
        let fronts = s.fronts.clone();
        book.active = i;
        let title = format!("Rack Studio | {}", book.current().name);
        let (path, list, price, locked) = (
            s.path.clone(),
            s.list.clone(),
            s.cassette_price,
            s.locked.clone(),
        );
        let prefs = self.preferences.clone();
        let game = self.discovery.game.clone();
        let owner = cx.entity().downgrade();
        let bounds = Bounds::centered(None, size(px(1440.), px(860.)), cx);
        let result = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1120.), px(640.))),
                window_background: noryx_ui::shell::background(),
                titlebar: Some(TitlebarOptions {
                    title: Some(title.into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_decorations: if cfg!(target_os = "linux") {
                    Some(WindowDecorations::Client)
                } else {
                    None
                },
                ..Default::default()
            },
            move |window, cx| {
                let manager = cx.new(|cx| {
                    let mut v = Manager::with_preferences(window, cx, window.appearance(), prefs);
                    #[cfg(test)]
                    {
                        v.applied_caption =
                            Some(v.preferences.appearance.dark(window.appearance()));
                    }
                    v.page = Page::Rack;
                    v.discovery.game = game;
                    let s = &mut v.planner;
                    s.owner = Some(owner);
                    s.path = path;
                    s.list = list;
                    s.fronts = fronts;
                    s.cassette_price = price;
                    s.book = book;
                    s.locked = locked;
                    s.ready = true;
                    s.title
                        .update(cx, |field, cx| field.set_value(&s.book.current().name, cx));
                    v.rack_stage(Stage::Designer, cx);
                    v.focus.focus(window);
                    v
                });
                let weak = manager.downgrade();
                window.on_window_should_close(cx, move |_, cx| {
                    weak.update(cx, |v, cx| v.allow_rack_close(cx))
                        .unwrap_or(true)
                });
                cx.new(|cx| noryx_ui::catalog::Root::new(manager, window, cx))
            },
        );
        #[cfg(test)]
        let configured = result;
        #[cfg(not(test))]
        let configured = result.and_then(|handle| {
            handle
                .update(cx, |_, window, _| crate::native_window::configure(window))
                .and_then(|v| v)
        });
        if let Err(err) = configured {
            self.planner.error = Some(format!("Designer window: {err}"));
            cx.notify();
        }
    }
    pub(super) fn rack_stage(&mut self, stage: Stage, cx: &mut Context<Self>) {
        if self.planner.placement.busy {
            return;
        }
        if stage == Stage::Projects && !self.confirm_rack_exit(session::Exit::Projects, cx) {
            return;
        }
        self.close_rack_scene(cx);
        self.planner.resume = None;
        let s = &mut self.planner;
        let returning = stage == Stage::Projects && s.stage != Stage::Projects;
        s.stage = stage;
        s.preview = None;
        s.reset_pick();
        s.preview_devices = false;
        s.placement = Default::default();
        for handle in &s.scroll {
            handle.scroll_to_start();
        }
        if stage == Stage::Designer {
            s.previous = None;
            let d = s.book.current();
            s.project = Some(d.project);
            s.folder = d.group;
            self.start_default_view(cx);
        }
        if returning {
            self.refresh_projects(cx);
        }
        self.rack_front(cx);
    }
    fn browse(&mut self, project: Option<usize>, folder: Option<usize>, cx: &mut Context<Self>) {
        self.close_rack_scene(cx);
        let s = &mut self.planner;
        s.project_search
            .update(cx, |field, cx| field.set_value("", cx));
        if let Some(p) = project {
            s.expanded
                .extend(trail(&s.book, p, folder).into_iter().map(|f| (p, f)));
        }
        s.preview_devices = false;
        s.project = project;
        s.preview = None;
        s.folder = folder;
        s.reset_pick();
        s.scroll[1].scroll_to_start();
        cx.notify();
    }
    fn begin_create(&mut self, kind: Create, window: &mut Window, cx: &mut Context<Self>) {
        let s = &mut self.planner;
        s.reset_pick();
        s.creating = Some(kind);
        let initial = match kind {
            Create::RenameLocation => {
                location(&s.book, s.project.expect("Project selection"), s.folder)
            }
            Create::RenameRack(i) => s.book.plans[i].name.clone(),
            _ => String::new(),
        };
        s.folder_name
            .update(cx, |field, cx| field.set_value(&initial, cx));
        s.folder_name.read(cx).focus_handle(cx).focus(window);
        cx.notify();
    }
    pub(super) fn create_dialog(&self, kind: Create, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let title = match kind {
            Create::Project => "New project",
            Create::Folder => "New folder",
            Create::RenameRack(_) => "Rename rack",
            Create::RenameLocation if s.folder.is_some() => "Rename folder",
            Create::RenameLocation => "Rename project",
        };
        ui.island()
            .flex()
            .flex_col()
            .p_4()
            .gap_3()
            .child(
                ui.label(title, TEXT, FONT_HEADING)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(s.folder_name.clone())
            .when_some(s.error.clone(), |v, e| v.child(ui.meta(e)))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        ui.button("cancel-create", "Cancel", false, true)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.planner.reset_pick();
                                cx.notify();
                            })),
                    )
                    .child(
                        ui.button(
                            "confirm-create",
                            if matches!(kind, Create::Project | Create::Folder) {
                                "Create"
                            } else {
                                "Rename"
                            },
                            true,
                            true,
                        )
                        .debug_selector(|| "confirm-create".into())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let s = &this.planner;
                            let name = s.folder_name.read(cx).value().trim().to_owned();
                            let folder = s.folder;
                            let project = s.project;
                            this.design_change(cx, |b| match kind {
                                Create::Project => b.new_project(name),
                                Create::RenameRack(i) => {
                                    b.plans[i].name = name;
                                    Ok(())
                                }
                                Create::RenameLocation => {
                                    let p = project
                                        .ok_or_else(|| anyhow::anyhow!("Select a project"))?;
                                    if let Some(i) = folder {
                                        let project = &mut b.projects[p];
                                        let parent =
                                            |i: usize| project.parents.get(i).copied().flatten();
                                        anyhow::ensure!(
                                            !project
                                                .folders
                                                .iter()
                                                .enumerate()
                                                .any(|(j, n)| i != j
                                                    && parent(i) == parent(j)
                                                    && n.eq_ignore_ascii_case(&name)),
                                            "This folder already exists."
                                        );
                                        project.folders[i] = name;
                                    } else {
                                        anyhow::ensure!(
                                            !b.projects.iter().enumerate().any(|(j, row)| p != j
                                                && row.name.eq_ignore_ascii_case(&name)),
                                            "This project already exists."
                                        );
                                        b.projects[p].name = name;
                                    }
                                    Ok(())
                                }
                                Create::Folder => b.new_group(
                                    project.ok_or_else(|| anyhow::anyhow!("Select a project"))?,
                                    folder,
                                    name,
                                ),
                            });
                            if this.planner.error.is_none() && kind == Create::Project {
                                this.browse(Some(this.planner.book.projects.len() - 1), None, cx);
                            }
                        })),
                    ),
            )
    }
    fn select_design(&mut self, i: usize, cx: &mut Context<Self>) {
        let scene = self.planner.scene;
        self.close_rack_scene(cx);
        let s = &mut self.planner;
        s.reset_pick();
        s.preview = Some(i);
        s.scroll[4].scroll_to_start();
        if scene {
            self.show_rack_scene(cx);
        }
        self.rack_front(cx);
    }
    fn enter_design(&mut self, i: usize, stage: Stage, cx: &mut Context<Self>) {
        self.design_change(cx, |b| {
            anyhow::ensure!(i < b.plans.len(), "Rack no longer exists");
            b.active = i;
            Ok(())
        });
        if self.planner.error.is_none() {
            self.rack_stage(stage, cx);
        }
    }
    fn duplicate_design(&mut self, i: usize, cx: &mut Context<Self>) {
        self.design_change(cx, |b| {
            let d = b.plans[i].clone();
            b.add_design(d.project, d.group);
            let name = b.current().name.clone();
            *b.edit() = Design { name, ..d };
            Ok(())
        });
        if self.planner.error.is_none() {
            self.select_design(self.planner.book.active, cx);
        }
    }
    fn new_design(&mut self, p: usize, folder: Option<usize>, cx: &mut Context<Self>) {
        self.design_change(cx, |b| {
            b.add_design(p, folder);
            Ok(())
        });
        if self.planner.error.is_none() {
            self.rack_stage(Stage::Designer, cx);
        }
    }
    fn project_context(
        &self,
        row: Stateful<Div>,
        item: Entry,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        row.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |v, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                if let Entry::Rack(i) = item {
                    v.select_design(i, cx);
                }
                v.planner.project_menu = Some((event.position, item));
                cx.notify();
            }),
        )
    }
    fn project_popup(&self, cx: &Context<Self>) -> Option<Deferred> {
        let (position, item) = self.planner.project_menu?;
        let ui = self.ui;
        let mut menu = ui
            .island()
            .id("project-context")
            .debug_selector(|| "project-context".into())
            .occlude()
            .bg(ui.rgb(SURFACE))
            .p_1()
            .flex()
            .flex_col()
            .gap(px(2.))
            .w(px(224.))
            .border_1()
            .border_color(ui.rgb(BORDER))
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|v, _, _, cx| {
                v.planner.project_menu = None;
                cx.notify();
            }));
        let actions: &[&str] = match item {
            Entry::Home => &["New project"],
            Entry::Location(..) => &["Rename", "New folder inside", "New rack inside"],
            Entry::Rack(_) => &[
                "Open rack",
                "Open in new window",
                "Place rack in savegame",
                "Rename",
                "Duplicate",
            ],
        };
        for (n, &action) in actions.iter().enumerate() {
            menu = menu.child(
                ui.select_option(("project-action", n), action, false, false)
                    .h(px(30.))
                    .debug_selector(move || format!("project-action-{n}"))
                    .on_click(cx.listener(move |v, _, window, cx| {
                        v.planner.project_menu = None;
                        match item {
                            Entry::Home => v.begin_create(Create::Project, window, cx),
                            Entry::Location(p, f) => {
                                v.browse(Some(p), f, cx);
                                match n {
                                    0 => v.begin_create(Create::RenameLocation, window, cx),
                                    1 => v.begin_create(Create::Folder, window, cx),
                                    _ => v.new_design(p, f, cx),
                                }
                            }
                            Entry::Rack(i) => match n {
                                0 => v.enter_design(i, Stage::Designer, cx),
                                1 => v.open_detached(i, cx),
                                2 => v.enter_design(i, Stage::Placement, cx),
                                3 => v.begin_create(Create::RenameRack(i), window, cx),
                                _ => v.duplicate_design(i, cx),
                            },
                        }
                        cx.notify();
                    })),
            );
        }
        Some(
            deferred(
                anchored()
                    .position(position)
                    .snap_to_window_with_margin(px(8.))
                    .child(menu),
            )
            .with_priority(10),
        )
    }
    fn destination(
        &self,
        row: Stateful<Div>,
        p: usize,
        f: Option<usize>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let ui = self.ui;
        self.project_context(row, Entry::Location(p, f), cx)
            .drag_over::<RackDrag>(move |style, _, _, _| {
                style.border_color(ui.rgb(ACCENT_TEXT)).bg(ui.rgb(HOVER))
            })
            .on_drop(cx.listener(move |v, d: &RackDrag, _, cx| {
                if d.project == p
                    && v.planner
                        .book
                        .plans
                        .get(d.index)
                        .is_some_and(|r| r.project == p && r.name == d.name)
                {
                    v.design_change(cx, |b| {
                        b.plans[d.index].group = f;
                        Ok(())
                    });
                    if v.planner.error.is_none() {
                        v.browse(Some(p), f, cx);
                        v.select_design(d.index, cx);
                    }
                } else {
                    v.planner.error = Some("Move racks within the same project.".into());
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |v, _, _, cx| v.browse(Some(p), f, cx)))
    }
    fn project_tree(&self, width: f32, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let b = &s.book;
        let mut tree = div()
            .id("projects-tree")
            .overflow_y_scroll()
            .w_full()
            .child(
                div()
                    .id("project-home")
                    .debug_selector(|| "project-home".into())
                    .h(px(42.))
                    .flex()
                    .gap_2()
                    .px_3()
                    .items_center()
                    .rounded_md()
                    .cursor_pointer()
                    .when(s.project.is_none(), |v| v.bg(ui.rgb(HOVER)))
                    .hover(move |v| v.bg(ui.rgb(HOVER)))
                    .child(self.pm_icon(IconName::DashboardSquare01))
                    .child(ui.label("All projects", TEXT, FONT_BODY).flex_1())
                    .child(ui.meta(b.projects.len().to_string()))
                    .on_click(cx.listener(|v, _, _, cx| v.browse(None, None, cx))),
            );
        for (p, project) in b.projects.iter().enumerate() {
            let mut counts = vec![0usize; project.folders.len() + 1];
            let mut children = vec![vec![]; counts.len()];
            for d in b.plans.iter().filter(|d| d.project == p) {
                counts[d.group.map_or(0, |f| f + 1)] += 1;
            }
            for i in (0..project.folders.len()).rev() {
                let parent = project
                    .parents
                    .get(i)
                    .copied()
                    .flatten()
                    .map_or(0, |j| j + 1);
                counts[parent] += counts[i + 1];
                children[parent].push(i + 1);
            }
            let mut stack = vec![(0usize, 0usize)];
            while let Some((index, depth)) = stack.pop() {
                let f = index.checked_sub(1);
                let current = s.project == Some(p) && s.folder == f;
                let expanded = s.expanded.contains(&(p, f));
                if expanded {
                    stack.extend(children[index].iter().map(|&i| (i, depth + 1)));
                }
                let mut row = div()
                    .id(SharedString::from(format!("tree-{p}-{index}")))
                    .debug_selector(move || format!("tree-{p}-{index}"))
                    .h(px(36.))
                    .w_full()
                    .pl(px(4. + 16. * depth.min(6) as f32))
                    .pr_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded_md()
                    .cursor_pointer()
                    .when(current, |v| v.bg(ui.rgb(HOVER)))
                    .hover(move |v| v.bg(ui.rgb(HOVER)));
                if children[index].is_empty() {
                    row = row.child(div().w(px(16.)).flex_none());
                } else {
                    row = row.child(
                        div()
                            .id(SharedString::from(format!("tree-toggle-{p}-{index}")))
                            .cursor_pointer()
                            .child(self.pm_icon(if expanded {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            }))
                            .on_click(cx.listener(move |v, _, _, cx| {
                                cx.stop_propagation();
                                if !v.planner.expanded.insert((p, f)) {
                                    v.planner.expanded.remove(&(p, f));
                                }
                                cx.notify();
                            })),
                    );
                }
                row = row
                    .child(self.pm_icon(if f.is_some() {
                        IconName::FolderClosed
                    } else {
                        IconName::Workflow
                    }))
                    .child(
                        ui.label(location(b, p, f), TEXT, FONT_BODY)
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .when(f.is_none() || current, |v| {
                                v.font_weight(FontWeight::SEMIBOLD)
                            }),
                    )
                    .child(ui.meta(counts[index].to_string()));
                tree = tree.child(self.destination(row, p, f, cx));
            }
        }
        div()
            .w(px(width))
            .flex_none()
            .flex()
            .flex_col()
            .min_h_0()
            .gap_2()
            .child(
                self.project_header("projects-heading")
                    .child(self.pm_icon(IconName::FolderClosed))
                    .child(
                        ui.label("Projects", TEXT, FONT_TITLE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_1(),
                    )
                    .child(ui.button("add-project", "+", false, true).on_click(
                        cx.listener(|v, _, w, cx| v.begin_create(Create::Project, w, cx)),
                    )),
            )
            .child(
                ui.island()
                    .flex()
                    .flex_col()
                    .p_2()
                    .min_h_0()
                    .flex_1()
                    .debug_selector(|| "projects-content".into())
                    .child(s.scroll[0].view(ui.0, scrollbars::Area::Summary, tree)),
            )
            .child(
                ui.island().p_2().child(
                    ui.button("new-project", "+ New project", false, true)
                        .w_full()
                        .debug_selector(|| "new-project".into())
                        .on_click(
                            cx.listener(|v, _, w, cx| v.begin_create(Create::Project, w, cx)),
                        ),
                ),
            )
    }

    fn project_header(&self, selector: &'static str) -> Div {
        self.ui
            .island()
            .flex()
            .items_center()
            .flex_none()
            .p_3()
            .gap_2()
            .h(px(noryx_ui::ControlSize::Default.height() + 24.))
            .debug_selector(move || selector.into())
    }

    fn pm_icon(&self, icon: IconName) -> impl IntoElement + use<> {
        svg()
            .path(icon.path())
            .size(px(16.))
            .flex_none()
            .text_color(self.ui.rgb(ACCENT_TEXT))
    }
    fn project_bar(&self, compact: bool, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let mut line = div().flex().gap_2().items_center().w_full();
        if let Some(p) = s.project {
            let folder = s.folder;
            let path = trail(&s.book, p, folder);
            let parent = path.iter().rev().nth(1).copied().flatten();
            let mut crumbs = div()
                .flex()
                .items_center()
                .gap_1()
                .flex_1()
                .min_w_0()
                .overflow_hidden();
            if !compact {
                crumbs = crumbs.child(
                    ui.button_variant(
                        "home-crumb",
                        "Projects",
                        noryx_ui::ButtonVariant::Ghost,
                        noryx_ui::ControlSize::Default,
                        true,
                    )
                    .on_click(cx.listener(|v, _, _, cx| v.browse(None, None, cx))),
                );
            }
            for f in path
                .into_iter()
                .rev()
                .take(if compact { 1 } else { 3 })
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
            {
                crumbs = crumbs.child(self.pm_icon(IconName::ChevronRight)).child(
                    div()
                        .id(("breadcrumb", f.map_or(0, |i| i + 1)))
                        .min_w_0()
                        .cursor_pointer()
                        .child(
                            ui.label(
                                location(&s.book, p, f),
                                if folder == f { TEXT } else { MUTED },
                                FONT_BODY,
                            )
                            .truncate(),
                        )
                        .on_click(cx.listener(move |v, _, _, cx| v.browse(Some(p), f, cx))),
                );
            }
            line = line
                .child(
                    ui.button("folder-up", "↑", false, true)
                        .debug_selector(|| "folder-up".into())
                        .on_click(
                            cx.listener(move |v, _, _, cx| v.browse(folder.map(|_| p), parent, cx)),
                        ),
                )
                .child(crumbs)
                .child(ui.button("rename-folder", "Rename", false, true).on_click(
                    cx.listener(|v, _, w, cx| v.begin_create(Create::RenameLocation, w, cx)),
                ))
                .child(
                    ui.button("new-folder", "New folder", false, true)
                        .debug_selector(|| "new-folder".into())
                        .on_click(cx.listener(|v, _, w, cx| v.begin_create(Create::Folder, w, cx))),
                )
                .child(self.preset_button(cx))
                .child(
                    ui.button("new-rack", "+ New rack", true, true)
                        .debug_selector(|| "new-rack".into())
                        .on_click(cx.listener(move |v, _, _, cx| v.new_design(p, folder, cx))),
                );
        } else {
            line = line
                .child(ui.label("Projects", TEXT, FONT_TITLE).flex_1())
                .child(
                    ui.button("project-create", "+ New project", true, true)
                        .on_click(
                            cx.listener(|v, _, w, cx| v.begin_create(Create::Project, w, cx)),
                        ),
                );
        }
        ui.island()
            .flex()
            .flex_col()
            .p_3()
            .flex_none()
            .gap_2()
            .child(line)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .max_w(px(460.))
                            .child(s.project_search.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .max_w(if compact { px(0.) } else { px(10000.) }),
                    )
                    .child(ui.meta("Sort by"))
                    .child(
                        self.select_button(select::Target::ProjectSort, cx)
                            .w(px(130.)),
                    ),
            )
    }
    fn project_contents(&self, cx: &Context<Self>) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let b = &s.book;
        let query = s.project_search.read(cx).value().trim().to_lowercase();
        let search = !query.is_empty();
        let mut list = div().flex().flex_col().gap_1().w_full().pb_2();
        let mut locations = vec![];
        for (p, project) in b.projects.iter().enumerate() {
            if (search && project.name.to_lowercase().contains(&query))
                || (!search && s.project.is_none())
            {
                locations.push((p, None, project.name.clone()));
            }
            for (i, name) in project.folders.iter().enumerate() {
                if (search && name.to_lowercase().contains(&query))
                    || (!search
                        && s.project == Some(p)
                        && project.parents.get(i).copied().flatten() == s.folder)
                {
                    locations.push((p, Some(i), name.clone()));
                }
            }
        }
        let empty = locations.is_empty();
        if !empty {
            list = list.child(
                ui.meta(if search {
                    "PROJECTS & FOLDERS"
                } else if s.project.is_some() {
                    "FOLDERS"
                } else {
                    "PROJECTS"
                })
                .mb_1(),
            );
            locations.sort_by_cached_key(|(_, _, name)| name.to_lowercase());
        }
        for (n, (p, f, name)) in locations.into_iter().enumerate() {
            let project = &b.projects[p];
            let sub = (0..project.folders.len())
                .filter(|&i| project.parents.get(i).copied().flatten() == f)
                .count();
            let count = b
                .plans
                .iter()
                .filter(|d| d.project == p && (f.is_none() || trail(b, p, d.group).contains(&f)))
                .count();
            let id = f.map_or_else(
                || format!("project-tile-{p}"),
                |i| format!("folder-tile-{i}"),
            );
            let row = div()
                .id(("project-folder", n))
                .debug_selector(move || id.clone())
                .w_full()
                .flex_none()
                .h(px(52.))
                .px_3()
                .flex()
                .items_center()
                .gap_3()
                .rounded_md()
                .cursor_pointer()
                .bg(ui.rgb(SURFACE))
                .hover(move |v| v.bg(ui.rgb(HOVER)))
                .child(self.pm_icon(if f.is_some() {
                    IconName::FolderClosed
                } else {
                    IconName::DashboardSquare01
                }))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            ui.label(name, TEXT, FONT_BODY)
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate(),
                        )
                        .child(
                            ui.meta(if search {
                                path_label(b, p, f)
                            } else {
                                format!("{sub} subfolders")
                            })
                            .truncate(),
                        ),
                )
                .child(ui.meta(format!("{count} racks")))
                .child(self.pm_icon(IconName::ChevronRight));
            list = list.child(self.destination(row, p, f, cx));
        }
        let mut racks = b
            .plans
            .iter()
            .enumerate()
            .filter(|(_, d)| {
                if search {
                    d.name.to_lowercase().contains(&query)
                        || d.devices.iter().any(|e| {
                            [&e.item.id, &e.item.name, &e.local_name]
                                .iter()
                                .any(|a| a.to_lowercase().contains(&query))
                        })
                } else {
                    s.project == Some(d.project) && s.folder == d.group
                }
            })
            .collect::<Vec<_>>();
        match s.project_sort.as_str() {
            "Capacity" => racks.sort_by_key(|(_, d)| std::cmp::Reverse(d.size)),
            "Cost" => racks.sort_by_cached_key(|(_, d)| {
                std::cmp::Reverse(
                    d.devices
                        .iter()
                        .filter_map(|e| s.unit_cost(e))
                        .map(i128::from)
                        .sum::<i128>(),
                )
            }),
            _ => racks.sort_by_cached_key(|(_, d)| d.name.to_lowercase()),
        }
        if racks.is_empty() && empty {
            list = list.child(
                ui.meta(if search {
                    "No matching racks or folders."
                } else {
                    "This folder is empty. Right-click here to create a folder or rack."
                })
                .p_3(),
            );
        }
        if !racks.is_empty() {
            list = list.child(
                div()
                    .flex()
                    .justify_between()
                    .mt_3()
                    .mb_1()
                    .child(ui.meta("RACKS"))
                    .child(ui.meta(racks.len().to_string())),
            );
        }
        for (i, d) in racks {
            let active = s.preview == Some(i);
            let row = div()
                .id(("plan", i))
                .debug_selector(move || format!("open-design-{i}"))
                .w_full()
                .flex_none()
                .h(px(58.))
                .px_3()
                .flex()
                .gap_3()
                .items_center()
                .rounded_md()
                .cursor_pointer()
                .bg(if active {
                    ui.rgb(ACCENT).opacity(0.20)
                } else {
                    ui.rgb(SURFACE)
                })
                .when(!active, |v| v.hover(move |v| v.bg(ui.rgb(HOVER))))
                .child(self.pm_icon(IconName::Server))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            ui.label(d.name.clone(), TEXT, FONT_BODY)
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate(),
                        )
                        .child(
                            ui.meta(if search {
                                path_label(b, d.project, d.group)
                            } else {
                                format!("{} devices", d.devices.len())
                            })
                            .truncate(),
                        ),
                )
                .child(
                    div()
                        .w(relative(0.21))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(ui.label(format!("{} / {}U", d.used(), d.size), TEXT, FONT_META))
                        .child(
                            div()
                                .w_full()
                                .h(px(4.))
                                .rounded_sm()
                                .bg(ui.rgb(BORDER))
                                .child(
                                    div()
                                        .h_full()
                                        .rounded_sm()
                                        .w(relative(f32::from(d.used()) / f32::from(d.size)))
                                        .bg(ui.rgb(ACCENT)),
                                ),
                        ),
                )
                .child(
                    ui.label(s.estimate_for(d), TEXT, FONT_META)
                        .w(px(184.))
                        .flex_none()
                        .text_right()
                        .truncate(),
                )
                .child(self.pm_icon(IconName::ChevronRight))
                .on_drag(
                    RackDrag {
                        index: i,
                        project: d.project,
                        name: d.name.clone(),
                    },
                    |data, _, _, cx| cx.new(|_| data.clone()),
                )
                .on_click(cx.listener(move |v, _, _, cx| v.select_design(i, cx)));
            list = list.child(self.project_context(row, Entry::Rack(i), cx));
        }
        list
    }
    fn preview_panel(&self, width: f32, cx: &Context<Self>) -> Div {
        let s = &self.planner;
        let ui = self.ui;
        let selected = s.preview.and_then(|i| s.book.plans.get(i).map(|d| (i, d)));
        let frame = div()
            .flex()
            .flex_col()
            .flex_none()
            .min_h_0()
            .gap_2()
            .w(px(width))
            .debug_selector(|| "rack-preview".into())
            .child(
                self.project_header("preview-heading")
                    .child(self.pm_icon(IconName::Cube))
                    .child(
                        ui.label("Rack preview", TEXT, FONT_TITLE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_1(),
                    )
                    .when_some(selected, |v, (i, _)| {
                        v.child(
                            ui.button("preview-window", "Open in new window", false, s.ready)
                                .debug_selector(|| "preview-window".into())
                                .on_click(cx.listener(move |v, _, _, cx| v.open_detached(i, cx))),
                        )
                    })
                    .child(
                        ui.button("close-preview", "×", false, selected.is_some())
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.close_rack_scene(cx);
                                v.planner.preview = None;
                                v.planner.preview_devices = false;
                                cx.notify();
                            })),
                    ),
            );
        let panel = ui
            .island()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .p_3()
            .debug_selector(|| "preview-content".into());
        let Some((i, d)) = selected else {
            return frame.child(
                panel.child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap_2()
                        .items_center()
                        .justify_center()
                        .child(self.pm_icon(IconName::Server))
                        .child(ui.meta("Select a rack to preview its layout and cost.")),
                ),
            );
        };
        let mut modes = div().flex().items_center().gap_1().flex_none();
        for (n, name) in ["Layout", "3D", "Devices"].into_iter().enumerate() {
            let active = if s.scene {
                n == 1
            } else if s.preview_devices {
                n == 2
            } else {
                n == 0
            };
            modes = modes.child(
                ui.button_variant(
                    ("preview-mode", n),
                    name,
                    if active {
                        noryx_ui::ButtonVariant::Primary
                    } else {
                        noryx_ui::ButtonVariant::Ghost
                    },
                    noryx_ui::ControlSize::Default,
                    n != 1 || s.ready,
                )
                .debug_selector(move || format!("preview-mode-{n}"))
                .on_click(cx.listener(move |v, _, _, cx| {
                    v.planner.preview_devices = n == 2;
                    v.planner.scroll[4].scroll_to_start();
                    if n == 1 {
                        if !v.planner.scene {
                            v.show_rack_scene(cx);
                        }
                    } else {
                        v.close_rack_scene(cx);
                        v.rack_front(cx);
                    }
                    cx.notify();
                })),
            );
        }
        modes = modes
            .child(div().flex_1())
            .when(!s.scene && !s.preview_devices, |v| {
                v.child(
                    ui.button("preview-labels", "Labels", s.preview_labels, true)
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.planner.preview_labels = !v.planner.preview_labels;
                            cx.notify();
                        })),
                )
            });
        let mut panel = panel
            .child(
                ui.label(d.name.clone(), TEXT, FONT_HEADING)
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate(),
            )
            .child(ui.meta(path_label(&s.book, d.project, d.group)).truncate())
            .child(modes);
        if s.scene {
            panel = panel.child(self.rack_viewport(cx));
        } else {
            let mut rows = div().id("rack-preview-units").w_full().overflow_y_scroll();
            if s.preview_devices {
                for u in (1..=d.size).rev() {
                    if let Some(item) = d.at(u).filter(|item| item.start == u) {
                        rows = rows.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .p_2()
                                .mb_1()
                                .rounded_md()
                                .bg(ui.rgb(SURFACE))
                                .child(ui.badge(format!("U{u:02}"), false))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            ui.label(item.label().to_owned(), TEXT, FONT_BODY)
                                                .truncate(),
                                        )
                                        .child(ui.meta(item.item.name.clone()).truncate()),
                                )
                                .child(
                                    ui.meta(
                                        s.unit_cost(item)
                                            .map(cost_text)
                                            .unwrap_or_else(|| "Unpriced".into()),
                                    ),
                                ),
                        );
                    }
                }
                if d.devices.is_empty() {
                    rows = rows.child(ui.meta("No devices installed."));
                }
            } else {
                rows = rows.child(self.preview_rack(d));
            }
            panel = panel.child(s.scroll[4].view(ui.0, scrollbars::Area::Components, rows));
        }
        let stat = |name: &'static str, value: String| {
            div()
                .flex()
                .flex_col()
                .child(
                    ui.label(value, TEXT, FONT_BODY)
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(ui.meta(name))
        };
        frame
            .child(
                panel.child(
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .pt_2()
                        .child(stat("Occupied", format!("{} / {}U", d.used(), d.size)))
                        .child(stat("Devices", d.devices.len().to_string()))
                        .child(stat("Estimated cost", s.estimate_for(d)).items_end()),
                ),
            )
            .child(
                ui.island()
                    .p_2()
                    .flex()
                    .gap_2()
                    .items_center()
                    .flex_none()
                    .child(
                        ui.button("preview-open", "Open rack", true, true)
                            .debug_selector(|| "preview-open".into())
                            .flex_1()
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.enter_design(i, Stage::Designer, cx)
                            })),
                    )
                    .child(
                        ui.button("preview-place", "Place rack in savegame", false, true)
                            .debug_selector(|| "preview-place".into())
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.enter_design(i, Stage::Placement, cx)
                            })),
                    ),
            )
    }
    pub(super) fn project_view(&self, window: &Window, cx: &Context<Self>) -> Div {
        let s = &self.planner;
        let ui = self.ui;
        let width = f32::from(window.viewport_size().width);
        let location_entry = s
            .project
            .map_or(Entry::Home, |p| Entry::Location(p, s.folder));
        let body = div()
            .id("project-plans")
            .debug_selector(|| "project-manager".into())
            .w_full()
            .h_full()
            .overflow_y_scroll()
            .child(self.project_contents(cx));
        let title = if !s.project_search.read(cx).value().trim().is_empty() {
            "Search results".into()
        } else {
            s.project
                .map_or_else(|| "All projects".into(), |p| location(&s.book, p, s.folder))
        };
        let center = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .gap_2()
            .child(
                self.project_header("plans-heading")
                    .child(
                        ui.label(title, TEXT, FONT_HEADING)
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate(),
                    )
                    .when_some(s.preview, |v, i| {
                        v.child(ui.button("rename-plan", "Rename", false, true).on_click(
                            cx.listener(move |v, _, w, cx| {
                                v.begin_create(Create::RenameRack(i), w, cx)
                            }),
                        ))
                        .child(
                            ui.button("duplicate-plan", "Duplicate", false, true)
                                .on_click(
                                    cx.listener(move |v, _, _, cx| v.duplicate_design(i, cx)),
                                ),
                        )
                    }),
            )
            .child(
                ui.island()
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .flex_1()
                    .p_3()
                    .debug_selector(|| "plans-content".into())
                    .child(s.scroll[1].view(
                        ui.0,
                        scrollbars::Area::RecordFields,
                        self.project_context(body, location_entry, cx),
                    )),
            )
            .child(
                ui.island()
                    .px_3()
                    .py_2()
                    .child(ui.meta("Drag racks to folders. Right-click for more actions.")),
            );
        let tree = width >= 1450. || s.preview.is_none();
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap_2()
            .when(tree, |v| {
                v.child(self.project_tree((width * 0.18125).clamp(218., 348.), cx))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(self.project_bar(width < 1600., cx))
                    .child(center),
            )
            .when(width >= 1450. || s.preview.is_some(), |v| {
                v.child(self.preview_panel(if width < 1350. { 440. } else { 480. }, cx))
            })
            .children(self.project_popup(cx))
    }
    fn preview_rack(&self, d: &Design) -> Div {
        let ui = self.ui;
        let s = &self.planner;
        let mut rack = div()
            .flex()
            .flex_col()
            .w_full()
            .bg(ui.rgb(BG))
            .rounded_md()
            .p_1();
        for u in (1..=d.size).rev() {
            let slot = d.at(u);
            let start = slot.map_or(u, |p| p.start);
            if slot.is_some_and(|p| start + p.item.height - 1 != u) {
                continue;
            }
            let mut row = div()
                .flex()
                .relative()
                .flex_none()
                .w_full()
                .items_center()
                .rounded_sm()
                .mb(px(3.))
                .bg(ui.rgb(SURFACE))
                .h(px(36. * f32::from(u + 1 - start) - 3.))
                .child(self.rack_scale(start, u, false, "preview-left"));
            if let Some(p) = slot {
                row = row
                    .child(
                        s.front_image(&p.item, s.find(&p.item).is_some(), ui)
                            .debug_selector(move || format!("library-face-{start}"))
                            .h_full()
                            .flex_1()
                            .min_w_0(),
                    )
                    .when(
                        s.preview_labels && s.fronts.get(&p.item).is_some_and(Option::is_some),
                        |v| {
                            v.child(
                                div()
                                    .absolute()
                                    .left(px(32.))
                                    .bottom(px(6.))
                                    .right(px(32.))
                                    .flex()
                                    .items_center()
                                    .child(
                                        div()
                                            .debug_selector(move || format!("library-name-{start}"))
                                            .min_w_0()
                                            .rounded_md()
                                            .bg(rgba(0x080a10de))
                                            .px_2()
                                            .text_size(px(12.))
                                            .text_color(rgb(0xffffff))
                                            .truncate()
                                            .child(p.label().to_owned()),
                                    ),
                            )
                        },
                    );
            } else {
                row = row.child(div().flex_1());
            }
            rack = rack.child(row.child(self.rack_scale(start, u, false, "preview-right")));
        }
        rack
    }
}
