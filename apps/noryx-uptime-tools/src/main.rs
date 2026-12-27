#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod avatars;
mod build_info;
mod compatibility;
#[cfg(windows)]
mod diagnostics;
mod discovery;
mod editor;
mod explorer;
mod library;
mod licensing;
mod native;
#[cfg(windows)]
mod native_capture;
#[cfg(windows)]
mod native_window;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "native_window_desktop.rs"]
mod native_window;
mod packs;
mod plan;
mod platform;
mod presentation;
mod progress;
mod sandbox;
mod save;
mod scenario;
mod update;

use anyhow::{Context, Result, bail};
use std::path::Path;

fn cli(args: &[String]) -> Result<()> {
    match args.first().map(String::as_str) {
        Some("--beta-editor-probe") if args.len() == 3 => {
            editor::probe::beta(Path::new(&args[1]), Path::new(&args[2]))?
        }
        Some("--save-structure") if args.len() == 2 => {
            editor::probe::structure(Path::new(&args[1]))?
        }
        Some("--legacy-publish-probe") if args.len() == 4 => editor::probe::legacy_publish(
            Path::new(&args[1]),
            Path::new(&args[2]),
            Path::new(&args[3]),
        )?,
        Some("--legacy-load-probe") if args.len() == 4 => editor::probe::legacy_load(
            Path::new(&args[1]),
            Path::new(&args[2]),
            Path::new(&args[3]),
        )?,
        Some("--editor-probe") if args.len() == 3 => {
            editor::probe::run(Path::new(&args[1]), Path::new(&args[2]))?
        }
        #[cfg(windows)]
        Some("--release-screenshots") if args.len() == 3 => {
            presentation::run_release_capture(args[1].clone().into(), args[2].clone().into())?
        }
        #[cfg(windows)]
        Some("--ui-layout-check") if args.len() == 2 => {
            presentation::run_layout_check(args[1].clone().into())?
        }
        Some("--licenses") if args.len() == 1 => println!("{}", licensing::SUMMARY),
        Some("--check-update") if args.len() == 1 => {
            println!("{}", serde_json::to_string_pretty(&update::check()?)?)
        }
        #[cfg(windows)]
        Some("--diagnose-save") if args.len() == 2 => {
            println!(
                "{}",
                serde_json::to_string_pretty(&diagnostics::saved_report(Path::new(&args[1]))?)?
            );
        }
        #[cfg(windows)]
        Some("--diagnose-api") if args.len() == 2 => {
            println!(
                "{}",
                serde_json::to_string_pretty(&diagnostics::rest_sample(args[1].parse()?)?)?
            );
        }
        Some("--verify-assets") if args.len() == 1 => {
            println!(
                "{}",
                serde_json::to_string_pretty(&native_window::asset_report()?)?
            );
        }
        Some("--verify-workshop") if args.len() == 3 => {
            let roots = vec![std::path::PathBuf::from(&args[1])];
            let installed = packs::scan_roots(&roots)?;
            let previews = avatars::resolve(&installed, Path::new(&args[2]))?;
            println!("{}", serde_json::to_string_pretty(&previews)?);
        }
        Some("--sandbox-options") if args.len() == 3 => {
            let options = sandbox::options(Path::new(&args[1]), Path::new(&args[2]), &|_| {})?;
            println!("{}", serde_json::to_string_pretty(&options)?);
        }
        Some("--create-sandbox") if args.len() == 5 => {
            let request: sandbox::Request =
                serde_json::from_slice(&save::bounded_read(Path::new(&args[4]), 65536)?)?;
            let activity = std::cell::RefCell::new(Vec::new());
            let report = |message: &str| activity.borrow_mut().push(message.to_owned());
            let options = sandbox::options(Path::new(&args[1]), Path::new(&args[2]), &report)?;
            let output = sandbox::create(
                Path::new(&args[1]),
                Path::new(&args[2]),
                Path::new(&args[3]),
                &options,
                &request,
                &report,
            )?;
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &serde_json::json!({"output":output,"activity":activity.into_inner()})
                )?
            );
        }
        Some("--discover") if args.len() == 1 => {
            println!("{}", serde_json::to_string_pretty(&discovery::detect())?);
        }
        Some("--inspect") if args.len() == 2 => {
            let save = save::read(Path::new(&args[1]))?;
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &serde_json::json!({"save_version": save::format_version(&save.raw), "summary": save.summary, "mods": save.active, "gameplay_modded_ever": library::modded_marker(&save), "sha256": save::hash(&save.raw)})
                )?
            );
        }
        Some("--dry-run" | "--stage" | "--stage-auto") if args.len() >= 5 => {
            let stage = args[0] == "--stage";
            let automatic = args[0] == "--stage-auto";
            let first_id = if stage { 5 } else { 4 };
            anyhow::ensure!(args.len() > first_id, "Select at least one package ID");
            let roots: Vec<_> = args[2]
                .split(';')
                .filter(|v| !v.trim().is_empty())
                .map(std::path::PathBuf::from)
                .collect();
            let installed = packs::scan_roots(&roots)?;
            let mut additions = Vec::new();
            let mut removals = Vec::new();
            for value in &args[first_id..] {
                if let Some(id) = value.strip_prefix("--remove=") {
                    removals.push(id.to_owned());
                } else {
                    additions.push(value.clone());
                }
            }
            let plan = if removals.is_empty() {
                plan::prepare(
                    Path::new(&args[1]),
                    Path::new(&args[3]),
                    &installed,
                    &additions,
                )?
            } else {
                plan::prepare_changes(
                    Path::new(&args[1]),
                    Path::new(&args[3]),
                    &installed,
                    &additions,
                    &removals,
                )?
            };
            let report = if stage {
                plan::commit(&plan, Path::new(&args[4]))?
            } else if automatic {
                let entry = discovery::external_save(plan.source.clone());
                let output = plan::automatic_output(&plan.source, &entry.name)?;
                plan::commit_with_title(&plan, &output.path, Some(&output.title))?
            } else {
                plan.report
            };
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        Some("--help") => println!(
            "NORYX | Uptime Tools\n\nNo arguments: GPUI desktop app.\n--discover\n--inspect SAVE\n--dry-run SAVE MODS_FOLDERS SDK_EXE PACK_ID...\n--stage-auto SAVE MODS_FOLDERS SDK_EXE PACK_ID...\n--stage SAVE MODS_FOLDERS SDK_EXE OUTPUT.save PACK_ID...\n\nUse --remove=PACK_ID instead of a package ID for unused hardware removal.\nOriginals are never overwritten."
        ),
        _ => bail!("Invalid arguments. Use --help."),
    }
    Ok(())
}

fn main() -> Result<()> {
    #[cfg(target_os = "linux")]
    platform::launcher::restore_environment();
    let args: Vec<_> = std::env::args().skip(1).take(271).collect();
    anyhow::ensure!(args.len() <= 270, "Too many arguments");
    if args.first().map(String::as_str) == Some("--restart-after-update") {
        anyhow::ensure!(args.len() == 3, "Invalid update restart arguments");
        update::wait_for_parent(args[1].parse()?, args[2].parse()?)?;
        return presentation::run();
    }
    if args.first().map(String::as_str) == Some("--update-test") {
        anyhow::ensure!(args.len() <= 2, "Use --update-test [LOCAL_EXECUTABLE]");
        let root = update::test_mode::launch(args.get(1).map(Path::new))?;
        println!("{}", root.display());
        return Ok(());
    }
    if args.is_empty() {
        return presentation::run();
    }
    cli(&args).context("No original save was modified")
}
