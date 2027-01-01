//! Resolve one reviewed set of source locks for the purchase copy only.
use super::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub lines: Vec<String>,
    pub scripts: Vec<String>,
    pub cable_advisories: usize,
    fingerprints: Vec<String>,
}
pub struct Inspection {
    pub plan: &'static floor::Plan,
    pub hash: String,
    pub targets: Vec<Target>,
    pub changes: Changes,
    pub balance: i64,
}
#[cfg(test)]
pub fn inspect(
    source: &Path,
    size: u8,
    installed: &[Pack],
    game: &Path,
    devices: &[Device],
) -> Result<Inspection> {
    inspect_with_progress(source, size, installed, game, devices, &|_| {})
}
pub fn inspect_with_progress(
    source: &Path,
    size: u8,
    installed: &[Pack],
    game: &Path,
    devices: &[Device],
    progress: crate::progress::Reporter<'_>,
) -> Result<Inspection> {
    crate::progress::phase(progress, "read", "Reading the selected snapshot");
    let save = save::read(source)?;
    crate::progress::phase(
        progress,
        "targets",
        "Checking rack heights and occupied units",
    );
    let targets = targets(&save, size, devices)?;
    let balance = save::cash(&save)?;
    crate::progress::phase(
        progress,
        "validate",
        "Checking dependencies and required versions",
    );
    let (_, updates, changes) = resolve(
        &save,
        installed,
        &crate::platform::validator(game),
        devices,
        progress,
    )?;
    if !updates.is_empty() {
        save::rack_locks(&save, &updates)
            .context("The snapshot cannot safely register these packages.")?;
    }
    Ok(Inspection {
        plan: floor::from_save(&save)?,
        hash: save.source_hash,
        targets,
        changes,
        balance,
    })
}

fn required<'a>(installed: &'a [Pack], d: &Device) -> Result<&'a Pack> {
    let mut matching = installed.iter().filter(|p| {
        p.manifest.id == d.package
            && p.manifest.version == d.version
            && crate::avatars::workshop_id(p).unwrap_or_default() == d.workshop
    });
    let pack = matching.next().with_context(|| {
        format!(
            "Install {} v{} from the design's source and refresh the mod list.",
            d.package, d.version
        )
    })?;
    ensure!(
        matching.next().is_none(),
        "Multiple matching installations of {}. Choose one mods folder.",
        d.package
    );
    Ok(pack)
}

fn dependencies<'a>(
    installed: &'a [Pack],
    sdk: &Path,
    chosen: &mut BTreeMap<String, &'a Pack>,
    locked: &BTreeMap<&str, &ActivePack>,
) -> Result<()> {
    for _ in 0..=128 {
        ensure!(chosen.len() <= 128, "Too many mods");
        let mut missing = BTreeMap::<String, Vec<VersionReq>>::new();
        for p in chosen.values() {
            ensure!(
                p.manifest.dependencies.len() <= 128,
                "Too many dependencies"
            );
            for (id, range) in &p.manifest.dependencies {
                let req = dependency_range(range)?;
                if let Some(dep) = chosen.get(id) {
                    ensure!(
                        req.matches(&Version::parse(&dep.manifest.version)?),
                        "{} requires {id} {range}. Incompatible rack or mod selection.",
                        p.manifest.id
                    );
                } else {
                    missing.entry(id.clone()).or_default().push(req);
                }
            }
        }
        if missing.is_empty() {
            return Ok(());
        }
        for (id, ranges) in missing {
            let lock = locked.get(id.as_str());
            let matches = |v: &Version| ranges.iter().all(|range| range.matches(v));
            let original = lock.map(|p| Version::parse(&p.version)).transpose()?;
            if let Some(old) = lock
                && original.as_ref().is_some_and(matches)
                && let Some(same) = installed
                    .iter()
                    .filter(|p| p.manifest.id == id && p.manifest.version == old.version)
                    .filter(|p| packs::verify_lock(sdk, p, old).is_ok())
                    .min_by_key(|p| {
                        crate::avatars::workshop_id(p).unwrap_or_default() != old.workshop_id
                    })
            {
                chosen.insert(id, same);
                continue;
            }
            let mut candidates = installed.iter().filter(|p| {
                p.manifest.id == id
                    && Version::parse(&p.manifest.version)
                        .is_ok_and(|v| matches(&v) && original.as_ref().is_none_or(|old| v > *old))
            });
            let pack = candidates
                .next()
                .with_context(|| format!("Missing compatible dependency {id}"))?;
            ensure!(
                candidates.next().is_none(),
                "Multiple compatible copies of {id}. Keep one source or include its hardware in the design."
            );
            chosen.insert(id, pack);
        }
    }
    bail!("Dependency chain exceeds the supported limit")
}

pub(super) fn resolve(
    source: &save::Save,
    installed: &[Pack],
    sdk: &Path,
    devices: &[Device],
    progress: crate::progress::Reporter<'_>,
) -> Result<(Selection, Vec<ActivePack>, Changes)> {
    for lock in &source.active {
        ensure!(
            lock.kinds == ["content"]
                || lock.kinds == ["script"]
                || lock.kinds == ["script", "content"]
                || lock.kinds == ["content", "script"],
            "{} v{} has an unsupported package type. No scripts were started.",
            lock.id,
            lock.version
        );
    }
    let locks = source
        .active
        .iter()
        .map(|p| (p.id.as_str(), p))
        .collect::<BTreeMap<_, _>>();
    let mut chosen = BTreeMap::new();
    for d in devices.iter().filter(|d| d.package != "Vanilla") {
        let p = required(installed, d)?;
        if let Some(other) = chosen.insert(d.package.clone(), p) {
            ensure!(
                other.path == p.path,
                "Design mixes sources or versions of {}",
                d.package
            );
        }
    }
    // Only expand the dependency closure of hardware requested by this rack.
    // Existing packages outside that closure must still match their original lock.
    dependencies(installed, sdk, &mut chosen, &locks)?;
    for old in &source.active {
        if chosen.contains_key(&old.id) {
            continue;
        }
        progress(&format!(
            "Matching {} v{} against installed packages",
            old.id, old.version
        ));
        let pack = installed.iter().filter(|p|p.manifest.id == old.id && p.manifest.version == old.version)
            .filter(|p|packs::verify_lock(sdk,p,old).is_ok())
            .min_by_key(|p| crate::avatars::workshop_id(p).unwrap_or_default()!=old.workshop_id)
            .with_context(||format!("Restore {} v{} with its original hash. Unrelated snapshot mods cannot be replaced.",old.id,old.version))?;
        chosen.insert(old.id.clone(), pack);
    }
    let mut changes = Changes::default();
    let mut updates = Vec::new();
    let mut selection = Selection::default();
    for (id, pack) in chosen {
        progress(&format!("Validating {id} v{}", pack.manifest.version));
        let old = locks.get(id.as_str()).copied();
        ensure!(
            pack.manifest.run_supported(),
            "Unsupported script or runtime for {id}. Only verified Lua packs can be reloaded."
        );
        let validation = packs::validate(sdk, pack)?;
        changes.cable_advisories += validation.warnings.len();
        let next = packs::active(pack, &validation)?;
        selection.select(pack);
        selection.packs.push(pack.clone());
        let registered_script = old.is_some_and(|p| p.kinds.iter().any(|k| k == "script"));
        if registered_script || pack.manifest.uses_lua() {
            let lock=old.with_context(||format!("Cannot add Lua mod {id} during placement. Choose a snapshot that already uses it."))?;
            ensure!(
                registered_script
                    && pack.manifest.uses_lua()
                    && lock.version == next.version
                    && !lock.hash.is_empty()
                    && lock.hash == next.hash
                    && lock.kinds.len() == next.kinds.len()
                    && lock.kinds.iter().all(|k| next.kinds.contains(k)),
                "Restore {id} v{} with its original script and package hash. Rack Studio cannot replace scripts.",
                lock.version
            );
            let origin = if next.workshop_id == 0 {
                "Local".to_owned()
            } else {
                format!("Workshop #{}", next.workshop_id)
            };
            changes
                .scripts
                .push(format!("{id} v{} · {origin}", next.version));
            changes.fingerprints.push(next.hash);
            continue;
        }
        if let Some(lock) = old {
            if lock.version == next.version {
                ensure!(
                    lock.hash == next.hash,
                    "Hash mismatch for {id} v{}. Restore the exact package.",
                    lock.version
                );
                if lock.workshop_id == next.workshop_id || !devices.iter().any(|d| d.package == id)
                {
                    continue;
                }
            } else {
                ensure!(
                    Version::parse(&next.version)? > Version::parse(&lock.version)?,
                    "The design requests an older version of {id}. Downgrades are blocked."
                );
                ensure!(
                    source
                        .section("scenario_id")?
                        .as_str()
                        .is_some_and(|v| !v.starts_with(&format!("{id}:"))),
                    "The current scenario depends on {id}. Update this scenario in Uptime first."
                );
            }
        }
        packs::hardware_only(&pack.path, &pack.manifest)?;
        let action = old.map_or_else(
            || format!("Add {id}"),
            |l| format!("Update {id} v{} →", l.version),
        );
        let origin = if next.workshop_id == 0 {
            "Local".to_string()
        } else {
            format!("Workshop #{}", next.workshop_id)
        };
        changes
            .lines
            .push(format!("{action} v{} · {origin}", next.version));
        changes.fingerprints.push(next.hash.clone());
        updates.push(next);
    }
    selection.check_packages()?;
    selection.check_rack_scripts(source)?;
    Ok((selection, updates, changes))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn pack(id: &str, version: &str, deps: Json) -> Pack {
        Pack{path:id.into(),aliases:vec![],blocked:None,manifest:serde_json::from_value(json!({
            "id":id,"version":version,"kind":["content"],"content":["hardware"],"dependencies":deps
        })).unwrap()}
    }

    #[test]
    fn rack_dependencies_are_scoped_and_unambiguous() {
        let server = pack("server", "1.0.0", json!({"module":">=2.0.0"}));
        let module = pack("module", "2.1.0", json!({"card":"1.0.0"}));
        let card = pack("card", "1.0.0", json!({}));
        let unrelated = pack("unrelated", "1.0.0", json!({}));
        let installed = [module.clone(), card.clone(), unrelated];
        let saved = ActivePack {
            id: "module".into(),
            version: "1.0.0".into(),
            hash: "old".into(),
            kinds: vec!["content".into()],
            client_required: false,
            workshop_id: 0,
            affects_gameplay: true,
        };
        let locked = BTreeMap::from([("module", &saved)]);
        let base = BTreeMap::from([("server".into(), &server)]);
        let mut chosen = base.clone();
        let sdk = Path::new("");
        dependencies(&installed, sdk, &mut chosen, &locked).unwrap();
        assert_eq!(chosen.len(), 3);
        assert!(chosen.contains_key("card") && !chosen.contains_key("unrelated"));
        assert!(dependencies(&installed[..1], sdk, &mut base.clone(), &locked).is_err());
        assert!(
            dependencies(
                &[module.clone(), module, card],
                sdk,
                &mut base.clone(),
                &locked
            )
            .is_err()
        );
    }
}
