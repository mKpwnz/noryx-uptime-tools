//! Explicit developer capture: synthetic data, no discovery, SDK, update checks or input takeover.
use super::*;
use std::path::Path;

const PACKS: &[(&str, &str, u64)] = &[
    ("com.noryx.ai", "0.1.8", 3846407594),
    ("com.noryx.gaming", "0.1.3", 3848077107),
    ("com.noryx.hardware.network", "0.1.8", 3845897167),
    ("com.noryx.hardware.servers", "0.1.6", 3845896762),
];

pub(super) struct Fixture {
    assets: PathBuf,
    options: crate::sandbox::Options,
    save: save::Save,
}

impl Fixture {
    pub(super) fn load(assets: &Path) -> Result<Self> {
        save::regular_path(assets)?;
        let options: crate::sandbox::Options =
            serde_json::from_slice(&save::bounded_read(&assets.join("options.json"), 65536)?)?;
        anyhow::ensure!(
            options.sites.len() == 4 && options.edds.len() == 5,
            "Expected current demo profiles"
        );
        for (_, _, workshop) in PACKS {
            let bytes =
                save::bounded_read(&assets.join(format!("{workshop}.image")), 2 * 1024 * 1024)?;
            anyhow::ensure!(
                bytes.starts_with(&[0xff, 0xd8]) || bytes.starts_with(b"\x89PNG"),
                "Unsupported demo preview"
            );
        }
        Ok(Self {
            assets: assets.into(),
            options,
            save: if assets.join("beta-demo.save").exists() {
                normalize_demo(save::read(&assets.join("beta-demo.save"))?)?
            } else {
                demo_save()?
            },
        })
    }
}

fn demo_save() -> Result<save::Save> {
    use rmpv::Value;
    let active = save::ActivePack {
        id: PACKS[2].0.into(),
        version: PACKS[2].1.into(),
        affects_gameplay: true,
        hash: format!("sha256:{}", "0".repeat(64)),
        workshop_id: PACKS[2].2,
        client_required: true,
        kinds: vec!["content".into()],
    };
    let mut fields = vec![
        (
            "mods".into(),
            Value::Map(vec![
                ("active".into(), rmpv::ext::to_value(vec![active])?),
                ("gameplay_modded_ever".into(), true.into()),
            ]),
        ),
        ("scenario_id".into(), "sandbox".into()),
        ("cash".into(), 125_000_000_000_000u64.into()),
        ("customers".into(), Value::Array(Vec::new())),
        ("config".into(), Value::Map(Vec::new())),
        ("base_config".into(), Value::Map(Vec::new())),
        ("pool".into(), Value::Map(Vec::new())),
    ];
    for index in 0..100 {
        fields.push((format!("demo_field_{index}").into(), Value::Nil));
    }
    let mut bytes = b"CSIMC".to_vec();
    rmpv::encode::write_value(&mut bytes, &Value::Map(fields))?;
    save::decode(bytes)
}

fn normalize_demo(saved: save::Save) -> Result<save::Save> {
    let demo = demo_save()?;
    let mut root =
        rmpv::decode::read_value_with_max_depth(&mut std::io::Cursor::new(&saved.raw[5..]), 128)?;
    if let rmpv::Value::Map(fields) = &mut root {
        for (key, value) in fields {
            if key.as_str() == Some("modules") && value.as_map().is_some_and(|rows| rows.is_empty())
            {
                fn map(fields: Vec<(&str, rmpv::Value)>) -> rmpv::Value {
                    rmpv::Value::Map(
                        fields
                            .into_iter()
                            .map(|(key, value)| (key.into(), value))
                            .collect(),
                    )
                }
                *value = rmpv::Value::Map(vec![(
                    9001.into(),
                    map(vec![
                        ("id", 9001.into()),
                        ("sku", map(vec![("name", "25G SFP28 Module".into())])),
                        (
                            "mount",
                            map(vec![
                                ("owner", map(vec![("Host", 1.into())])),
                                ("family", "NicCage".into()),
                                ("slot", 0.into()),
                            ]),
                        ),
                        ("inv", "Mounted".into()),
                        ("health_pct", 100.into()),
                        ("wear_hours", 0.0.into()),
                        ("status", "Healthy".into()),
                    ]),
                )]);
            }
            if key.as_str() == Some("mods") {
                *value = demo.mods.clone();
            }
        }
    }
    let mut bytes = saved.raw[..5].to_vec();
    rmpv::encode::write_value(&mut bytes, &root)?;
    save::decode(bytes)
}

pub(super) fn manager(
    fixture: Fixture,
    folder: &Path,
    window: &mut Window,
    cx: &mut Context<Manager>,
) -> Manager {
    let mut manager = Manager::with_preferences(
        window,
        cx,
        WindowAppearance::Dark,
        theme::Preferences {
            appearance: theme::Mode::Dark,
            ..Default::default()
        },
    );
    // Files are created by the scheduled task, inside its already validated empty output directory.
    let source = folder.join("demo.save");
    for (index, name) in [
        "Campus Sandbox",
        "Garage Workshop",
        "Data Center Expansion",
        "Basement Lab",
    ]
    .into_iter()
    .enumerate()
    {
        for snapshot in 0..3 {
            manager.discovery.saves.push(SaveEntry {
                path: if index == 0 && snapshot == 0 {
                    source.clone()
                } else {
                    folder.join(format!("demo-{index}-{snapshot}.save"))
                },
                label: "Isolated demo snapshot".into(),
                modified_secs: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
                    .saturating_sub(snapshot * 3600),
                name: if snapshot == 0 {
                    "Before the expansion".into()
                } else {
                    format!("Day {}", 12 - snapshot)
                },
                thread_id: format!("demo-{index}"),
                thread_name: name.into(),
                scenario: "Sandbox".into(),
                site: ["Campus", "Garage", "Data Center", "Basement"][index].into(),
                cash: save::cash(&fixture.save)
                    .ok()
                    .map(|cash| cash as f64 / crate::editor::UNITS as f64),
                day: Some(12 - snapshot),
                modded: Some(true),
                customer_count: Some(2),
            });
        }
    }
    for (id, version, workshop) in PACKS {
        manager.installed.push(Pack {
            path: fixture.assets.join(id),
            aliases: Vec::new(),
            manifest: packs::Manifest {
                id: (*id).into(),
                script: None,
                version: (*version).into(),
                content: vec!["hardware".into()],
                kind: vec!["content".into()],
                affects_gameplay: true,
                dependencies: BTreeMap::new(),
            },
            blocked: None,
        });
        manager.avatars.insert(
            (*id).into(),
            fixture.assets.join(format!("{workshop}.image")),
        );
    }
    manager.selected_run = Some("demo-0".into());
    manager.selected_save = Some(source);
    manager.library_page = layout::LibraryPage::Snapshots;
    manager.loaded = Some(fixture.save);
    manager
        .additions
        .extend([PACKS[0].0.into(), PACKS[1].0.into()]);
    manager
        .removal_blocks
        .insert(PACKS[2].0.into(), "Hardware still in use".into());
    manager.creator.release_demo(fixture.options);
    manager.status = format!(
        "Read 4 maps and 5 EDD profiles from Uptime {}",
        manager.creator.release_demo_version()
    );
    manager
}

pub(super) fn schedule(handle: ManagerWindow, folder: PathBuf, cx: &mut App) {
    cx.spawn(async move |cx| {
        let result: Result<Vec<PathBuf>> = async {
            handle.update(cx, |this, window, _| {
                crate::native_capture::show_without_activation(window)?;
                use std::io::Write;
                let mut file = std::fs::OpenOptions::new().create_new(true).write(true).open(folder.join("demo.save"))?;
                file.write_all(&this.loaded.as_ref().expect("Validated demo").raw)?;
                let entry = &this.discovery.saves[0];
                let metadata = serde_json::json!({"slot":"demo","note":entry.name,"thread_id":entry.thread_id,"scenario_title":"Sandbox","scenario_id":"sandbox","site":entry.site,"cash":entry.cash,"day":entry.day,"saved_at":entry.modified_secs,"save_version":68,"customers":2});
                std::fs::write(folder.join("demo.meta.json"),serde_json::to_vec_pretty(&metadata)?)?;
                std::fs::write(folder.join("threads.json"),serde_json::to_vec_pretty(&serde_json::json!({"threads":{"demo-0":{"name":"Campus Sandbox"}}}))?)?;
                window.refresh();
                Ok::<_, anyhow::Error>(())
            })??;
            let mut captures = Vec::new();
            for stage in ["01-mod-manager", "04-sandbox-creator", "03-settings", "15-settings-light", "16-appearance-light", "17-services-light", "12-appearance-select", "13-settings-installation", "20-beta-overview", "21-beta-services", "22-beta-editing", "23-beta-confirmed", "00-editor-locked", "09-editor-editing", "05-savegame-editor", "08-editor-review", "11-edited-snapshot-created", "24-beta-hardware", "34-record-details", "35-record-editing", "36-record-confirmed", "38-device-part", "39-part-confirmed", "25-beta-network", "26-beta-customers", "27-beta-diagnostics", "40-service-cdn", "41-service-databases", "42-service-functions", "43-service-kubernetes", "44-service-load-balancers", "47-service-select", "45-service-object-storage", "46-service-vms", "07-license-notification", "30-mod-dependencies", "48-review-layout", "49-save-layout", "02-snapshot-progress", "14-snapshot-list", "37-savegame-list", "10-unsupported-snapshot"] {
                if matches!(stage,"10-unsupported-snapshot" | "14-snapshot-list") { Timer::after(std::time::Duration::from_millis(650)).await; }
                handle.update(cx, |this, window, cx| {
                    if matches!(stage,"49-save-layout"|"02-snapshot-progress") && matches!(this.operation,Some(loading::Operation::Review|loading::Operation::Save)) { this.operation=None; }
                    this.page = match stage { "04-sandbox-creator" => Page::Sandbox, "03-settings" | "07-license-notification" | "12-appearance-select" | "13-settings-installation" | "15-settings-light" | "16-appearance-light" => Page::Settings, _ => Page::ModManager };
                    this.previous_page = None;
                    this.page_started = None;
                    this.select.dismiss = true;
                    this.editor.beta.clear_detail();
                    let light = matches!(stage,"15-settings-light" | "16-appearance-light" | "17-services-light");
                    this.preferences.appearance=if light {theme::Mode::Light} else {theme::Mode::Dark};
                    this.sync_theme(window,cx);
                    this.select.appearance.update(cx,|state,cx| state.set_selected_index(Some(noryx_ui::catalog::controls::IndexPath::new(if light {1} else {2})),window,cx));
                    if matches!(stage,"15-settings-light" | "16-appearance-light") {this.settings_section=settings::Section::General;}
                    if stage == "16-appearance-light" {this.select.dismiss=false; this.select.appearance.update(cx,|state,cx|state.open_menu(window,cx));}
                    if stage == "17-services-light" {this.release_service_stage("41-service-databases",window,cx);}
                    if stage.starts_with("2") {this.release_beta_stage(stage,window,cx);}
                    if stage.starts_with("4") && stage != "47-service-select" {this.release_service_stage(stage,window,cx);}
                    if stage == "03-settings" || stage == "12-appearance-select" { this.settings_section=settings::Section::General; }
                    if stage == "12-appearance-select" { this.select.dismiss=false; this.select.appearance.update(cx, |state,cx| state.open_menu(window,cx)); }
                    if stage == "13-settings-installation" {
                        this.settings_section=settings::Section::Installation;
                        let owned=folder.canonicalize().expect("Owned audit folder");
                        // These paths are part of the owned fixture, not merely display placeholders:
                        // the normal post-save reload scans the configured mod roots.
                        for relative in ["Synthetic/Uptime","Synthetic/Mods","Synthetic/Workshop"] {
                            std::fs::create_dir_all(owned.join(relative)).expect("Owned synthetic location");
                        }
                        this.discovery.game=Some(owned.join("Synthetic/Uptime"));
                        this.discovery.mods=vec![owned.join("Synthetic/Mods"),owned.join("Synthetic/Workshop")];
                    }
                    if stage == "47-service-select" && let Some(index)=this.editor.beta.fields.iter().position(|field|field.definition.id=="service:lb:algorithm") {
                            this.beta_action(index,beta_ui::Action::Edit,window,cx);
                            this.select.dismiss=false;
                            if let Some(state)=&this.editor.beta.fields[index].choice {state.update(cx,|state,cx|state.open_menu(window,cx));}
                    }
                    if stage == "14-snapshot-list" {
                        this.selected_save=None; this.loaded=None; this.library_page=layout::LibraryPage::Snapshots;
                        this.error=false; this.status="Choose a snapshot".into();
                    }
                    if matches!(stage,"34-record-details"|"35-record-editing"|"36-record-confirmed") {
                        this.editor.section=editor_ui::Section::Beta(save::analysis::Area::Hardware);
                        if let Some(id)=this.editor.beta.table_records[0].first() && let Some(record)=this.editor.beta.analysis.records.iter().position(|record|&record.id==id) {
                            this.open_record(record,window,cx);
                            if let Some(index)=this.editor.beta.analysis.records[record].fields.first().and_then(|id|this.editor.beta.fields.iter().position(|field|&field.definition.id==id)) {
                                if stage=="35-record-editing" {this.beta_action(index,beta_ui::Action::Edit,window,cx);if let Some(input)=&this.editor.beta.fields[index].input {input.update(cx,|input,cx|input.set_value("Campus application server",cx));}}
                                if stage=="36-record-confirmed" {this.beta_action(index,beta_ui::Action::Save,window,cx);}
                            }
                        }
                    }
                    if matches!(stage,"38-device-part"|"39-part-confirmed") && let Some(device)=this.editor.beta.detail.or_else(||this.editor.beta.table_records[0].first().and_then(|id|this.editor.beta.analysis.records.iter().position(|record| &record.id==id))) {
                            this.open_record(device,window,cx);
                            let id=this.editor.beta.analysis.records[device].id.clone();
                            if let Some(part)=this.editor.beta.analysis.records.iter().position(|record|record.id.starts_with("components:") && record.links.contains(&id)) {
                                this.editor.beta.part_detail=Some(part);
                                if let Some(field)=this.editor.beta.analysis.records[part].fields.iter().find(|id|id.ends_with(":health_pct")).and_then(|id|this.editor.beta.fields.iter().position(|field|&field.definition.id==id)) {
                                    if stage=="38-device-part" {this.beta_action(field,beta_ui::Action::Edit,window,cx); if let Some(input)=&this.editor.beta.fields[field].number {input.update(cx,|input,cx|input.set_value("55",window,cx));}}
                                    if stage=="39-part-confirmed" {this.beta_action(field,beta_ui::Action::Save,window,cx);}
                                }
                            }
                    }
                    if stage=="37-savegame-list" {this.leave_savegame(cx);}
                    if stage == "30-mod-dependencies" { dependency_demo(this, cx); }
                    if stage == "01-mod-manager" { this.sync_editor(cx); this.editor.section = editor_ui::Section::Mods; }
                    if stage == "00-editor-locked" {
                        this.additions.clear(); this.removals.clear(); this.plan=None;
                        this.sync_editor(cx);
                        this.editor.section=editor_ui::Section::General;
                    }
                    if stage == "09-editor-editing" { this.editor_demo_editing(window,cx); }
                    if stage == "10-unsupported-snapshot" {
                        let path=folder.join("synthetic-legacy.save");
                        std::fs::write(&path,b"CSIM:\xc0").expect("Owned synthetic legacy fixture");
                        let mut entry=this.discovery.saves[0].clone();
                        entry.path=path.clone();entry.name="Older snapshot".into();
                        this.discovery.saves.push(entry);
                        this.discovery.game=Some(folder.clone());
                        this.select(path,cx);
                    }
                    if stage == "05-savegame-editor" {
                        this.additions.clear(); this.removals.clear(); this.plan = None;
                        this.sync_editor(cx);
                        this.editor.section = editor_ui::Section::General;
                        this.editor_demo_values(window,cx);
                    }
                    if stage == "08-editor-review" { this.preview(Default::default(), cx); }
                    if stage == "11-edited-snapshot-created" { this.save_variant(cx); }
                    if stage == "07-license-notification" {
                        this.settings_section = settings::Section::About;
                        this.license_download_notice(window, cx);
                    }
                    // Explicit synthetic layout states; no SDK/save action is invoked here.
                    if matches!(stage,"48-review-layout"|"49-save-layout") {
                        let operation=if stage=="48-review-layout" {loading::Operation::Review} else {loading::Operation::Save};
                        let _progress=this.begin_activity(operation,cx);
                        this.activity.current=1;
                        this.activity.detail="Checking planned snapshot changes".into();
                    }
                    if stage == "02-snapshot-progress" { this.select(folder.join("demo.save"), cx); }
                    cx.notify();
                })?;
                Timer::after(std::time::Duration::from_millis(if stage == "02-snapshot-progress" { 350 } else if stage == "11-edited-snapshot-created" { 2000 } else { 700 })).await;
                if !matches!(stage,"02-snapshot-progress"|"48-review-layout"|"49-save-layout") {
                    let mut settled=false;
                    for _ in 0..100 {
                        settled=handle.update(cx,|this,_,_| this.operation.is_none())?;
                        if settled {break;}
                        Timer::after(std::time::Duration::from_millis(100)).await;
                    }
                    anyhow::ensure!(settled,"Timed out awaiting actual controller completion at {stage}");
                    Timer::after(std::time::Duration::from_millis(120)).await;
                }
                let hwnd = handle.update(cx, |this, window, _| {
                    if stage == "10-unsupported-snapshot" {
                        anyhow::ensure!(this.error && this.operation.is_none() && this.selected_save.is_none() && this.loaded.is_none() && this.legacy_source.is_some(), "Failed selection entered editor or lost conversion action");
                    }
                    if stage == "11-edited-snapshot-created" {
                        anyhow::ensure!(this.operation.is_none() && this.selected_save.as_ref().is_some_and(|path| path!=&folder.join("demo.save")), "Editor controller did not create its isolated copy: {}",this.status);
                        let edited = save::read(this.selected_save.as_ref().expect("Created copy"))?;
                        anyhow::ensure!(save::cash(&edited)? == crate::editor::parse_amount("2500000.25")?, "Created editor copy has wrong balance");
                        if this.editor.beta.analysis.fields.iter().any(|field|field.id=="service:db:auto_failover_enabled") {anyhow::ensure!(save::field(save::field(&edited.section("service_settings")?,"db")?,"auto_failover_enabled")?.as_bool()==Some(false),"BETA setting not included in combined save");}

                    }
                    if stage == "07-license-notification" {
                        anyhow::ensure!(this.updater.status == "Checking for updates…", "License notice changed updater state");
                    }
                    anyhow::ensure!(stage != "02-snapshot-progress" || matches!(this.operation, Some(loading::Operation::Read)), "Real read dialog completed before capture");
                    crate::native_capture::own_window(window)
                })??;
                let destination = folder.join(stage);
                captures.push(cx.background_spawn(async move { crate::native_capture::capture(hwnd, &destination) }).await?);
            }
            Ok(captures)
        }.await;
        let report = match result { Ok(paths) => serde_json::json!({"ok":true,"version":env!("CARGO_PKG_VERSION"),"isolated_demo":true,"input_takeover":false,"captures":paths}), Err(error) => serde_json::json!({"ok":false,"error":format!("{error:#}")}) };
        let _ = std::fs::write(folder.join("capture-report.json"), serde_json::to_vec_pretty(&report).unwrap_or_default());
        let _ = cx.update(|cx| cx.quit());
    }).detach();
}

fn dependency_demo(this: &mut Manager, cx: &mut Context<Manager>) {
    this.loaded = Some(demo_save().expect("Owned synthetic dependency fixture"));
    this.selected_save = Some(this.discovery.saves[0].path.clone());
    this.sync_editor(cx);
    this.editor.section = editor_ui::Section::Mods;
    this.additions.clear();
    this.removals.clear();
    this.removal_blocks.clear();
    this.error = false;
    this.status = "Dependency checks ready".into();
    this.installed = PACKS
        .iter()
        .map(|(id, version, _)| Pack {
            path: PathBuf::from(format!("synthetic-{id}")),
            aliases: Vec::new(),
            blocked: None,
            manifest: packs::Manifest {
                id: (*id).into(),
                version: (*version).into(),
                script: None,
                content: vec!["hardware".into()],
                kind: vec!["content".into()],
                affects_gameplay: true,
                dependencies: BTreeMap::new(),
            },
        })
        .collect();
    let mut scenario = Pack {
        path: PathBuf::from("synthetic-scenario"),
        aliases: Vec::new(),
        blocked: None,
        manifest: packs::Manifest {
            id: "com.noryx.scenarios".into(),
            script: None,
            version: "0.1.0".into(),
            content: vec!["scenarios".into()],
            kind: vec!["content".into()],
            affects_gameplay: true,
            dependencies: BTreeMap::new(),
        },
    };
    scenario.manifest.id = "com.noryx.scenarios".into();
    scenario.manifest.dependencies = [
        ("com.noryx.ai".into(), "^0.1".into()),
        ("com.noryx.hardware.servers".into(), "^0.1".into()),
    ]
    .into();
    this.installed.push(scenario);
    let saved = this.loaded.as_mut().expect("Synthetic save");
    saved.active = this
        .installed
        .iter()
        .filter(|pack| pack.manifest.id != "com.noryx.gaming")
        .map(|pack| save::ActivePack {
            id: pack.manifest.id.clone(),
            version: pack.manifest.version.clone(),
            affects_gameplay: true,
            hash: String::new(),
            workshop_id: 0,
            client_required: true,
            kinds: vec!["content".into()],
        })
        .collect();
    this.refresh_dependency_guards();
    for id in ["com.noryx.ai", "com.noryx.hardware.servers"] {
        assert!(
            this.removal_reason(id)
                .is_some_and(|reason| reason.contains("NORYX Scenario Pack"))
        );
        this.toggle_remove(id.into(), cx);
        assert!(!this.removals.contains(id));
    }
}
