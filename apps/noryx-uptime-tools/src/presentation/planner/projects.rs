use super::*;
use data::Design;
mod library;
mod templates;
pub(super) use templates::TemplateEdit;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum LibraryPage {
    Projects,
    Templates,
    Trash,
}
pub(super) use library::LibraryDialog;
use noryx_ui::icons::IconName;

const OPEN_RACK: &str = "Open";
const OPEN_WINDOW: &str = "Open in new Window";
const PLACE_RACK: &str = "Place in Save";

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
            match Book::open_projects(path, chrono::Utc::now().timestamp()) {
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
                    s.reset_pick();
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
    pub(super) fn open_detached(&mut self, i: usize, cx: &mut Context<Self>) {
        let s = &self.planner;
        let mut book = s.book.clone();
        let sources = s.sources.clone();
        let fronts = s.fronts.clone();
        let backs = s.backs.clone();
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
                    s.sources = sources;
                    s.fronts = fronts;
                    s.backs = backs;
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
        if let Some(editor) = s.template_edit.take() {
            s.book = editor.library;
            s.previous = None;
            s.library_page = LibraryPage::Templates;
            s.title
                .update(cx, |field, cx| field.set_value(&s.book.current().name, cx));
        }
        s.spatial.enabled = false;
        s.views.open(stage == Stage::Designer, &self.preferences);
        s.labels = self.preferences.rack_labels.unwrap_or(true);
        s.labels_3d = self.preferences.labels_3d();
        s.template_catalog = false;
        s.stage = stage;
        s.preview = None;
        s.reset_pick();
        s.preview_devices = false;
        s.placement = Default::default();
        for handle in &s.scroll {
            handle.scroll_to_start();
        }
        if stage == Stage::Placement {
            s.placement_search
                .update(cx, |field, cx| field.set_value("", cx));
            self.show_rack_scene(cx);
        } else if stage == Stage::Designer {
            s.previous = None;
            let d = s.book.current();
            s.project = Some(d.project);
            s.folder = d.group;
            self.remember_rack();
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
        s.library_page = LibraryPage::Projects;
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
            Create::Template(Some(i)) => s.book.templates[i].name.clone(),
            Create::ProjectSettings => s.book.projects[s.project.expect("Project selection")]
                .name
                .clone(),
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
            Create::Template(None) => "New template",
            Create::Template(Some(_)) => "Rename template",
            Create::ProjectSettings => "Project settings",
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
            .when(kind == Create::ProjectSettings, |body| {
                body.child(ui.meta("Project name"))
            })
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
                            if kind == Create::ProjectSettings {
                                "Save"
                            } else if matches!(
                                kind,
                                Create::Project | Create::Folder | Create::Template(None)
                            ) {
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
                            if let Create::Template(index) = kind {
                                this.name_template(index, name, cx);
                                return;
                            }
                            let folder = if kind == Create::ProjectSettings {
                                None
                            } else {
                                s.folder
                            };
                            let project = s.project;
                            this.design_change(cx, |b| match kind {
                                Create::Project => b.new_project(name),
                                Create::RenameRack(i) => {
                                    b.plans[i].name = name;
                                    Ok(())
                                }
                                Create::Template(_) => anyhow::bail!("Open Templates first."),
                                Create::ProjectSettings | Create::RenameLocation => {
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
    fn remember_rack(&mut self) {
        let s = &self.planner;
        if s.template_edit.is_some() || s.owner.is_some() {
            return;
        }
        let b = &s.book;
        let d = b.current();
        self.home.record(
            home::Target::Rack {
                library: s.path.clone(),
                index: b.active,
                project: d.project,
                epoch: b.removal_epoch,
                name: d.name.clone(),
                project_name: b.project().name.clone(),
            },
            d.name.clone(),
            format!(
                "{}  ·  {}U  ·  {}",
                b.project().name,
                d.size,
                device_count(d.devices.len())
            ),
        );
    }

    pub(in crate::presentation) fn home_rack(
        &mut self,
        target: Option<home::Target>,
        create: bool,
        cx: &mut Context<Self>,
    ) {
        if self.planner.stage == Stage::Placement {
            self.home_notice(
                "Finish or leave the active placement before switching racks.",
                cx,
            );
            return;
        }
        if let Some(home::Target::Rack {
            index,
            project,
            epoch,
            name,
            project_name,
            library,
        }) = &target
        {
            let b = &self.planner.book;
            if self.planner.path.as_ref() != library.as_ref() {
                self.home_notice("This rack belongs to another library. Check the application folder in General settings.",cx);
                return;
            }
            if self.planner.stage == Stage::Designer
                && self.planner.template_edit.is_none()
                && b.active == *index
                && b.removal_epoch == *epoch
                && b.current().project == *project
                && b.current().name == *name
                && b.project().name == *project_name
            {
                self.remember_rack();
                return;
            }
        }
        if self.planner.stage != Stage::Projects {
            self.rack_stage(Stage::Projects, cx);
            if self.planner.stage != Stage::Projects {
                return;
            }
        } else {
            self.refresh_projects(cx);
        }
        if self.planner.locked.is_some() || self.planner.error.is_some() {
            return;
        }
        let s = &self.planner;
        if let Some(home::Target::Rack {
            index,
            project,
            epoch,
            name,
            project_name,
            ..
        }) = target
        {
            if s.book.removal_epoch == epoch
                && s.book
                    .plans
                    .get(index)
                    .is_some_and(|d| d.project == project && d.name == name)
                && s.book
                    .projects
                    .get(project)
                    .is_some_and(|p| p.name == project_name)
            {
                self.enter_design(index, Stage::Designer, cx);
            } else {
                self.browse(None, None, cx);
                self.home_notice(
                    "Rack renamed, removed or reorganized. Choose it again in Projects.",
                    cx,
                );
            }
        } else if create && let Some(p) = s.project {
            self.new_design(p, s.folder, cx);
        } else {
            self.browse(None, None, cx);
        }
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
        let actions: &[(&str, IconName)] = match item {
            Entry::Home => &[("New project", IconName::FolderPlus)],
            Entry::Location(..) => &[
                ("Rename", IconName::Pencil),
                ("New folder inside", IconName::FolderPlus),
                ("New rack inside", IconName::Server),
            ],
            Entry::Rack(_) => &[
                (OPEN_RACK, IconName::FolderOpen),
                (OPEN_WINDOW, IconName::ExternalLink),
                (PLACE_RACK, IconName::Database),
                ("Rename", IconName::Pencil),
                ("Duplicate…", IconName::Copy),
                ("Move to Trash…", IconName::Trash),
                ("Export rack…", IconName::ExternalLink),
            ],
        };
        for (n, &(action, icon)) in actions.iter().enumerate() {
            menu = menu.child(
                self.context_action(("project-action", n), icon, action, "")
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
                                4 => v.duplicate_design(i, cx),
                                6 => v.portable(
                                    Some(files::Document::device(&v.planner.book.plans[i], false)),
                                    cx,
                                ),
                                _ => v.delete_design(i, cx),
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
                    .when(
                        s.library_page == LibraryPage::Projects && s.project.is_none(),
                        |v| v.bg(ui.rgb(HOVER)),
                    )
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
                let current = s.library_page == LibraryPage::Projects
                    && s.project == Some(p)
                    && s.folder == f;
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
                ui.island()
                    .p_2()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.library_link(
                        LibraryPage::Templates,
                        "open-templates",
                        "Templates",
                        "noryx-icons/boxes.svg",
                        b.templates.len(),
                        cx,
                    ))
                    .child(self.library_link(
                        LibraryPage::Trash,
                        "open-trash",
                        "Trash",
                        "noryx-icons/trash.svg",
                        b.trash.len(),
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .child(
                                ui.icon_button(
                                    "studio-import",
                                    IconName::FileImport,
                                    "Import…",
                                    false,
                                    s.locked.is_none(),
                                )
                                .flex_grow()
                                .on_click(cx.listener(|v, _, _, cx| v.portable(None, cx))),
                            )
                            .child(
                                ui.icon_button(
                                    "library-files",
                                    IconName::FolderOpen,
                                    "Show files",
                                    false,
                                    s.path.is_some(),
                                )
                                .flex_grow()
                                .on_click(cx.listener(
                                    |v, _, _, cx| {
                                        if let Some(p) = &v.planner.path {
                                            cx.reveal_path(&p.with_file_name("Projects"));
                                        }
                                    },
                                )),
                            ),
                    )
                    .child(
                        ui.icon_button(
                            "new-project",
                            IconName::PlusSign,
                            "New project",
                            false,
                            true,
                        )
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
                .child(
                    ui.icon_button(
                        "project-export",
                        IconName::FileExport,
                        "Export…",
                        false,
                        true,
                    )
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.portable(Some(files::Document::project(&v.planner.book, p)), cx)
                    })),
                )
                .child(
                    ui.icon_button(
                        "project-settings",
                        IconName::Settings02,
                        "Project settings",
                        false,
                        true,
                    )
                    .debug_selector(|| "project-settings".into())
                    .on_click(
                        cx.listener(|v, _, w, cx| v.begin_create(Create::ProjectSettings, w, cx)),
                    ),
                );
        } else {
            line = line.child(self.pm_icon(IconName::DashboardSquare01)).child(
                ui.label("All projects", TEXT, FONT_TITLE)
                    .font_weight(FontWeight::SEMIBOLD),
            );
        }
        self.project_header("project-path").child(line)
    }

    fn explorer_tools(&self, narrow: bool, cx: &Context<Self>) -> Div {
        let s = &self.planner;
        let ui = self.ui;
        let mut actions = div()
            .debug_selector(|| "explorer-actions".into())
            .flex()
            .gap_2()
            .items_center()
            .flex_none();
        if let Some(p) = s.project {
            let folder = s.folder;
            actions = actions
                .child(
                    ui.icon_button("new-folder", IconName::FolderAdd, "New folder", false, true)
                        .debug_selector(|| "new-folder".into())
                        .on_click(cx.listener(|v, _, w, cx| v.begin_create(Create::Folder, w, cx))),
                )
                .child(self.preset_button(cx))
                .child(
                    ui.icon_button("new-rack", IconName::PlusSign, "New rack", true, true)
                        .debug_selector(|| "new-rack".into())
                        .on_click(cx.listener(move |v, _, _, cx| v.new_design(p, folder, cx))),
                );
        } else {
            actions = actions.child(
                ui.icon_button(
                    "project-create",
                    IconName::PlusSign,
                    "New project",
                    true,
                    true,
                )
                .on_click(cx.listener(|v, _, w, cx| v.begin_create(Create::Project, w, cx))),
            );
        }
        let filters = div()
            .debug_selector(|| "explorer-filters".into())
            .flex()
            .h(px(32.))
            .when(!narrow, |v| v.flex_1())
            .min_w_0()
            .items_center()
            .gap_2()
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .max_w(px(460.))
                    .child(s.project_search.clone()),
            )
            .child(ui.meta("Sort by"))
            .child(
                self.select_button(select::Target::ProjectSort, cx)
                    .w(px(130.)),
            );
        div()
            .flex()
            .gap_2()
            .flex_none()
            .mb_3()
            .when(narrow, |r| r.flex_col())
            .child(filters)
            .child(actions)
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
                                device_count(d.devices.len())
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
        let mut modes = ui.segment_track();
        for (n, name) in ["Layout", "3D", "Devices"].into_iter().enumerate() {
            let active = if s.scene {
                n == 1
            } else if s.preview_devices {
                n == 2
            } else {
                n == 0
            };
            modes = modes.child(
                ui.segment(("preview-mode", n), name, active, n != 1 || s.ready)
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
        modes = div()
            .flex()
            .items_center()
            .gap_2()
            .flex_none()
            .child(modes)
            .child(div().flex_1())
            .when(!s.preview_devices && !s.scene, |v| {
                v.child(
                    ui.smooth_toggle(
                        "preview-labels",
                        "Labels",
                        s.preview_labels,
                        noryx_ui::ControlSize::Small,
                        true,
                    )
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
                        ui.icon_button("preview-open", IconName::FolderOpen, OPEN_RACK, true, true)
                            .debug_selector(|| "preview-open".into())
                            .flex_grow()
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.enter_design(i, Stage::Designer, cx)
                            })),
                    )
                    .child(
                        ui.icon_button(
                            "preview-window",
                            IconName::ArrowUpRight01,
                            OPEN_WINDOW,
                            false,
                            s.ready,
                        )
                        .debug_selector(|| "preview-window".into())
                        .flex_grow()
                        .on_click(cx.listener(move |v, _, _, cx| v.open_detached(i, cx))),
                    )
                    .child(
                        ui.icon_button(
                            "preview-place",
                            IconName::Database,
                            PLACE_RACK,
                            false,
                            true,
                        )
                        .debug_selector(|| "preview-place".into())
                        .flex_grow()
                        .on_click(
                            cx.listener(move |v, _, _, cx| v.enter_design(i, Stage::Placement, cx)),
                        ),
                    ),
            )
    }
    pub(super) fn project_view(&self, window: &Window, cx: &Context<Self>) -> Div {
        let s = &self.planner;
        let ui = self.ui;
        let width = f32::from(window.viewport_size().width);
        let tree_width = (width * 0.18125).clamp(218., 348.);
        if s.library_page != LibraryPage::Projects {
            let content = match s.library_page {
                LibraryPage::Trash => self.trash_page(cx),
                LibraryPage::Templates => self.templates_page(cx),
                LibraryPage::Projects => unreachable!(),
            };
            return div()
                .flex()
                .flex_1()
                .min_h_0()
                .gap_2()
                .child(self.project_tree(tree_width, cx))
                .child(content);
        }
        let tree = width >= 1450. || s.preview.is_none();
        let preview = width >= 1450. || s.preview.is_some();
        let preview_width = 480.;
        let center_width = width
            - 16.
            - if tree { tree_width + 8. } else { 0. }
            - if preview { preview_width + 8. } else { 0. };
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
                        v.child(
                            ui.icon_button(
                                "rename-plan",
                                IconName::PencilEdit01,
                                "Rename",
                                false,
                                true,
                            )
                            .on_click(cx.listener(
                                move |v, _, w, cx| v.begin_create(Create::RenameRack(i), w, cx),
                            )),
                        )
                        .child(
                            ui.icon_button(
                                "duplicate-plan",
                                IconName::Copy01,
                                "Duplicate…",
                                false,
                                true,
                            )
                            .debug_selector(|| "duplicate-plan".into())
                            .on_click(cx.listener(move |v, _, _, cx| v.duplicate_design(i, cx))),
                        )
                        .child(
                            ui.icon_button(
                                "delete-plan",
                                IconName::Delete02,
                                "Delete…",
                                false,
                                true,
                            )
                            .debug_selector(|| "delete-plan".into())
                            .on_click(cx.listener(move |v, _, _, cx| v.delete_design(i, cx))),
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
                    .child(self.explorer_tools(center_width < 740., cx))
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
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap_2()
            .when(tree, |v| v.child(self.project_tree(tree_width, cx)))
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
            .when(preview, |v| v.child(self.preview_panel(preview_width, cx)))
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
            let stack = d.stack(u);
            let slot = stack.map(|g| g.base).or_else(|| d.at(u));
            let start = slot.map_or(u, |p| p.start);
            if slot.is_some_and(|p| start + stack.map_or(p.item.height, |g| g.height) - 1 != u) {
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
                        s.stack_front(stack, p, ui)
                            .debug_selector(move || format!("library-face-{start}"))
                            .h_full()
                            .flex_1()
                            .min_w_0(),
                    )
                    .when(
                        s.preview_labels && s.face(&p.item).is_some_and(Option::is_some),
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
                                            .child(
                                                stack.map_or_else(
                                                    || p.designer_label(),
                                                    |g| g.label(),
                                                ),
                                            ),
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
