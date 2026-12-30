use super::{Book, Item, Page};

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
    for (w, h, cols) in [(1920., 1080., 2), (2560., 1440., 2)] {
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
            assert!(front.size.width >= px(360.) && front.size.width >= first.size.width - px(10.));
            if w == 2560. {
                assert!(front.size.width >= px(600.));
            }
            let settings = cx.debug_bounds("rack-settings").unwrap();
            for id in ["rack-mode-0", "rack-mode-1", "rack-mode-2"] {
                let b = cx.debug_bounds(id).unwrap();
                assert_eq!(b.size.height, settings.size.height);
                assert_eq!(b.top(), settings.top());
            }
            let name = cx.debug_bounds("rack-mod-label-1").unwrap();
            let version = cx.debug_bounds("rack-version-1").unwrap();
            assert!(
                name.size.width >= px(210.)
                    && name.right() <= version.left()
                    && version.size.width >= px(32.),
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
        assert!(cx.debug_bounds("placement-product-1").is_some());
        assert!(cx.debug_bounds("placement-product-2").is_none());
    }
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
    assert_eq!(viewport, panel);
    assert!((controls.center().x - panel.center().x).abs() <= gpui::px(1.));
    let bar = cx.debug_bounds("rack-toolbar").unwrap();
    for button in [
        "rack-cost",
        "rack-save",
        "rack-png",
        "rack-settings",
        "rack-mode-1",
        "stage-0",
    ] {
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
    click("rack-u-41", cx);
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
    assert_eq!(view.read_with(cx, |v, _| v.planner.results().len()), 100);
    click("rack-scope-2", cx);
    click("sources-done", cx);
    assert!(view.read_with(cx, |v, _| v.planner.results().len() == 40));
    assert!(cx.debug_bounds("rack-group-2").is_some());
    click("rack-group-2", cx);
    assert!(view.read_with(cx, |v, _| v.planner.collapsed.contains(&2)));
    click("rack-source-filter", cx);
    click("rack-scope-1", cx);
    click("sources-done", cx);
    assert!(cx.debug_bounds("rack-group-1").is_some());
    assert!(view.read_with(cx, |v, _| v.planner.results().len() == 60));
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
        cx.debug_bounds("rack-u-24").unwrap().right()
            < cx.debug_bounds("rack-products").unwrap().left()
    );
    click("rack-mode-2", cx);
    assert!(view.read_with(cx, |v, _| !v.planner.live && v.planner.scene));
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
        "rack-u-41",
        "mpo-bay-0",
        "mpo-bay-4",
    ] {
        let point = cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("Missing {id}"))
            .center();
        cx.simulate_click(point, gpui::Modifiers::default());
        draw(&view, cx);
    }
    view.update(cx, |v, cx| assert!(v.save_design(cx)));
    let b = Book::load(&path).unwrap();
    assert_eq!(b.plans.len(), 2);
    assert!(b.current().at(42).unwrap().fixed);
    assert_eq!(b.current().at(41).unwrap().item.cassettes, 17);
    assert!(cx.debug_bounds("remove-u-42").is_none());
    let close = cx.debug_bounds("rack-save-label").unwrap().center();
    cx.simulate_click(close, gpui::Modifiers::default());
    draw(&view, cx);
    let device = cx.debug_bounds("rack-u-41").unwrap().center();
    cx.simulate_click(device, gpui::Modifiers::default());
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
    view.update(cx, |this, cx| {
        assert_eq!(this.planner.menu.map(|m| m.0), Some(40));
        this.planner
            .local_name
            .update(cx, |t, cx| t.set_value("API 02", cx));
    });
    assert!(cx.debug_bounds("selected-u-40").is_some());
    let save = cx.debug_bounds("rack-save-label").unwrap().center();
    cx.simulate_click(save, mods);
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
            if head == "preview-heading" {
                let button = cx.debug_bounds("preview-window").unwrap();
                assert!(button.size.width > px(110.) && heading.contains(&button.center()));
            }
        }
        let name = cx.debug_bounds("library-name-42").unwrap();
        assert!(
            name.size.width > px(50.) && name.right() <= preview.right(),
            "{name:?}"
        );
        let open = cx.debug_bounds("preview-open").unwrap();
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
            open.right() <= place.left()
                && place.right() <= preview.right()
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
        for button in [
            "stage-0",
            "rack-cost",
            "rack-mode-0",
            "rack-labels",
            "rack-undo",
            "rack-save",
            "rack-png",
            "rack-settings",
        ] {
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
