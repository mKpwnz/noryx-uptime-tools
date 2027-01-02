use crate::save::{ActivePack, bounded_read, regular_path};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::Duration,
};

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Manifest {
    #[serde(default)]
    pub script: Option<serde_json::Value>,
    pub id: String,
    pub version: String,
    #[serde(default)]
    pub content: Vec<String>,
    #[serde(default)]
    pub kind: Vec<String>,
    #[serde(default)]
    pub affects_gameplay: bool,
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
}

#[derive(Clone, Debug)]
pub struct Pack {
    pub path: PathBuf,
    pub aliases: Vec<PathBuf>,
    pub manifest: Manifest,
    pub blocked: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub struct Validation {
    pub ok: bool,
    pub id: String,
    pub version: String,
    pub hash: String,
    pub problems: Vec<serde_json::Value>,
    pub warnings: Vec<serde_json::Value>,
}

pub fn scan(directory: &Path) -> Result<Vec<Pack>> {
    regular_path(directory)?;
    ensure!(
        directory.is_dir(),
        "Choose a folder containing pack folders"
    );
    let entries: Vec<_> = std::fs::read_dir(directory)?.take(1025).collect();
    ensure!(entries.len() <= 1024, "Too many mod folders (maximum 1024)");
    let mut packs = Vec::new();
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if !entry.file_type()?.is_dir() || !path.join("manifest.json").is_file() {
            continue;
        }
        // A broken unrelated package is not evidence for any saved lock.
        // Missing required packs still fail SDK verification during review.
        let Ok(manifest) = bounded_read(&path.join("manifest.json"), 65536)
            .and_then(|bytes| Ok(serde_json::from_slice::<Manifest>(&bytes)?))
        else {
            continue;
        };
        let blocked = editor_addition(&path, &manifest)
            .err()
            .map(|e| e.to_string());
        packs.push(Pack {
            path,
            aliases: Vec::new(),
            manifest,
            blocked,
        });
    }
    packs.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    Ok(packs)
}

pub fn scan_roots(directories: &[PathBuf]) -> Result<Vec<Pack>> {
    scan_roots_with_progress(directories, &|_| {})
}

pub fn scan_roots_with_progress(
    directories: &[PathBuf],
    progress: crate::progress::Reporter<'_>,
) -> Result<Vec<Pack>> {
    ensure!(
        !directories.is_empty() && directories.len() <= 16,
        "Choose 1–16 mod folders"
    );
    let mut result: Vec<Pack> = Vec::new();
    for directory in directories {
        progress(&format!("Scanning mod location: {}", directory.display()));
        for pack in scan(directory)? {
            progress(&format!(
                "Found mod: {} v{}",
                pack.manifest.id, pack.manifest.version
            ));
            if !result.iter().any(|other| other.path == pack.path) {
                result.push(pack);
            }
        }
    }
    ensure!(result.len() <= 1024, "Too many installed packs");
    result.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    Ok(result)
}

impl Pack {
    #[cfg(test)]
    pub fn origin(&self) -> String {
        if let Some(id) = crate::avatars::workshop_id(self) {
            format!("Workshop #{id}")
        } else {
            format!("Local · {}", self.path.display())
        }
    }
}

pub fn verify_lock(sdk: &Path, pack: &Pack, lock: &ActivePack) -> Result<()> {
    ensure!(
        pack.manifest.id == lock.id && pack.manifest.version == lock.version,
        "Expected {} v{}",
        lock.id,
        lock.version
    );
    let validation = validate(sdk, pack)?;
    ensure!(
        validation.hash == lock.hash,
        "The installed files differ from the saved hash for {} v{}",
        lock.id,
        lock.version
    );
    Ok(())
}

// Resolve only saved identities. Never use a newer semver match in place of
// the bytes that the game recorded. Source breaks ties between identical copies.
pub fn locked(packs: &[Pack], active: &[ActivePack], sdk: &Path) -> Vec<Pack> {
    let mut result = Vec::new();
    for lock in active {
        let mut options = packs
            .iter()
            .filter(|p| p.manifest.id == lock.id && p.manifest.version == lock.version)
            .collect::<Vec<_>>();
        options.sort_by_key(|p| {
            crate::avatars::workshop_id(p).unwrap_or_default() != lock.workshop_id
        });
        if let Some(p) = options
            .into_iter()
            .find(|p| verify_lock(sdk, p, lock).is_ok())
        {
            result.push(p.clone());
        }
    }
    result
}

pub fn editor_addition(path: &Path, manifest: &Manifest) -> Result<()> {
    if manifest.script.is_some() || manifest.kind.iter().any(|k| k == "script") {
        ensure!(
            manifest.kind == ["script"]
                && manifest.content.is_empty()
                && manifest.uses_lua()
                && manifest.affects_gameplay,
            "Only standalone Lua gameplay mods can be added. Mixed packs require a new run."
        );
        return Ok(());
    }
    hardware_only(path, manifest)
}

pub fn hardware_only(path: &Path, manifest: &Manifest) -> Result<()> {
    ensure!(
        manifest.kind == ["content"] && manifest.content.iter().any(|c| c == "hardware"),
        "No hardware to add. Scenario-only packs require a new run."
    );
    ensure!(
        manifest
            .content
            .iter()
            .all(|c| ["hardware", "art", "locale", "scenarios"].contains(&c.as_str())),
        "Changes global customer, service or event content; migration has not been validated."
    );
    ensure!(
        manifest.affects_gameplay,
        "Hardware pack must declare affects_gameplay"
    );
    let mut count = 0;
    for (filename, key) in [
        ("hosts.json", "hosts"),
        ("switches.json", "switches"),
        ("cable_managers.json", "cable_managers"),
    ] {
        let file = path.join("hardware").join(filename);
        if !file.exists() {
            continue;
        }
        let json: serde_json::Value =
            serde_json::from_slice(&bounded_read(&file, 32 * 1024 * 1024)?)?;
        let rows = json[key].as_array().context("Invalid hardware rows")?;
        ensure!(rows.len() <= 4096, "Too many hardware rows");
        for row in rows {
            ensure!(
                row.get("overrides").is_none(),
                "Overrides of existing hardware are unsupported"
            );
        }
        count += rows.len();
    }
    ensure!(count > 0, "Pack has no hardware rows");
    Ok(())
}

// Uptime 0.2.2 reports cosmetic cable bends even for unmounted accessories.
// Keep every other rule and the SDK verdict, package identity and hash checks strict.
fn cable_bend_warning(id: &str, w: &serde_json::Value) -> bool {
    id == "com.noryx.rack.utilities"
        && w["rule"] == "manager_too_shallow"
        && w["field"] == "/rack_anchors"
        && w["file"].as_str().is_some_and(|p| {
            p.starts_with("art/models/nx-") && p.ends_with(".pips.json") && !p.contains("..")
        })
}
fn check_findings(checked: &Validation) -> Result<()> {
    let blocked = checked.problems.first().or_else(|| {
        checked
            .warnings
            .iter()
            .find(|w| !cable_bend_warning(&checked.id, w))
    });
    if !checked.ok || blocked.is_some() {
        let detail = blocked
            .map(|v| {
                let field = |key: &str| v[key].as_str().unwrap_or("");
                format!("{} · {} {}", field("file"), field("rule"), field("message"))
                    .chars()
                    .take(360)
                    .collect::<String>()
            })
            .unwrap_or_else(|| "SDK reported a failed check.".to_owned());
        anyhow::bail!(
            "SDK validation blocked {} v{}. {detail}",
            checked.id,
            checked.version
        );
    }
    Ok(())
}
#[test]
fn cable_advisory_requires_a_successful_validation_and_exact_scope() {
    let warning = serde_json::json!({"rule":"manager_too_shallow","field":"/rack_anchors","file":"art/models/nx-ring-1u-default.pips.json"});
    let mut result = Validation {
        ok: true,
        id: "com.noryx.rack.utilities".into(),
        version: "0.3.11".into(),
        hash: String::new(),
        problems: vec![],
        warnings: vec![warning.clone()],
    };
    assert!(check_findings(&result).is_ok());
    result.ok = false;
    assert!(check_findings(&result).is_err());
    result.ok = true;
    result.problems.push(warning);
    assert!(check_findings(&result).is_err());
    result.problems.clear();
    result.id = "other".into();
    assert!(check_findings(&result).is_err());
    result.id = "com.noryx.rack.utilities".into();
    result.warnings.push(serde_json::json!({"rule":"unknown"}));
    assert!(check_findings(&result).is_err());
}
#[test]
#[ignore = "Read-only validation against local Uptime SDK and Workshop"]
fn installed_rack_utilities_validation() -> Result<()> {
    let path = PathBuf::from(std::env::var("NORYX_TEST_WORKSHOP")?).join("3860523027");
    let pack = Pack {
        manifest: serde_json::from_slice(&bounded_read(&path.join("manifest.json"), 65536)?)?,
        path,
        aliases: vec![],
        blocked: None,
    };
    let checked = validate(Path::new(&std::env::var("NORYX_TEST_VALIDATOR")?), &pack)?;
    eprintln!(
        "{} {} · {} advisories",
        checked.id,
        checked.version,
        checked.warnings.len()
    );
    Ok(())
}

fn validate_one(sdk: &Path, pack: &Pack) -> Result<Validation> {
    regular_path(sdk)?;
    let current: Manifest =
        serde_json::from_slice(&bounded_read(&pack.path.join("manifest.json"), 65536)?)?;
    ensure!(
        current == pack.manifest,
        "Manifest changed since scanning; rescan first"
    );
    let mut command = Command::new(sdk);
    command
        .args(["validate"])
        .arg(&pack.path)
        .arg("--json")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .spawn()
        .context("Cannot start Uptime SDK validator")?;
    let mut finished = false;
    for _ in 0..3000 {
        if child.try_wait()?.is_some() {
            finished = true;
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    if !finished {
        let _ = child.kill();
        let _ = child.wait();
        anyhow::bail!("SDK validation timed out after 30 seconds");
    }
    let output = child.wait_with_output()?;
    ensure!(
        output.status.success(),
        "SDK rejected {}: {} {}",
        pack.manifest.id,
        String::from_utf8_lossy(&output.stdout)
            .chars()
            .take(4000)
            .collect::<String>(),
        String::from_utf8_lossy(&output.stderr)
            .chars()
            .take(1000)
            .collect::<String>()
    );
    let checked: Validation =
        serde_json::from_slice(&output.stdout).context("Invalid SDK validation response")?;
    check_findings(&checked)?;
    ensure!(
        checked.id == pack.manifest.id && checked.version == pack.manifest.version,
        "Pack changed since scan; rescan first"
    );
    ensure!(
        checked.hash.starts_with("sha256:") && checked.hash.len() == 71,
        "Invalid SDK hash"
    );
    Ok(checked)
}

pub fn validate(sdk: &Path, pack: &Pack) -> Result<Validation> {
    let checked = validate_one(sdk, pack)?;
    ensure!(pack.aliases.len() <= 8, "Too many aliases");
    for path in &pack.aliases {
        let alias = Pack {
            path: path.clone(),
            aliases: Vec::new(),
            ..pack.clone()
        };
        let other = validate_one(sdk, &alias)?;
        ensure!(
            other.hash == checked.hash,
            "Local and Workshop bytes differ for {}; choose a single mods folder",
            checked.id
        );
    }
    Ok(checked)
}

pub fn active(pack: &Pack, validation: &Validation) -> Result<ActivePack> {
    let mut workshop_id = 0;
    for folder in std::iter::once(&pack.path)
        .chain(pack.aliases.iter())
        .take(9)
    {
        let metadata_path = folder.join("uptime-package.json");
        if !metadata_path.is_file() {
            continue;
        }
        let metadata: serde_json::Value =
            serde_json::from_slice(&bounded_read(&metadata_path, 65536)?)?;
        if let Some(id) = metadata
            .get("workshop_id")
            .and_then(serde_json::Value::as_u64)
        {
            ensure!(
                workshop_id == 0 || workshop_id == id,
                "Conflicting Workshop item IDs"
            );
            workshop_id = id;
        }
    }
    Ok(ActivePack {
        id: validation.id.clone(),
        version: validation.version.clone(),
        hash: validation.hash.clone(),
        affects_gameplay: pack.manifest.affects_gameplay,
        client_required: pack
            .manifest
            .content
            .iter()
            .any(|c| c == "art" || c == "locale"),
        kinds: pack.manifest.kind.clone(),
        workshop_id: crate::avatars::workshop_id(pack).unwrap_or(workshop_id),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_accepts_only_standalone_lua_beside_hardware() {
        let path = Path::new("unused");
        let mut pack: Manifest = serde_json::from_value(serde_json::json!({
            "id":"example.script", "version":"1.0.0", "kind":["script"], "affects_gameplay":true,
            "script":{"runtime":"lua","entry":"logic/main.lua"}
        }))
        .unwrap();
        assert!(editor_addition(path, &pack).is_ok());
        assert!(hardware_only(path, &pack).is_err());
        pack.content.push("scenarios".into());
        assert!(editor_addition(path, &pack).is_err());
        pack.content.clear();
        pack.kind.push("content".into());
        assert!(editor_addition(path, &pack).is_err());
        pack.kind.pop();
        pack.script.as_mut().unwrap()["entry"] = "../main.lua".into();
        assert!(editor_addition(path, &pack).is_err());
        pack.script = None;
        assert!(editor_addition(path, &pack).is_err());
        pack.kind = vec!["content".into()];
        pack.content = vec!["scenarios".into()];
        assert!(editor_addition(path, &pack).is_err());
    }

    #[test]
    fn hardware_bundles_with_optional_scenarios_are_allowed_but_global_content_is_not() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap()
            .join("test-fixtures")
            .join(format!(
                "pack-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        let hardware = path.join("hardware");
        std::fs::create_dir_all(&hardware).unwrap();
        let file = hardware.join("hosts.json");
        std::fs::write(&file, br#"{"hosts":[{"id":"host"}]}"#).unwrap();
        let mut manifest = Manifest {
            script: None,
            id: "com.test.bundle".into(),
            version: "0.1.0".into(),
            kind: vec!["content".into()],
            content: vec!["hardware".into(), "art".into(), "scenarios".into()],
            affects_gameplay: true,
            dependencies: BTreeMap::new(),
        };
        assert!(hardware_only(&path, &manifest).is_ok());
        manifest.content.push("customers".into());
        assert!(hardware_only(&path, &manifest).is_err());
        manifest.content.pop();
        std::fs::write(
            &file,
            br#"{"hosts":[{"id":"host","overrides":"base:model"}]}"#,
        )
        .unwrap();
        assert!(hardware_only(&path, &manifest).is_err());
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(hardware).unwrap();
        std::fs::remove_dir(path).unwrap();
    }
}

pub mod dependencies;
