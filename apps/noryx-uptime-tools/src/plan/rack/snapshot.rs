//! Bind the explicit conversion action to the snapshot and exact installed runner.
use super::*;

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct SnapshotCheck {
    pub version: u8,
    pub runner: u8,
    pub engine: String,
    pub hash: String,
    changes: Changes,
}

impl SnapshotCheck {
    pub fn scripts(&self) -> &[String] {
        &self.changes.scripts
    }

    pub fn inspect(
        game: &Path,
        path: &Path,
        packs: &[Pack],
        cache: &Path,
        progress: crate::progress::Reporter<'_>,
    ) -> Result<Self> {
        let bytes = save::bounded_read(path, save::MAX_SAVE)?;
        let version =
            save::format_version(&bytes).context("Not a CSIM snapshot. Choose another file.")?;
        std::fs::create_dir_all(cache)?;
        save::regular_path(cache)?;
        let temp = tempfile::tempdir_in(cache)?;
        let (runner, engine) = {
            let mut session = Session::start(game, temp.path())?;
            session.boot(serde_json::Value::Null, 42)?;
            let engine = session.hello["engine_version"]
                .as_str()
                .context("Unknown Uptime engine version")?
                .to_owned();
            let runner = session.hello["save_version"]
                .as_u64()
                .and_then(|v| u8::try_from(v).ok())
                .filter(|v| *v > 0 && *v < u8::MAX)
                .context("Uptime did not report a valid save version.")?;
            (runner, engine)
        };
        ensure!(
            version <= runner,
            "This snapshot uses CSIM {version}. Your installed Uptime writes CSIM {runner}. Update Uptime or choose an older snapshot. Downgrades are unsafe."
        );
        let hash = save::hash(&bytes);
        let mut changes = Changes::default();
        if save::legacy_header(&bytes) {
            ensure!(version < runner, "Choose a current Uptime installation.");
            crate::compatibility::check_legacy(&bytes)?;
        } else {
            let source = save::read_editor(path, Some(game))?;
            ensure!(
                source.source_hash == hash,
                "Snapshot changed. Select it again."
            );
            if version < runner {
                let (_, updates, resolved) = requirements::resolve(
                    &source,
                    packs,
                    &crate::platform::validator(game),
                    &[],
                    progress,
                )?;
                ensure!(
                    updates.is_empty(),
                    "Conversion requires the original packages."
                );
                changes = resolved;
            }
        }
        Ok(Self {
            version,
            runner,
            engine,
            hash,
            changes,
        })
    }

    fn prepare_current_schema(
        &self,
        game: &Path,
        path: &Path,
        packs: &[Pack],
        temp: &tempfile::TempDir,
        consent: bool,
        progress: crate::progress::Reporter<'_>,
    ) -> Result<()> {
        let work = temp.path();
        let source = save::read(path)?;
        ensure!(
            source.source_hash == self.hash,
            "Snapshot changed during conversion."
        );
        let (mut selection, updates, changes) = requirements::resolve(
            &source,
            packs,
            &crate::platform::validator(game),
            &[],
            progress,
        )?;
        ensure!(
            updates.is_empty() && changes == self.changes,
            "Packages changed. Select this snapshot again."
        );
        selection.lua_allowed = consent && !changes.scripts.is_empty();
        progress("Upgrading a private copy with the original packages");
        let (_profile, mut session, _) = selection.rack_session(game, work, &source, progress)?;
        let output = work.join("converted.save");
        session.save(&output)?;
        let converted = save::read(&output)?;
        ensure!(
            converted.raw[4] == self.runner,
            "Runner changed during conversion."
        );
        for key in [
            "cash",
            "scenario_id",
            "current_site",
            "now",
            "racks",
            "customers",
        ] {
            ensure!(
                source.section(key)? == converted.section(key)?,
                "Conversion changed {key}. No copy created."
            );
        }
        ensure!(
            save::field(&source.section("pool")?, "hosts")?
                == save::field(&converted.section("pool")?, "hosts")?,
            "Conversion changed hosts."
        );
        let converted = converted.preserve_registry(&source)?;
        if save::bounded_read(&output, save::MAX_SAVE)? != converted.raw {
            std::fs::write(&output, &converted.raw)?;
        }
        progress("Reopening the compatible copy");
        let (_probe, mut reload, _) = selection.rack_session(game, work, &converted, progress)?;
        let checked = work.join("reload.save");
        reload.save(&checked)?;
        let check = save::read(&checked)?.checked_rack_registry(&converted)?;
        ensure!(
            check.summary == converted.summary,
            "The converted world failed its reload check."
        );
        for key in [
            "cash",
            "scenario_id",
            "current_site",
            "now",
            "racks",
            "customers",
            "pool",
        ] {
            ensure!(
                check.section(key)? == converted.section(key)?,
                "Reload changed {key}. No copy created."
            );
        }
        let report = json!({"conversion":"passed","source_sha256":self.hash,"converted_sha256":converted.source_hash,"source_save_version":self.version,"output_save_version":self.runner});
        std::fs::write(
            work.join("report.json"),
            serde_json::to_vec_pretty(&report)?,
        )?;
        Ok(())
    }

    pub fn convert(
        &self,
        game: &Path,
        path: &Path,
        packs: &[Pack],
        cache: &Path,
        consent: bool,
        progress: crate::progress::Reporter<'_>,
    ) -> Result<PathBuf> {
        ensure!(
            self.version < self.runner && (self.scripts().is_empty() || consent),
            "Review the version and listed scripts before conversion."
        );
        ensure!(
            *self == Self::inspect(game, path, packs, cache, progress)?,
            "Snapshot, runner or packages changed. Select the snapshot again."
        );
        let original = save::bounded_read(path, save::MAX_SAVE)?;
        ensure!(
            save::hash(&original) == self.hash,
            "Snapshot changed. Select it again."
        );
        let metadata = crate::plan::metadata_bytes(path)?;
        let temp = tempfile::tempdir_in(cache)?;
        let work = temp.path();
        if save::legacy_header(&original) {
            crate::compatibility::prepare_copy(game, path, work, progress)?;
            let report: Json =
                serde_json::from_slice(&save::bounded_read(&work.join("report.json"), 65536)?)?;
            ensure!(
                report["source_sha256"] == self.hash,
                "Source changed during conversion."
            );
        } else {
            self.prepare_current_schema(game, path, packs, &temp, consent, progress)?;
        }
        ensure!(
            save::read(&work.join("converted.save"))?.raw[4] == self.runner,
            "Unexpected conversion format."
        );
        crate::compatibility::publish_copy(
            path,
            work,
            crate::editor::title("Rack Studio")?,
            original,
            metadata,
            progress,
        )
    }
}

#[test]
#[ignore = "Synthetic installed runner fixture for compatible-copy verification"]
fn verify_conversion_pipeline() -> Result<()> {
    let game = PathBuf::from(std::env::var("NORYX_TEST_GAME")?);
    let temp = tempfile::tempdir_in(std::env::var("NORYX_TEST_ROOT")?)?;
    let path = temp.path().join("input.save");
    let mut session = Session::start(&game, temp.path())?;
    session.boot(json!(null), 42)?;
    session.save(&path)?;
    drop(session);
    let before = save::read(&path)?;
    let checked = SnapshotCheck::inspect(&game, &path, &[], temp.path(), &|_| {})?;
    let out = tempfile::tempdir_in(temp.path())?;
    // Exercise both private loads and the publication guards without forging a legacy header.
    checked.prepare_current_schema(&game, &path, &[], &out, false, &|_| {})?;
    let copy = crate::compatibility::publish_copy(
        &path,
        out.path(),
        "Test".into(),
        before.raw.clone(),
        None,
        &|_| {},
    )?;
    ensure!(
        copy != path
            && fs::read(&path)? == before.raw
            && fs::read(sibling(&copy, ".source-backup"))? == before.raw,
        "Backup mismatch"
    );
    ensure!(
        save::read(&copy)?.summary == before.summary,
        "Converted world changed"
    );
    Ok(())
}
