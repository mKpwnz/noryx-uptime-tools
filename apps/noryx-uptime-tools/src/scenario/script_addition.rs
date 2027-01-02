//! Validate an editor candidate twice. Never publish the runner's reserialized world.
use super::*;

impl Selection {
    pub(crate) fn verify_script_addition(
        &self,
        game: &Path,
        cache: &Path,
        candidate: &save::Save,
        progress: crate::progress::Reporter<'_>,
    ) -> Result<()> {
        ensure!(
            candidate.raw[4] >= 70,
            "Lua additions require a snapshot from Uptime 0.2.2 or later. Save a separate copy in the current game first."
        );
        let id = candidate.section("scenario_id")?;
        let id = id.as_str().context("Missing saved scenario")?;
        ensure!(
            !id.is_empty()
                && id.len() <= 128
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b)),
            "Invalid saved scenario"
        );
        let scenario = Scenario {
            id: id.into(),
            title: String::new(),
        };
        let profile = self.profile_with_progress(game, cache, progress)?;
        ensure!(
            profile.hashes.len() == candidate.active.len()
                && candidate
                    .active
                    .iter()
                    .all(|p| profile.hashes.get(&p.id) == Some(&p.hash)
                        && profile.versions.get(&p.id) == Some(&p.version)),
            "A reviewed package changed. Refresh mods and review again."
        );
        progress("Checking Lua initialization on a private copy");
        let first = profile.generate(game, &scenario, "first", Some(&candidate.raw))?;
        candidate.check_script_load(&first)?;
        progress("Checking a second private load with the initialized scripts");
        let second = profile.generate(game, &scenario, "second", Some(&first.raw))?;
        first.check_script_load(&second)?;
        ensure!(
            first.section("mod_runtime")? == second.section("mod_runtime")?,
            "Script state changed on reload. No snapshot was written."
        );
        Ok(())
    }
}

#[cfg(test)]
fn advance_profile(game: &Path, profile: &Profile, original: Option<&[u8]>) -> Result<save::Save> {
    let dir = profile.work.path().join("advanced");
    fs::create_dir(&dir)?;
    let mut session = Session::start(game, &dir)?;
    session.send(json!({"SelectMods":{"dir":profile.mods,"enabled":profile.hashes.keys().collect::<Vec<_>>()}}))?;
    session.take("Ack")?;
    session.boot_scenario("sandbox", Value::Null, 42)?;
    if let Some(raw) = original {
        let path = dir.join("bootstrap.save");
        write_new(&path, raw)?;
        session.send(json!({"Load":{"path":path}}))?;
    }
    session.send(json!({"Tick":{"sim_seconds":3600.0}}))?;
    let update = session.take("Update")?;
    let target = dir.join("world.save");
    session.save(&target)?;
    let saved = save::read(&target)?;
    let panels = update["sections"]["mod_panels"]
        .as_array()
        .context("Missing dashboard panels")?;
    for id in &profile.scripts {
        ensure!(
            panels.iter().any(|panel| panel["mod_id"] == *id),
            "Missing live panel for {id}"
        );
    }
    let hours = if original.is_some() { 2 } else { 1 };
    assert_eq!(
        saved.section("now")?.as_u64(),
        Some(hours * 3_600_000_000_000)
    );
    Ok(saved)
}

#[cfg(test)]
#[test]
#[ignore = "requires installed Uptime and two trusted standalone Lua packs with dashboard panels"]
fn script_addition_native() -> Result<()> {
    let game = PathBuf::from(std::env::var("UPTIME_GAME")?);
    let root = PathBuf::from(std::env::var("NORYX_TEST_ROOT")?);
    fs::create_dir_all(&root)?;
    let new = packs::scan(Path::new(&std::env::var("NORYX_TEST_MOD")?))?;
    let old = packs::scan(Path::new(&std::env::var("NORYX_TEST_EXISTING")?))?;
    ensure!(
        new.len() == 1
            && old.len() == 1
            && new[0].manifest.uses_lua()
            && old[0].manifest.uses_lua(),
        "Expected one Lua pack per folder"
    );
    for existing in [false, true] {
        let mut selection = Selection::default();
        if existing {
            selection.packs = old.clone();
            selection.select(&old[0]);
            selection.lua_allowed = true;
        }
        let profile = selection.profile(&game, &root)?;
        let base = advance_profile(&game, &profile, None)?;
        let source = profile.work.path().join("advanced/world.save");
        let output = profile.work.path().join("copy.save");
        let mut installed = selection.packs.clone();
        installed.extend(new.clone());
        let approved = installed
            .iter()
            .map(|p| format!("{} v{}", p.manifest.id, p.manifest.version))
            .collect();
        let mut plan = plan::prepare_editor(
            &source,
            &crate::platform::validator(&game),
            &installed,
            std::slice::from_ref(&new[0].manifest.id),
            &[],
            None,
            &|_| {},
        )?;
        assert!(
            plan.verify_scripts(&BTreeSet::new(), &root, &|_| {})
                .is_err()
        );
        let wrong = BTreeSet::from(["example.other v0.0.1".to_string()]);
        assert!(plan.verify_scripts(&wrong, &root, &|_| {}).is_err());
        assert!(plan::commit_with_progress(&plan, &output, None, &|_| {}).is_err());
        assert!(!output.exists());
        plan.verify_scripts(&approved, &root, &|msg| eprintln!("{msg}"))?;
        plan::commit_with_progress(&plan, &output, None, &|_| {})?;
        let copy = save::read(&output)?;
        assert_eq!(copy.section("mod_runtime")?, base.section("mod_runtime")?);
        assert_eq!(copy.summary, base.summary);
        selection.packs.extend(new.clone());
        selection.select(&new[0]);
        selection.lua_allowed = true;
        let resumed = advance_profile(&game, &selection.profile(&game, &root)?, Some(&copy.raw))?;
        selection.check_rack_scripts(&resumed)?;
        assert_eq!(copy.active.len(), base.active.len() + 1);
        assert_eq!(fs::read(&source)?, base.raw);
        assert_eq!(
            copy.raw,
            save::add(&base, &copy.active[base.active.len()..])?
        );
    }
    Ok(())
}
