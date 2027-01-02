use crate::{
    packs::{self, Pack},
    save::{self, ActivePack},
};
use anyhow::{Context, Result, ensure};
use semver::{Version, VersionReq};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

pub struct Plan {
    pub source: PathBuf,
    pub sdk: PathBuf,
    pub selected: Vec<Pack>,
    pub installed: Vec<Pack>,
    pub removals: Vec<String>,
    pub report: serde_json::Value,
    source_bytes: Vec<u8>,
    source_metadata: Option<Vec<u8>>,
    output_bytes: Vec<u8>,
    edited_cash: Option<i64>,
    editor_mode: bool,
    beta_edits: Vec<save::editing::Edit>,
    verified_script_copy: Option<String>,
}

pub struct AutoVariant {
    pub path: PathBuf,
    pub title: String,
}

pub fn automatic_output(source: &Path, source_title: &str) -> Result<AutoVariant> {
    let parent = source.parent().context("Save has no parent folder")?;
    save::regular_path(parent)?;
    let stem = source
        .file_stem()
        .context("Save has no filename")?
        .to_string_lossy();
    let stem = stem
        .rsplit_once("-noryx-modded")
        .filter(|(_, suffix)| {
            suffix.is_empty()
                || suffix
                    .strip_prefix('-')
                    .is_some_and(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
        })
        .map_or(stem.as_ref(), |(root, _)| root);
    let title: String = source_title
        .split(" — NORYX Modded")
        .next()
        .unwrap_or("Save")
        .chars()
        .take(100)
        .collect();
    for sequence in 1..=10_000 {
        let suffix = if sequence == 1 {
            String::new()
        } else {
            format!("-{sequence}")
        };
        let path = parent.join(format!("{stem}-noryx-modded{suffix}.save"));
        let occupied = path.exists()
            || path.with_extension("meta.json").exists()
            || [
                ".source-backup",
                ".source-backup.meta.json",
                ".migration.json",
            ]
            .iter()
            .any(|suffix| sibling(&path, suffix).exists());
        if !occupied {
            let number = if sequence == 1 {
                String::new()
            } else {
                format!(" {sequence}")
            };
            return Ok(AutoVariant {
                path,
                title: format!("{title} — NORYX Modded{number}"),
            });
        }
    }
    anyhow::bail!("Too many existing variants; no free output filename found")
}

pub fn prepare(
    source: &Path,
    sdk: &Path,
    installed: &[Pack],
    selected_ids: &[String],
) -> Result<Plan> {
    prepare_changes(source, sdk, installed, selected_ids, &[])
}

pub fn removal_check(save: &save::Save, pack: &Pack) -> Result<()> {
    let registered = save
        .active
        .iter()
        .find(|p| p.id == pack.manifest.id)
        .context("Mod is not registered")?;
    ensure!(
        registered.kinds == ["content"],
        "Script removal has not been validated"
    );
    packs::hardware_only(&pack.path, &pack.manifest)?;
    let references = save::content_references(save, &pack.manifest.id)?;
    ensure!(
        references.is_empty(),
        "Mod content is still in use ({}) — remove its equipment in Uptime first. Scenario-defining packs cannot be removed.",
        references.join(", ")
    );
    Ok(())
}

pub fn prepare_changes(
    source: &Path,
    sdk: &Path,
    installed: &[Pack],
    selected_ids: &[String],
    removal_ids: &[String],
) -> Result<Plan> {
    ensure!(
        !installed
            .iter()
            .any(|p| selected_ids.contains(&p.manifest.id) && p.manifest.uses_lua()),
        "Use Savegame editor to review and approve Lua scripts."
    );
    prepare_changes_with_progress(source, sdk, installed, selected_ids, removal_ids, &|_| {})
}

pub fn prepare_changes_with_progress(
    source: &Path,
    sdk: &Path,
    installed: &[Pack],
    selected_ids: &[String],
    removal_ids: &[String],
    progress: crate::progress::Reporter<'_>,
) -> Result<Plan> {
    ensure!(
        !selected_ids.is_empty() || !removal_ids.is_empty(),
        "Select at least one mod change"
    );
    ensure!(
        selected_ids.len() <= 128 && removal_ids.len() <= 128,
        "Too many mod changes"
    );
    crate::progress::phase(progress, "read", "Reading the source save and its metadata");
    let save = save::read(source)?;
    let source_metadata = metadata_bytes(source)?;
    let ids: BTreeSet<_> = selected_ids.iter().collect();
    ensure!(ids.len() == selected_ids.len(), "Duplicate selection");
    let mut resolved = packs::locked(installed, &save.active, sdk);
    for id in selected_ids {
        let mut options = installed.iter().filter(|p| &p.manifest.id == id);
        if let Some(p) = options.next() {
            ensure!(
                options.next().is_none(),
                "Multiple copies of {id}. Choose the source folder for this addition."
            );
            resolved.push(p.clone());
        }
    }
    let installed = resolved.as_slice();
    let index: BTreeMap<_, _> = installed
        .iter()
        .map(|p| (p.manifest.id.as_str(), p))
        .collect();
    ensure!(index.len() == installed.len(), "Duplicate installed IDs");
    let old_ids: BTreeSet<_> = save.active.iter().map(|p| p.id.as_str()).collect();
    let removed: BTreeSet<_> = removal_ids.iter().collect();
    ensure!(
        removed.len() == removal_ids.len(),
        "Duplicate removal selection"
    );
    crate::progress::phase(
        progress,
        "removals",
        "Checking selected removals and content ownership",
    );
    for id in removal_ids {
        progress(&format!("Checking removal: {id}"));
        ensure!(
            old_ids.contains(id.as_str()) && !ids.contains(id),
            "Invalid or conflicting removal: {id}"
        );
        let pack = index.get(id.as_str()).with_context(|| {
            format!("Install {id} first so its content type can be checked before removal")
        })?;
        removal_check(&save, pack)?;
        // Already verified by packs::locked for this fresh plan.
    }
    let selected: Vec<_> = selected_ids
        .iter()
        .map(|id| {
            ensure!(!old_ids.contains(id.as_str()), "Already registered: {id}");
            let pack = *index
                .get(id.as_str())
                .with_context(|| format!("Not installed: {id}"))?;
            packs::editor_addition(&pack.path, &pack.manifest)?;
            Ok(pack.clone())
        })
        .collect::<Result<_>>()?;
    crate::progress::phase(
        progress,
        "validate",
        "Validating current and selected package hashes",
    );
    let mut versions = BTreeMap::new();
    for old in &save.active {
        if removed.contains(&old.id) {
            continue;
        }
        progress(&format!("Validating existing mod: {}", old.id));
        let pack = index.get(old.id.as_str()).with_context(|| {
            format!(
                "Missing exact copy of {} v{} with the saved hash",
                old.id, old.version
            )
        })?;
        versions.insert(old.id.clone(), Version::parse(&pack.manifest.version)?);
    }
    let mut additions: Vec<ActivePack> = Vec::new();
    for pack in &selected {
        progress(&format!(
            "Validating addition: {} v{}",
            pack.manifest.id, pack.manifest.version
        ));
        let validation = packs::validate(sdk, pack)?;
        versions.insert(
            pack.manifest.id.clone(),
            Version::parse(&pack.manifest.version)?,
        );
        additions.push(packs::active(pack, &validation)?);
    }
    crate::progress::phase(
        progress,
        "dependencies",
        "Checking dependency versions and cycles",
    );
    for id in versions.keys() {
        let pack = index.get(id.as_str()).context("Lost pack index")?;
        ensure!(
            pack.manifest.dependencies.len() <= 128,
            "Too many dependencies"
        );
        for (dep, range) in &pack.manifest.dependencies {
            let version = versions
                .get(dep)
                .with_context(|| format!("Also select required dependency {dep} for {id}"))?;
            ensure!(
                dependency_range(range)?.matches(version),
                "Dependency {dep} version is incompatible with {id}"
            );
        }
    }
    check_cycles(&versions, &index)?;
    crate::progress::phase(
        progress,
        "prepare",
        "Building mod registrations and preserving all unrelated save bytes",
    );
    let output_bytes = if removal_ids.is_empty() {
        save::add(&save, &additions)?
    } else {
        save::change(&save, &additions, removal_ids)?
    };
    let report = json!({
        "tool": "NORYX | Uptime Tools", "tool_version": env!("CARGO_PKG_VERSION"), "status": "dry_run",
        "source": source, "source_sha256": save::hash(&save.raw), "output_sha256": save::hash(&output_bytes),
        "added_packs": additions, "existing_packs": save.active, "removed_pack_ids": removal_ids,
        "saved_progress": save.summary, "unrelated_save_bytes_identical": true,
        "original_untouched": true, "native_validation": "pending_for_this_save",
        "scope": "additive_hardware_and_unused_hardware_removal", "modded_achievements_marker": true,
        "next_step": "Enable every listed pack in Uptime, then load the new variant. Multiplayer peers need matching art/locale package hashes."
    });
    progress("Review complete: the selected changes passed validation");
    Ok(Plan {
        source: source.to_owned(),
        sdk: sdk.to_owned(),
        selected,
        installed: installed.to_vec(),
        report,
        removals: removal_ids.to_vec(),
        source_bytes: save.raw,
        source_metadata,
        output_bytes,
        edited_cash: None,
        editor_mode: false,
        beta_edits: Vec::new(),
        verified_script_copy: None,
    })
}

/// Editor plans share the same exclusive-write, backup and receipt pipeline.
pub fn prepare_cash(source: &Path, amount: i64) -> Result<Plan> {
    crate::editor::validate_amount(amount)?;
    let saved = save::read(source)?;
    let output_bytes = save::edit_cash(&saved, amount)?;
    Ok(Plan {
        source: source.into(),
        sdk: PathBuf::new(),
        selected: Vec::new(),
        installed: Vec::new(),
        removals: Vec::new(),
        source_metadata: metadata_bytes(source)?,
        report: json!({"tool":"NORYX | Uptime Tools", "tool_version":env!("CARGO_PKG_VERSION"),
            "scope":"savegame_cash_editor", "source":source, "source_sha256":save::hash(&saved.raw),
            "output_sha256":save::hash(&output_bytes), "previous_cash_minor_units":save::cash(&saved)?,
            "cash_minor_units":amount, "unrelated_save_bytes_identical":true, "original_untouched":true,
            "modded_achievements_marker":true, "native_validation":"pending_for_this_save"}),
        source_bytes: saved.raw,
        output_bytes,
        edited_cash: Some(amount),
        editor_mode: true,
        beta_edits: Vec::new(),
        verified_script_copy: None,
    })
}
pub fn automatic_edited_output(source: &Path, title: &str) -> Result<AutoVariant> {
    let parent = source.parent().context("Save has no parent")?;
    save::regular_path(parent)?;
    let stem = source
        .file_stem()
        .context("Save has no name")?
        .to_string_lossy();
    for sequence in 1..=10_000 {
        let path = parent.join(format!("{stem}-noryx-edited-{sequence}.save"));
        if !path.exists()
            && !path.with_extension("meta.json").exists()
            && [
                ".source-backup",
                ".source-backup.meta.json",
                ".migration.json",
            ]
            .iter()
            .all(|suffix| !sibling(&path, suffix).exists())
        {
            return Ok(AutoVariant {
                path,
                title: title.into(),
            });
        }
    }
    anyhow::bail!("Too many edited variants")
}

pub(crate) fn dependency_range(range: &str) -> Result<VersionReq> {
    ensure!(
        !range.is_empty() && range.len() <= 1024,
        "Invalid dependency version range"
    );
    if let Ok(parsed) = VersionReq::parse(range) {
        return Ok(parsed);
    }
    // The Uptime SDK also writes adjacent comparator clauses without Rust's comma separator.
    let tokens: Vec<_> = range.split_whitespace().take(33).collect();
    ensure!(tokens.len() <= 32, "Dependency range exceeds clause limit");
    VersionReq::parse(&tokens.join(", ")).context("Unsupported dependency version range")
}

pub(crate) fn metadata_bytes(source: &Path) -> Result<Option<Vec<u8>>> {
    let path = source.with_extension("meta.json");
    if path.exists() {
        Ok(Some(save::bounded_read(&path, 1024 * 1024)?))
    } else {
        Ok(None)
    }
}

pub(crate) fn check_cycles(
    versions: &BTreeMap<String, Version>,
    index: &BTreeMap<&str, &Pack>,
) -> Result<()> {
    let mut unresolved: BTreeSet<_> = versions.keys().cloned().collect();
    for _ in 0..versions.len() {
        if unresolved.is_empty() {
            return Ok(());
        }
        let ready: Vec<_> = unresolved
            .iter()
            .filter(|id| {
                index.get(id.as_str()).is_some_and(|p| {
                    p.manifest
                        .dependencies
                        .keys()
                        .all(|dep| !unresolved.contains(dep))
                })
            })
            .cloned()
            .collect();
        ensure!(
            !ready.is_empty(),
            "Dependency cycle in active/selected mods"
        );
        for id in ready {
            unresolved.remove(&id);
        }
    }
    ensure!(unresolved.is_empty(), "Unresolved dependency cycle");
    Ok(())
}

pub(crate) fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| format!("Cannot create new file {}", path.display()))?;
    file.write_all(bytes)?;
    file.sync_all()?;
    ensure!(fs::read(path)? == bytes, "File verification failed");
    Ok(())
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(suffix);
    PathBuf::from(value)
}

pub fn commit(plan: &Plan, output: &Path) -> Result<serde_json::Value> {
    commit_with_title(plan, output, None)
}

pub fn commit_with_title(
    plan: &Plan,
    output: &Path,
    title: Option<&str>,
) -> Result<serde_json::Value> {
    commit_with_progress(plan, output, title, &|_| {})
}

pub fn commit_with_progress(
    plan: &Plan,
    output: &Path,
    title: Option<&str>,
    progress: crate::progress::Reporter<'_>,
) -> Result<serde_json::Value> {
    crate::progress::phase(
        progress,
        "integrity",
        "Checking output location and source integrity",
    );
    check_destination(plan, output, title)?;
    let ids: Vec<_> = plan
        .selected
        .iter()
        .map(|p| p.manifest.id.clone())
        .collect();
    crate::progress::phase(
        progress,
        "revalidate",
        if plan.edited_cash.is_some() {
            "Revalidating edited fields and preserved world data"
        } else {
            "Revalidating packages before writing"
        },
    );
    let mut fresh = if plan.editor_mode {
        prepare_editor(
            &plan.source,
            &plan.sdk,
            &plan.installed,
            &ids,
            &plan.removals,
            plan.edited_cash,
            progress,
        )?
    } else {
        prepare_changes_with_progress(
            &plan.source,
            &plan.sdk,
            &plan.installed,
            &ids,
            &plan.removals,
            progress,
        )?
    };
    if !plan.beta_edits.is_empty() {
        fresh.apply_beta(&plan.beta_edits)?;
    }
    ensure!(
        fresh.output_bytes == plan.output_bytes,
        "Pack or save changed since preview"
    );
    if fresh.selected.iter().any(|p| p.manifest.uses_lua()) {
        ensure!(
            plan.editor_mode
                && plan.verified_script_copy.as_ref() == Some(&save::hash(&fresh.output_bytes)),
            "Review and verify this snapshot with Lua permission before saving."
        );
    }
    persist_verified(plan, output, title, progress)
}

pub(crate) mod rack;

fn check_destination(plan: &Plan, output: &Path, title: Option<&str>) -> Result<()> {
    if let Some(title) = title {
        ensure!(
            !title.is_empty()
                && title.chars().count() <= 160
                && !title.chars().any(char::is_control),
            "Invalid variant title"
        );
    }
    ensure!(
        output.is_absolute()
            && output
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("save")),
        "Output must be an absolute .save path"
    );
    save::regular_path(output.parent().context("Missing output folder")?)?;
    let source = fs::canonicalize(&plan.source)?;
    let destination = fs::canonicalize(output.parent().context("No parent")?)?
        .join(output.file_name().context("No filename")?);
    ensure!(
        source != destination && !output.exists(),
        "Never overwrite an existing save"
    );
    ensure!(
        save::bounded_read(&plan.source, save::MAX_SAVE)? == plan.source_bytes,
        "Source changed since dry-run; repeat preview"
    );
    ensure!(
        metadata_bytes(&plan.source)? == plan.source_metadata,
        "Save metadata changed since preview"
    );
    Ok(())
}

fn persist_verified(
    plan: &Plan,
    output: &Path,
    title: Option<&str>,
    progress: crate::progress::Reporter<'_>,
) -> Result<serde_json::Value> {
    check_destination(plan, output, title)?;
    let backup = sibling(output, ".source-backup");
    let report_path = sibling(output, ".migration.json");
    let metadata_path = output.with_extension("meta.json");
    let backup_metadata = sibling(output, ".source-backup.meta.json");
    ensure!(
        !backup.exists() && !report_path.exists(),
        "Backup or report already exists; choose a different name"
    );
    let metadata = if let Some(raw) = &plan.source_metadata {
        ensure!(
            !metadata_path.exists() && !backup_metadata.exists(),
            "Output metadata or metadata backup already exists; choose another filename"
        );
        let mut metadata: serde_json::Value = serde_json::from_slice(raw)?;
        ensure!(metadata.is_object(), "Unsupported save metadata");
        metadata["slot"] = output
            .file_stem()
            .context("No output name")?
            .to_string_lossy()
            .as_ref()
            .into();
        let filename = output
            .file_stem()
            .context("No output title")?
            .to_string_lossy();
        metadata["note"] = title.unwrap_or(filename.as_ref()).into();
        metadata["saved_at"] = chrono::Utc::now().timestamp().into();
        metadata["save_version"] = (plan.output_bytes[4] as u64).into();
        if let Some(amount) = plan.edited_cash {
            metadata["cash"] = json!(amount as f64 / 100_000_000.);
        }
        Some(serde_json::to_vec_pretty(&metadata)?)
    } else if plan.editor_mode {
        ensure!(
            !metadata_path.exists() && !backup_metadata.exists(),
            "Output metadata already exists"
        );
        let mut metadata = json!({"slot":output.file_stem().context("No output name")?.to_string_lossy(),"note":title.unwrap_or("Edited snapshot")});
        metadata["saved_at"] = chrono::Utc::now().timestamp().into();
        metadata["save_version"] = (plan.output_bytes[4] as u64).into();
        if let Ok(amount) = save::cash(&save::decode(plan.output_bytes.clone())?) {
            metadata["cash"] = json!(amount as f64 / crate::editor::UNITS as f64);
        }
        Some(serde_json::to_vec_pretty(&metadata)?)
    } else {
        None
    };
    let mut report = plan.report.clone();
    report["status"] =
        if report["scope"] == "rack_placement" || plan.verified_script_copy.is_some() {
            "verified_native_reload"
        } else {
            "staged_pending_native_load"
        }
        .into();
    report["output"] = json!(output);
    report["backup"] = json!(backup);
    report["thread_metadata_preserved"] = json!(plan.source_metadata.is_some());
    report["variant_title"] = json!(title.map(str::to_owned).unwrap_or_else(|| {
        output
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }));
    // Reserve all names exclusively. A failed operation may leave these new files for recovery.
    crate::progress::phase(
        progress,
        "backup",
        "Writing and verifying the original-save backup",
    );
    write_new(&backup, &plan.source_bytes)?;
    if let Some(raw) = &plan.source_metadata {
        write_new(&backup_metadata, raw)?;
    }
    crate::progress::phase(progress, "write", "Writing the uniquely named save variant");
    progress(&format!(
        "Writing variant: {}",
        output.file_name().unwrap_or_default().to_string_lossy()
    ));
    write_new(output, &plan.output_bytes)?;
    if let Some(metadata) = metadata {
        write_new(&metadata_path, &metadata)?;
    }
    crate::progress::phase(
        progress,
        "metadata",
        "Writing snapshot title, thread metadata and migration receipt",
    );
    write_new(&report_path, &serde_json::to_vec_pretty(&report)?)?;
    crate::progress::phase(
        progress,
        "verify",
        "Verifying the source save remains unchanged",
    );
    ensure!(
        save::bounded_read(&plan.source, save::MAX_SAVE)? == plan.source_bytes,
        "Source changed during staging; do not use the variant"
    );
    ensure!(
        metadata_bytes(&plan.source)? == plan.source_metadata,
        "Source metadata changed during staging; repeat from a fresh preview"
    );
    progress("Variant and backup verified successfully");
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_review_never_reports_success() {
        let messages = std::cell::RefCell::new(Vec::new());
        let result = prepare_changes_with_progress(
            Path::new(""),
            Path::new(""),
            &[],
            &["com.test.hardware".into()],
            &[],
            &|message| messages.borrow_mut().push(message.to_owned()),
        );
        assert!(result.is_err());
        assert_eq!(
            messages.borrow().first().map(String::as_str),
            Some("@step:read|Reading the source save and its metadata")
        );
        assert!(
            !messages
                .borrow()
                .iter()
                .any(|message| message.contains("complete"))
        );
    }
    #[test]
    fn sdk_whitespace_ranges_and_caret_ranges_are_checked() {
        let range = dependency_range(">=0.1.6 <0.2.0").unwrap();
        assert!(range.matches(&Version::new(0, 1, 8)));
        assert!(!range.matches(&Version::new(0, 2, 0)));
        assert!(!range.matches(&Version::new(0, 1, 5)));
        assert!(
            dependency_range("^0.1.6")
                .unwrap()
                .matches(&Version::new(0, 1, 9))
        );
        assert!(dependency_range(">=0.1.6, <0.2.0").is_ok());
    }

    #[test]
    fn dependency_cycles_are_rejected_and_dependency_order_is_not_required() {
        fn pack(id: &str, dependency: Option<&str>) -> Pack {
            Pack {
                path: PathBuf::from("unused"),
                aliases: Vec::new(),
                blocked: None,
                manifest: packs::Manifest {
                    script: None,
                    id: id.into(),
                    version: "0.1.0".into(),
                    content: vec!["hardware".into()],
                    kind: vec!["content".into()],
                    affects_gameplay: true,
                    dependencies: dependency
                        .map(|d| BTreeMap::from([(d.into(), "^0.1.0".into())]))
                        .unwrap_or_default(),
                },
            }
        }
        let a = pack("com.test.a", Some("com.test.b"));
        let b = pack("com.test.b", None);
        let versions = BTreeMap::from([
            (a.manifest.id.clone(), Version::new(0, 1, 0)),
            (b.manifest.id.clone(), Version::new(0, 1, 0)),
        ]);
        let index = BTreeMap::from([(a.manifest.id.as_str(), &a), (b.manifest.id.as_str(), &b)]);
        assert!(check_cycles(&versions, &index).is_ok());
        let b = pack("com.test.b", Some("com.test.a"));
        let index = BTreeMap::from([(a.manifest.id.as_str(), &a), (b.manifest.id.as_str(), &b)]);
        assert!(check_cycles(&versions, &index).is_err());
    }

    #[test]
    fn automatic_variants_stay_beside_source_and_skip_existing_names() {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap()
            .join("test-fixtures")
            .join(format!(
                "auto-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        std::fs::create_dir_all(&folder).unwrap();
        let source = folder.join("original.save");
        std::fs::write(&source, b"original untouched").unwrap();
        let first = automatic_output(&source, "No switch").unwrap();
        assert_eq!(first.path.parent(), Some(folder.as_path()));
        assert_eq!(first.title, "No switch — NORYX Modded");
        std::fs::write(&first.path, b"existing variant").unwrap();
        let second = automatic_output(&source, "No switch").unwrap();
        assert_ne!(first.path, second.path);
        assert_eq!(second.title, "No switch — NORYX Modded 2");
        let from_variant = automatic_output(&first.path, &first.title).unwrap();
        assert_eq!(from_variant.path, second.path);
        assert_eq!(from_variant.title, second.title);
        assert_eq!(std::fs::read(&source).unwrap(), b"original untouched");
        std::fs::remove_file(first.path).unwrap();
        std::fs::remove_file(source).unwrap();
        std::fs::remove_dir(folder).unwrap();
    }
}

mod editor_plan;
pub use editor_plan::prepare_editor;
