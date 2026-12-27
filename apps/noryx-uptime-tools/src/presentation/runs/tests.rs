use super::Plan;
use crate::packs::{Manifest, Pack};
use crate::scenario::{Choices, Scenario, Selection};

fn fixture() -> Plan {
    let mut packs = Vec::new();
    let mut origins = Vec::new();
    for (root, id) in [
        ("local", "story"),
        ("local", "base"),
        ("workshop", "story"),
        ("workshop", "base"),
        ("local", "extra"),
    ] {
        packs.push(Pack {
            path: format!("{root}/{id}").into(),
            aliases: vec![],
            blocked: None,
            manifest: Manifest {
                script: None,
                id: id.into(),
                version: "1.0.0".into(),
                content: vec!["scenarios".into()],
                kind: vec!["content".into()],
                affects_gameplay: true,
                dependencies: if id == "story" {
                    [("base".into(), "^1".into())].into()
                } else {
                    Default::default()
                },
            },
        });
        origins.push(if root == "workshop" {
            "Workshop #42".into()
        } else {
            "Local".into()
        });
    }
    Plan {
        selection: Selection {
            packs,
            ..Default::default()
        },
        catalog: Choices {
            items: ["vanilla", "story:one", "story:one"]
                .map(|id| Scenario {
                    id: id.into(),
                    title: id.into(),
                })
                .to_vec(),
            owners: vec![None, Some(0), Some(2)],
            origins,
            skipped: 0,
        },
        ..Default::default()
    }
}

fn script_plan() -> Plan {
    let mut p = fixture();
    for (i, version) in [(1, "1.0.0"), (3, "1.2.0")] {
        let m = &mut p.selection.packs[i].manifest;
        m.version = version.into();
        m.kind = vec!["script".into()];
        m.content.clear();
        m.script = Some(serde_json::json!({"runtime":"lua","entry":"logic/main.lua"}));
    }
    p
}

#[test]
fn script_dependency_follows_owner_and_requires_fresh_consent() {
    let mut p = script_plan();
    p.choose(Some(1));
    assert_eq!(p.included, [0, 1]);
    assert_eq!(p.required_count(), 2);
    assert!(p.problem.as_deref().unwrap().contains("Lua"));
    assert_eq!(p.selection.scripts(), ["base"]);
    p.resolve(true);
    assert!(p.problem.is_none());
    p.toggle(3);
    assert_eq!(p.included, [0, 3]);
    assert!(p.problem.is_some() && !p.selection.lua_allowed);
    p.resolve(true);
    assert!(p.problem.is_none());
    p.choose(Some(0));
    assert!(p.scripts.is_empty() && !p.selection.lua_allowed);
    p.selection.packs[3].manifest.version = "2.0.0".into();
    p.choose(Some(1));
    p.toggle(3);
    p.resolve(true);
    assert!(p.problem.as_deref().unwrap().contains("compatible"));
}

#[test]
fn unsupported_script_types_and_entries_cannot_be_enabled() {
    for (kind, runtime, entry) in [
        ("script", "other", "logic/main.lua"),
        ("script", "lua", "logic/main.txt"),
        ("script", "lua", "../main.lua"),
        ("script", "lua", "/main.lua"),
        ("other", "lua", "logic/main.lua"),
        ("content", "lua", "logic/main.lua"),
    ] {
        let mut p = script_plan();
        let m = &mut p.selection.packs[1].manifest;
        m.kind = vec![kind.into()];
        m.script = Some(serde_json::json!({"runtime":runtime,"entry":entry}));
        p.choose(Some(0));
        p.toggle(1);
        assert!(p.included.is_empty());
        p.selection.enabled.insert("base".into());
        p.selection.packs.truncate(2);
        p.selection.lua_allowed = true;
        assert!(p.selection.check().is_err());
    }
}

#[cfg(any(windows, target_os = "linux"))]
#[gpui::test]
fn standalone_script_selection_and_consent_in_memory(cx: &mut gpui::TestAppContext) {
    use crate::presentation::{
        Page,
        editor_regression::{draw, fixture as window},
    };
    let (view, cx) = window(cx);
    view.update(cx, |this, _| {
        this.runs.plan = script_plan();
        this.runs.ready = true;
        this.page = Page::Scenarios;
    });
    draw(&view, cx);
    for (id, selected, allowed) in [
        ("pick-scenario-0", None, false),
        ("run-pack-1", Some(1), false),
        ("confirm-lua", Some(1), true),
        ("run-pack-3", Some(3), false),
        ("confirm-lua", Some(3), true),
        ("confirm-lua", Some(3), false),
        ("run-pack-3", None, false),
    ] {
        let bounds = cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("Missing {id}"));
        cx.simulate_click(bounds.center(), gpui::Modifiers::default());
        draw(&view, cx);
        view.read_with(cx, |this, _| {
            let p = &this.runs.plan;
            assert_eq!(p.included, selected.as_slice(), "{id}");
            assert_eq!(p.selection.lua_allowed, allowed, "{id}");
            assert_eq!(p.problem.is_some(), selected.is_some() && !allowed, "{id}");
        });
    }
}

#[test]
fn choose_story_locks_owner_and_resets_extras_and_consent() {
    let mut p = fixture();
    let story = &mut p.selection.packs[0].manifest;
    story.kind.push("script".into());
    story.script = Some(serde_json::json!({"runtime":"lua","entry":"init.lua"}));
    p.choose(Some(1));
    assert_eq!(p.included, [0, 1]);
    assert_eq!(p.source(p.owner()), 2);
    assert!(p.problem.as_deref().unwrap().contains("Lua"));
    p.resolve(true);
    assert!(p.problem.is_none());
    for i in [0, 1, 2] {
        p.toggle(i);
    }
    assert_eq!(p.included, [0, 1]);
    p.toggle(4);
    assert_eq!(p.included, [0, 1, 4]);
    assert!(!p.selection.lua_allowed);
    p.choose(None);
    assert!(p.included.is_empty());
    p.choose(Some(2));
    assert_eq!(p.included, [2, 3]);
    assert_eq!(p.source(p.owner()), 3);
    assert!(p.problem.is_none());
    p.choose(Some(0));
    assert!(p.included.is_empty());
    assert_eq!(p.source(p.owner()), 1);
}

#[test]
fn ambiguous_dependency_needs_a_copy_and_does_not_block_vanilla() {
    let mut p = fixture();
    p.selection.packs[0].path = "other/story".into();
    p.choose(Some(1));
    assert!(p.problem.as_deref().unwrap().contains("Choose a source"));
    p.toggle(3);
    assert!(p.problem.is_none());
    assert_eq!(p.included, [0, 3]);
    assert_eq!(p.required_count(), 2);
    p.toggle(1);
    assert_eq!(p.included, [0, 1]);
    p.choose(Some(0));
    assert!(p.problem.is_none());
    assert!(p.included.is_empty());
}

#[test]
#[ignore = "Explicit read-only roots and installed Uptime, no mod scripts"]
fn installed_menu() -> anyhow::Result<()> {
    use crate::presentation::{Discovery, mod_index::CatalogIndex};
    let path = |key| std::env::var(key).map(std::path::PathBuf::from);
    let game = path("NORYX_TEST_GAME")?;
    let cache = path("NORYX_TEST_ROOT")?;
    let index = CatalogIndex::new(&Discovery {
        game: Some(game.clone()),
        mods: vec![path("NORYX_TEST_MODS")?, path("NORYX_TEST_WORKSHOP")?],
        ..Default::default()
    });
    let packs = index.read().packs();
    let origins = packs.iter().map(|p| index.origin(p)).collect();
    let catalog = Choices::with_origins(&game, &cache, &packs, origins)?;
    let mut p = Plan {
        catalog,
        selection: Selection {
            packs,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut counts = [0usize; 4];
    let mut blocked = 0;
    for i in 0..p.catalog.items.len() {
        p.choose(Some(i));
        counts[p.source(p.owner())] += 1;
        if let Some(owner) = p.owner() {
            assert!(p.included.contains(&owner));
        } else {
            assert!(p.included.is_empty());
        }
        assert!(p.extras.is_empty() && !p.selection.lua_allowed);
        if p.problem
            .as_ref()
            .is_some_and(|s| !s.contains("Confirm the selected Lua"))
        {
            blocked += 1;
        }
    }
    eprintln!(
        "{} packages, {} Vanilla / {} local / {} Workshop scenarios, {} skipped, {} unresolved",
        p.selection.packs.len(),
        counts[1],
        counts[2],
        counts[3],
        p.catalog.skipped,
        blocked
    );
    assert!(counts[1..].iter().all(|n| *n > 0));
    Ok(())
}

#[test]
#[ignore = "Explicit trusted local Auto LACP only, isolated runner and synthetic save"]
fn installed_auto_lacp() -> anyhow::Result<()> {
    use crate::{
        packs, platform,
        presentation::{Discovery, mod_index::CatalogIndex},
        save,
        scenario::Request,
    };
    use anyhow::{Context, ensure};
    let path = |key| std::env::var(key).map(std::path::PathBuf::from);
    let game = path("NORYX_TEST_GAME")?;
    let local = path("NORYX_TEST_MODS")?;
    let workshop = path("NORYX_TEST_WORKSHOP")?;
    let work = tempfile::tempdir_in(path("NORYX_TEST_ROOT")?)?;
    let root = work.path();
    let index = CatalogIndex::new(&Discovery {
        game: Some(game.clone()),
        mods: vec![local.clone(), workshop.clone()],
        ..Default::default()
    });
    let packs = index.read().packs();
    let origins = packs.iter().map(|p| index.origin(p)).collect();
    let catalog = Choices::with_origins(&game, root, &packs, origins)?;
    let mut p = Plan {
        catalog,
        selection: Selection {
            packs,
            ..Default::default()
        },
        ..Default::default()
    };
    let id = "com.noryx.auto-lacp";
    let story = p
        .catalog
        .items
        .iter()
        .position(|s| s.id == "demo")
        .context("Missing Vanilla demo")?;
    ensure!(p.catalog.owners[story].is_none(), "Expected Vanilla");
    p.choose(Some(story));
    assert!(p.included.is_empty());
    let sdk = platform::validator(&game);
    for (folder, version, source) in [
        (workshop.join("3860523035"), "0.3.5", "Workshop #3860523035"),
        (local.join("com.noryx.auto-lacp-0.3.8"), "0.3.8", "Local"),
    ] {
        let i = p
            .selection
            .packs
            .iter()
            .position(|pack| {
                pack.path == folder && pack.manifest.id == id && pack.manifest.version == version
            })
            .with_context(|| format!("Missing {id} {source} {version}"))?;
        let pack = &p.selection.packs[i];
        ensure!(
            pack.manifest.kind == ["script"] && pack.manifest.dependencies.is_empty(),
            "Unexpected package shape"
        );
        ensure!(p.catalog.origins[i].starts_with(source), "Wrong source");
        let validated = packs::validate(&sdk, pack)?;
        p.toggle(i);
        assert_eq!(p.included, [i]);
        assert_eq!(p.selection.scripts(), [id]);
        assert!(p.scripts.contains(source) && p.scripts.contains(version));
        assert!(!p.selection.lua_allowed && p.selection.check().is_err());
        p.resolve(true);
        p.selection.check()?;
        eprintln!("{source} v{version} selectable, SDK verified, consent required");
        if source != "Local" {
            continue;
        }
        let saves = root.join("saves");
        let request = Request {
            title: "Private Auto LACP check".into(),
            scenario: p.catalog.items[story].clone(),
            catalog: p.selection.list(&game, root)?,
            saves,
        };
        let output = p.selection.create(&game, root, &request, &|_| {})?;
        let saved = save::read(&output)?;
        assert_eq!(saved.active.len(), 1);
        let lock = &saved.active[0];
        assert_eq!(lock.id, id);
        assert_eq!(lock.version, version);
        assert_eq!(lock.kinds, ["script"]);
        assert_eq!(lock.hash, validated.hash);
        let runtime = saved.section("mod_runtime")?;
        let scripts = save::field(&runtime, "mods")?
            .as_array()
            .context("Missing scripts")?;
        assert_eq!(scripts.len(), 1);
        assert_eq!(save::field(&scripts[0], "id")?.as_str(), Some(id));
        assert!(save::field(&scripts[0], "off")?.is_nil());
        let receipt: serde_json::Value =
            serde_json::from_slice(&std::fs::read(output.with_extension("creation.json"))?)?;
        assert_eq!(receipt["native_reload_verified"], true);
        assert_eq!(receipt["output_sha256"], saved.source_hash);
        assert_eq!(receipt["packages"][id], validated.hash);
        eprintln!(
            "Verified native creation and reload, CSIM {}, one active Lua script, receipt matches",
            saved.raw[4]
        );
    }
    work.close()?;
    Ok(())
}

#[cfg(any(windows, target_os = "linux"))]
#[gpui::test]
fn choose_add_and_back_in_memory(cx: &mut gpui::TestAppContext) {
    use crate::presentation::{
        Page,
        editor_regression::{draw, fixture as window},
    };
    use gpui::Modifiers;
    let (view, cx) = window(cx);
    view.update(cx, |this, _| {
        this.runs.plan = fixture();
        this.runs.ready = true;
        this.page = Page::Scenarios;
    });
    draw(&view, cx);
    for id in [
        "pick-scenario-1",
        "run-pack-4",
        "runs-back",
        "pick-scenario-0",
    ] {
        let bounds = cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("Missing {id}"));
        cx.simulate_click(bounds.center(), Modifiers::default());
        draw(&view, cx);
        view.read_with(cx, |this, _| {
            let p = &this.runs.plan;
            match id {
                "pick-scenario-1" => assert_eq!(p.included, [0, 1]),
                "run-pack-4" => assert_eq!(p.included, [0, 1, 4]),
                "runs-back" => assert!(p.selected.is_none()),
                _ => assert!(p.selected == Some(0) && p.included.is_empty()),
            }
        });
    }
}
