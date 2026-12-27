use super::*;

#[test]
#[ignore = "Requires installed Uptime and private synthetic fixture"]
fn native_scenario() -> Result<()> {
    let game = PathBuf::from(std::env::var("NORYX_TEST_GAME")?);
    let root = PathBuf::from(std::env::var("NORYX_TEST_ROOT")?);
    let cache = sandbox::workspace(&root)?;
    eprintln!("Private test root {}", cache.display());
    let saves = cache.join("saves");
    let fixture = sandbox::workspace(&cache)?;
    editor::probe::beta(&game, &fixture)?;
    let mut selection = Selection {
        packs: packs::scan(&fixture.join("fixture-mods"))?,
        ..Default::default()
    };
    let pack = selection.packs[0].manifest.id.clone();
    for enabled in [false, true] {
        if enabled {
            selection.enabled.insert(pack.clone());
        }
        let catalog = selection.list(&game, &cache)?;
        ensure!(
            catalog.items.iter().any(|s| s.id.contains(':')) == enabled,
            "Unexpected scenario list"
        );
        for scenario in &catalog.items {
            eprintln!("Testing {} with {:?}", scenario.id, selection.enabled);
            let request = Request {
                title: scenario.title.clone(),
                scenario: scenario.clone(),
                catalog: catalog.clone(),
                saves: saves.clone(),
            };
            let path = selection.create(&game, &cache, &request, &|_| {})?;
            let saved = save::read(&path)?;
            assert_eq!(saved.active.len(), usize::from(enabled));
        }
    }
    let original = selection.packs[0].path.clone();
    let extra = cache.join("other-root").join("fixture");
    fs::create_dir_all(extra.join("scenarios"))?;
    let mut manifest: Value = serde_json::from_slice(&fs::read(original.join("manifest.json"))?)?;
    let dep = "com.noryx.tools.base";
    manifest["id"] = dep.into();
    fs::write(
        extra.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    let definition = fs::read_to_string(original.join("scenarios/probe.ron"))?.replace(&pack, dep);
    fs::write(extra.join("scenarios/probe.ron"), definition)?;
    manifest["id"] = pack.clone().into();
    manifest["dependencies"] = json!({(dep):"^0.0.1"});
    fs::write(
        original.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    selection.packs = packs::scan_roots(&[fixture.join("fixture-mods"), cache.join("other-root")])?;
    assert!(selection.list(&game, &cache).is_err());
    selection.enabled.insert(dep.into());
    let catalog = selection.list(&game, &cache)?;
    let scenario = catalog
        .items
        .iter()
        .find(|s| s.id.starts_with(&pack))
        .unwrap()
        .clone();
    let request = Request {
        title: "Dependent fixture".into(),
        scenario,
        catalog,
        saves: saves.clone(),
    };
    let path = selection.create(&game, &cache, &request, &|_| {})?;
    assert_eq!(save::read(&path)?.active.len(), 2);
    let before = fs::read(saves.join("threads.json"))?;
    selection.enabled.remove(&pack);
    assert!(selection.create(&game, &cache, &request, &|_| {}).is_err());
    assert_eq!(before, fs::read(saves.join("threads.json"))?);
    manifest["kind"] = json!(["content", "script"]);
    manifest["script"] = json!({"runtime":"lua","entry":"logic/main.lua"});
    // The test uses only Lua features shared by 0.2.1 and 0.2.2.
    manifest["api_minor"] = 14.into();
    manifest["state_schema"] = 1.into();
    fs::create_dir(original.join("logic"))?;
    fs::write(
        original.join("logic/main.lua"),
        "return { init = function(ctx) ctx:save_state({probe=16}) end, step = function(ctx) end }",
    )?;
    fs::write(
        original.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    selection.packs = packs::scan_roots(&[fixture.join("fixture-mods"), cache.join("other-root")])?;
    selection.enabled.insert(pack.clone());
    assert!(selection.list(&game, &cache).is_err());
    selection.lua_allowed = true;
    let catalog = selection.list(&game, &cache)?;
    let scenario = catalog
        .items
        .iter()
        .find(|s| s.id.starts_with(&pack))
        .unwrap()
        .clone();
    let lua = Request {
        title: "Private Lua run".into(),
        scenario,
        catalog,
        saves: saves.clone(),
    };
    let error = selection.create(&game, &cache, &lua, &|_| {}).unwrap_err();
    ensure!(
        error.to_string().contains("Uptime disabled"),
        "Unexpected failure: {error}"
    );
    assert_eq!(before, fs::read(saves.join("threads.json"))?);
    fs::write(
        original.join("logic/main.lua"),
        "return { init = function(ctx) assert(ctx.state == nil) end, step = function(ctx) ctx:save_state({probe=16}) end }",
    )?;
    assert!(selection.create(&game, &cache, &lua, &|_| {}).is_err());
    let lua = Request {
        catalog: selection.list(&game, &cache)?,
        ..lua
    };
    let path = selection.create(&game, &cache, &lua, &|_| {})?;
    let saved = save::read(&path)?;
    assert!(
        saved
            .active
            .iter()
            .any(|p| p.id == pack && p.kinds.iter().any(|k| k == "script"))
    );
    assert_eq!(
        save::field(&saved.section("mod_runtime")?, "mods")?
            .as_array()
            .unwrap()
            .len(),
        1
    );
    Ok(())
}

fn pack(id: &str, deps: &[(&str, &str)]) -> Pack {
    Pack {
        path: PathBuf::new(),
        aliases: vec![],
        blocked: None,
        manifest: packs::Manifest {
            script: None,
            id: id.into(),
            version: "1.0.0".into(),
            content: vec!["scenarios".into()],
            kind: vec!["content".into()],
            affects_gameplay: true,
            dependencies: deps
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        },
    }
}
#[test]
fn scenario_selection_is_source_aware_and_resets() {
    let mut list = vec![
        pack("story", &[("base", "^1")]),
        pack("base", &[("core", "^1")]),
        pack("base", &[]),
        pack("core", &[]),
        pack("extra", &[]),
    ];
    for (p, path) in list.iter_mut().zip([
        "local/story",
        "local/base",
        "workshop/base",
        "local/core",
        "local/extra",
    ]) {
        p.path = path.into();
    }
    let mut s = Selection {
        packs: list,
        ..Default::default()
    };
    s.resolve(Some(0), &BTreeSet::from([4])).unwrap();
    assert!(s.selected(&s.packs[1]) && !s.selected(&s.packs[2]) && s.selected(&s.packs[3]));
    assert_eq!(s.enabled.len(), 4);
    s.lua_allowed = true;
    s.resolve(None, &BTreeSet::new()).unwrap();
    assert!(s.enabled.is_empty() && s.sources.is_empty() && !s.lua_allowed);
    s.packs[0].path = "third/story".into();
    assert!(s.resolve(Some(0), &BTreeSet::new()).is_err());
    s.resolve(Some(0), &BTreeSet::from([2])).unwrap();
    assert_eq!(s.enabled.len(), 2);
    s.packs.truncate(1);
    assert!(s.resolve(Some(0), &BTreeSet::new()).is_err());
}
#[test]
fn dependencies_require_explicit_selection() {
    let mut selection = Selection {
        packs: vec![pack("story", &[("base", "^1")])],
        ..Default::default()
    };
    assert!(selection.check().is_ok());
    selection.enabled.insert("story".into());
    assert!(
        selection
            .check()
            .unwrap_err()
            .to_string()
            .contains("missing")
    );
    selection.packs.push(pack("base", &[]));
    assert!(
        selection
            .check()
            .unwrap_err()
            .to_string()
            .contains("Select base")
    );
    assert_eq!(selection.enabled.len(), 1);
    selection.enabled.insert("base".into());
    assert!(selection.check().is_ok());
    selection.packs[1].manifest.version = "2.0.0".into();
    assert!(selection.check().is_err());
    selection.packs[1] = pack("base", &[("story", "^1")]);
    assert!(selection.check().is_err());
    selection.packs[1] = pack("base", &[]);
    selection.packs[1].manifest.kind = vec!["script".into()];
    assert!(selection.check().is_err());
}
#[test]
#[ignore = "Explicit local release check with trusted installed packs and isolated output"]
fn installed_profiles() -> Result<()> {
    let path = |name| std::env::var(name).map(PathBuf::from);
    let game = path("NORYX_TEST_GAME")?;
    let root = sandbox::workspace(&path("NORYX_TEST_ROOT")?)?;
    let local = path("NORYX_TEST_MODS")?;
    let workshop = path("NORYX_TEST_WORKSHOP")?;
    let packs = packs::scan_roots(&[local.clone(), workshop.clone()])?;
    let reference = path("NORYX_TEST_REFERENCE")?;
    let saved = save::read(&reference)?;
    let resolved = packs::locked(&packs, &saved.active, &crate::platform::validator(&game));
    for active in &saved.active {
        let p = resolved
            .iter()
            .find(|p| p.manifest.id == active.id)
            .with_context(|| format!("Unresolved {} v{}", active.id, active.version))?;
        ensure!(
            p.manifest.version == active.version && p.path.starts_with(&local),
            "Unexpected source for {}",
            active.id
        );
    }
    ensure!(
        save::read(&reference)?.source_hash == saved.source_hash,
        "Test source changed"
    );
    eprintln!("Verified {} saved locks", saved.active.len());
    let mut failures = vec![];
    for (source, id, suffix, deps) in [
        (
            &local,
            "com.noryx.small-dc-extreme-challenge",
            "small-dc-extreme",
            vec!["com.noryx.ai"],
        ),
        (
            &workshop,
            "com.noryx.small-dc-extreme-challenge",
            "small-dc-extreme",
            vec!["com.noryx.ai"],
        ),
        (
            &workshop,
            "com.noryx.sandbox-collection",
            "arm-sandbox-balanced",
            vec![],
        ),
    ] {
        let mut selection = Selection {
            packs: packs.clone(),
            ..Default::default()
        };
        for key in deps.into_iter().chain([id]) {
            let item = packs
                .iter()
                .find(|p| p.path.starts_with(source) && p.manifest.id == key)
                .context("Missing selected test pack")?;
            eprintln!("{} {} {}", item.origin(), key, item.manifest.version);
            selection.select(item);
        }
        ensure!(selection.check().is_err(), "Missing Lua gate");
        selection.lua_allowed = true;
        let result = (|| -> Result<()> {
            let catalog = selection.list(&game, &root)?;
            let scenario = catalog
                .items
                .iter()
                .find(|s| s.id == format!("{id}:{suffix}"))
                .context("Missing test scenario")?
                .clone();
            eprintln!("Validating {}", scenario.id);
            let request = Request {
                title: "Private verification".into(),
                scenario,
                catalog,
                saves: root.join("saves"),
            };
            let output = selection.create(&game, &root, &request, &|_| {})?;
            let saved = save::read(&output)?;
            ensure!(
                saved.active.len() == selection.enabled.len(),
                "Unexpected active set"
            );
            eprintln!("Verified {} CSIM {}", request.scenario.id, saved.raw[4]);
            Ok(())
        })();
        if let Err(e) = result {
            eprintln!("Failed {id}: {e:#}");
            failures.push(id);
        }
    }
    ensure!(failures.is_empty(), "Failed scenarios {failures:?}");
    Ok(())
}

#[test]
fn unknown_scenarios_are_never_offered() {
    assert!(parse_list("other:story coop - Title", &BTreeMap::new()).is_err());
    assert!(parse_list("demo coop - Title\ndemo coop - Other", &BTreeMap::new()).is_err());
    assert!(parse_list("unexpected output", &BTreeMap::new()).is_err());
}
#[test]
#[ignore = "Requires installed Uptime"]
fn native_scenario_custom_sandbox() -> Result<()> {
    let game = PathBuf::from(std::env::var("NORYX_TEST_GAME")?);
    let root = PathBuf::from(std::env::var("NORYX_TEST_ROOT")?);
    let cache = sandbox::workspace(&root)?;
    let options = sandbox::options(&game, &cache, &|_| {})?;
    for site in &options.sites {
        for edd in options.edds.iter().filter(|e| {
            e.chassis_depth_m <= site.rack_depth_m + 0.00001 && e.rack_units <= site.rack_capacity_u
        }) {
            eprintln!("Custom sandbox {} · {}", site.id, edd.name);
            let request = sandbox::Request {
                title: "Private sandbox".into(),
                site: site.id.clone(),
                edd: edd.name.clone(),
                cash: 160000.,
                seed: 15,
            };
            let path = sandbox::create(
                &game,
                &cache,
                &cache.join("saves"),
                &options,
                &request,
                &|_| {},
            )?;
            assert_eq!(save::cash(&save::read(&path)?)?, 16_000_000_000_000);
        }
    }
    Ok(())
}
