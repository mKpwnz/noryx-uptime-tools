//! Native legacy upgrades operate exclusively on owned working copies.
use crate::{native::Session, plan, save};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};
fn legacy_root(original: &[u8]) -> Result<rmpv::Value> {
    ensure!(
        save::legacy_header(original),
        "Not a supported legacy snapshot"
    );
    let mut cursor = std::io::Cursor::new(&original[5..]);
    let old = rmpv::decode::read_value_with_max_depth(&mut cursor, 128)?;
    ensure!(
        cursor.position() as usize + 5 == original.len(),
        "Unexpected legacy data"
    );
    let mut keys = std::collections::BTreeSet::new();
    for (key, _) in old.as_map().context("Expected a named legacy map")? {
        let name = key.as_str().context("Invalid legacy key")?;
        ensure!(
            !name.is_empty() && keys.insert(name),
            "Ambiguous legacy field"
        );
    }
    if original[4] == 32 {
        ensure!(
            save::field(&old, "cash")?.as_i64().is_some()
                && save::field(&old, "now")?.as_u64().is_some()
                && save::field(&old, "current_site")?.is_str()
                && save::field(&old, "scenario_id")?.is_str()
                && save::field(&old, "config")?.is_map()
                && save::field(&old, "base_config")?.is_map()
                && save::field(&old, "customers")?.is_map()
                && save::field(&old, "racks")?.is_array()
                && save::field(save::field(&old, "pool")?, "hosts")?.is_array()
                && !keys.contains("mods"),
            "Unrecognized CSIM 32 structure. Open this snapshot in Uptime first."
        );
    }
    Ok(old)
}

fn customer_ids(root: &rmpv::Value) -> Result<std::collections::BTreeSet<u64>> {
    let customers = save::field(root, "customers")?
        .as_map()
        .context("Unknown customer map")?;
    let mut ids = std::collections::BTreeSet::new();
    for (key, _) in customers {
        ensure!(
            ids.insert(key.as_u64().context("Unknown customer ID")?),
            "Duplicate customer ID"
        );
    }
    Ok(ids)
}

pub(crate) fn check_legacy(bytes: &[u8]) -> Result<()> {
    check_unmodded(&legacy_root(bytes)?)
}
fn check_unmodded(old: &rmpv::Value) -> Result<()> {
    if let Some((_, registry)) = old
        .as_map()
        .context("Legacy root is not a map")?
        .iter()
        .find(|(key, _)| key.as_str() == Some("mods"))
    {
        ensure!(
            save::field(registry, "active")?
                .as_array()
                .is_some_and(Vec::is_empty),
            "Convert this modded save in Uptime so its pack selection is preserved"
        );
        ensure!(
            save::field(registry, "gameplay_modded_ever")?.as_bool() == Some(false),
            "Convert this modded legacy save in Uptime"
        );
    }
    ensure!(
        !save::field(old, "scenario_id")?
            .as_str()
            .context("Invalid legacy scenario")?
            .contains(':'),
        "Convert custom scenarios in Uptime with their selected packs"
    );
    Ok(())
}
/// Only an owned copy enters the runner; the supplied source is never loaded.
pub fn prepare_copy(
    game: &Path,
    source: &Path,
    work: &Path,
    progress: crate::progress::Reporter<'_>,
) -> Result<()> {
    ensure!(
        work.is_absolute() && work.is_dir() && fs::read_dir(work)?.next().is_none(),
        "Conversion needs an empty working directory"
    );
    save::regular_path(work)?;
    let original = save::bounded_read(source, save::MAX_SAVE)?;
    ensure!(
        save::legacy_header(&original),
        "Expected a recognized older CSIM envelope"
    );
    let old = legacy_root(&original)?;
    let copy = work.join("isolated-input.save");
    let converted = work.join("converted.save");
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&copy)?;
    use std::io::Write;
    file.write_all(&original)?;
    file.sync_all()?;
    drop(file);
    check_unmodded(&old)?;
    crate::progress::phase(
        progress,
        "load",
        "Upgrading the isolated copy through Uptime",
    );
    let result = (|| -> Result<serde_json::Value> {
        let mut session = Session::start(game, work)?;
        session.boot(serde_json::json!({"site":"garage","starting_cash_dollars":100000.,"difficulty":"normal","lock_churn":false,"tuning":{}}),42)?;
        session.reload_and_save(&copy, &converted)?;
        let saved = save::read(&converted)?;
        let new = rmpv::decode::read_value_with_max_depth(
            &mut std::io::Cursor::new(&saved.raw[5..]),
            128,
        )?;
        ensure!(
            saved.active.is_empty(),
            "Unexpected packages after conversion"
        );
        let probe = work.join("reload.save");
        session.reload_and_save(&converted, &probe)?;
        let checked = save::read(&probe)?;
        ensure!(
            checked.active.is_empty()
                && checked.summary == saved.summary
                && checked.raw[4] == saved.raw[4],
            "Reload did not preserve the converted world"
        );
        if original[4] == 32 {
            ensure!(
                customer_ids(&old)? == customer_ids(&new)?,
                "Native conversion changed customer identities"
            );
            for (a, b, key) in [
                (&old, &new, "racks"),
                (
                    save::field(&old, "pool")?,
                    save::field(&new, "pool")?,
                    "hosts",
                ),
            ] {
                ensure!(
                    save::field(a, key)?.as_array().map(Vec::len)
                        == save::field(b, key)?.as_array().map(Vec::len),
                    "Native upgrade changed {key} count"
                );
            }
        }
        let mut invariants = serde_json::Map::new();
        for key in ["cash", "scenario_id", "now", "current_site"] {
            let before = save::field(&old, key)?;
            let after = save::field(&new, key)?;
            ensure!(before == after, "Native upgrade changed {key}");
            invariants.insert(key.into(), serde_json::json!(format!("{after}")));
        }
        Ok(
            serde_json::json!({"conversion":"passed","source_format":save::format_label(&original),"source_save_version":save::format_version(&original),"output_format":save::format_label(&saved.raw),"output_save_version":save::format_version(&saved.raw),"source_sha256":save::hash(&original),"converted_sha256":save::hash(&saved.raw),"preserved":invariants,"input_copy_was_upgraded_in_place":fs::read(&copy)?!=original}),
        )
    })();
    ensure!(
        save::bounded_read(source, save::MAX_SAVE)? == original,
        "Original changed during the isolated test"
    );
    let report = match &result {
        Ok(report) => report.clone(),
        Err(error) => {
            serde_json::json!({"conversion":"failed","error":format!("{error:#}"),"original_unchanged":true})
        }
    };
    fs::write(
        work.join("report.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    result.map(|_| ())
}

fn output_path(source: &Path) -> Result<PathBuf> {
    let parent = source.parent().context("Save has no parent")?;
    save::regular_path(parent)?;
    let stem = source
        .file_stem()
        .context("Save has no name")?
        .to_string_lossy();
    for number in 1..=10_000 {
        let output = parent.join(format!("{stem}-noryx-compatible-{number}.save"));
        if !output.exists()
            && !output.with_extension("meta.json").exists()
            && [
                ".source-backup",
                ".source-backup.meta.json",
                ".conversion.json",
            ]
            .iter()
            .all(|suffix| !sibling(&output, suffix).exists())
        {
            return Ok(output);
        }
    }
    anyhow::bail!("No free filename for a compatible copy")
}
fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    name.into()
}
/// Called only from the user's explicit Create compatible copy action.
pub fn create_copy(
    game: &Path,
    source: &Path,
    work: &Path,
    title: &str,
    progress: crate::progress::Reporter<'_>,
) -> Result<PathBuf> {
    let title = crate::editor::title(title)?;
    let original = save::bounded_read(source, save::MAX_SAVE)?;
    let metadata = plan::metadata_bytes(source)?;
    crate::progress::phase(
        progress,
        "copy",
        "Copying the old snapshot to an isolated workspace",
    );
    prepare_copy(game, source, work, progress)?;
    publish_copy(source, work, title, original, metadata, progress)
}

pub(crate) fn publish_copy(
    source: &Path,
    work: &Path,
    title: String,
    original: Vec<u8>,
    metadata: Option<Vec<u8>>,
    progress: crate::progress::Reporter<'_>,
) -> Result<PathBuf> {
    let converted = save::read(&work.join("converted.save"))?;
    ensure!(
        save::bounded_read(source, save::MAX_SAVE)? == original
            && plan::metadata_bytes(source)? == metadata,
        "Source changed during conversion; select it again"
    );
    let output = output_path(source)?;
    let mut sidecar: serde_json::Value = metadata
        .as_ref()
        .map(|bytes| serde_json::from_slice(bytes))
        .transpose()?
        .unwrap_or_else(|| serde_json::json!({}));
    ensure!(sidecar.is_object(), "Unsupported source metadata");
    sidecar["slot"] = output
        .file_stem()
        .context("Missing output name")?
        .to_string_lossy()
        .to_string()
        .into();
    sidecar["note"] = format!("{title} — Compatible").into();
    sidecar["save_version"] = (converted.raw[4] as u64).into();
    sidecar["saved_at"] = chrono::Utc::now().timestamp().into();
    crate::progress::phase(
        progress,
        "verify",
        "Verified the converted format, balance, scenario, time and map",
    );
    let report = save::bounded_read(&work.join("report.json"), 65536)?;
    plan::write_new(&sibling(&output, ".source-backup"), &original)?;
    if let Some(bytes) = &metadata {
        plan::write_new(&sibling(&output, ".source-backup.meta.json"), bytes)?;
    }
    crate::progress::phase(
        progress,
        "write",
        "Writing a new compatible snapshot, metadata and receipt",
    );
    plan::write_new(&output, &converted.raw)?;
    plan::write_new(
        &output.with_extension("meta.json"),
        &serde_json::to_vec_pretty(&sidecar)?,
    )?;
    plan::write_new(&sibling(&output, ".conversion.json"), &report)?;
    ensure!(
        save::bounded_read(source, save::MAX_SAVE)? == original
            && plan::metadata_bytes(source)? == metadata,
        "Source changed while publishing the compatible copy"
    );
    Ok(output)
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "Read-only historical structure check, no runner"]
    fn inspect_v32_structure() -> anyhow::Result<()> {
        let raw = crate::save::bounded_read(
            std::path::Path::new(&std::env::var("NORYX_V32")?),
            crate::save::MAX_SAVE,
        )?;
        assert_eq!(crate::save::format_version(&raw), Some(32));
        let root = super::legacy_root(&raw)?;
        assert!(!super::customer_ids(&root)?.is_empty());
        assert!(
            crate::save::decode(raw)
                .err()
                .unwrap()
                .is::<crate::save::LegacyFormat>()
        );
        Ok(())
    }
    #[test]
    fn legacy_32_requires_named_structure_and_no_trailing_data() {
        for raw in [
            b"CSIM \x80".as_slice(),
            b"CSIM \x80\xc0",
            b"CSIM \x82\xa1a\xc0\xa1a\xc0",
        ] {
            assert!(super::legacy_root(raw).is_err());
        }
    }
    #[test]
    fn legacy_format_is_typed_and_never_accepted_by_header_relabeling() {
        let error = crate::save::decode(b"CSIM3\xc0".to_vec()).err().unwrap();
        assert_eq!(
            error.downcast_ref::<crate::save::LegacyFormat>().unwrap().0,
            51
        );
        assert!(error.to_string().contains("save version 51"));
        assert!(error.to_string().contains("original was not changed"));
        let error = crate::save::decode(b"WRONG\xc0".to_vec()).err().unwrap();
        assert!(error.downcast_ref::<crate::save::LegacyFormat>().is_none());
        assert!(error.to_string().contains("expected CSIM magic"));
    }
    #[test]
    fn conversion_filenames_preserve_existing_output_and_sidecars() {
        let directory = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-fixtures")
            .join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&directory).unwrap();
        let directory = directory.canonicalize().unwrap();
        let source = directory.join("old.save");
        std::fs::write(&source, b"source").unwrap();
        std::fs::write(directory.join("old-noryx-compatible-1.save"), b"existing").unwrap();
        std::fs::write(
            directory.join("old-noryx-compatible-2.meta.json"),
            b"existing",
        )
        .unwrap();
        let output = super::output_path(&source).unwrap();
        assert_eq!(output.file_name().unwrap(), "old-noryx-compatible-3.save");
        assert_eq!(std::fs::read(&source).unwrap(), b"source");
        std::fs::remove_dir_all(directory).unwrap();
    }
}
