//! Explicit developer probe. Boots and edits only newly generated isolated worlds.
use super::*;
use crate::{native::Session, save};
use rmpv::Value;
use std::{fs, path::Path};
pub fn run(game: &Path, work: &Path) -> Result<()> {
    ensure!(
        work.is_absolute() && work.is_dir() && fs::read_dir(work)?.next().is_none(),
        "Probe requires an empty absolute project review directory"
    );
    let mut session = Session::start(game, work)?;
    session.boot(serde_json::json!({"site":"garage","starting_cash_dollars":100000.,"difficulty":"normal","lock_churn":false,"tuning":{}}),42)?;
    let original = work.join("original.save");
    session.save(&original)?;
    let saved = save::read(&original)?;
    let amount = parse_amount("125000.25")?;
    let edited = work.join("edited.save");
    fs::write(&edited, save::edit_cash(&saved, amount)?)?;
    let reloaded = work.join("native-reloaded.save");
    session.reload_and_save(&edited, &reloaded)?;
    let loaded = save::read(&reloaded)?;
    ensure!(
        save::cash(&loaded)? == amount,
        "Native reload changed edited balance"
    );
    ensure!(
        saved.summary["scenario_id"] == loaded.summary["scenario_id"],
        "Scenario changed"
    );
    ensure!(
        fs::read(&original)? == saved.raw,
        "Probe changed the original"
    );
    let root = rmpv::decode::read_value(&mut std::io::Cursor::new(&saved.raw[5..]))?;
    let fields: Vec<_> = root
        .as_map()
        .context("Expected map")?
        .iter()
        .filter_map(|(key, _)| key.as_str())
        .collect();
    let report = serde_json::json!({"synthetic_only":true,"game_version":session.hello.get("engine_version"),"format":save::format_label(&saved.raw),"original_cash":display_amount(save::cash(&saved)?),"edited_cash":display_amount(save::cash(&loaded)?),"native_reload":"passed","fields":fields,"career_conversion":"not implemented or claimed"});
    fs::write(
        work.join("report.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    Ok(())
}

pub fn legacy_load(game: &Path, source: &Path, work: &Path) -> Result<()> {
    crate::compatibility::prepare_copy(game, source, work, &|_| {})
}

/// Tests publication only beside a newly owned source; never beside player data.
pub fn legacy_publish(game: &Path, source: &Path, work: &Path) -> Result<()> {
    ensure!(
        work.is_absolute() && work.is_dir() && fs::read_dir(work)?.next().is_none(),
        "Probe requires an empty owned output directory"
    );
    let original = save::bounded_read(source, save::MAX_SAVE)?;
    let metadata = crate::plan::metadata_bytes(source)?;
    let owned = work.join("legacy.save");
    crate::plan::write_new(&owned, &original)?;
    if let Some(bytes) = &metadata {
        crate::plan::write_new(&owned.with_extension("meta.json"), bytes)?;
    }
    let conversion = work.join("conversion");
    fs::create_dir(&conversion)?;
    let output = crate::compatibility::create_copy(
        game,
        &owned,
        &conversion,
        "Isolated compatibility check",
        &|_| {},
    )?;
    let converted = save::read(&output)?;
    ensure!(
        output != owned && fs::read(&owned)? == original,
        "Owned source changed"
    );
    ensure!(
        save::bounded_read(source, save::MAX_SAVE)? == original
            && crate::plan::metadata_bytes(source)? == metadata,
        "Player source changed"
    );
    let backup = std::path::PathBuf::from(format!("{}.source-backup", output.display()));
    ensure!(
        save::bounded_read(&backup, save::MAX_SAVE)? == original,
        "Backup mismatch"
    );
    let sidecar: serde_json::Value =
        serde_json::from_slice(&fs::read(output.with_extension("meta.json"))?)?;
    ensure!(
        sidecar["note"] == "Isolated compatibility check — Compatible",
        "Incorrect title"
    );
    ensure!(
        sidecar["save_version"].as_u64() == Some(converted.raw[4] as u64),
        "Converted metadata format version mismatch"
    );
    ensure!(
        sidecar["saved_at"].as_i64().is_some_and(|value| value > 0),
        "Converted timestamp missing"
    );
    if let Some(bytes) = &metadata {
        let old: serde_json::Value = serde_json::from_slice(bytes)?;
        for (key, value) in old.as_object().context("Invalid metadata")? {
            if !["slot", "note", "saved_at", "save_version"].contains(&key.as_str()) {
                ensure!(sidecar[key] == *value, "Metadata changed: {key}");
            }
        }
    }
    fs::write(
        work.join("publication.json"),
        serde_json::to_vec_pretty(
            &serde_json::json!({"publication":"passed","source_unchanged":true,"metadata_preserved":true,"backup_verified":true,"format":save::format_label(&converted.raw),"source_sha256":save::hash(&original),"converted_sha256":save::hash(&converted.raw)}),
        )?,
    )?;
    Ok(())
}

/// Read-only bounded structural survey for owned synthetic save fixtures.
pub fn structure(source: &Path) -> Result<()> {
    let saved = save::read(source)?;
    let root =
        rmpv::decode::read_value_with_max_depth(&mut std::io::Cursor::new(&saved.raw[5..]), 128)?;
    let fields = root.as_map().context("Expected named save map")?;
    let mut report = serde_json::Map::new();
    for (key, value) in fields.iter().take(1024) {
        let key = key.as_str().context("Non-string root key")?;
        let mut item = serde_json::json!({"kind":kind(value)});
        if let Some(rows) = value.as_array() {
            item["count"] = rows.len().into();
            item["sample_fields"] = shape(rows.first()).into();
        }
        if let Some(rows) = value.as_map() {
            item["count"] = rows.len().into();
            item["fields"] = shape(Some(value)).into();
        }
        if [
            "unlocked_services",
            "service_settings",
            "service_control_plane_replica_overrides",
            "difficulty",
            "min_difficulty",
        ]
        .contains(&key)
        {
            let text = format!("{value}");
            item["value"] = text.chars().take(8192).collect::<String>().into();
        }
        if key == "config" {
            for sub in ["service_investment", "service_plane"] {
                if let Ok(value) = save::field(value, sub) {
                    item[sub] = format!("{value}")
                        .chars()
                        .take(16384)
                        .collect::<String>()
                        .into();
                }
            }
        }
        if [
            "components",
            "switches",
            "racks",
            "gateways",
            "customers",
            "units",
            "service_control_planes",
        ]
        .contains(&key)
            && let Some((_, first)) = value.as_map().and_then(|rows| rows.first())
        {
            item["first_value_fields"] = shape(Some(first)).into();
            if key == "components" {
                item["component_example"] = format!("{first}")
                    .chars()
                    .take(4000)
                    .collect::<String>()
                    .into();
            }

            if let Some(first) = first.as_array().and_then(|rows| rows.first()) {
                item["first_item_fields"] = shape(Some(first)).into();
            }
        }
        if key == "pool"
            && let Ok(hosts) = save::field(value, "hosts")
        {
            item["host_fields"] = shape(hosts.as_array().and_then(|rows| rows.first())).into();
        }
        report.insert(key.into(), item);
    }
    let analysis = save::analysis::Analysis::read(&saved);
    let modules: Vec<_> = analysis
        .records
        .iter()
        .filter(|record| record.id.starts_with("modules:"))
        .take(128)
        .map(
            |record| serde_json::json!({"id":record.id,"title":record.title,"owners":record.links}),
        )
        .collect();
    report.insert("_tools_modules".into(),serde_json::json!({"decoded":analysis.counts.get("Module").copied().unwrap_or(0),"samples":modules}));
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
fn kind(value: &rmpv::Value) -> &'static str {
    match value {
        rmpv::Value::Nil => "null",
        rmpv::Value::Boolean(_) => "bool",
        rmpv::Value::Integer(_) => "integer",
        rmpv::Value::F32(_) | rmpv::Value::F64(_) => "float",
        rmpv::Value::String(_) => "string",
        rmpv::Value::Binary(_) => "binary",
        rmpv::Value::Array(_) => "array",
        rmpv::Value::Map(_) => "map",
        rmpv::Value::Ext(_, _) => "extension",
    }
}
fn shape(value: Option<&rmpv::Value>) -> Vec<String> {
    value
        .and_then(rmpv::Value::as_map)
        .map(|rows| {
            rows.iter()
                .take(128)
                .map(|(key, value)| {
                    format!(
                        "{}: {}",
                        key.as_str().unwrap_or("non-string-key"),
                        kind(value)
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Native round trip of generated BETA editor fixtures; never loads a player world.
pub fn beta(game: &Path, work: &Path) -> Result<()> {
    ensure!(
        work.is_absolute() && work.is_dir() && fs::read_dir(work)?.next().is_none(),
        "Use an empty owned synthetic probe directory"
    );
    let mut discovery = Session::start(game, work)?;
    let catalog = discovery.boot(serde_json::Value::Null, 142)?;
    fs::write(
        work.join("catalog.json"),
        serde_json::to_vec_pretty(&catalog)?,
    )?;
    drop(discovery);
    let pack = "com.noryx.tools.beta-probe";
    let mods = work.join("fixture-mods");
    let package = mods.join(pack);
    fs::create_dir_all(package.join("scenarios"))?;
    fs::write(
        package.join("manifest.json"),
        serde_json::to_vec_pretty(
            &serde_json::json!({"manifest_version":1,"id":pack,"version":"0.0.1","api_version":"v1alpha1","api_minor":0,"game_version":">=0.1.0, <1.0.0","kind":["content"],"content":["scenarios"],"affects_gameplay":true}),
        )?,
    )?;
    let sku = |key: &str| -> Result<String> {
        Ok(serde_json::to_string(
            catalog[key]
                .as_array()
                .and_then(|values| values.first())
                .and_then(|value| value["name"].as_str())
                .context("Native fixture SKU missing")?,
        )?)
    };
    let scenario = format!("{pack}:probe");
    let definition = format!(
        r#"ScenarioFile(id: "{scenario}", title: "Synthetic editor probe", description: "Private test fixture", released: true,
        starting_site: Some("small_campus"), include_standard_sites: true, starting_cash_dollars: 1000000000.0,
        include_standard_campaign_config: true, include_standard_triggers: false, include_milestone1_customers: true,
        pre_built: [Edd(sku: "Residential ONT", uplinks: ["Consumer Fibre"]), Gateway(sku: {gateway}, patch_to_edd: true), Switch(sku: {switch}, count: 1), Host(sku: {host}, count: 2)],
        rules: (wins: [CustomerCountAtLeast(9999)], loses: [Bankruptcy], triggers: []))"#,
        host = sku("hosts")?,
        switch = sku("switches")?,
        gateway = sku("gateway_skus")?
    );
    fs::write(package.join("scenarios/probe.ron"), definition)?;
    let job = work.join("native");
    fs::create_dir(&job)?;
    let mut session = Session::profile(game, &job, &mods, &scenario, pack)?;
    session.boot(serde_json::Value::Null, 142)?;
    let source = work.join("generated.save");
    session.save(&source)?;
    let original = save::read(&source)?;
    let analysis = save::analysis::Analysis::read(&original);
    let mut edits = Vec::new();
    for field in &analysis.fields {
        use save::analysis::FieldKind;
        let value = match &field.kind {
            FieldKind::Bool => Value::Boolean(!field.original.as_bool().context("Expected bool")?),
            FieldKind::Unlock(_) => true.into(),
            FieldKind::Integer(min, max) => (*min + (*max - *min).min(1)).into(),
            FieldKind::Decimal(min, max) => (*min + (*max - *min).min(1.)).into(),
            FieldKind::Choice(choices) => choices
                .iter()
                .find(|value| field.original.as_str() != Some(value))
                .context("No alternative enum")?
                .clone()
                .into(),
            FieldKind::Text => format!("NORYX test {}", edits.len() + 1).into(),
        };
        let value = field.parse(&field.input(&value))?;
        edits.push(save::editing::Edit {
            id: field.id.clone(),
            value,
        });
    }
    let edited = work.join("edited.save");
    fs::write(&edited, save::editing::apply(&original, &edits)?)?;
    drop(session);
    let reload_job = work.join("reload-native");
    fs::create_dir(&reload_job)?;
    fs::copy(&edited, reload_job.join("bootstrap.save"))?;
    let mut session = Session::profile(game, &reload_job, &mods, &scenario, pack)?;
    session.boot(serde_json::Value::Null, 142)?;
    let reloaded = work.join("native-reloaded.save");
    session.save(&reloaded)?;
    let loaded = save::read(&reloaded)?;
    let after = save::analysis::Analysis::read(&loaded);
    for edit in &edits {
        let value = &after
            .fields
            .iter()
            .find(|field| field.id == edit.id)
            .with_context(|| format!("Native reload lost {}", edit.id))?
            .original;
        ensure!(
            value == &edit.value,
            "Native reload changed {}: {:?} instead of {:?}",
            edit.id,
            value,
            edit.value
        );
    }
    ensure!(
        fs::read(&source)? == original.raw,
        "Synthetic source was changed"
    );
    fs::write(
        work.join("report.json"),
        serde_json::to_vec_pretty(
            &serde_json::json!({"synthetic_only":true,"native_reload":"passed","edited_fields":edits.iter().map(|edit|&edit.id).collect::<Vec<_>>(),"inventory":analysis.counts,"original_unchanged":true}),
        )?,
    )?;
    Ok(())
}
