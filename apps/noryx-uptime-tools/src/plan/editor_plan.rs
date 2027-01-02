//! One immutable reviewed plan combines general fields and validated mod changes.
use super::*;

pub fn prepare_editor(
    source: &Path,
    sdk: &Path,
    installed: &[Pack],
    additions: &[String],
    removals: &[String],
    cash: Option<i64>,
    progress: crate::progress::Reporter<'_>,
) -> Result<Plan> {
    let has_mods = !additions.is_empty() || !removals.is_empty();
    let mut plan = if has_mods {
        prepare_changes_with_progress(source, sdk, installed, additions, removals, progress)?
    } else {
        crate::progress::phase(progress, "read", "Read snapshot and metadata");
        let saved = save::read(source)?;
        prepare_cash(source, cash.unwrap_or(save::cash(&saved)?))?
    };
    if has_mods && let Some(amount) = cash {
        apply_cash(&mut plan, amount)?;
    }
    plan.editor_mode = true;
    plan.report["scope"] = "savegame_editor".into();
    plan.report["output_sha256"] = save::hash(&plan.output_bytes).into();
    if let Some(amount) = plan.edited_cash {
        plan.report["cash_minor_units"] = amount.into();
        plan.report["previous_cash_minor_units"] =
            save::cash(&save::decode(plan.source_bytes.clone())?)?.into();
        plan.report["unrelated_save_bytes_identical"] = true.into();
    }
    crate::progress::phase(
        progress,
        "prepare",
        "Verified the combined snapshot changes",
    );
    Ok(plan)
}
fn apply_cash(plan: &mut Plan, amount: i64) -> Result<()> {
    crate::editor::validate_amount(amount)?;
    let mod_result = save::decode(plan.output_bytes.clone())?;
    let edited = save::edit_cash(&mod_result, amount)?;
    let checked = save::decode(edited.clone())?;
    ensure!(
        save::field(&checked.mods, "active")? == save::field(&mod_result.mods, "active")?,
        "Cash edit changed the reviewed mod registrations"
    );
    plan.output_bytes = edited;
    plan.edited_cash = Some(amount);
    Ok(())
}
impl Plan {
    pub fn apply_beta(&mut self, edits: &[save::editing::Edit]) -> Result<()> {
        self.output_bytes = save::editing::apply(&save::decode(self.output_bytes.clone())?, edits)?;
        self.beta_edits = edits.to_vec();
        self.report["edited_snapshot_fields"] =
            serde_json::json!(edits.iter().map(|edit| &edit.id).collect::<Vec<_>>());
        self.report["output_sha256"] = save::hash(&self.output_bytes).into();
        Ok(())
    }
    pub fn verify_scripts(
        &mut self,
        approved: &BTreeSet<String>,
        cache: &Path,
        progress: crate::progress::Reporter<'_>,
    ) -> Result<()> {
        ensure!(
            self.editor_mode && !approved.is_empty(),
            "Approve Lua during review first."
        );
        let game = self.sdk.ancestors().nth(3).context("Missing game folder")?;
        ensure!(
            crate::platform::validator(game) == self.sdk,
            "Choose the installed Uptime SDK."
        );
        let candidate = save::decode(self.output_bytes.clone())?;
        let mut selection = crate::scenario::Selection::default();
        for lock in &candidate.active {
            let pack = self
                .installed
                .iter()
                .find(|p| p.manifest.id == lock.id)
                .context("Missing reviewed package")?;
            ensure!(
                lock.kinds == pack.manifest.kind,
                "Package type mismatch for {}",
                lock.id
            );
            selection.select(pack);
            selection.packs.push(pack.clone());
        }
        let scripts: BTreeSet<_> = selection
            .packs
            .iter()
            .filter(|p| p.manifest.uses_lua())
            .map(|p| format!("{} v{}", p.manifest.id, p.manifest.version))
            .collect();
        ensure!(
            &scripts == approved,
            "The script list changed. Review the mods again."
        );
        selection.lua_allowed = true;
        selection.verify_script_addition(game, cache, &candidate, progress)?;
        self.verified_script_copy = Some(candidate.source_hash);
        self.report["native_validation"] = "private_lua_load_and_reload".into();
        self.report["approved_scripts"] = json!(approved);
        self.report["script_initialization"] = "on_first_game_load".into();
        Ok(())
    }

    pub fn matches_source(&self, expected: &[u8]) -> bool {
        self.source_bytes == expected
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cash_and_mod_edits_compose_without_losing_either_change() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-fixtures")
            .join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let source = root.join("source.save");
        let original = crate::editor::tests::fixture(b"CSIMD");
        fs::write(&source, &original).unwrap();
        let mut plan = prepare_cash(&source, 12345600000).unwrap();
        let pack = ActivePack {
            id: "synthetic.hardware".into(),
            version: "1.0.0".into(),
            affects_gameplay: true,
            hash: format!("sha256:{}", "0".repeat(64)),
            workshop_id: 0,
            client_required: true,
            kinds: vec!["content".into()],
        };
        plan.output_bytes = save::change(
            &save::decode(original.clone()).unwrap(),
            std::slice::from_ref(&pack),
            &[],
        )
        .unwrap();
        apply_cash(&mut plan, 250000025000000).unwrap();
        let combined = save::decode(plan.output_bytes).unwrap();
        assert_eq!(save::cash(&combined).unwrap(), 250000025000000);
        assert_eq!(combined.active.len(), 1);
        assert_eq!(combined.active[0].id, pack.id);
        assert_eq!(fs::read(&source).unwrap(), original);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn general_only_plan_needs_no_sdk_and_revalidates_before_writing() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-fixtures")
            .join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let source = root.join("source.save");
        let original = crate::editor::tests::fixture(b"CSIMC");
        fs::write(&source, &original).unwrap();
        let plan = prepare_editor(
            &source,
            Path::new(""),
            &[],
            &[],
            &[],
            Some(12500025000000),
            &|_| {},
        )
        .unwrap();
        assert!(plan.matches_source(&original));
        let output = automatic_edited_output(&source, "Combined changes").unwrap();
        commit_with_title(&plan, &output.path, Some("Combined changes")).unwrap();
        assert_eq!(
            save::cash(&save::read(&output.path).unwrap()).unwrap(),
            12500025000000
        );
        assert_eq!(fs::read(&source).unwrap(), original);
        fs::remove_dir_all(root).unwrap();
    }
}
