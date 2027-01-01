//! Explicit Windows-only synthetic layout audit. Never discovers or loads user worlds.
use super::*;
use noryx_ui::text::TextAudit;
pub(super) fn manager(window: &mut Window, cx: &mut Context<Manager>) -> Manager {
    let mut manager = Manager::with_preferences(
        window,
        cx,
        WindowAppearance::Dark,
        theme::Preferences {
            appearance: theme::Mode::Dark,
            ..Default::default()
        },
    );
    for (index, (name, scenario)) in [
        ("Test Sandbox 14x400G", "Sandbox"),
        (
            "NORYX Game Hosting - Final Test",
            "NORYX Game Hosting - From Co-op to Campus (Beta)",
        ),
        ("The ARM Race", "The ARM Race"),
        (
            "NORYX Microslop - Campus Sandbox",
            "NORYX Microslop - Campus Sandbox",
        ),
        (
            "NORYX | All 71 Servers - NIC Slot Inspection",
            "NORYX | All 71 Servers - NIC Slot Inspection",
        ),
        ("The ARM Race - Garage", "The ARM Race - Garage"),
        ("Sandbox - Data Center", "Sandbox - Data Center"),
        ("Sandbox - Campus", "Sandbox - Campus"),
    ]
    .into_iter()
    .enumerate()
    {
        for snapshot in 0..3 {
            manager.discovery.saves.push(SaveEntry {
                path: if index == 4 {
                    format!("branches/beta/synthetic-{index}-{snapshot}.save").into()
                } else {
                    format!("synthetic-{index}-{snapshot}.save").into()
                },
                label: "Synthetic snapshot".into(),
                modified_secs: 1_798_500_000,
                name: if snapshot == 0 {
                    format!("{name} - NORYX Modded")
                } else {
                    "Day 15".into()
                },
                thread_id: format!("synthetic-run-{index}"),
                thread_name: if index == 4 {
                    format!("[BETA] {name}")
                } else {
                    name.into()
                },
                scenario: scenario.into(),
                site: "Campus".into(),
                cash: Some(127823.),
                day: Some(15),
                modded: Some(true),
                customer_count: Some(12),
            });
        }
    }
    manager
}
pub(super) fn schedule(handle: ManagerWindow, folder: PathBuf, cx: &mut App) {
    TextAudit::enable(cx);
    cx.spawn(async move |cx| {
        let result: Result<()> = async {
            handle.update(cx, |_, window, _| {
                crate::native_capture::show_without_activation(window)?;
                window.refresh();
                Ok::<_, anyhow::Error>(())
            })??;
            handle.update(cx, |this, window, cx| {
                this.navigate(Page::Settings, window, cx);
                anyhow::ensure!(this.page == Page::Settings, "Settings route failed");
                this.navigate(Page::ModManager, window, cx);
                anyhow::ensure!(this.page == Page::ModManager, "Mod manager route failed");
                anyhow::ensure!(this.operation.is_none(), "Tool navigation unexpectedly started discovery");
                this.previous_page = None;
                Ok::<_, anyhow::Error>(())
            })??;
            #[cfg(feature="dev-build")]
            if let (Some(root),Some(fixture))=(std::env::var_os("NORYX_AUDIT_MODS"),std::env::var_os("NORYX_AUDIT_SYNTHETIC")){
                let business = std::env::var_os("NORYX_CUSTOMER_AUDIT").is_some();
                let catalog=cx.background_spawn(async move {
                    let path=PathBuf::from(&root);
                    if business && path.join("manifest.json").is_file() {
                        let package=crate::explorer::Package::read(path,&mut 4096)?;
                        Ok::<_,anyhow::Error>(crate::explorer::Catalog{packages:vec![package],warnings:vec![]})
                    } else {
                        Ok(crate::explorer::Catalog::scan(&std::env::split_paths(&root).collect::<Vec<_>>()))
                    }
                }).await?;
                let saved=save::read(&PathBuf::from(fixture))?;
                let open_case=catalog.packages.iter().enumerate().find_map(|(i,p)|(p.pack.manifest.id=="com.noryx.opencase.hq").then(||p.models.iter().position(|m|m.id=="nx-oc-swift-1d").map(|j|(i,j))).flatten());
                let (i,j)=if business {(0,0)} else {catalog.packages.iter().enumerate().find_map(|(i,p)|p.models.iter().position(|m|m.id=="nx-aero-1").map(|j|(i,j))).ok_or_else(||anyhow::anyhow!("No local preview fixture"))?};
                handle.update(cx,|this,_,cx|{
                    this.explorer.catalog=catalog;
                    this.explorer.loaded=(0..this.explorer.catalog.packages.len()).collect();
                    this.page=Page::Explorer;
                    this.choose_model(usize::MAX,0,cx);
                })?;
                let stages=if business {
                    &["open-case","customers","customer-workloads","workload-details","workload-metadata","server","server-workloads","customer-profile","customer-back"][..]
                }else if std::env::var_os("NORYX_STUDIO_AUDIT").is_some(){
                    &["open-case","workloads","customer-workloads"][..]
                }else{&["mods","studio","rear","ports","specs","open-case","rack-loading","projects","rack","sources","device","styles","replace","group","map","overview","cdn","placement","inventory","network","customers","workloads","checks"][..]};
                for &stage in stages{
                    if stage=="open-case" && open_case.is_none(){continue;}
                    handle.update(cx,|this,window,cx|{
                        use editor_ui::{Section,Service};
                        use save::analysis::Area;
                        TextAudit::clear(cx);
                        if stage=="studio"{this.choose_model(i,j,cx);}else if stage=="open-case"{if let Some((p,m))=open_case{this.choose_model(p,m,cx);}}else if stage=="rear"{
                            this.explorer.camera.yaw=std::f32::consts::PI;
                            this.explorer.camera.pitch=0.;
                            this.explorer.camera.markers=true;
                            this.render_model(cx);
                        }else if stage=="rack-loading"{
                        this.page=Page::Rack;
                    }else if matches!(stage,"projects"|"rack"){
                            if stage=="projects"{
    // Keep this synthetic layout run independent of the size of the local catalogs.
    for package in &mut this.explorer.catalog.packages {
        package.models.retain(|m|m.id.starts_with("nx-ring-1u-") || m.id.starts_with("nx-finger-1u-") || m.id.starts_with("nx-aero-1"));
    }
}
this.audit_rack(stage=="rack",cx)?;
                        }else if stage=="sources"{
this.planner.sources_open=true;
}else if matches!(stage,"device"|"styles"|"replace"){this.audit_context(stage);
}else if stage=="group"{
this.audit_group()?;
}else if stage=="map"{
this.audit_floor()?;
}else if stage=="ports"{this.explorer.property_tab=1;}else if stage=="specs"{this.explorer.property_tab=2;}else if stage!="mods"{
                            this.page=Page::ModManager;
                            if this.loaded.is_none(){
                                this.selected_save=Some(this.discovery.saves[0].path.clone());
                                this.loaded=Some(save::decode(saved.raw.clone())?);
this.sync_editor(cx);
if !business {
    // Exercise overflow and a real two-sided model in this in-memory fixture.
    let state=&mut this.editor.beta;
    if let Some(first)=state.table_records[0].first()
        && let Some(server)=state.analysis.records.iter_mut().find(|r|&r.id==first){
        server.facts.retain(|(k,_)|!matches!(k.as_str(),"Model name"|"Model pack"|"Model model"));
        server.facts.extend([("Model name".into(),"NORYX NX-AERO-1".into()),("Model pack".into(),"com.noryx.hardware.servers".into()),("Model model".into(),"nx-aero-1".into())]);
    }
    if let Some(record)=state.analysis.records.iter().find(|r|r.area==Area::Network).cloned(){
        for n in 1..=60{
            let mut row=record.clone();
            row.id=format!("sample-{n}");
            row.title=format!("Switch {n}");
            state.analysis.records.push(row);
        }
    }
    state.populate_tables(cx);
}
}
                            let section=match stage{
                                "placement"=>Section::Service(Service::Databases),
"cdn"=>Section::Service(Service::Cdn),
                                "inventory"=>Section::Beta(Area::Hardware),
                                "network"=>Section::Beta(Area::Network),
                                "customers"|"customer-workloads"=>Section::Beta(Area::Customers),
                                "workloads"=>Section::Beta(Area::Workloads),
                                "checks"=>Section::Beta(Area::Diagnostics),
                                _=>Section::Beta(Area::Overview),
                            };
                            if stage=="workload-details" {
                                let key = this.editor.beta.table_records[4].first().ok_or_else(||anyhow::anyhow!("No customer workload"))?;
                                let index = this.editor.beta.analysis.records.iter().position(|r| &r.id == key).unwrap();
                                this.open_record(index, window, cx);
                            } else if stage=="workload-metadata" || stage=="server-workloads" {
                                this.editor.beta.detail_tab=1;
                            } else if stage=="server" {
                                let records = &this.editor.beta.analysis.records;
                                let unit = &records[this.editor.beta.detail.unwrap()];
                                let server = records.iter().position(|r| r.id.starts_with("pool:") && unit.links.contains(&r.id))
                                    .ok_or_else(||anyhow::anyhow!("Synthetic workload has no linked server"))?;
                                this.open_record(server,window,cx);
                            } else if stage=="customer-profile" {
                                this.back_from_record(window,cx);
                                this.back_from_record(window,cx);
                                this.editor.beta.detail_tab=1;
                            } else if stage=="customer-back" {
                                this.back_from_record(window, cx);
                            } else {
                                this.editor_navigate(section,window,cx);
if stage=="inventory"{ this.editor.beta.tables[0].update(cx,|table,cx| table.select_row(0,cx));this.inventory_preview(cx); }
if stage=="network" { this.editor.beta.tables[1].update(cx,|table,cx| table.select_row(0,cx)); }
                            }
                            if stage=="customer-workloads"{
                                let records = &this.editor.beta.analysis.records;
                                let index=records.iter().position(|r|r.area==Area::Customers && records.iter().any(|w| w.area==Area::Workloads && w.links.contains(&r.id)))
                                    .ok_or_else(||anyhow::anyhow!("No customer with workloads found"))?;
                                this.open_record(index, window, cx);
                            }
                        }
                        cx.notify();
                        Ok::<_,anyhow::Error>(())
                    })??;
                    let mut ready = false;
                    for _ in 0..800 {
                        Timer::after(std::time::Duration::from_millis(100)).await;
ready = handle.update(cx,|this,_,_| {
    if stage=="inventory" && !this.editor.beta.preview.ready_for_audit(){return false;}
    stage=="rack-loading" || this.audit_rack_ready() && !this.explorer.rendering && (stage=="mods" || this.page!=Page::Explorer || this.explorer.image.is_some())
})?;
                        if ready { break; }
                    }
                    anyhow::ensure!(ready,"Timed out waiting for {stage}");
                    Timer::after(std::time::Duration::from_millis(700)).await;
                    let hwnd=handle.update(cx,|this,window,_|{
                        if matches!(stage,"customer-workloads"|"customer-profile"|"workload-details"|"workload-metadata"|"server"|"server-workloads"){
                            let record = this.editor.beta.detail.and_then(|i|this.editor.beta.analysis.records.get(i)).ok_or_else(||anyhow::anyhow!("Missing detail page"))?;
                            let expected = if stage.starts_with("customer") {save::analysis::Area::Customers} else if stage.starts_with("server") {save::analysis::Area::Hardware} else {save::analysis::Area::Workloads};
                            anyhow::ensure!(record.area == expected && this.dialog_key.is_none(),"Unexpected detail route");
                        }
                        if stage=="customer-back" {
                            anyhow::ensure!(this.editor.beta.detail.is_none() && this.dialog_key.is_none(),"Failed to return to customer list");
                        }
                        if this.page==Page::Explorer && stage!="mods"{
                            anyhow::ensure!(!this.explorer.rendering && this.explorer.image.is_some(),"Missing studio frame");
                        }
                        crate::native_capture::own_window(window)
                    })??;
                    let out=folder.join(stage);
                    std::fs::create_dir(&out)?;
                    cx.background_spawn(async move{crate::native_capture::capture(hwnd,&out)}).await?;
                }
                return Ok(());
            }
            for (stage, snapshots) in [
                ("home", false),
                ("update-available", false),
                ("savegames", false),
                ("status-long", false),
                ("sandbox", false),
                ("snapshots", true),
                ("game-settings",false),("save-settings",false),("about-settings",false),("rack-settings", false),
                ("settings", false),
            ] {
                handle.update(cx, |this, _window, cx| {
                    TextAudit::clear(cx);
                    this.page = match stage {
                        "home" => Page::Home,
                        "sandbox" => Page::Sandbox,
                        "game-settings"|"save-settings"|"about-settings" => {
this.settings_section=match stage {"game-settings"=>settings::Section::Installation,"save-settings"=>settings::Section::Saves,_=>settings::Section::About};
Page::Settings
}
"rack-settings" => {
                            this.settings_section=settings::Section::RackStudio;
                            Page::Settings
                        }
                        "settings" => {
                            this.settings_section=settings::Section::General;
                            Page::Settings
                        }
                        _ => Page::ModManager,
                    };
                    this.updater.available = if stage == "update-available" {
                        Some(demo_update()?)
                    } else {
                        None
                    };
                    this.discovery.game =
                        matches!(stage, "update-available" | "status-long").then(|| PathBuf::from("synthetic-game"));
                    this.error = stage == "status-long";
                    this.status = if this.error {
                        "A selected hardware package needs attention. Check its installed version and dependencies before creating a new save variant. Your original savegame remains unchanged.".into()
                    } else { "Ready".into() };
                    this.select.dismiss = true;
                    this.selected_run = snapshots.then(|| "synthetic-run-1".into());
                    this.library_page = if snapshots {
                        layout::LibraryPage::Snapshots
                    } else {
                        layout::LibraryPage::Savegames
                    };
                    cx.notify();
                    Ok::<_, anyhow::Error>(())
                })??;
                Timer::after(std::time::Duration::from_millis(600)).await;
                if stage == "settings" {
                    handle.update(cx, |this, window, cx| {
                        this.select.appearance.update(cx,|state,cx|state.open_menu(window,cx));
                        cx.notify();
                    })?;
                }
                Timer::after(std::time::Duration::from_millis(600)).await;
                let (records, hwnd) = handle.update(cx, |_, window, cx| {
                    Ok::<_, anyhow::Error>((
                        TextAudit::take(cx),
                        crate::native_capture::own_window(window)?,
                    ))
                })??;
                let stage_folder = folder.join(stage);
                std::fs::create_dir(&stage_folder)?;
                std::fs::write(
                    stage_folder.join("text-layout.json"),
                    serde_json::to_vec_pretty(&records)?,
                )?;
                cx.background_spawn(
                    async move { crate::native_capture::capture(hwnd, &stage_folder) },
                )
                .await?;
                anyhow::ensure!(
                    !records.is_empty(),
                    "Native window did not render any labels"
                );
                let scenario: Vec<_> = records
                    .iter()
                    .filter(|record| {
                        if matches!(stage, "savegames" | "snapshots" | "update-available" | "status-long") {
                            record.text == "NORYX Game Hosting - Final Test"
                        } else {
                            record.text.contains("Day 15")
                        }
                    })
                    .collect();
                anyhow::ensure!(
                    matches!(
                        stage,
                        "game-settings"|"save-settings"|"about-settings"|"settings" | "rack-settings" | "sandbox" | "home"
                    ) || (!scenario.is_empty()
                        && scenario.iter().all(|record| record.width >= 180.
                            && record.height < 160.
                            && record.wrapped.lines().count() <= 4)),
                    "Native scenario text still collapsed"
                );
            }
            Ok(())
        }
        .await;
        let report = match result {
            Ok(()) => "ok".to_owned(),
            Err(error) => format!("{error:#}"),
        };
        let _ = std::fs::write(folder.join("result.txt"), report);
        let _ = cx.update(|cx| cx.quit());
    })
    .detach();
}

fn demo_update() -> Result<crate::update::Release> {
    crate::update::parse_release(&serde_json::json!({
        "tag_name": "v0.1.12", "draft": false, "prerelease": false,
        "body": "# Update preview\n\n- Synthetic layout fixture; never downloaded.",
        "assets": [{ "name": "noryx-uptime-tools.exe", "state": "uploaded",
            "browser_download_url": "https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v0.1.12/noryx-uptime-tools.exe",
            "digest": format!("sha256:{}", "0".repeat(64)), "size": 1024 }]
    }), "0.1.11")?.ok_or_else(|| anyhow::anyhow!("Demo update not available"))
}
