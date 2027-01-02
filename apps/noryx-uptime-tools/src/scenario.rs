//! Private runner profiles. Every enabled package is an explicit user choice.
mod browse;
use crate::{
    editor,
    native::Session,
    packs::{self, Pack},
    plan::{self, write_new},
    sandbox, save,
};
use anyhow::{Context, Result, ensure};
pub use browse::Choices;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scenario {
    pub id: String,
    pub title: String,
}
#[derive(Clone, Default)]
pub struct Selection {
    pub packs: Vec<Pack>,
    pub enabled: BTreeSet<String>,
    pub lua_allowed: bool,
    pub sources: BTreeMap<String, PathBuf>,
}
#[derive(Clone, Default)]
pub struct Catalog {
    pub items: Vec<Scenario>,
    hashes: BTreeMap<String, String>,
}
pub struct Request {
    pub scenario: Scenario,
    pub title: String,
    pub catalog: Catalog,
    pub saves: PathBuf,
}
impl packs::Manifest {
    pub fn uses_lua(&self) -> bool {
        let supported_kind = self.kind == ["script"]
            || self.kind == ["content", "script"]
            || self.kind == ["script", "content"];
        supported_kind
            && self.script.as_ref().is_some_and(|script| {
                script["runtime"] == "lua"
                    && script["entry"].as_str().is_some_and(|entry| {
                        entry.ends_with(".lua")
                            && !entry.contains([':', '\0'])
                            && entry
                                .split(['/', '\\'])
                                .all(|part| !matches!(part, "" | "." | ".."))
                    })
            })
    }
    pub fn run_supported(&self) -> bool {
        (self.kind == ["content"] && self.script.is_none()) || self.uses_lua()
    }
}
impl Selection {
    pub fn selected(&self, pack: &Pack) -> bool {
        self.enabled.contains(&pack.manifest.id)
            && self
                .sources
                .get(&pack.manifest.id)
                .is_none_or(|path| *path == pack.path)
    }
    pub fn select(&mut self, pack: &Pack) {
        self.enabled.insert(pack.manifest.id.clone());
        self.sources
            .insert(pack.manifest.id.clone(), pack.path.clone());
        self.lua_allowed = false;
    }
    pub fn scripts(&self) -> Vec<&str> {
        self.packs
            .iter()
            .filter(|p| self.selected(p) && p.manifest.uses_lua())
            .map(|p| p.manifest.id.as_str())
            .collect()
    }

    pub fn check(&self) -> Result<()> {
        self.check_packages()?;
        ensure!(
            self.lua_allowed || self.scripts().is_empty(),
            "Confirm the selected Lua packs before creating this run."
        );
        Ok(())
    }
    pub(crate) fn check_packages(&self) -> Result<()> {
        ensure!(self.enabled.len() <= 128, "Choose at most 128 mods");
        let mut versions = BTreeMap::new();
        let mut index = BTreeMap::new();
        for id in &self.enabled {
            ensure!(
                !id.is_empty()
                    && id.len() <= 160
                    && id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c)),
                "Invalid package ID"
            );
            let mut candidates = self
                .packs
                .iter()
                .filter(|p| &p.manifest.id == id && self.selected(p));
            let pack = candidates
                .next()
                .with_context(|| format!("Missing package {id}"))?;
            ensure!(candidates.next().is_none(), "Choose one source for {id}");
            ensure!(
                pack.manifest.run_supported(),
                "{id} has an unsupported package type, runtime or script entry."
            );
            versions.insert(id.clone(), semver::Version::parse(&pack.manifest.version)?);
            index.insert(id.as_str(), pack);
        }
        for (id, pack) in &index {
            for (dep, range) in &pack.manifest.dependencies {
                ensure!(
                    self.packs.iter().any(|p| &p.manifest.id == dep),
                    "{id} requires missing pack {dep} {range}"
                );
                let version = versions
                    .get(dep)
                    .with_context(|| format!("Select {dep} {range} to use {id}"))?;
                ensure!(
                    plan::dependency_range(range)?.matches(version),
                    "{id} needs {dep} {range}, installed {version}"
                );
            }
        }
        plan::check_cycles(&versions, &index)
    }
    pub(crate) fn check_rack_scripts(&self, source: &save::Save) -> Result<()> {
        let ids = self.scripts();
        let registered = source
            .active
            .iter()
            .filter(|l| l.kinds.iter().any(|k| k == "script"))
            .collect::<Vec<_>>();
        ensure!(
            registered.len() == ids.len()
                && registered.iter().all(|l| ids.contains(&l.id.as_str())),
            "The active scripts differ from this snapshot."
        );
        if ids.is_empty() {
            return Ok(());
        }
        let runtime = source
            .section("mod_runtime")
            .context("Missing script state. Placement stopped.")?;
        let entries = save::field(&runtime, "mods")?
            .as_array()
            .context("Unsupported script state")?;
        ensure!(
            entries.len() == ids.len(),
            "Unexpected number of saved scripts."
        );
        for id in ids {
            let entry = entries
                .iter()
                .find(|m| save::field(m, "id").ok().and_then(rmpv::Value::as_str) == Some(id))
                .with_context(|| format!("Missing runtime data for {id}."))?;
            ensure!(
                save::field(entry, "off")?.is_nil(),
                "{id} is disabled in this snapshot. Placement cannot restart it."
            );
        }
        Ok(())
    }
    pub(crate) fn rack_session(
        &self,
        game: &Path,
        cache: &Path,
        source: &save::Save,
        progress: crate::progress::Reporter<'_>,
    ) -> Result<(tempfile::TempDir, Session, Value)> {
        self.check_rack_scripts(source)?;
        ensure!(
            self.scripts().is_empty() || self.lua_allowed,
            "Allow the listed snapshot scripts before reviewing this placement."
        );
        let p = self.profile_with_progress(game, cache, progress)?;
        ensure!(
            p.hashes.len() == source.active.len()
                && source
                    .active
                    .iter()
                    .all(|l| p.hashes.get(&l.id) == Some(&l.hash)),
            "Snapshot package hashes do not match"
        );
        let scenario = source.section("scenario_id")?;
        let scenario = scenario.as_str().context("No scenario identifier")?;
        ensure!(
            !scenario.is_empty()
                && scenario
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_.:".contains(&c)),
            "Unsupported scenario identifier"
        );
        let work = p.work.path().join("rack");
        fs::create_dir(&work)?;
        write_new(&work.join("bootstrap.save"), &source.raw)?;
        let mut session =
            Session::profile_with_progress(game, &work, &p.mods, scenario, &p.ids, progress)?;
        progress("Opening the private snapshot and reading the hardware catalog");
        let catalog = session.boot_scenario(scenario, Value::Null, 42)?;
        Ok((p.work, session, catalog))
    }
    fn profile(&self, game: &Path, cache: &Path) -> Result<Profile> {
        self.profile_with_progress(game, cache, &|_| {})
    }
    fn profile_with_progress(
        &self,
        game: &Path,
        cache: &Path,
        progress: crate::progress::Reporter<'_>,
    ) -> Result<Profile> {
        self.check()?;
        fs::create_dir_all(cache)?;
        save::regular_path(cache)?;
        let work = tempfile::Builder::new()
            .prefix("scenario-")
            .tempdir_in(cache)?;
        let mods = work.path().join("mods");
        fs::create_dir(&mods)?;
        let mut hashes = BTreeMap::new();
        let mut versions = BTreeMap::new();
        let mut budget = (32768usize, 2u64 * 1024 * 1024 * 1024);
        for (i, p) in self.packs.iter().filter(|p| self.selected(p)).enumerate() {
            progress(&format!(
                "Preparing pack {} of {} · {}",
                i + 1,
                self.enabled.len(),
                p.manifest.id
            ));
            let sdk = crate::platform::validator(game);
            let validated = packs::validate(&sdk, p)?;
            let target = mods.join(format!("pack-{i}"));
            stage(&p.path, &target, 0, &mut budget)?;
            let local = Pack {
                path: target,
                aliases: vec![],
                ..p.clone()
            };
            ensure!(
                packs::validate(&sdk, &local)?.hash == validated.hash,
                "Package changed while preparing the run"
            );
            versions.insert(validated.id.clone(), validated.version);
            hashes.insert(validated.id, validated.hash);
        }
        ensure!(
            hashes.len() == self.enabled.len(),
            "Unexpected package selection"
        );
        let ids = self.enabled.iter().cloned().collect::<Vec<_>>().join(",");
        Ok(Profile {
            work,
            mods,
            ids,
            scripts: self.scripts().into_iter().map(str::to_owned).collect(),
            hashes,
            versions,
        })
    }
    pub fn list(&self, game: &Path, cache: &Path) -> Result<Catalog> {
        self.profile(game, cache)?.list(game)
    }
    pub fn create(
        &self,
        game: &Path,
        cache: &Path,
        request: &Request,
        progress: crate::progress::Reporter<'_>,
    ) -> Result<PathBuf> {
        crate::progress::phase(progress, "validate", "Rechecking packages and scenario");
        let title = editor::title(&request.title)?;
        let profile = self.profile(game, cache)?;
        ensure!(
            profile.hashes == request.catalog.hashes,
            "Packages changed. Refresh scenarios first."
        );
        let s = &request.scenario;
        ensure!(
            request.catalog.items.contains(s) && profile.list(game)?.items.contains(s),
            "Scenario changed. Refresh first."
        );
        let run = uuid::Uuid::new_v4().to_string();
        crate::progress::phase(progress, "new", &s.title);
        let generated = profile.generate(game, s, "start", None)?;
        let identified = save::identify_new_run(&generated, &run)?;
        crate::progress::phase(
            progress,
            "reload",
            "Verifying the same world and exact pack selection",
        );
        let verified = profile.generate(game, s, "reload", Some(&identified.raw))?;
        ensure!(
            verified.section("thread_id")?.as_str() == Some(run.as_str())
                && verified.summary == generated.summary
                && verified.raw[4] == generated.raw[4],
            "Uptime did not preserve the new run"
        );
        let cash = save::cash(&verified)? as f64 / 100_000_000.;
        let site = verified.section("current_site")?;
        let site = site.as_str().context("Missing site")?;
        let now = verified
            .section("now")?
            .as_u64()
            .context("Missing start time")?;
        ensure!(now == 0, "Runner advanced before the first save");
        let slot = format!("noryx-run-{run}");
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs();
        let metadata = json!({"meta_version":3,"save_version":verified.raw[4],"slot":slot,"note":title,
            "thread_id":run,"scenario_id":s.id,"scenario_title":s.title,"site":site,"cash":cash,
            "day":1,"saved_at":timestamp,"kind":"manual","customers":verified.summary["customers_entries"]});
        let receipt = json!({"tool":"NORYX | Uptime Tools","version":env!("CARGO_PKG_VERSION"),"scenario":s.id,
            "packages":profile.hashes,"lua_in_game_runner":self.scripts(),"native_reload_verified":true,"output_sha256":verified.source_hash});
        // Recheck the live sources after native staging and reload. The
        // directory inventory is a browsing aid, never a write authorization.
        let sdk = crate::platform::validator(game);
        for pack in self.packs.iter().filter(|p| self.selected(p)) {
            let current = packs::validate(&sdk, pack)?;
            ensure!(
                profile.hashes.get(&current.id) == Some(&current.hash),
                "Package changed. Refresh the mod list and review this run again."
            );
        }
        let saves = &request.saves;
        fs::create_dir_all(saves)?;
        save::regular_path(saves)?;
        crate::progress::phase(progress, "write", "Writing a separate run");
        let output = saves.join(format!("{slot}.save"));
        write_new(
            &output.with_extension("meta.json"),
            &serde_json::to_vec_pretty(&metadata)?,
        )?;
        write_new(
            &output.with_extension("creation.json"),
            &serde_json::to_vec_pretty(&receipt)?,
        )?;
        write_new(&output, &verified.raw)?;
        ensure!(
            save::read(&output)?.source_hash == verified.source_hash,
            "New save verification failed"
        );
        crate::progress::phase(progress, "register", "Updating the save list");
        sandbox::register_thread(saves, &output, &run, &title, timestamp, &s.id, &s.title)?;
        Ok(output)
    }
}

// The runner accepts one mods directory. Stage only validated content from selected
// roots, never link to an installation or read the player's enabled-mods file.
fn stage(src: &Path, dst: &Path, depth: usize, budget: &mut (usize, u64)) -> Result<()> {
    ensure!(depth <= 24, "Pack folder is too deep");
    save::regular_path(src)?;
    fs::create_dir(dst)?;
    for item in fs::read_dir(src)? {
        budget.0 = budget.0.checked_sub(1).context("Too many pack files")?;
        let item = item?;
        let path = item.path();
        save::regular_path(&path)?;
        let target = dst.join(item.file_name());
        if item.file_type()?.is_dir() {
            stage(&path, &target, depth + 1, budget)?;
        } else {
            ensure!(item.file_type()?.is_file(), "Unsupported pack file");
            let size = item.metadata()?.len();
            budget.1 = budget
                .1
                .checked_sub(size)
                .context("Selected packs exceed 2 GiB")?;
            ensure!(
                fs::copy(&path, target)? == size,
                "Pack changed while copying"
            );
        }
    }
    Ok(())
}
struct Profile {
    work: tempfile::TempDir,
    mods: PathBuf,
    ids: String,
    scripts: Vec<String>,
    versions: BTreeMap<String, String>,
    hashes: BTreeMap<String, String>,
}
impl Profile {
    fn list(&self, game: &Path) -> Result<Catalog> {
        let runner = crate::platform::runner(game);
        let mut cmd = Command::new(runner);
        cmd.arg("--list-scenarios");
        if !self.ids.is_empty() {
            cmd.arg("--mods-dir")
                .arg(&self.mods)
                .arg("--enable-mods")
                .arg(&self.ids);
        }
        let text = String::from_utf8(crate::native::query(&mut cmd, self.work.path())?)?;
        Ok(Catalog {
            items: parse_list(&text, &self.hashes)?,
            hashes: self.hashes.clone(),
        })
    }
    fn generate(
        &self,
        game: &Path,
        s: &Scenario,
        folder: &str,
        source: Option<&[u8]>,
    ) -> Result<save::Save> {
        let work = self.work.path().join(folder);
        fs::create_dir(&work)?;
        if let Some(bytes) = source {
            write_new(&work.join("bootstrap.save"), bytes)?;
        }
        let path = work.join("world.save");
        let mut session = Session::profile(game, &work, &self.mods, &s.id, &self.ids)?;
        session.boot_scenario(&s.id, Value::Null, 42)?;
        session.save(&path)?;
        let saved = save::read(&path)?;
        ensure!(
            saved.section("scenario_id")?.as_str() == Some(&s.id),
            "Runner returned another scenario"
        );
        let mut seen = BTreeSet::new();
        ensure!(
            saved.active.len() == self.hashes.len()
                && saved.active.iter().all(|p| seen.insert(&p.id)
                    && self.hashes.get(&p.id) == Some(&p.hash)
                    && self.versions.get(&p.id) == Some(&p.version)
                    && self.scripts.contains(&p.id) == p.kinds.iter().any(|kind| kind == "script")),
            "Runner enabled different packages. No run created."
        );
        if !self.scripts.is_empty() {
            let runtime = saved.section("mod_runtime")?;
            let mods = save::field(&runtime, "mods")?
                .as_array()
                .context("Unknown Uptime script state")?;
            ensure!(
                mods.len() == self.scripts.len(),
                "Unexpected script count in new run"
            );
            for id in &self.scripts {
                let script = mods
                    .iter()
                    .find(|m| {
                        save::field(m, "id").ok().and_then(rmpv::Value::as_str) == Some(id.as_str())
                    })
                    .with_context(|| format!("Uptime did not start {id}"))?;
                let off = save::field(script, "off")?;
                ensure!(
                    off.is_nil(),
                    "Uptime disabled {id}: {}",
                    off.as_str()
                        .unwrap_or("unknown reason")
                        .chars()
                        .take(240)
                        .collect::<String>()
                );
            }
        }
        Ok(saved)
    }
}
fn parse_list(text: &str, hashes: &BTreeMap<String, String>) -> Result<Vec<Scenario>> {
    let mut result = Vec::new();
    let mut ids = BTreeSet::new();
    for line in text.lines() {
        let mut cells = line.split_whitespace();
        let (Some(id), Some("coop" | "solo-only"), Some("-" | "yes")) =
            (cells.next(), cells.next(), cells.next())
        else {
            continue;
        };
        ensure!(
            id.len() <= 128
                && id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_.:".contains(&c))
                && ids.insert(id)
                && result.len() < 1024,
            "Unexpected or duplicate scenario ID"
        );
        if let Some((pack, _)) = id.split_once(':') {
            ensure!(hashes.contains_key(pack), "Unknown scenario source {pack}");
        }
        let title = cells.collect::<Vec<_>>().join(" ");
        let title = match title.trim_end_matches(" (pack)") {
            "scenario-garage-to-glory-title" => "Garage to Glory",
            "scenario-arm-race-title" => "The ARM Race",
            "scenario-demo-title" => "Demo",
            "scenario-sandbox-title" => "Sandbox",
            other => other,
        };
        ensure!(
            !title.is_empty() && title.len() <= 512,
            "Invalid scenario title"
        );
        result.push(Scenario {
            id: id.to_owned(),
            title: title.to_owned(),
        });
    }
    ensure!(
        !result.is_empty(),
        "No compatible scenario list returned by Uptime"
    );
    Ok(result)
}
mod script_addition;
#[cfg(test)]
mod tests;
