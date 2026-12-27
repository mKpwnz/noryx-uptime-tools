use super::*;
fn map(keys: &[&str]) -> Value {
    Value::Map(
        keys.iter()
            .map(|k| (Value::from(*k), Value::Map(vec![])))
            .collect(),
    )
}
fn fixture() -> Value {
    let raw = crate::editor::tests::fixture(b"CSIMF");
    let Value::Map(mut rows) = rmpv::decode::read_value(&mut Cursor::new(&raw[5..])).unwrap()
    else {
        panic!()
    };
    rows.retain(|(k, _)| {
        !matches!(
            k.as_str(),
            Some("config" | "base_config" | "pool" | "customers" | "mods")
        )
    });
    let config = map(&["tuning", "sites", "service_plane", "service_investment"]);
    let mut services = map(&["db", "vms", "cdn", "lb", "k8s", "functions"]);
    for (service, key) in [
        ("db", "auto_failover_enabled"),
        ("vms", "anti_affinity_enabled"),
        ("cdn", "compression_enabled"),
    ] {
        set(
            &mut services,
            service,
            Value::Map(vec![(key.into(), true.into())]),
        )
        .unwrap();
    }
    for (key, value) in [
        ("config", config.clone()),
        ("base_config", config),
        ("thread_id", "abc".into()),
        ("now", 0.into()),
        ("current_site", "garage".into()),
        ("customers", map(&[])),
        ("components", map(&[])),
        ("switches", map(&[])),
        ("groups", map(&[])),
        ("units", map(&[])),
        ("service_settings", services),
        ("racks", Value::Array(vec![])),
        ("unlocked_services", Value::Array(vec![])),
        ("service_control_planes", map(&[])),
        ("service_control_plane_replica_overrides", map(&[])),
        (
            "pool",
            Value::Map(vec![
                ("hosts".into(), Value::Array(vec![])),
                ("total_mem_mb".into(), 0.into()),
            ]),
        ),
        (
            "mods",
            Value::Map(vec![
                ("active".into(), Value::Array(vec![])),
                ("gameplay_modded_ever".into(), false.into()),
                ("dev_reloaded".into(), false.into()),
                ("recovered_without".into(), Value::Array(vec![])),
            ]),
        ),
        (
            "future_section",
            Value::Array(vec!["example:part".into(), Value::Binary(vec![1, 255])]),
        ),
    ] {
        rows.push((key.into(), value));
    }
    Value::Map(rows)
}
fn encode(v: u8, data: &Value) -> Vec<u8> {
    let mut bytes = b"CSIM".to_vec();
    bytes.push(v);
    rmpv::encode::write_value(&mut bytes, data).unwrap();
    bytes
}
#[test]
fn modern_edits_keep_header_unknown_bytes_and_mod_references() -> Result<()> {
    for v in 69..=schema::LAST {
        let saved = decode(encode(v, &fixture()))?;
        let edited = decode(edit_cash(&saved, 999)?)?;
        let pack = ActivePack {
            id: "test".into(),
            version: "1.0.0".into(),
            affects_gameplay: true,
            hash: format!("sha256:{}", "a".repeat(64)),
            workshop_id: 0,
            client_required: false,
            kinds: vec!["content".into()],
        };
        let added = decode(add(&edited, &[pack])?)?;
        let removed = decode(change(&added, &[], &["test".to_owned()])?)?;
        assert_eq!(removed.raw[4], v);
        assert_eq!(cash(&removed)?, 999);
        assert_eq!(
            removed.section("future_section")?,
            saved.section("future_section")?
        );
        assert_eq!(content_references(&removed, "example")?, ["future_section"]);
        assert!(identify_new_run(&saved, "new").is_err());
    }
    Ok(())
}
#[cfg(unix)]
#[test]
fn linked_save_folder_is_rejected_before_inspection() -> Result<()> {
    let dir = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
    let root = dir.path();
    let saves = root.join("saves");
    std::fs::create_dir(&saves)?;
    let bytes = encode(schema::LAST + 1, &fixture());
    std::fs::write(saves.join("future.save"), &bytes)?;
    let link = root.join("linked");
    std::os::unix::fs::symlink(&saves, &link)?;
    let error = read_editor(&link.join("future.save"), None)
        .err()
        .context("unexpected access through a linked folder")?;
    assert_eq!(error.to_string(), "Symbolic links are unsupported");
    assert_eq!(std::fs::read(saves.join("future.save"))?, bytes);
    Ok(())
}

#[test]
fn future_inspection_keeps_values_when_writing_is_blocked() -> Result<()> {
    let mut world = fixture();
    for version in [schema::LAST + 1, 120] {
        let dir = tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)?;
        let path = dir.path().join("future.save");
        let bytes = encode(version, &world);
        std::fs::write(&path, &bytes)?;
        let error = read_editor(&path, None)
            .err()
            .context("unexpected edit access")?;
        let report = error
            .downcast_ref::<inspection::Report>()
            .context("missing read-only report")?;
        assert_eq!(report.version, version);
        assert!(
            report
                .rows
                .iter()
                .any(|(key, value, _)| key == "cash" && !value.is_empty())
        );
        assert!(
            report
                .rows
                .iter()
                .any(|(key, _, state)| key == "future_section" && state.starts_with("Additional"))
        );
        assert_eq!(std::fs::read(path)?, bytes);
    }
    set(&mut world, "cash", "not numeric".into())?;
    let report = inspection::Report::read(&encode(120, &world))?;
    assert!(report.rows.iter().any(|(key, val, state)| key == "cash"
        && val == "not numeric"
        && state.contains("integer")));
    Ok(())
}
#[test]
fn isolated_service_issues_do_not_block_other_fields() -> Result<()> {
    for case in [None, Some(Value::from("unknown"))] {
        let mut world = fixture();
        let mut settings = field(&world, "service_settings")?.clone();
        let mut cdn = vec![
            ("future_option".into(), Value::Binary(vec![1, 2, 3])),
            ("default_cache_ttl_secs".into(), (-1).into()),
        ];
        if let Some(value) = case.clone() {
            cdn.push(("compression_enabled".into(), value));
        }
        set(&mut settings, "cdn", Value::Map(cdn))?;
        set(&mut world, "service_settings", settings.clone())?;
        let saved = decode(encode(72, &world))?;
        let info = analysis::Analysis::read(&saved);
        let id = "service:cdn:compression_enabled";
        assert!(info.unavailable[id].contains(if case.is_none() { "Missing" } else { "type" }));
        assert!(info.unavailable["service:cdn:default_cache_ttl_secs"].contains("604800"));
        assert!(info.unavailable["service:cdn:future_option"].contains("Unmapped"));
        assert!(!info.fields.iter().any(|f| f.id.starts_with("service:cdn:")));
        assert!(
            editing::apply(
                &saved,
                &[editing::Edit {
                    id: id.into(),
                    value: true.into()
                }]
            )
            .is_err()
        );
        let updated = decode(editing::apply(
            &saved,
            &[editing::Edit {
                id: "service:db:auto_failover_enabled".into(),
                value: false.into(),
            }],
        )?)?;
        let changed = updated.section("service_settings")?;
        assert_eq!(field(&changed, "cdn")?, field(&settings, "cdn")?);
        assert_eq!(
            field(field(&changed, "db")?, "auto_failover_enabled")?.as_bool(),
            Some(false)
        );
        assert_eq!(
            updated.section("future_section")?,
            saved.section("future_section")?
        );
    }
    Ok(())
}
#[test]
fn unknown_replica_type_preserves_original_and_disables_that_target() -> Result<()> {
    let mut world = fixture();
    let mut config = field(&world, "config")?.clone();
    set(
        &mut config,
        "service_investment",
        Value::Map(vec![(
            "vm".into(),
            Value::Map(vec![("enabled_by_default".into(), true.into())]),
        )]),
    )?;
    set(
        &mut config,
        "service_plane",
        Value::Map(vec![(
            "vm".into(),
            Value::Map(vec![("control_plane_replicas".into(), 1.into())]),
        )]),
    )?;
    set(&mut world, "config", config)?;
    let data = Value::Map(vec![("Vm".into(), "auto".into())]);
    set(
        &mut world,
        "service_control_plane_replica_overrides",
        data.clone(),
    )?;
    let saved = decode(encode(73, &world))?;
    let info = analysis::Analysis::read(&saved);
    assert!(info.unavailable["replicas:Vm"].contains("No default"));
    assert!(!info.fields.iter().any(|f| f.id == "replicas:Vm"));
    let edited = decode(edit_cash(&saved, 99)?)?;
    assert_eq!(
        edited.section("service_control_plane_replica_overrides")?,
        data
    );
    assert!(decode(encode(69, &world)).is_err());
    Ok(())
}
#[test]
fn header_alone_does_not_authorize_writes() {
    for v in [0, schema::LAST + 1, 255] {
        assert!(decode(encode(v, &fixture())).is_err());
    }
    assert!(decode(crate::editor::tests::fixture(b"CSIMF")).is_err());
    let mut bytes = encode(70, &fixture());
    bytes.pop();
    assert!(decode(bytes).is_err());
    for (key, value) in [
        ("pool", map(&[])),
        ("mods", map(&[])),
        ("cash", Value::F64(0.)),
        (
            "components",
            Value::Map(vec![(3.into(), Value::Map(vec![("id".into(), 4.into())]))]),
        ),
        ("units", Value::Map(vec![(1.into(), map(&["id", "id"]))])),
        ("groups", Value::Array(vec![])),
        (
            "service_settings",
            map(&["db", "vms", "cdn", "lb", "k8s", "functions"]),
        ),
        (
            "config",
            map(&[
                "tuning",
                "sites",
                "service_plane",
                "service_investment",
                "sites",
            ]),
        ),
    ] {
        let mut data = fixture();
        set(&mut data, key, value).unwrap();
        let err = decode(encode(71, &data)).err().unwrap();
        assert!(format!("{err:#}").contains(key));
    }
}
