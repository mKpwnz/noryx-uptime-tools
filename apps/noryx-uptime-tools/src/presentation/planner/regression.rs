use super::{Book, Item, Page};

fn right_click(point: gpui::Point<gpui::Pixels>, cx: &mut gpui::VisualTestContext) {
    let button = gpui::MouseButton::Right;
    cx.simulate_mouse_down(point, button, Default::default());
    cx.simulate_mouse_up(point, button, Default::default());
}

#[gpui::test]
fn home_rack_draft_survives_and_renamed_target_stays_closed(cx: &mut gpui::TestAppContext) {
    use super::{
        Stage,
        editor_regression::{draw, fixture},
        home::Target,
        theme,
    };
    let (view, cx) = fixture(cx);
    let target = view.update(cx, |v, cx| {
        v.page = Page::Rack;
        v.preferences.rack_view = theme::RackView::Layout;
        v.preferences.rack_labels = Some(true);
        v.planner.ready = true;
        v.rack_stage(Stage::Designer, cx);
        let b = &v.planner.book;
        let target = Target::Rack {
            library: v.planner.path.clone(),
            index: b.active,
            project: b.current().project,
            name: b.current().name.clone(),
            project_name: b.project().name.clone(),
            epoch: 0,
        };
        v.planner.original = Some(b.clone());
        target
    });
    draw(&view, cx);
    let button = cx.debug_bounds("menu-home").unwrap().center();
    cx.simulate_click(button, Default::default());
    draw(&view, cx);
    view.update(cx, |v, cx| {
        assert!(v.page == Page::Home && v.planner.draft_name().is_some());
        assert!(v.planner.resume.is_some());
        v.page = Page::Rack;
        v.home_rack(Some(target.clone()), false, cx);
        assert!(v.planner.stage == Stage::Designer && v.planner.original.is_some());
        v.planner.original = None;
        v.rack_stage(Stage::Projects, cx);
        v.planner.book.plans[0].name = "Renamed".into();
        v.home_rack(Some(target), false, cx);
        assert!(v.planner.stage == Stage::Projects && v.error && v.status.contains("renamed"));
    });
}

#[gpui::test]
fn rack_view_setup_and_independent_labels(cx: &mut gpui::TestAppContext) {
    use super::{
        Stage,
        editor_regression::{draw, fixture},
        theme,
    };
    let (view, cx) = fixture(cx);
    let temp = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
    let path = temp.path().join("settings.json");
    view.update(cx, |v, cx| {
        v.page = Page::Rack;
        v.preferences.rack_labels = None;
        v.preferences.rack_view = theme::RackView::Layout;
        v.planner.views.test_settings = Some(path.clone());
        v.planner.ready = true;
        v.rack_stage(Stage::Designer, cx);
    });
    let click = |id: &'static str, cx: &mut gpui::VisualTestContext| {
        draw(&view, cx);
        let p = cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("missing {id}"))
            .center();
        cx.simulate_click(p, gpui::Modifiers::default());
        draw(&view, cx);
    };
    click("default-view-3", cx);
    click("default-labels", cx);
    view.update(cx, |v, _| v.planner.scene = true);
    click("confirm-profile", cx);
    assert!(
        path.exists(),
        "No file saved. Setup still visible at {:?}",
        cx.debug_bounds("confirm-profile")
    );
    // GPUI 0.2.2 keeps old debug bounds. Check live state for dismissals.
    assert!(view.read_with(cx, |v, _| v.planner.views.setup.is_none()));
    let saved = std::fs::read(&path).unwrap();
    let prefs: theme::Preferences = serde_json::from_slice(&saved).unwrap();
    assert_eq!(prefs.designer_view(), theme::RackView::Design);
    assert_eq!(prefs.rack_labels, Some(false));
    assert!(view.read_with(cx, |v, _| v.planner.editing_3d() && !v.planner.labels));
    click("designer-view", cx);
    click("rack-mode-1", cx);
    assert_eq!(prefs.rack_labels_3d, Some(true));
    assert!(cx.debug_bounds("profile-Default").is_none());
    assert!(cx.debug_bounds("profile-Custom").is_none());
    click("rack-labels-2d", cx);
    assert!(view.read_with(cx, |v, _| v.planner.live
        && v.planner.labels
        && v.planner.labels_3d));
    click("rack-labels-3d", cx);
    assert!(view.read_with(cx, |v, _| v.planner.live
        && v.planner.labels
        && !v.planner.labels_3d));
    click("designer-view", cx);
    click("edit-defaults", cx);
    click("default-view-0", cx);
    click("cancel-profile", cx);
    assert_eq!(std::fs::read(&path).unwrap(), saved);
    assert!(view.read_with(cx, |v, _| v.planner.live
        && v.planner.labels
        && v.planner.original.is_none()));
    view.update(cx, |v, cx| {
        v.rack_stage(Stage::Projects, cx);
        v.rack_stage(Stage::Designer, cx);
        assert!(v.planner.editing_3d() && !v.planner.labels);
        v.pause_racks(cx);
        assert_eq!(v.planner.resume, Some(theme::RackView::Design));
        v.preferences.set_designer_view(theme::RackView::Layout);
        v.preferences.rack_labels = Some(true);
        v.update_rack_defaults();
        v.start_default_view(cx);
        assert!(!v.planner.scene && v.planner.labels && v.planner.preview_labels);
    });
}

#[gpui::test]
fn rack_session_save_discard_and_cancel(cx: &mut gpui::TestAppContext) {
    use super::{
        Stage,
        editor_regression::{draw, fixture},
    };
    let (view, cx) = fixture(cx);
    let temp = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
    let path = temp.path().join("session.json");
    view.update(cx, |v, cx| {
        v.page = Page::Rack;
        let s = &mut v.planner;
        s.stage = Stage::Designer;
        s.ready = true;
        s.path = Some(path.clone());
        s.project = Some(0);
        v.design_change(cx, |b| b.edit().resize(24));
        assert!(v.planner.original.is_some());
    });
    let click = |id: &'static str, cx: &mut gpui::VisualTestContext| {
        draw(&view, cx);
        let point = cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("missing {id}"))
            .center();
        cx.simulate_click(point, gpui::Modifiers::default());
        draw(&view, cx);
    };
    click("design-window", cx);
    assert!(cx.debug_bounds("rack-save-close").is_some());
    assert!(cx.debug_bounds("rack-discard-close").is_none());
    click("rack-cancel-close", cx);
    assert!(!path.exists());
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            v.navigate(Page::Settings, window, cx);
            assert!(v.page == Page::Settings);
            assert!(!v.allow_rack_close(cx));
        })
    });
    click("rack-cancel-close", cx);
    assert!(!path.exists());
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            assert!(!v.planner.confirming());
            v.navigate(Page::Rack, window, cx);
            assert!(v.planner.stage == Stage::Designer && v.planner.project == Some(0));
            assert_eq!(v.planner.book.current().size, 24);
            v.rack_stage(Stage::Placement, cx);
            v.navigate(Page::Settings, window, cx);
            v.navigate(Page::Rack, window, cx);
            assert!(v.planner.stage == Stage::Placement);
            v.rack_stage(Stage::Projects, cx);
        })
    });
    click("rack-save-close", cx);
    assert_eq!(Book::load(&path).unwrap().current().size, 24);
    view.update(cx, |v, cx| {
        assert!(v.planner.stage == Stage::Projects && v.allow_rack_close(cx));
        v.preferences.rack_view = super::theme::RackView::Layout;
        v.rack_stage(Stage::Designer, cx);
        v.design_change(cx, |b| b.edit().resize(12));
        v.rack_stage(Stage::Projects, cx);
    });
    click("rack-discard-close", cx);
    assert_eq!(view.read_with(cx, |v, _| v.planner.book.current().size), 24);
    assert_eq!(Book::load(&path).unwrap().current().size, 24);
    let windows = view.read_with(cx, |_, cx| cx.windows().len());
    view.update(cx, |v, cx| {
        v.rack_stage(Stage::Designer, cx);
        v.design_change(cx, |b| b.edit().resize(12));
    });
    click("design-window", cx);
    click("rack-save-close", cx);
    assert_eq!(Book::load(&path).unwrap().current().size, 12);
    view.read_with(cx, |v, cx| {
        assert_eq!(cx.windows().len(), windows + 1, "{:?}", v.planner.error);
        assert!(v.planner.original.is_none());
    });
}

#[gpui::test]
fn rack_catalog_sizes_and_placement_summary(cx: &mut gpui::TestAppContext) {
    use super::editor_regression::fixture;
    use gpui::{IntoElement, point, px, size};
    let (view, cx) = fixture(cx);
    view.update(cx,|this,cx|{
        this.page=Page::Rack;
        let s=&mut this.planner;
        s.stage=super::Stage::Designer;
        s.ready=true;
        s.pending=true;
        let p=crate::explorer::products::source(std::path::Path::new("fixture"));
        for i in 0..20{
            let model=super::Model::from_row(&serde_json::json!({"id":format!("item-{i}"),"u_size":1,"capex_dollars":25.0,"pack_units":5}),"Blanking panel",None).unwrap();
            let mut item=Item::from(&p,&model).unwrap();
            if i>=5 {
                item.source="com.noryx.hardware.servers".into();
                item.version="0.3.12".into();
                item.workshop=Some(3845896762+i);
                if i>5{item.source=format!("com.test.sample{i}");}
            }
            s.list.push(super::Product{model,item,search:String::new()});
        }
        let item=s.list[0].item.clone();
        s.book.edit().place(1,item.clone(),None).unwrap();
        s.book.edit().place(2,item.clone(),None).unwrap();
        s.book.edit().place(42,Item{id:"mpo_plate_tray_1u6".into(),kind:"Patch panel".into(),..item},None).unwrap();
        assert_eq!(s.estimate(),"$10 · 1 not priced");
        cx.notify();
    });
    let render = |cx: &mut gpui::VisualTestContext, dimensions| {
        for _ in 0..3 {
            cx.draw(point(px(0.), px(0.)), dimensions, |_, _| {
                view.clone().into_any_element()
            });
            cx.run_until_parked();
        }
    };
    for (w, h, cols) in [(1800., 1000., 2), (1920., 1080., 2), (2560., 1440., 2)] {
        let dimensions = size(px(w), px(h));
        cx.simulate_resize(dimensions);
        for live in [true, false] {
            view.update(cx, |this, cx| {
                let s = &mut this.planner;
                s.stage = super::Stage::Designer;
                s.live = live;
                s.scene = live;
                s.sources_open = true;
                cx.notify();
            });
            render(cx, dimensions);
            let cards = [
                "catalog-card-0",
                "catalog-card-1",
                "catalog-card-2",
                "catalog-card-3",
            ]
            .map(|id| cx.debug_bounds(id).unwrap());
            let card = |n: usize| cards[n];
            let first = card(0);
            let front = cx.debug_bounds("catalog-front-0").unwrap();
            eprintln!(
                "{w} live={live} front {:?} first {:?} next {:?}",
                front.size,
                first,
                card(cols)
            );
            assert_eq!(first.top(), card(cols - 1).top());
            assert_eq!(first.left(), card(cols).left());
            assert!(card(cols).top() > first.bottom());
            assert_eq!(front.left() - first.left(), px(12.));
            assert_eq!(first.right() - front.right(), px(12.));
            assert!(front.size.width >= px(if live { 186. } else { 336. }));
            if w == 2560. {
                assert!(front.size.width >= px(if live { 366. } else { 576. }));
            }
            assert!(cx.debug_bounds("rack-inspector").is_none());
            let rail = cx.debug_bounds("rack-u-42").unwrap();
            assert!(first.left() > rail.right());
            if live {
                assert!(cx.debug_bounds("rack-full-image").unwrap().right() < rail.left());
            }
            let settings = cx.debug_bounds("rack-settings").unwrap();
            let b = cx.debug_bounds("designer-view").unwrap();
            assert_eq!(b.size.height, settings.size.height);
            assert_eq!(b.top(), settings.top());
            let toggle = cx.debug_bounds("rack-labels-2d").unwrap();
            assert!(toggle.top() > b.bottom());
            let name = cx.debug_bounds("rack-mod-label-1").unwrap();
            let version = cx.debug_bounds("rack-count-1").unwrap();
            assert!(
                name.size.width >= px(152.)
                    && name.right() <= version.left()
                    && version.size.width >= px(22.),
                "{name:?} {version:?}"
            );
        }
        view.update(cx, |this, cx| {
            this.planner.stage = super::Stage::Placement;
            this.planner.placement.source = Some("test.save".into());
            cx.notify();
        });
        render(cx, dimensions);
        let rack = cx.debug_bounds("placement-rack").unwrap();
        let face = cx.debug_bounds("placement-face-1").unwrap();
        assert!(
            face.size.width >= px(146.)
                && face.size.height >= px(13.)
                && face.left() > rack.left()
                && face.right() < rack.right(),
            "{face:?} {rack:?}"
        );
        let products = cx.debug_bounds("placement-products").unwrap();
        assert!(rack.right() < products.left());
        assert!(rack.bottom() < px(h));
        let next = cx.debug_bounds("purchase-scope").unwrap();
        let back = cx.debug_bounds("source-back").unwrap();
        let viewer = cx.debug_bounds("placement-3d").unwrap();
        assert!(
            back.left() > rack.right()
                && next.left() > back.right()
                && next.bottom() <= viewer.bottom()
        );
        assert!(rack.bottom() >= next.bottom());
        let controls = cx.debug_bounds("rack-angle-controls").unwrap();
        assert!(controls.top() < viewer.top() + px(20.) && controls.right() <= viewer.right());
        for id in ["rack-labels-3d", "rack-sides"] {
            assert!(controls.contains(&cx.debug_bounds(id).unwrap().center()));
        }
        assert!(cx.debug_bounds("placement-product-1").is_some());
        assert!(cx.debug_bounds("placement-product-2").is_none());
    }
}

#[gpui::test]
fn rack_global_templates_without_a_project_selection(cx: &mut gpui::TestAppContext) {
    use super::editor_regression::{draw, fixture};
    let (view, cx) = fixture(cx);
    let tmp = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
    let path = tmp.path().join("library.json");
    view.update(cx, |v, cx| {
        v.page = Page::Rack;
        let s = &mut v.planner;
        s.ready = true;
        s.pending = true;
        s.path = Some(path.clone());
        let source = crate::explorer::products::source(tmp.path());
        let model = super::Model::from_row(
            &serde_json::json!({"id":"fixture","rack_units":1}),
            "Server",
            None,
        )
        .unwrap();
        let item = Item::from(&source, &model).unwrap();
        s.list.push(super::Product {
            model,
            item,
            search: "fixture".into(),
        });
        cx.notify();
    });
    let click = |id: &'static str, cx: &mut gpui::VisualTestContext| {
        let p = cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("missing {id}"))
            .center();
        cx.simulate_click(p, gpui::Modifiers::default());
        draw(&view, cx);
    };
    draw(&view, cx);
    click("open-templates", cx);
    click("new-template", cx);
    view.update(cx, |v, cx| {
        v.planner
            .folder_name
            .update(cx, |f, cx| f.set_value("Stack", cx))
    });
    click("confirm-create", cx);
    assert!(cx.debug_bounds("template-editor").is_some());
    assert!(cx.debug_bounds("rack-settings").is_none());
    assert!(cx.debug_bounds("templates").is_none());
    click("catalog-card-0", cx);
    click("rack-u-47", cx);
    click("rack-u-44", cx);
    assert!(cx.debug_bounds("template-scale").is_some());
    let guide = cx.debug_bounds("limit-2d-4").unwrap();
    let fourth = cx.debug_bounds("rack-u-44").unwrap();
    assert!((guide.center().y - fourth.bottom()).abs() < gpui::px(2.));
    click("template-contents", cx);
    assert!(cx.debug_bounds("template-part-0-47").is_some());
    let top = cx.debug_bounds("template-front-0-47").unwrap();
    let bottom = cx.debug_bounds("template-front-0-44").unwrap();
    assert!(top.size.width > gpui::px(100.) && top.size.width == bottom.size.width);
    assert!(bottom.top() - top.top() > top.size.height * 2.);
    assert!(
        view.read_with(cx, |v, _| v.planner.book.current().template_summary()
            == "2 devices · 4U span · 2U occupied")
    );
    view.update(cx, |v, _| v.planner.scene = true);
    click("designer-view", cx);
    click("rack-mode-1", cx);
    assert!(view.read_with(cx, |v, _| v.planner.live && v.planner.template_stack()));
    assert!(cx.debug_bounds("rack-viewer").is_some());
    view.update(cx, |v, _| {
        let camera = crate::explorer::studio::Camera::default();
        v.planner.spatial.geometry =
            Some(crate::explorer::studio::RackGeometry::cabinet_fixture(48));
        v.explorer.displayed = Some((camera, (820, 660)));
        v.planner.labels_3d = false;
        assert!(v.template_limits_3d(1.).is_some());
    });
    draw(&view, cx);
    assert!(cx.debug_bounds("limit-3d-4").is_some());
    click("designer-view", cx);
    click("rack-mode-0", cx);
    assert!(!path.exists());
    click("save-template", cx);
    assert!(cx.debug_bounds("templates-page").is_some());
    let saved = Book::load(&path).unwrap();
    assert_eq!(saved.plans, Book::default().plans);
    assert_eq!(saved.templates.len(), 1);
    let template = &saved.templates[0];
    assert_eq!(template.span(), 4);
    assert!(template.at(1).is_some() && template.at(4).is_some());
    view.update(cx, |v, cx| {
        let template = &mut v.planner.book.templates[0];
        let first = template.devices[0].clone();
        template.devices = (1..=48)
            .map(|start| super::data::Placement {
                start,
                ..first.clone()
            })
            .collect();
        cx.notify();
    });
    draw(&view, cx);
    let bounds = cx.debug_bounds("library-template-0").unwrap();
    assert!(
        bounds.size.height <= gpui::px(188.) && bounds.size.height >= gpui::px(140.),
        "{bounds:?}"
    );
    assert!(bounds.contains(&cx.debug_bounds("template-front-0-48").unwrap().center()));
    assert!(bounds.contains(&cx.debug_bounds("template-front-0-1").unwrap().center()));
    view.update(cx, |v, cx| {
        v.planner.book.templates[0] = template.clone();
        cx.notify();
    });
    draw(&view, cx);
    click("edit-template-0", cx);
    click("catalog-card-0", cx);
    click("rack-u-47", cx);
    click("stage-0", cx);
    click("rack-save-close", cx);
    let saved = Book::load(&path).unwrap();
    assert_eq!(saved.templates[0].devices.len(), 3);
    assert_eq!(saved.plans, Book::default().plans);
    click("rename-template-0", cx);
    view.update(cx, |v, cx| {
        v.planner
            .folder_name
            .update(cx, |f, cx| f.set_value("Stack II", cx))
    });
    click("confirm-create", cx);
    assert_eq!(Book::load(&path).unwrap().templates[0].name, "Stack II");
    click("remove-template-0", cx);
    assert_eq!(Book::load(&path).unwrap().templates.len(), 1);
    click("delete-template", cx);
    assert!(Book::load(&path).unwrap().templates.is_empty());
    click("project-home", cx);
    assert!(cx.debug_bounds("project-manager").is_some());
}

#[gpui::test]
fn rack_project_explorer(cx: &mut gpui::TestAppContext) {
    use super::editor_regression::{draw, fixture};
    let (view, cx) = fixture(cx);
    let temp = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
    let path = temp.path().join("folders.json");
    view.update(cx, |this, cx| {
        this.page = Page::Rack;
        this.preferences.rack_view = super::theme::RackView::Layout;
        this.planner.ready = true;
        this.planner.path = Some(path.clone());
        cx.notify();
    });
    let click = |id: &'static str, cx: &mut gpui::VisualTestContext| {
        let at = cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("missing {id}"))
            .center();
        cx.simulate_click(at, gpui::Modifiers::default());
        draw(&view, cx);
    };
    draw(&view, cx);
    for (id, name) in [
        ("new-project", "Campus"),
        ("new-folder", "AZ1"),
        ("new-folder", "Network"),
    ] {
        click(id, cx);
        view.update(cx, |this, cx| {
            assert!(this.planner.creating.is_some());
            this.planner
                .folder_name
                .update(cx, |input, cx| input.set_value(name, cx));
        });
        draw(&view, cx);
        click("confirm-create", cx);
        if id == "new-folder" {
            click(
                if name == "AZ1" {
                    "folder-tile-0"
                } else {
                    "folder-tile-1"
                },
                cx,
            );
        }
    }
    assert_eq!(view.read_with(cx, |v, _| v.planner.folder), Some(1));
    click("project-settings", cx);
    view.update(cx, |v, cx| {
        v.planner
            .folder_name
            .update(cx, |f, cx| f.set_value("Campus 2", cx))
    });
    click("confirm-create", cx);
    let project = Book::load(&path).unwrap().projects[1].clone();
    assert_eq!(project.name, "Campus 2");
    assert_eq!(project.folders[1], "Network");
    click("new-rack", cx);
    assert!(
        view.read_with(cx, |v, _| v.planner.stage == super::Stage::Designer
            && !v.planner.scene)
    );
    assert_eq!(Book::load(&path).unwrap().current().group, Some(1));
    click("stage-0", cx);
    let at = cx.debug_bounds("open-design-1").unwrap().center();
    cx.simulate_mouse_down(at, gpui::MouseButton::Right, gpui::Modifiers::default());
    draw(&view, cx);
    cx.simulate_mouse_up(at, gpui::MouseButton::Right, gpui::Modifiers::default());
    let menu = cx.debug_bounds("project-context").unwrap();
    let action = cx.debug_bounds("project-action-3").unwrap();
    assert!(action.size.width >= menu.size.width - gpui::px(12.));
    click("project-action-3", cx);
    view.update(cx, |v, cx| {
        v.planner
            .folder_name
            .update(cx, |f, cx| f.set_value("Core", cx))
    });
    click("confirm-create", cx);
    assert_eq!(Book::load(&path).unwrap().current().name, "Core");
    let from = cx.debug_bounds("open-design-1").unwrap().center();
    let to = cx.debug_bounds("tree-1-1").unwrap().center();
    let mods = gpui::Modifiers::default();
    let left = gpui::MouseButton::Left;
    cx.simulate_mouse_down(from, left, mods);
    for at in [
        from + gpui::point(gpui::px(10.), gpui::px(0.)),
        to + gpui::point(gpui::px(2.), gpui::px(0.)),
        to,
    ] {
        cx.simulate_mouse_move(at, Some(left), mods);
        draw(&view, cx);
    }
    cx.simulate_mouse_up(to, left, mods);
    draw(&view, cx);
    click("preview-open", cx);
    assert_eq!(Book::load(&path).unwrap().current().group, Some(0));
    assert!(view.read_with(cx, |v, _| v.planner.stage == super::Stage::Designer));
    click("stage-0", cx);
    let from = cx.debug_bounds("open-design-1").unwrap().center();
    let to = cx.debug_bounds("folder-tile-1").unwrap().center();
    let left = gpui::MouseButton::Left;
    let mods = gpui::Modifiers::default();
    cx.simulate_mouse_down(from, left, mods);
    for at in [
        from + gpui::point(gpui::px(10.), gpui::px(0.)),
        to + gpui::point(gpui::px(2.), gpui::px(0.)),
        to,
    ] {
        cx.simulate_mouse_move(at, Some(left), mods);
        draw(&view, cx);
    }
    cx.simulate_mouse_up(to, left, mods);
    draw(&view, cx);
    assert_eq!(Book::load(&path).unwrap().current().group, Some(1));
    click("open-design-1", cx);
    click("duplicate-plan", cx);
    click("copy-target-0-0", cx);
    click("copy-rack", cx);
    let copied = Book::load(&path).unwrap();
    assert_eq!(copied.current().project, 0);
    assert_eq!(copied.current().group, None);
    assert_eq!(copied.plans.len(), 3);
    click("delete-plan", cx);
    click("trash-confirm", cx);
    let after = Book::load(&path).unwrap();
    assert_eq!(after.plans.len(), 2);
    assert_eq!(after.trash.len(), 1);
    click("open-trash", cx);
    assert!(cx.debug_bounds("trash-page").is_some());
    assert!(cx.debug_bounds("project-home").is_some());
    assert!(view.read_with(cx, |v, _| v.planner.library_dialog.is_none()));
    click("restore-rack-0", cx);
    let restored = Book::load(&path).unwrap();
    assert_eq!(restored.plans.len(), 3);
    assert!(restored.trash.is_empty());
    click("delete-plan", cx);
    click("trash-confirm", cx);
    click("open-trash", cx);
    let trashed = Book::load(&path).unwrap();
    click("purge-rack-0", cx);
    click("cancel-library", cx);
    assert!(Book::load(&path).unwrap() == trashed);
    click("purge-rack-0", cx);
    click("purge-confirm", cx);
    let purged = Book::load(&path).unwrap();
    assert!(purged.trash.is_empty());
    assert_eq!(purged.plans, trashed.plans);
    assert!(view.read_with(cx, |v, _| v.planner.previous.is_none()
        && v.planner.library_dialog.is_none()));
}

#[gpui::test]
fn explorer_uses_catalog_image_handle(cx: &mut gpui::TestAppContext) {
    use std::sync::Arc;
    let (view, cx) = super::editor_regression::fixture(cx);
    view.update(cx, |v, cx| {
        let mut pack = crate::explorer::products::source(std::path::Path::new("fixture"));
        let model = super::Model::from_row(
            &serde_json::json!({"id":"gateway","rack_units":2}),
            "Appliance",
            None,
        )
        .unwrap();
        let item = Item::from(&pack, &model).unwrap();
        pack.models.push(model);
        v.explorer.catalog.packages.push(pack);
        v.choose_model(0, 0, cx);
        let image = Arc::new(gpui::RenderImage::new(vec![image::Frame::new(
            image::RgbaImage::new(32, 6),
        )]));
        v.planner.fronts.insert(item.clone(), Some(image.clone()));
        assert!(v.uses_catalog_face());
        assert!(Arc::ptr_eq(&v.explorer_face().unwrap(), &image));
        v.planner.fronts.insert(item, None);
        assert!(!v.uses_catalog_face());
    });
}

#[gpui::test]
fn rack_3d_interactive(cx: &mut gpui::TestAppContext) {
    use super::editor_regression::{draw, fixture};
    use crate::explorer::studio::{Camera, RackGeometry};
    use gpui::{Modifiers, MouseButton, point, px};
    let (view, cx) = fixture(cx);
    let tmp = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
    let path = tmp.path().join("scene.json");
    let camera = Camera::default();
    let frame = RackGeometry::fixture();
    view.update(cx, |v, cx| {
        v.page = Page::Rack;
        v.discovery.game = None;
        let s = &mut v.planner;
        s.stage = super::Stage::Designer;
        s.ready = true;
        s.pending = true;
        s.path = Some(path.clone());
        let pack = crate::explorer::products::source(tmp.path());
        let model = super::Model::from_row(
            &serde_json::json!({"id":"server","rack_units":4,"capex":275000000000_i64}),
            "Server",
            None,
        )
        .unwrap();
        let item = Item::from(&pack, &model).unwrap();
        s.list.push(super::Product {
            model,
            item,
            search: String::new(),
        });
        s.scene = true;
        s.live = true;
        cx.notify();
    });
    let mods = Modifiers::default();
    let left = MouseButton::Left;
    draw(&view, cx);
    let trigger = cx.debug_bounds("designer-view").unwrap().center();
    cx.simulate_click(trigger, mods);
    draw(&view, cx);
    let pos = cx.debug_bounds("rack-mode-3").unwrap().center();
    cx.simulate_click(pos, mods);
    let install = |cx: &mut gpui::VisualTestContext| {
        view.update(cx, |v, cx| {
            let s = &mut v.planner;
            s.scene_ticket = std::sync::Arc::new(());
            s.scene = true;
            s.spatial.enabled = true;
            s.error = None;
            s.spatial.geometry = Some(frame);
            v.explorer.image = Some(std::sync::Arc::new(gpui::RenderImage::new(vec![
                image::Frame::new(image::RgbaImage::new(82, 66)),
            ])));
            v.explorer.displayed = Some((camera, (820, 660)));
            cx.notify();
        });
        draw(&view, cx);
    };
    assert!(view.read_with(cx, |v, _| v.planner.editing_3d()));
    install(cx);
    let bounds = cx.debug_bounds("edit-rails").unwrap();
    let rows = frame.project(camera, (820, 660), 42);
    let at = |u: usize| {
        let q = rows[u - 1];
        let p = (q[0] + q[1] + q[2] + q[3]) * 0.25;
        point(
            bounds.left() + bounds.size.width * p.x,
            bounds.top() + bounds.size.height * p.y,
        )
    };
    let drag = |from: gpui::Point<gpui::Pixels>,
                to: gpui::Point<gpui::Pixels>,
                cx: &mut gpui::VisualTestContext| {
        cx.simulate_mouse_down(from, left, mods);
        for p in [
            from + point(px(10.), px(0.)),
            to + point(px(2.), px(0.)),
            to,
        ] {
            cx.simulate_mouse_move(p, Some(left), mods);
            draw(&view, cx);
        }
        cx.simulate_mouse_up(to, left, mods);
        draw(&view, cx);
    };
    view.update(cx, |v, _| {
        let s = &mut v.planner;
        s.spatial.install_test_preview(s.list[0].item.clone());
    });
    let from = cx.debug_bounds("catalog-card-0").unwrap().center();
    cx.simulate_mouse_down(from, left, mods);
    cx.simulate_mouse_move(from + point(px(10.), px(0.)), Some(left), mods);
    draw(&view, cx);
    cx.simulate_mouse_move(at(30), Some(left), mods);
    draw(&view, cx);
    cx.simulate_mouse_move(at(20), Some(left), mods);
    draw(&view, cx);
    cx.run_until_parked();
    draw(&view, cx);
    cx.run_until_parked();
    draw(&view, cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.planner.spatial.visible_preview()),
        Some((17, 4, 0x2ccc88))
    );
    let ghost = cx.debug_bounds("rack-hologram").unwrap();
    assert!(
        ghost.contains(&at(18)) && !ghost.contains(&at(30)),
        "{ghost:?} at {:?}",
        at(18)
    );
    assert_eq!(
        view.read_with(cx, |v, _| v.planner.book.current().used()),
        0
    );
    cx.simulate_mouse_up(at(20), left, mods);
    draw(&view, cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.planner.book.current().used()),
        4
    );
    install(cx);
    view.update(cx, |v, _| {
        let s = &mut v.planner;
        s.spatial.install_test_preview(s.list[0].item.clone());
    });
    cx.simulate_mouse_down(from, left, mods);
    cx.simulate_mouse_move(from + point(px(10.), px(0.)), Some(left), mods);
    draw(&view, cx);
    cx.simulate_mouse_move(at(19), Some(left), mods);
    draw(&view, cx);
    cx.run_until_parked();
    draw(&view, cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.planner.spatial.visible_preview()),
        Some((16, 4, 0xe95764))
    );
    cx.simulate_mouse_up(at(19), left, mods);
    draw(&view, cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.planner.book.current().used()),
        4
    );
    assert_eq!(cx.debug_bounds("edit-rails").unwrap(), bounds);
    let label = cx.debug_bounds("model-label-17").unwrap();
    assert!(bounds.contains(&label.center()));
    let toggle = cx.debug_bounds("rack-labels-3d").unwrap().center();
    cx.simulate_click(toggle, mods);
    draw(&view, cx);
    assert!(
        view.read_with(cx, |v, _| !v.planner.labels_3d && v.planner.labels),
        "toggle at {toggle:?} failed"
    );
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    draw(&view, cx);
    assert!(view.read_with(cx, |v, _| v.device_labels(1.).is_none()));
    let ctrl = Modifiers {
        control: true,
        ..mods
    };
    cx.simulate_click(at(18), ctrl);
    draw(&view, cx);
    assert!(view.read_with(cx, |v, _| v.planner.marked(17)
        && v.device_labels(1.).is_some()));
    view.update(cx, |v, _| {
        for yaw in [
            std::f32::consts::PI,
            std::f32::consts::FRAC_PI_2,
            -std::f32::consts::FRAC_PI_2,
        ] {
            v.explorer.displayed = Some((Camera { yaw, ..camera }, (820, 660)));
            assert!(v.device_labels(1.).is_some());
        }
    });
    install(cx);
    cx.simulate_click(at(18), ctrl);
    draw(&view, cx);
    assert!(view.read_with(cx, |v, _| !v.planner.marked(17)));
    cx.simulate_click(toggle, mods);
    draw(&view, cx);
    drag(at(18), at(10), cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.planner.book.current().devices[0].start),
        9
    );
    install(cx);
    let moved = cx.debug_bounds("model-label-9").unwrap();
    assert!(moved.center().y > label.center().y);
    assert!(view.read_with(cx, |v, _| v.planner.book.current().at(17).is_none()));
    cx.simulate_click(at(10), mods);
    draw(&view, cx);
    view.read_with(cx, |v, _| {
        assert!(v.planner.menu.is_none() && v.planner.marked(9))
    });
    cx.simulate_keystrokes("f2");
    draw(&view, cx);
    view.update(cx, |v, cx| {
        assert!(v.planner.batch.prompt.is_some());
        v.planner
            .local_name
            .update(cx, |field, cx| field.set_value("Core", cx));
    });
    cx.simulate_keystrokes("enter");
    draw(&view, cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.planner.book.current().at(9).unwrap().label(), "Core")
    });
    cx.simulate_click(at(10), mods);
    draw(&view, cx);
    cx.simulate_keystrokes("delete");
    draw(&view, cx);
    assert!(cx.debug_bounds("confirm-device-action").is_some());
    cx.simulate_keystrokes("escape");
    draw(&view, cx);
    view.read_with(cx, |v, _| {
        assert!(v.planner.batch.prompt.is_none() && v.planner.book.current().at(9).is_some())
    });
    let rear = Camera {
        yaw: std::f32::consts::PI,
        ..camera
    };
    view.update(cx, |v, cx| {
        v.explorer.displayed = Some((rear, (820, 660)));
        v.planner.batch.picked.clear();
        cx.notify();
    });
    draw(&view, cx);
    let q = frame.project(rear, (820, 660), 42)[9];
    let center = (q[0] + q[1] + q[2] + q[3]) * 0.25;
    let rear_device = point(
        bounds.left() + bounds.size.width * center.x,
        bounds.top() + bounds.size.height * center.y,
    );
    cx.simulate_click(rear_device, mods);
    draw(&view, cx);
    assert!(view.read_with(cx, |v, _| v.planner.marked(9)));
    right_click(rear_device, cx);
    draw(&view, cx);
    assert!(view.read_with(cx, |v, _| v.planner.menu.is_some_and(|(u, _)| u == 9)));
    cx.simulate_keystrokes("escape");
    install(cx);
    let original = view.read_with(cx, |v, _| v.planner.book.current().clone());
    view.update(cx, |v, _| {
        let plan = v.planner.book.edit();
        let other = plan.at(9).unwrap().item.clone();
        plan.place(13, other, None).unwrap();
        plan.group_devices(&[9, 13].into(), true).unwrap();
    });
    right_click(at(10), cx);
    draw(&view, cx);
    assert!(view.read_with(cx, |v, _| v.planner.batch.picked == [9, 13].into()));
    assert!(cx.debug_bounds("group-window").is_some());
    let rack = cx.debug_bounds("group-rack").unwrap();
    assert!(rack.right() < cx.debug_bounds("device-actions").unwrap().left());
    let pos = cx.debug_bounds("group-part-13").unwrap().center();
    cx.simulate_click(pos, mods);
    draw(&view, cx);
    let pos = cx.debug_bounds("rename-unit").unwrap().center();
    cx.simulate_click(pos, mods);
    draw(&view, cx);
    view.update(cx, |v, cx| {
        v.planner
            .local_name
            .update(cx, |f, cx| f.set_value("Backup", cx))
    });
    cx.simulate_keystrokes("enter");
    draw(&view, cx);
    assert_eq!(cx.debug_bounds("group-rack").unwrap().origin, rack.origin);
    assert!(view.read_with(cx, |v, _| v.planner.menu.is_some_and(|(u, _)| u == 13)));
    let pos = cx.debug_bounds("group-part-9").unwrap().center();
    cx.simulate_click(pos, mods);
    draw(&view, cx);
    assert!(view.read_with(cx, |v, _| v.planner.batch.picked == [9].into()));
    cx.simulate_keystrokes("f2");
    draw(&view, cx);
    assert!(cx.debug_bounds("group-edit").unwrap().left() > rack.right());
    cx.simulate_keystrokes("escape");
    draw(&view, cx);
    assert!(view.read_with(cx, |v, _| v.planner.batch.prompt.is_none()
        && v.planner.group_menu().is_some()));
    let close = cx.debug_bounds("close-device-menu").unwrap().center();
    cx.simulate_click(close, mods);
    draw(&view, cx);
    assert!(view.read_with(cx, |v, _| v.planner.menu.is_none()));
    view.update(cx, |v, cx| {
        let d = v.planner.book.edit();
        assert_eq!(d.at(9).unwrap().label(), "Core");
        assert_eq!(d.at(13).unwrap().label(), "Backup");
        assert_eq!(d.members(9), [9, 13].into());
        v.planner.reset_pick();
        cx.notify();
    });
    draw(&view, cx);
    install(cx);
    assert!(cx.debug_bounds("model-stack-label-9").is_some());
    let grab = at(14);
    cx.simulate_mouse_down(grab, left, mods);
    cx.simulate_mouse_move(at(22), Some(left), mods);
    draw(&view, cx);
    view.read_with(cx, |v, _| {
        let (start, h, color, _) = v.planner.feedback(false).unwrap();
        assert_eq!((start, h, color), (17, 8, 0x2ccc88));
    });
    cx.simulate_mouse_up(at(22), left, mods);
    draw(&view, cx);
    view.update(cx, |v, cx| {
        let d = v.planner.book.edit();
        assert_eq!(d.members(17), [17, 21].into());
        assert_eq!(d.at(21).unwrap().label(), "Backup");
        *d = original;
        cx.notify();
    });
    install(cx);
    right_click(at(10), cx);
    draw(&view, cx);
    let pos = cx.debug_bounds("rack-menu-remove").unwrap().center();
    cx.simulate_click(pos, mods);
    draw(&view, cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.planner.book.current().used()),
        0
    );
    let pos = cx.debug_bounds("rack-undo").unwrap().center();
    cx.simulate_click(pos, mods);
    draw(&view, cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.planner.book.current().used()),
        4
    );
    assert!(!path.exists());
    install(cx);
    view.update(cx, |v, _| {
        v.planner.stage = super::Stage::Projects;
        let mut empty = v.planner.book.current().clone();
        empty.devices.clear();
        v.planner.book.plans.push(empty);
        v.planner.book.active = 1;
        v.planner.preview = Some(0);
        v.planner.labels_3d = true;
        v.planner.preview_labels = false;
        assert!(v.device_labels(1.).is_some());
        v.planner.labels_3d = false;
        assert!(v.device_labels(1.).is_none());
        v.planner.labels_3d = true;
        v.explorer.displayed = Some((
            Camera {
                yaw: std::f32::consts::PI,
                ..camera
            },
            (820, 660),
        ));
        assert!(v.device_labels(1.).is_some());
        v.explorer.displayed = Some((
            Camera {
                yaw: std::f32::consts::FRAC_PI_2,
                ..camera
            },
            (820, 660),
        ));
        assert!(v.device_labels(1.).is_some());
    });
}

#[test]
#[ignore = "Installed catalogue, in-memory only"]
fn preset_devices_match_the_installed_catalog() {
    let game = std::env::var("NORYX_TEST_GAME").unwrap();
    let root = std::env::var("NORYX_TEST_ROOT").unwrap();
    let p = crate::explorer::products::read(game.as_ref(), root.as_ref()).unwrap();
    let mut book = Book::default();
    for preset in super::data::PRESETS {
        let item = p
            .models
            .iter()
            .find(|m| m.id == preset.id)
            .and_then(|m| Item::from(&p, m))
            .unwrap();
        book.preset(0, None, preset, item).unwrap();
        assert!(book.current().at(preset.size).unwrap().fixed);
    }
    let trays = p
        .models
        .iter()
        .filter_map(|m| Item::from(&p, m))
        .filter(Item::tray)
        .count();
    assert_eq!(trays, 1);
}
#[gpui::test]
#[ignore = "Installed catalog and GPU, isolated in-memory test"]
fn rack_live_preview_tracks_edits(cx: &mut gpui::TestAppContext) {
    use super::editor_regression::{draw, fixture};
    let (view, cx) = fixture(cx);
    let game = std::env::var("NORYX_TEST_GAME").unwrap();
    let tmp = tempfile::tempdir_in(std::env::var("NORYX_TEST_ROOT").unwrap()).unwrap();
    let package = crate::explorer::products::read(game.as_ref(), tmp.path()).unwrap();
    let model = package
        .models
        .iter()
        .find(|m| m.category == "Server" && m.units == Some(2) && m.preview().is_some())
        .unwrap()
        .clone();
    let item = Item::from(&package, &model).unwrap();
    view.update(cx, |this, cx| {
        this.page = Page::Rack;
        this.discovery.game = Some(game.into());
        let s = &mut this.planner;
        s.ready = true;
        s.path = Some(tmp.path().join("live.json"));
        s.list.push(super::Product {
            model,
            item,
            search: String::new(),
        });
        this.rack_stage(super::Stage::Designer, cx);
    });
    let click = |id: &'static str, cx: &mut gpui::VisualTestContext| {
        let p = cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("missing {id}"))
            .center();
        cx.simulate_click(p, gpui::Modifiers::default());
        draw(&view, cx);
        cx.run_until_parked();
        draw(&view, cx);
    };
    draw(&view, cx);
    cx.run_until_parked();
    draw(&view, cx);
    let frame = |cx: &gpui::VisualTestContext| {
        view.read_with(cx, |v, _| {
            assert!(v.planner.error.is_none(), "{:?}", v.planner.error);
            assert!(v.planner.live && v.planner.scene);
            v.explorer.image.clone().expect("3D image")
        })
    };
    let before = frame(cx);
    let viewport = cx.debug_bounds("rack-full-image").unwrap();
    let panel = cx.debug_bounds("rack-viewer").unwrap();
    let controls = cx.debug_bounds("rack-angle-controls").unwrap();
    assert_eq!(viewport.top(), panel.top());
    assert_eq!(viewport.bottom(), panel.bottom());
    assert!(cx.debug_bounds("rack-navigation").is_none());
    assert!(controls.contains(&cx.debug_bounds("rack-labels-3d").unwrap().center()));
    assert!((controls.center().x - panel.center().x).abs() <= gpui::px(1.));
    let bar = cx.debug_bounds("rack-toolbar").unwrap();
    for button in [
        "rack-cost",
        "rack-save",
        "rack-png",
        "rack-settings",
        "designer-view",
        "stage-0",
    ] {
        let bar = if matches!(button, "rack-save" | "rack-cost") {
            cx.debug_bounds("rack-commit").unwrap()
        } else {
            bar
        };
        let control = cx.debug_bounds(button).unwrap();
        assert!(
            (control.center().y - bar.center().y).abs() <= gpui::px(1.),
            "{button} {control:?} in {bar:?}"
        );
    }
    click("catalog-card-0", cx);
    click("rack-u-42", cx);
    let mounted = frame(cx);
    assert!(!std::sync::Arc::ptr_eq(&before, &mounted));
    assert_eq!(
        view.read_with(cx, |v, _| v.planner.book.current().used()),
        2
    );
    let cost = view.read_with(cx, |v, _| v.planner.estimate());
    assert!(cost.starts_with('$') && cost != "$0", "{cost}");
    right_click(cx.debug_bounds("rack-u-41").unwrap().center(), cx);
    draw(&view, cx);
    click("rack-menu-remove", cx);
    assert_eq!(view.read_with(cx, |v, _| v.planner.estimate()), "$0");
    assert!(!std::sync::Arc::ptr_eq(&mounted, &frame(cx)));
    assert_eq!(
        view.read_with(cx, |v, _| v.planner.book.current().used()),
        0
    );
    view.update(cx, |v, cx| assert!(v.save_design(cx)));
    click("stage-0", cx);
    click("open-design-0", cx);
    click("preview-mode-1", cx);
    cx.run_until_parked();
    draw(&view, cx);
    assert!(
        view.read_with(cx, |v, _| v.planner.scene && v.explorer.image.is_some()),
        "Missing project scene"
    );
    click("preview-mode-0", cx);
    assert!(!view.read_with(cx, |v, _| v.planner.scene));
    view.update(cx, |v, cx| {
        let item = v.planner.list[0].item.clone();
        v.planner.book.edit().place(1, item, None).unwrap();
        v.rack_stage(super::Stage::Placement, cx);
    });
    draw(&view, cx);
    cx.run_until_parked();
    draw(&view, cx);
    assert!(cx.debug_bounds("placement-overview").is_some());
    assert!(cx.debug_bounds("rack-full-image").is_some());
    view.read_with(cx, |v, _| {
        assert!(v.planner.scene && v.explorer.image.is_some())
    });
}

#[test]
#[ignore = "Local Workshop hardware geometry"]
fn rack_style_geometry() -> anyhow::Result<()> {
    use crate::explorer::{Package, studio::Mesh};
    let root = std::env::var("NORYX_TEST_WORKSHOP")?;
    let mut budget = 4096;
    let mut groups = std::collections::BTreeMap::<_, Vec<_>>::new();
    for id in ["3860523027", "3846407594"] {
        let package = Package::read(std::path::Path::new(&root).join(id), &mut budget)?;
        for model in package
            .models
            .iter()
            .filter(|m| matches!(m.category, "Cable manager" | "Blanking panel"))
        {
            let item = Item::from(&package, model).expect("mountable hardware");
            let mesh = Mesh::hardware(model, None, true, 0)?;
            groups
                .entry(mesh.geometry_signature())
                .or_default()
                .push(item);
        }
    }
    let mut families = std::collections::BTreeSet::new();
    let mut variants = 0;
    for items in groups.values() {
        let first = &items[0];
        eprintln!(
            "{} · {:?} · {} variants",
            first.id,
            first.family(),
            items.len()
        );

        if let Some(key) = first.family() {
            families.insert(key);
            assert!(items.iter().all(|i| i.family() == Some(key)));
            variants += items.len();
        } else {
            assert!(items.iter().all(|i| i.family().is_none()));
        }
    }
    assert_eq!((families.len(), variants), (12, 90));
    Ok(())
}

#[test]
fn rack_style_identity_requires_an_exact_pack_model_and_height() {
    let mut item = Item {
        source: "com.noryx.rack.utilities".into(),
        workshop: None,
        version: "1".into(),
        id: "nx-blank-1u".into(),
        name: "Plate".into(),
        kind: "Blanking panel".into(),
        height: 1,
        cassettes: 0,
    };
    let family = item.family().unwrap().to_owned();
    item.source = "com.noryx.ai".into();
    assert!(item.family().is_none());
    item.id = "nx-blank-1u-gold".into();
    assert_eq!(item.family(), Some(family.as_str()));
    item.height = 2;
    assert!(item.family().is_none());
    item.height = 1;
    item.id.push_str("-bottom");
    assert!(item.family().is_none());
    item.id = "nx-blank-1u-gold".into();
    item.source = "other.pack".into();
    assert!(item.family().is_none());
}

#[gpui::test]
fn rack_updated_models_keep_identity_without_guessing(cx: &mut gpui::TestAppContext) {
    let (view, cx) = super::editor_regression::fixture(cx);
    let tmp = tempfile::tempdir().unwrap();
    let pack = crate::explorer::products::source(tmp.path());
    view.update(cx, |v, _| {
        let s = &mut v.planner;
        for (source, id) in [
            ("com.noryx.rack.utilities", "nx-ring-1u-champagne"),
            ("com.noryx.ai", "nx-guide-1u-gold"),
        ] {
            let model = super::Model::from_row(
                &serde_json::json!({"id":id,"rack_units":1}),
                "Cable manager",
                None,
            )
            .unwrap();
            let mut current = Item::from(&pack, &model).unwrap();
            current.source = source.into();
            current.workshop = Some(123);
            current.version = "0.3.15".into();
            let mut old = current.clone();
            old.version = "0.3.12".into();
            old.name = "Previous label".into();
            s.fronts.insert(current.clone(), None);
            s.list.push(super::Product {
                model,
                item: current.clone(),
                search: id.to_string(),
            });
            assert_eq!(s.current_item(&old), current);
            assert!(s.face(&old).is_some());
            for mismatch in [
                Item {
                    height: 2,
                    ..old.clone()
                },
                Item {
                    workshop: None,
                    ..old.clone()
                },
                Item {
                    id: "different".into(),
                    ..old.clone()
                },
                Item {
                    source: "different".into(),
                    ..old.clone()
                },
            ] {
                assert!(s.find(&mismatch).is_none());
            }
            s.ambiguous.insert(current);
            assert!(s.find(&old).is_none());
        }
    });
}

#[gpui::test]
fn rack_batch_workflow(cx: &mut gpui::TestAppContext) {
    use super::editor_regression::{draw, fixture};
    let (view, cx) = fixture(cx);
    let tmp = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
    let path = tmp.path().join("layout.json");
    view.update(cx, |this, cx| {
        this.page = Page::Rack;
        let s = &mut this.planner;
        s.ready = true;
        s.pending = true;
        s.stage = super::Stage::Designer;
        s.scene = false;
        s.path = Some(path.clone());
        this.preferences.rack_view = super::theme::RackView::Layout;
        let p = crate::explorer::products::source(tmp.path());
        for i in 0..4 {
            let model = super::Model::from_row(
                &serde_json::json!({"id":format!("server-{i}"),"rack_units":1}),
                "Server",
                None,
            )
            .unwrap();
            let mut item = Item::from(&p, &model).unwrap();
            if i < 2 {
                item.source = "com.noryx.rack.utilities".into();
                item.kind = "Cable manager".into();
                item.id = ["nx-finger-1u-default", "nx-finger-1u-arm"][i].into();
            }
            s.backs.insert(
                item.clone(),
                std::sync::Arc::new(gpui::RenderImage::new(vec![image::Frame::new(
                    image::RgbaImage::new(350, 33),
                )])),
            );
            let image =
                gpui::RenderImage::new(vec![image::Frame::new(image::RgbaImage::new(350, 33))]);
            s.fronts
                .insert(item.clone(), Some(std::sync::Arc::new(image)));
            s.list.push(super::Product {
                model,
                item,
                search: format!("server-{i}"),
            });
        }
        cx.notify();
    });
    let click = |id: &'static str, cx: &mut gpui::VisualTestContext| {
        let p = cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("missing {id}"))
            .center();
        cx.simulate_click(p, gpui::Modifiers::default());
        draw(&view, cx);
    };
    draw(&view, cx);
    let search = cx.debug_bounds("catalog-search").unwrap();
    click("kind-1", cx);
    assert_eq!(cx.debug_bounds("catalog-search"), Some(search));
    click("multi-color", cx);
    assert_eq!(cx.debug_bounds("catalog-search"), Some(search));
    assert!(cx.debug_bounds("catalog-card-0").is_some());
    view.read_with(cx, |v, _| {
        let matches = v.planner.results(None, "");
        assert_eq!(matches.len(), 1);
        assert!(matches[0].item.family().is_some());
        assert!(v.planner.filters.category == super::CatalogKind::MultiColor);
    });
    click("templates", cx);
    assert_eq!(cx.debug_bounds("catalog-search"), Some(search));
    assert!(cx.debug_bounds("rack-source-filter").is_some());
    click("hardware", cx);
    assert_eq!(cx.debug_bounds("catalog-search"), Some(search));
    assert!(cx.debug_bounds("styles").is_none());
    click("style-dots-0", cx);
    click("pick-finish-1", cx);
    view.update(cx, |v, cx| {
        assert_eq!(v.planner.selected.as_ref(), Some(&v.planner.list[1].item));
        v.planner.reset_pick();
        cx.notify();
    });
    draw(&view, cx);
    click("flip-product-0", cx);
    view.read_with(cx, |v, _| {
        assert!(v.planner.flipped.contains(&v.planner.list[0].item))
    });
    click("flip-product-0", cx);
    click("flip-product-1", cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.planner.flipped.len(), 1);
        assert!(v.planner.selected.is_none());
        assert!(v.planner.flipped.contains(&v.planner.list[2].item));
    });
    click("flip-product-1", cx);
    assert!(view.read_with(cx, |v, _| v.planner.flipped.is_empty()));
    assert_eq!(
        view.read_with(cx, |v, _| v.planner.results(None, &v.planner.query).len()),
        3
    );
    view.update(cx, |v, _| {
        v.planner.query = "server-1".into();
        assert_eq!(
            v.planner.results(None, &v.planner.query)[0].item.id,
            "nx-finger-1u-arm"
        );
        v.planner.query.clear();
    });
    click("catalog-card-0", cx);
    click("rack-u-42", cx);
    click("rack-u-41", cx);
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    draw(&view, cx);
    assert!(view.read_with(cx, |v, _| v.planner.last_placed.is_none()
        && v.planner.selected.is_none()));
    right_click(cx.debug_bounds("rack-u-42").unwrap().center(), cx);
    draw(&view, cx);
    assert!(cx.debug_bounds("device-actions").is_some());
    click("copy-finish", cx);
    click("pick-family", cx);
    let menu_size = cx.debug_bounds("device-actions").unwrap().size;
    assert!(cx.debug_bounds("style-choice-1").is_none());
    click("change-style", cx);
    let front = cx.debug_bounds("style-front-1").expect("preview");
    assert!(
        front.size.width >= gpui::px(140.),
        "style preview {front:?}"
    );
    click("style-choice-1", cx);
    assert_eq!(cx.debug_bounds("device-actions").unwrap().size, menu_size);
    assert!(cx.debug_bounds("active-style").is_some());
    assert!(view.read_with(cx, |v, _| {
        v.planner
            .book
            .current()
            .devices
            .iter()
            .all(|p| p.item.id == "nx-finger-1u-arm")
    }));
    click("apply-finish", cx);
    assert!(view.read_with(cx, |v, _| {
        v.planner
            .book
            .current()
            .devices
            .iter()
            .all(|p| p.item.id == v.planner.copied_style.as_ref().unwrap().id)
    }));
    click("change-style", cx);
    click("style-choice-1", cx);
    view.update(cx, |v, cx| {
        v.planner
            .book
            .edit()
            .group_devices(&[41, 42].into(), true)
            .unwrap();
        cx.notify();
    });
    draw(&view, cx);
    right_click(cx.debug_bounds("rack-u-41").unwrap().center(), cx);
    draw(&view, cx);
    assert!(cx.debug_bounds("rack-inspector").is_none());
    let before = cx.debug_bounds("group-window").unwrap();
    let grip = cx.debug_bounds("group-title").unwrap().center();
    let delta = gpui::point(gpui::px(68.), gpui::px(46.));
    let mods = gpui::Modifiers::default();
    let left = gpui::MouseButton::Left;
    cx.simulate_mouse_down(grip, left, mods);
    cx.simulate_mouse_move(grip + delta, Some(left), mods);
    draw(&view, cx);
    cx.simulate_mouse_up(grip + delta, left, mods);
    draw(&view, cx);
    let moved = cx.debug_bounds("group-window").unwrap();
    assert_eq!(moved.origin, before.origin + delta);
    for id in ["group-rack", "device-actions"] {
        assert!(moved.contains(&cx.debug_bounds(id).unwrap().center()));
    }
    click("group-part-42", cx);
    click("change-style", cx);
    click("style-choice-0", cx);
    view.read_with(cx, |v, _| {
        let d = v.planner.book.current();
        assert_eq!(d.at(41).unwrap().item.id, "nx-finger-1u-arm");
        assert_eq!(d.at(42).unwrap().item.id, "nx-finger-1u-default");
        assert_eq!(d.members(42), [41, 42].into());
    });
    assert_eq!(
        cx.debug_bounds("group-window").unwrap().origin,
        moved.origin
    );
    assert!(view.read_with(cx, |v, _| v.planner.menu.is_some_and(|(u, _)| u == 42)));
    let rack = cx.debug_bounds("group-rack").unwrap();
    assert!(rack.right() < cx.debug_bounds("device-actions").unwrap().left());
    click("group-part-41", cx);
    click("replace-selection", cx);
    assert!(cx.debug_bounds("group-edit").is_none());
    click("batch-choice-0", cx);
    assert!(
        view.read_with(cx, |v, _| v.planner.menu.is_some_and(|(u, _)| u == 41)
            && v.planner.book.current().at(41).unwrap().item.id
                == "nx-finger-1u-default")
    );
    click("replace-selection", cx);
    click("close-batch", cx);
    assert!(view.read_with(cx, |v, _| v.planner.batch.dialog.is_none()
        && v.planner.group_menu().is_some()));
    click("group-all", cx);
    click("change-style", cx);
    click("style-choice-1", cx);
    assert!(view.read_with(cx, |v, _| {
        v.planner
            .book
            .current()
            .devices
            .iter()
            .all(|p| p.item.id == "nx-finger-1u-arm")
    }));
    assert_eq!(cx.debug_bounds("group-rack").unwrap().origin, rack.origin);
    click("unlink-group", cx);
    assert!(view.read_with(cx, |v, _| v.planner.menu.is_none()));
    right_click(cx.debug_bounds("rack-u-41").unwrap().center(), cx);
    draw(&view, cx);
    click("pick-sku", cx);
    click("replace-selection", cx);
    // The two finishes now share one catalog card.
    click("batch-choice-1", cx);
    for id in ["rack-u-41", "rack-u-42"] {
        let center = cx.debug_bounds(id).unwrap().center();
        cx.simulate_click(
            center,
            gpui::Modifiers {
                control: true,
                ..Default::default()
            },
        );
        draw(&view, cx);
    }
    right_click(cx.debug_bounds("rack-u-42").unwrap().center(), cx);
    draw(&view, cx);
    click("link-group", cx);
    right_click(cx.debug_bounds("rack-u-41").unwrap().center(), cx);
    draw(&view, cx);
    assert!(view.read_with(cx, |v, _| v.planner.batch.picked == [41, 42].into()));
    click("group-part-42", cx);
    assert!(
        view.read_with(cx, |v, _| v.planner.batch.picked == [42].into()
            && !v.planner.marked(41))
    );
    cx.simulate_keystrokes("delete");
    draw(&view, cx);
    assert!(view.read_with(cx, |v, _| v.planner.batch.prompt.is_none()));
    click("group-all", cx);
    assert!(view.read_with(cx, |v, _| v.planner.batch.picked == [41, 42].into()));
    click("rack-menu-remove", cx);
    assert!(view.read_with(cx, |v, _| v.planner.batch.prompt.is_some()));
    cx.simulate_keystrokes("escape");
    draw(&view, cx);
    assert!(view.read_with(cx, |v, _| v.planner.group_menu().is_some()
        && v.planner.batch.prompt.is_none()));
    click("make-template", cx);
    view.update(cx, |v, cx| {
        v.planner
            .batch_name
            .update(cx, |t, cx| t.set_value("Pair", cx))
    });
    click("store-batch", cx);
    assert!(view.read_with(cx, |v, _| v.planner.group_menu().is_some()));
    click("close-device-menu", cx);
    view.update(cx, |v, cx| {
        let s = &mut v.planner;
        let mut tall = s.book.templates[0].clone();
        tall.name = "48U example".into();
        tall.size = 48;
        let first = tall.devices[0].clone();
        tall.devices = (1..=48)
            .map(|start| super::data::Placement {
                start,
                ..first.clone()
            })
            .collect();
        s.book.templates.push(tall);
        cx.notify();
    });
    click("templates", cx);
    view.update(cx, |v, cx| {
        v.planner
            .search
            .update(cx, |field, cx| field.set_value("48U EXAMPLE", cx))
    });
    draw(&view, cx);
    view.read_with(cx, |v, _| {
        assert_eq!(
            v.planner
                .matching_templates()
                .map(|(i, _)| i)
                .collect::<Vec<_>>(),
            vec![1]
        )
    });
    view.update(cx, |v, cx| {
        v.planner
            .search
            .update(cx, |field, cx| field.set_value("", cx))
    });
    draw(&view, cx);
    let tall = cx.debug_bounds("use-entry-1").unwrap();
    assert!(
        tall.size.height <= gpui::px(188.) && tall.size.height >= gpui::px(140.),
        "{tall:?}"
    );
    assert!(tall.contains(&cx.debug_bounds("template-front-1-48").unwrap().center()));
    assert!(tall.contains(&cx.debug_bounds("template-front-1-1").unwrap().center()));
    click("use-entry-1", cx);
    view.update(cx, |v, cx| {
        assert!(v.planner.batch.template.is_none());
        v.planner.book.templates.pop();
        cx.notify();
    });
    draw(&view, cx);
    assert!(cx.debug_bounds("template-catalog").is_some());
    let front = cx.debug_bounds("template-front-0-1").unwrap();
    assert!(front.size.width >= gpui::px(100.) && front.size.height > gpui::px(10.));
    assert!(
        cx.debug_bounds("use-entry-0")
            .unwrap()
            .contains(&front.center())
    );
    assert!(view.read_with(cx, |v, _| {
        v.planner
            .book
            .current()
            .stack(42)
            .is_some_and(|g| g.label() == "G1 · 2 devices · 2U")
    }));
    assert!(cx.debug_bounds("label-u-41").unwrap().size.width > gpui::px(36.));
    let stack = cx.debug_bounds("rack-u-41").unwrap();
    assert_eq!(stack.size.height, gpui::px(69.));
    assert_eq!(
        cx.debug_bounds("stack-part-42").unwrap().bottom(),
        cx.debug_bounds("stack-part-41").unwrap().top()
    );
    check_scale(cx, 0..2);
    let anchor = cx.debug_bounds("stack-part-41").unwrap().center();
    let dest = cx.debug_bounds("rack-u-37").unwrap().center();
    let button = gpui::MouseButton::Left;
    let keys = gpui::Modifiers::default();
    cx.simulate_mouse_down(anchor, button, keys);
    for p in [
        anchor + gpui::point(gpui::px(10.), gpui::px(0.)),
        dest,
        dest,
    ] {
        cx.simulate_mouse_move(p, Some(button), keys);
        draw(&view, cx);
    }
    assert_eq!(
        cx.debug_bounds("rack-drag-preview").unwrap().size.height,
        stack.size.height
    );
    assert_eq!(
        cx.debug_bounds("rack-drop-unit-1").unwrap().top(),
        cx.debug_bounds("rack-u-37").unwrap().top()
    );
    cx.simulate_mouse_up(dest, button, keys);
    draw(&view, cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.planner.book.current().members(37)),
        [37, 38].into()
    );
    click("rack-undo", cx);
    assert!(cx.debug_bounds("template-front-0-2").is_some());
    assert!(view.read_with(cx, |v, _| v.planner.batch.dialog.is_none()));
    let from = cx.debug_bounds("use-entry-0").unwrap().center();
    let to = cx.debug_bounds("rack-u-39").unwrap().center();
    let left = gpui::MouseButton::Left;
    let mods = gpui::Modifiers::default();
    cx.simulate_mouse_down(from, left, mods);
    for p in [from + gpui::point(gpui::px(10.), gpui::px(0.)), to, to] {
        cx.simulate_mouse_move(p, Some(left), mods);
        draw(&view, cx);
    }
    cx.simulate_mouse_up(to, left, mods);
    draw(&view, cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.planner.book.current().members(39)),
        [39].into()
    );
    click("rack-undo", cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.planner.book.current().used()),
        2
    );
    click("use-entry-0", cx);
    click("rack-u-39", cx);
    view.update(cx, |v, cx| assert!(v.save_design(cx)));
    let book = Book::load(&path).unwrap();
    assert_eq!(book.templates.len(), 1);
    assert!(book.families.is_empty());
    let copy = book.current().at(39).unwrap();
    assert_eq!(copy.designer_label(), copy.label());
    assert_eq!(book.current().members(39), [39].into());
    assert_eq!(book.current().members(38), [38].into());
    assert_eq!(book.current().members(42), [41, 42].into());
    click("rack-u-41", cx);
    assert!(view.read_with(cx, |v, _| v.planner.batch.picked == [41, 42].into()));
    cx.simulate_keystrokes("delete");
    draw(&view, cx);
    view.read_with(cx,|v,_|{
        assert_eq!(v.planner.book.current().used(),4);
        assert!(matches!(&v.planner.batch.prompt,Some(super::view::Prompt::Delete(units)) if units==&[41,42].into()));
    });
    cx.simulate_keystrokes("enter");
    draw(&view, cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.planner.book.current().used(), 2);
        assert_eq!(v.planner.book.current().members(39), [39].into());
        assert_eq!(v.planner.book.current().members(38), [38].into());
    });
    click("rack-undo", cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.planner.book.current(), book.current())
    });
    assert!(
        book.current()
            .devices
            .iter()
            .all(|p| p.item.id == "server-2")
    );
}

#[gpui::test]
fn rack_project_catalog_and_settings(cx: &mut gpui::TestAppContext) {
    use super::editor_regression::{draw, fixture};
    let (view, cx) = fixture(cx);
    let tmp = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
    let path = tmp.path().join("layout.json");
    view.update(cx, |this, cx| {
        this.page = Page::Rack;
        let s = &mut this.planner;
        s.ready = true;
        s.pending = true;
        s.path = Some(path.clone());
        this.preferences.rack_view = super::theme::RackView::Layout;
        let p = crate::explorer::products::source(tmp.path());
        for i in 0..100 {
            let model = super::Model::from_row(
                &serde_json::json!({"id":format!("server-{i}"),"rack_units":if i<60{1}else{2}}),
                "Server",
                None,
            )
            .unwrap();
            let mut item = Item::from(&p, &model).unwrap();
            if i >= 60 {
                item.source = "fixture".into();
            }
            s.list.push(super::Product {
                model,
                item,
                search: String::new(),
            });
        }
        cx.notify();
    });
    let click = |id: &'static str, cx: &mut gpui::VisualTestContext| {
        let p = cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("missing {id}"))
            .center();
        cx.simulate_click(p, gpui::Modifiers::default());
        draw(&view, cx);
    };
    draw(&view, cx);
    assert!(cx.debug_bounds("project-manager").is_some());
    assert!(cx.debug_bounds("rack-products").is_none());
    click("project-tile-0", cx);
    click("open-design-0", cx);
    assert!(cx.debug_bounds("preview-window").is_some());
    assert!(cx.debug_bounds("rack-preview").unwrap().size.width >= gpui::px(440.));
    click("preview-mode-2", cx);
    assert!(view.read_with(cx, |v, _| v.planner.preview_devices));
    click("preview-mode-0", cx);
    view.update(cx, |v, cx| {
        let s = &mut v.planner;
        let item = s.list[0].item.clone();
        let top = s.book.current().size;
        s.book.edit().place(top, item, None).unwrap();
        cx.notify();
    });
    draw(&view, cx);
    let face = cx.debug_bounds("library-face-42").unwrap().size;
    assert!(
        face.width >= gpui::px(350.) && face.height == gpui::px(33.),
        "{face:?}"
    );
    view.update(cx, |v, cx| {
        v.planner.book.edit().devices.clear();
        cx.notify();
    });
    draw(&view, cx);
    let windows = view.read_with(cx, |_, cx| cx.windows().len());
    click("preview-window", cx);
    view.read_with(cx, |v, cx| {
        assert_eq!(cx.windows().len(), windows + 1, "{:?}", v.planner.error);
        assert!(v.planner.stage == super::Stage::Projects);
    });
    click("preview-open", cx);
    click("rack-cost", cx);
    click("close-cost", cx);
    click("rack-png", cx);
    for id in [
        "rack-export-0",
        "rack-export-1",
        "rack-export-2",
        "rack-export-3",
        "rack-export-4",
        "rack-export-5",
    ] {
        click(id, cx);
    }
    assert!(view.read_with(cx, |v, _| v.planner.output.len() == 5
        && v.planner.output.contains(&super::export::View::Gallery)
        && !v.planner.output.contains(&super::export::View::Designer)));
    click("cancel-export", cx);
    assert!(cx.debug_bounds("rack-group-1").is_some());
    assert!(cx.debug_bounds("catalog-card-99").is_none());
    view.update(cx, |this, cx| {
        this.planner.scroll[2].scroll_to_end();
        cx.notify();
    });
    draw(&view, cx);
    cx.run_until_parked();
    draw(&view, cx);
    let last = cx.debug_bounds("catalog-card-99").unwrap();
    let viewport = cx.debug_bounds("rack-products").unwrap();
    assert!(viewport.contains(&last.center()), "{viewport:?} {last:?}");
    assert!(view.read_with(cx, |v, _| v.planner.scroll[2].vertical_viewport().0 > 1000.));
    click("rack-source-filter", cx);
    click("rack-scope-3", cx);
    click("source-choice-0", cx);
    click("source-choice-1", cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.planner.results(None, &v.planner.query).len()),
        100
    );
    click("rack-scope-2", cx);
    click("rack-toolbar", cx);
    assert!(
        view.read_with(cx, |v, _| v.planner.results(None, &v.planner.query).len()
            == 40)
    );
    assert!(cx.debug_bounds("rack-group-2").is_some());
    click("rack-group-2", cx);
    assert!(view.read_with(cx, |v, _| v.planner.filters.collapsed.contains(&2)));
    click("rack-source-filter", cx);
    click("rack-scope-1", cx);
    click("rack-toolbar", cx);
    assert!(cx.debug_bounds("rack-group-1").is_some());
    assert!(
        view.read_with(cx, |v, _| v.planner.results(None, &v.planner.query).len()
            == 60)
    );
    click("rack-settings", cx);
    click("rack-size-24", cx);
    click("save-settings", cx);
    click("rack-save", cx);
    assert_eq!(Book::load(&path).unwrap().current().size, 24);
    assert!(view.read_with(cx, |v, _| v.planner.settings.is_none()));
    view.update(cx, |this, cx| {
        this.planner.live = true;
        this.planner.scene = true;
        cx.notify();
    });
    draw(&view, cx);
    assert!(
        cx.debug_bounds("rack-products").unwrap().left()
            > cx.debug_bounds("rack-u-24").unwrap().right()
    );
    click("designer-view", cx);
    click("rack-mode-2", cx);
    assert!(view.read_with(cx, |v, _| !v.planner.live && v.planner.scene));
    click("designer-view", cx);
    click("rack-mode-0", cx);
    assert!(cx.debug_bounds("rack-products").is_some());
}
#[gpui::test]
fn rack_preset_and_mpo_controls(cx: &mut gpui::TestAppContext) {
    use super::super::editor_regression::{draw, fixture};
    let (view, cx) = fixture(cx);
    let dir = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
    let path = dir.path().join("rack.json");
    view.update(cx, |this, cx| {
        this.page = Page::Rack;
        this.planner.stage = super::Stage::Designer;
        let s = &mut this.planner;
        s.ready = true;
        s.path = Some(path.clone());
        s.pending = true;
        this.preferences.rack_view = super::theme::RackView::Layout;
        let p = crate::explorer::products::source(dir.path());
        for id in ["mpo_tray_1u6", "mpo_plate_tray_1u6"] {
            let model = super::Model::from_row(
                &serde_json::json!({"id":id,"u_size":1}),
                "Patch panel",
                None,
            )
            .unwrap();
            s.list.push(super::Product {
                item: Item::from(&p, &model).unwrap(),
                model,
                search: String::new(),
            });
        }
        cx.notify();
    });
    draw(&view, cx);
    let first = cx.debug_bounds("catalog-card-0").unwrap();
    let second = cx.debug_bounds("catalog-card-1").unwrap();
    assert!(first.right() <= second.left() || first.bottom() <= second.top());
    let slot = cx.debug_bounds("rack-u-42").unwrap();
    let lower = cx.debug_bounds("rack-u-41").unwrap();
    assert_eq!(lower.top() - slot.bottom(), gpui::px(3.));
    assert!(slot.size.width <= gpui::px(456.));
    for id in [
        "stage-0",
        "project-tile-0",
        "rack-presets",
        "rack-preset-0",
        "catalog-card-0",
        "rack-u-41",
        "tray-menu",
        "mpo-bay-0",
        "mpo-bay-4",
    ] {
        if id == "tray-menu" {
            right_click(cx.debug_bounds("rack-u-41").unwrap().center(), cx);
        } else {
            let point = cx
                .debug_bounds(id)
                .unwrap_or_else(|| panic!("Missing {id}"))
                .center();
            cx.simulate_click(point, gpui::Modifiers::default());
        }
        draw(&view, cx);
    }
    view.update(cx, |v, cx| assert!(v.save_design(cx)));
    let b = Book::load(&path).unwrap();
    assert_eq!(b.plans.len(), 2);
    assert!(b.current().at(42).unwrap().fixed);
    assert_eq!(b.current().at(41).unwrap().item.cassettes, 17);
    assert!(cx.debug_bounds("remove-u-42").is_none());
    assert!(
        cx.debug_bounds("mpo-bay-4").unwrap().bottom()
            <= cx.debug_bounds("rename-unit").unwrap().top()
    );
    let close = cx.debug_bounds("close-device-menu").unwrap().center();
    cx.simulate_click(close, gpui::Modifiers::default());
    draw(&view, cx);
    let device = cx.debug_bounds("rack-u-41").unwrap().center();
    view.update(cx, |v, cx| {
        let d = v.planner.book.edit();
        let other = d.at(41).unwrap().item.clone();
        d.place(40, other, None).unwrap();
        d.group_devices(&[40, 41].into(), true).unwrap();
        cx.notify();
    });
    draw(&view, cx);
    right_click(device, cx);
    draw(&view, cx);
    for id in ["group-part-40", "mpo-bay-1", "group-part-41", "mpo-bay-2"] {
        let target = cx.debug_bounds(id).unwrap().center();
        cx.simulate_click(target, gpui::Modifiers::default());
        draw(&view, cx);
        assert!(view.read_with(cx, |v, _| v.planner.group_menu().is_some()));
    }
    view.read_with(cx, |v, _| {
        let d = v.planner.book.current();
        assert_eq!(d.at(40).unwrap().item.cassettes, 19);
        assert_eq!(d.at(41).unwrap().item.cassettes, 21);
    });
    let close = cx.debug_bounds("close-device-menu").unwrap().center();
    cx.simulate_click(close, gpui::Modifiers::default());
    view.update(cx, |v, cx| {
        v.planner.book = b;
        v.planner.original = None;
        v.planner.reset_pick();
        cx.notify();
    });
    draw(&view, cx);
    right_click(device, cx);
    draw(&view, cx);
    let remove = cx.debug_bounds("rack-menu-remove").unwrap().center();
    cx.simulate_click(remove, gpui::Modifiers::default());
    draw(&view, cx);
    view.update(cx, |v, cx| assert!(v.save_design(cx)));
    assert!(Book::load(&path).unwrap().current().at(41).is_none());
    assert!(cx.debug_bounds("stage-2").is_none());
    for id in ["stage-0", "open-design-0", "open-design-1", "preview-place"] {
        let at = cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("missing {id}"))
            .center();
        if id == "preview-place" {
            assert!(cx.debug_bounds("rack-preview").unwrap().contains(&at));
        }
        cx.simulate_click(at, gpui::Modifiers::default());
        draw(&view, cx);
    }
    assert!(
        view.read_with(cx, |v, _| v.planner.stage == super::Stage::Placement
            && v.planner.book.active == 1)
    );
}
#[gpui::test]
fn empty_rack_width(cx: &mut gpui::TestAppContext) {
    use super::editor_regression::fixture;
    use gpui::{IntoElement, point, px, size};
    let (view, cx) = fixture(cx);
    for (w, h) in [
        (1120., 640.),
        (1600., 900.),
        (1920., 1080.),
        (2560., 1440.),
        (3840., 2160.),
    ] {
        let dimensions = size(px(w), px(h));
        cx.simulate_resize(dimensions);
        for live in [true, false] {
            view.update(cx, |v, cx| {
                v.page = Page::Rack;
                let s = &mut v.planner;
                s.stage = super::Stage::Designer;
                s.live = live;
                s.scene = live;
                s.ready = true;
                s.pending = true;
                s.book.edit().devices.clear();
                cx.notify();
            });
            for _ in 0..3 {
                cx.draw(point(px(0.), px(0.)), dimensions, |_, _| {
                    view.clone().into_any_element()
                });
                cx.run_until_parked();
            }
            let unit = cx.debug_bounds("rack-u-42").unwrap();
            let right = cx.debug_bounds("rack-right-42").unwrap();
            let left = cx.debug_bounds("rack-left-42").unwrap();
            eprintln!("Empty rack {w} live={live}: {unit:?}, {left:?}, {right:?}");
            let expected = 456f32.min((w - 16.) * if live { 0.32 } else { 0.45 }) - 40.;
            assert!(
                unit.size.width >= px(expected - 1.)
                    && right.left() - left.right() >= px(expected - 55.)
            );
            assert_eq!(unit.size.height, px(33.));
        }
    }
}
#[gpui::test]
fn rack_drag_snaps_four_units_at_bottom_of_gap(cx: &mut gpui::TestAppContext) {
    use super::editor_regression::{draw, fixture};
    use gpui::{Modifiers, MouseButton, point, px};
    let (view, cx) = fixture(cx);
    let tmp = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
    let path = tmp.path().join("drop.json");
    view.update(cx, |this, cx| {
        this.page = Page::Rack;
        this.planner.stage = super::Stage::Designer;
        let s = &mut this.planner;
        s.ready = true;
        s.pending = true;
        s.path = Some(path.clone());
        this.preferences.rack_view = super::theme::RackView::Layout;
        let p = crate::explorer::products::source(tmp.path());
        let model = super::Model::from_row(
            &serde_json::json!({"id":"server","rack_units":4,"capex":275000000000_i64}),
            "Server",
            None,
        )
        .unwrap();
        let item = Item::from(&p, &model).unwrap();
        s.list.push(super::Product {
            model,
            item: item.clone(),
            search: String::new(),
        });
        assert_eq!(s.list[0].price(), "$2750");
        s.change(|b| b.edit().place(38, Item { height: 1, ..item }, None))
            .unwrap();
        cx.notify();
    });
    draw(&view, cx);
    let from = cx.debug_bounds("catalog-card-0").unwrap().center();
    let to = cx.debug_bounds("rack-u-39").unwrap().center();
    let left = MouseButton::Left;
    let mods = Modifiers::default();
    cx.simulate_mouse_down(from, left, mods);
    for at in [
        from + point(px(10.), px(0.)),
        to + point(px(2.), px(0.)),
        to,
    ] {
        cx.simulate_mouse_move(at, Some(left), mods);
        draw(&view, cx);
    }
    for (overlay, target) in [
        ("rack-drop-unit-0", "rack-u-42"),
        ("rack-drop-unit-1", "rack-u-41"),
        ("rack-drop-unit-2", "rack-u-40"),
        ("rack-drop-unit-3", "rack-u-39"),
    ] {
        assert_eq!(
            cx.debug_bounds(overlay).expect("unit overlay"),
            cx.debug_bounds(target).unwrap()
        );
    }
    cx.simulate_mouse_up(to, left, mods);
    draw(&view, cx);
    view.update(cx, |v, cx| assert!(v.save_design(cx)));
    let book = Book::load(&path).unwrap();
    assert_eq!(book.current().at(42).unwrap().start, 39);
    assert_eq!(book.current().used(), 5);
    check_scale(cx, 0..4);
    let device = cx.debug_bounds("rack-u-39").unwrap();
    let grab = device.origin + point(px(66.), px(14.));
    cx.simulate_mouse_down(grab, left, mods);
    for dy in [8., 36., 72., 108., 144., 180., 216.] {
        cx.simulate_mouse_move(grab + point(px(0.), px(dy)), Some(left), mods);
        draw(&view, cx);
        let frame = cx.debug_bounds("rack-drag-preview").expect("preview");
        assert_eq!(frame.left(), device.left() + px(27.));
        assert_eq!(frame.size.width, device.size.width - px(54.));
    }
    cx.simulate_mouse_up(grab + point(px(0.), px(216.)), left, mods);
    draw(&view, cx);
    view.update(cx, |v, cx| assert!(v.save_design(cx)));
    assert_eq!(
        Book::load(&path).unwrap().current().at(36).unwrap().start,
        33
    );
}
fn check_scale(cx: &mut gpui::VisualTestContext, range: std::ops::Range<usize>) {
    let labels = [
        ("rack-left-42", "rack-right-42"),
        ("rack-left-41", "rack-right-41"),
        ("rack-left-40", "rack-right-40"),
        ("rack-left-39", "rack-right-39"),
    ];
    let mut prior = None;
    for &(left, right) in &labels[range] {
        let l = cx.debug_bounds(left).unwrap().center();
        let r = cx.debug_bounds(right).unwrap().center();
        assert_eq!(l.y, r.y);
        if let Some(y) = prior {
            assert_eq!(l.y - y, gpui::px(36.));
        }
        prior = Some(l.y);
    }
}
#[gpui::test]
fn rack_slot_click_persists_without_altering_editor(cx: &mut gpui::TestAppContext) {
    cx.update(noryx_ui::input::bind);
    use super::editor_regression::{draw, fixture};
    let (view, cx) = fixture(cx);
    let dir = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
    let path = dir.path().join("rack.json");
    view.update(cx, |this, cx| {
        this.page = Page::Rack;
        this.planner.stage = super::Stage::Designer;
        this.planner.ready = true;
        this.planner.path = Some(path.clone());
        this.planner.selected = Some(Item {
            source: "Vanilla".into(),
            workshop: None,
            version: String::new(),
            id: "test".into(),
            name: "Test server".into(),
            kind: "Server".into(),
            height: 2,
            cassettes: 0,
        });
        cx.notify();
    });
    draw(&view, cx);
    let u = cx.debug_bounds("rack-u-41").expect("visible upper slot");
    cx.simulate_click(u.center(), gpui::Modifiers::default());
    draw(&view, cx);
    view.update(cx, |v, cx| assert!(v.save_design(cx)));
    assert_eq!(Book::load(&path).unwrap().current().used(), 2);
    check_scale(cx, 1..3);
    let point = cx.debug_bounds("rack-u-40").unwrap().center();
    let right = gpui::MouseButton::Right;
    let mods = gpui::Modifiers::default();
    cx.simulate_click(point, mods);
    draw(&view, cx);
    assert!(view.read_with(cx, |v, _| v.planner.menu.is_none() && v.planner.marked(40)));
    assert!(cx.debug_bounds("selected-u-40").is_some());
    cx.simulate_keystrokes("f2");
    draw(&view, cx);
    view.update(cx, |v, cx| {
        assert!(v.planner.batch.prompt.is_some());
        v.planner
            .local_name
            .update(cx, |t, cx| t.set_value("API 02x", cx));
    });
    draw(&view, cx);
    cx.simulate_keystrokes("end left delete");
    draw(&view, cx);
    view.read_with(cx, |v, cx| {
        assert_eq!(v.planner.local_name.read(cx).value(), "API 02");
        assert!(v.planner.batch.prompt.is_some());
        assert_eq!(v.planner.book.current().used(), 2);
    });
    cx.simulate_keystrokes("enter");
    draw(&view, cx);
    view.update(cx, |v, cx| assert!(v.save_design(cx)));
    let book = Book::load(&path).unwrap();
    assert_eq!(book.current().at(41).unwrap().label(), "API 02");
    {
        let id = "label-u-40";
        assert!((cx.debug_bounds(id).unwrap().center().y - point.y).abs() <= gpui::px(1.));
    }
    assert_eq!(book.current().at(41).unwrap().item.name, "Test server");
    // Test a fresh row before the first hover. GPUI retains old debug bounds.
    view.update(cx, |v, cx| {
        let item = book.current().at(41).unwrap().item.clone();
        v.design_change(cx, |b| {
            b.edit().place(37, item, None)?;
            Ok(())
        });
    });
    let outside = cx.debug_bounds("rack-u-42").unwrap().center();
    cx.simulate_mouse_move(outside, None, mods);
    draw(&view, cx);
    assert!(cx.debug_bounds("remove-u-37").is_none());
    let other = cx.debug_bounds("rack-u-37").unwrap().center();
    cx.simulate_mouse_move(other, None, mods);
    draw(&view, cx);
    let cross = cx
        .debug_bounds("remove-u-37")
        .expect("Hover action")
        .center();
    assert!((cross.y - other.y).abs() <= gpui::px(1.));
    cx.simulate_mouse_move(cross, None, mods);
    draw(&view, cx);
    cx.simulate_click(cross, mods);
    draw(&view, cx);
    view.read_with(cx, |v, _| {
        assert!(v.planner.book.current().at(37).is_none());
        assert_eq!(v.planner.book.current().used(), 2);
        assert!(v.planner.menu.is_none());
    });
    cx.simulate_mouse_move(point, None, mods);
    draw(&view, cx);
    cx.simulate_mouse_down(point, right, mods);
    cx.simulate_mouse_up(point, right, mods);
    draw(&view, cx);
    let remove = cx.debug_bounds("rack-menu-remove").unwrap().center();
    cx.simulate_click(remove, mods);
    draw(&view, cx);
    view.update(cx, |v, cx| assert!(v.save_design(cx)));
    assert_eq!(Book::load(&path).unwrap().current().used(), 0);
    assert!(
        view.read_with(cx, |this, _| this.additions.contains("synthetic.pending")
            && this.selected_save.as_deref()
                == Some(std::path::Path::new("synthetic.save")))
    );
}

#[gpui::test]
fn rack_project_widths(cx: &mut gpui::TestAppContext) {
    use gpui::{IntoElement, point, px, size};
    let (view, cx) = super::editor_regression::fixture(cx);
    view.update(cx, |v, cx| {
        v.page = Page::Rack;
        let s = &mut v.planner;
        s.project = Some(0);
        s.preview = Some(0);
        s.ready = true;
        s.pending = true;
        s.book
            .edit()
            .place(
                42,
                Item {
                    source: "Vanilla".into(),
                    workshop: None,
                    version: String::new(),
                    id: "example".into(),
                    name: "Example".into(),
                    kind: "Server".into(),
                    height: 1,
                    cassettes: 0,
                },
                None,
            )
            .unwrap();
        let key = s.book.current().at(42).unwrap().item.clone();
        let image = gpui::RenderImage::new(vec![image::Frame::new(image::RgbaImage::new(350, 33))]);
        s.fronts.insert(key, Some(std::sync::Arc::new(image)));
        s.preview_labels = true;
        cx.notify();
    });
    for width in [1120., 1280., 1440., 1500., 1600., 1700., 1920., 2560.] {
        let bounds = size(px(width), px(860.));
        cx.simulate_resize(bounds);
        cx.draw(point(px(0.), px(0.)), bounds, |_, _| {
            view.clone().into_any_element()
        });
        let manager = cx.debug_bounds("project-manager").unwrap();
        let filters = cx.debug_bounds("explorer-filters").unwrap();
        let tools = cx.debug_bounds("explorer-actions").unwrap();
        assert_eq!(filters.size.height, px(32.));
        assert!(
            filters.right() <= tools.left() || filters.bottom() <= tools.top(),
            "{width} {filters:?} {tools:?}"
        );
        assert!(
            tools.bottom() <= manager.top(),
            "{width} {tools:?} {manager:?}"
        );
        let path = cx.debug_bounds("project-path").unwrap();
        let right = cx.debug_bounds("preview-heading").unwrap();
        assert_eq!((path.top(), path.bottom()), (right.top(), right.bottom()));
        if let Some(left) = cx.debug_bounds("projects-heading") {
            assert_eq!((left.top(), left.bottom()), (path.top(), path.bottom()));
        }
        let preview = cx.debug_bounds("rack-preview").unwrap();
        for (head, body) in [
            ("plans-heading", "plans-content"),
            ("preview-heading", "preview-content"),
            ("projects-heading", "projects-content"),
        ] {
            if head == "projects-heading" && width < 1450. {
                continue;
            }
            let heading = cx.debug_bounds(head).unwrap();
            let content = cx.debug_bounds(body).unwrap();
            assert_eq!(content.top() - heading.bottom(), px(8.));
        }
        let name = cx.debug_bounds("library-name-42").unwrap();
        assert!(
            name.size.width > px(50.) && name.right() <= preview.right(),
            "{name:?}"
        );
        let open = cx.debug_bounds("preview-open").unwrap();
        let window_button = cx.debug_bounds("preview-window").unwrap();
        let place = cx.debug_bounds("preview-place").unwrap();
        let face = cx.debug_bounds("library-face-42").unwrap();
        let source = cx.debug_bounds("source-update").unwrap();
        let controls = cx.debug_bounds("tools-window-controls").unwrap();
        eprintln!(
            "{width} list {:?} preview {:?} front {:?} buttons {:?} {:?} caption {:?}",
            manager.size,
            preview.size,
            face.size,
            open.size,
            place.size,
            controls.right()
        );
        assert!(controls.right() <= px(width) && source.right() <= controls.left());
        assert!(face.size.width >= px(330.) && face.size.height == px(33.));
        assert!(
            open.left() >= preview.left() + px(8.)
                && open.size.width >= px(64.)
                && open.center().y == window_button.center().y
                && window_button.center().y == place.center().y
                && window_button.left() - open.right() == px(8.)
                && place.left() - window_button.right() == px(8.)
                && window_button.size.width >= px(156.)
                && place.size.width >= px(110.)
                && place.right() <= preview.right() - px(8.)
                && place.bottom() <= preview.bottom()
        );
        assert!(manager.right() <= preview.left() && preview.right() <= px(width));
        assert!(cx.debug_bounds("new-rack").unwrap().right() <= preview.left());
        view.update(cx, |v, cx| {
            v.planner.stage = super::Stage::Designer;
            v.planner.preview = None;
            cx.notify();
        });
        cx.draw(point(px(0.), px(0.)), bounds, |_, _| {
            view.clone().into_any_element()
        });
        let bar = cx.debug_bounds("rack-toolbar").unwrap();
        assert_eq!(bar.size.height, px(56.));
        assert!(
            cx.debug_bounds("rack-settings").unwrap().right()
                < cx.debug_bounds("rack-png").unwrap().left()
        );
        assert!(cx.debug_bounds("rack-png").unwrap().right() < bar.right() - px(32.));
        assert_eq!(
            cx.debug_bounds("stage-0").unwrap().left(),
            bar.left() + px(8.)
        );
        for button in [
            "stage-0",
            "rack-cost",
            "designer-view",
            "rack-undo",
            "rack-save",
            "rack-png",
            "rack-settings",
        ] {
            let bar = if matches!(button, "rack-save" | "rack-cost") {
                cx.debug_bounds("rack-commit").unwrap()
            } else {
                bar
            };
            let rect = cx
                .debug_bounds(button)
                .unwrap_or_else(|| panic!("missing {button}"));
            assert!(
                (rect.center().y - bar.center().y).abs() <= px(1.) && rect.right() <= bar.right(),
                "{width} {button} {rect:?} in {bar:?}"
            );
        }
        view.update(cx, |v, cx| {
            v.planner.stage = super::Stage::Projects;
            v.planner.preview = Some(0);
            cx.notify();
        });
    }
}
