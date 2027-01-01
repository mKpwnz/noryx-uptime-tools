//! Read-only discovery of Steam libraries, Uptime and save files. Resolve Steam directory aliases before checking individual files.
use crate::save::{bounded_read, regular_path};
use anyhow::{Result, ensure};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::SystemTime,
};

const APP_ID: &str = "4813880";

#[derive(Debug, Default, serde::Serialize)]
pub struct Discovery {
    pub game: Option<PathBuf>,
    pub sdk: Option<PathBuf>,
    pub mods: Vec<PathBuf>,
    // Remember missing roots too, so installing the first mod only needs a refresh.
    #[serde(skip)]
    pub mod_candidates: Vec<PathBuf>,
    pub saves_dir: PathBuf,
    pub saves: Vec<SaveEntry>,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct SaveEntry {
    pub path: PathBuf,
    pub label: String,
    pub modified_secs: u64,
    pub name: String,
    pub thread_id: String,
    pub thread_name: String,
    pub scenario: String,
    pub site: String,
    pub cash: Option<f64>,
    pub day: Option<u64>,
    pub modded: Option<bool>,
    pub customer_count: Option<u64>,
}

fn vdf_field(text: &str, field: &str) -> Vec<String> {
    let mut result = Vec::new();
    for line in text.lines().take(16384) {
        let tokens: Vec<_> = line.split('"').take(6).collect();
        if tokens.len() >= 4 && tokens[1].eq_ignore_ascii_case(field) {
            result.push(tokens[3].replace("\\\\", "\\"));
        }
    }
    result
}

#[cfg(windows)]
fn registry_steam() -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::*;
    let key: Vec<u16> = "Software\\Valve\\Steam\0".encode_utf16().collect();
    let name: Vec<u16> = "SteamPath\0".encode_utf16().collect();
    let mut data = [0u16; 32768];
    let mut bytes = std::mem::size_of_val(&data) as u32;
    // SAFETY: registry output is bounded by the fixed buffer and decoded only on success.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            data.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != 0 {
        return None;
    }
    let end = data.iter().position(|v| *v == 0)?;
    Some(PathBuf::from(String::from_utf16_lossy(&data[..end])))
}

impl Discovery {
    pub fn select_game(&mut self, path: &Path) -> bool {
        if !path.is_absolute() {
            return false;
        }
        let Ok(game) = path.canonicalize() else {
            return false;
        };
        let sdk = crate::platform::validator(&game);
        if !crate::platform::game_present(&game) || !sdk.is_file() {
            return false;
        }
        self.game = Some(game);
        self.sdk = Some(sdk);
        true
    }
}

fn steam_directory(path: PathBuf) -> PathBuf {
    #[cfg(unix)]
    if let Ok(resolved) = path.canonicalize() {
        return resolved;
    }
    path
}

fn from_libraries_with_progress(
    roots: &[PathBuf],
    additional: impl FnOnce() -> Vec<PathBuf>,
    appdata: &Path,
    progress: crate::progress::Reporter<'_>,
) -> Discovery {
    let saves_dir = appdata.join("Uptime/saves");
    let mut found = Discovery {
        saves_dir: saves_dir.clone(),
        ..Discovery::default()
    };
    let local = appdata.join("Uptime/mods");
    found.mod_candidates.push(local.clone());
    if local.is_dir() {
        found.mods.push(local);
    }
    // Never let an additional Steam root or a leftover game directory
    // displace an installation recognized in the original Steam libraries.
    let mut seen = BTreeSet::new();
    let mut candidates = Vec::new();
    scan_libraries(roots, &mut found, &mut seen, &mut candidates);
    if found.game.is_none() {
        scan_libraries(&additional(), &mut found, &mut seen, &mut candidates);
    }
    if found.game.is_none() {
        for game in candidates {
            if found.select_game(&game) {
                break;
            }
        }
    }
    crate::progress::phase(
        progress,
        "library",
        "Reading snapshots and their thread metadata",
    );
    found.saves = list_saves(&saves_dir).unwrap_or_default();
    found
}

fn scan_libraries(
    roots: &[PathBuf],
    found: &mut Discovery,
    seen: &mut BTreeSet<PathBuf>,
    candidates: &mut Vec<PathBuf>,
) {
    let mut libraries: BTreeSet<PathBuf> = roots.iter().cloned().collect();
    for root in roots.iter().take(64) {
        for directory in ["steamapps", "config"] {
            let filename = steam_directory(root.join(directory)).join("libraryfolders.vdf");
            if let Ok(raw) = bounded_read(&filename, 1024 * 1024)
                && let Ok(text) = String::from_utf8(raw)
            {
                libraries.extend(
                    vdf_field(&text, "path")
                        .into_iter()
                        .take(64)
                        .map(PathBuf::from)
                        .filter(|path| path.is_absolute()),
                );
            }
        }
    }
    for library in libraries.into_iter().take(128) {
        let apps = steam_directory(library.join("steamapps"));
        #[cfg(windows)]
        let key = PathBuf::from(apps.to_string_lossy().to_lowercase());
        #[cfg(not(windows))]
        let key = apps.clone();
        if !seen.insert(key) {
            continue;
        }
        let workshop = apps.join("workshop/content").join(APP_ID);
        found.mod_candidates.push(workshop.clone());
        if workshop.is_dir() {
            found.mods.push(workshop);
        }
        if found.game.is_some() {
            continue;
        }
        let manifest = apps.join(format!("appmanifest_{APP_ID}.acf"));
        if cfg!(target_os = "linux") && matches!(manifest.try_exists(), Ok(false)) {
            candidates.push(apps.join("common/Uptime"));
            continue;
        }
        let Ok(raw) = bounded_read(&manifest, 1024 * 1024) else {
            continue;
        };
        let Ok(text) = String::from_utf8(raw) else {
            continue;
        };
        let Some(folder) = vdf_field(&text, "installdir").into_iter().next() else {
            continue;
        };
        if !matches!(
            Path::new(&folder).components().next(),
            Some(std::path::Component::Normal(_))
        ) || folder.contains(['/', '\\', ':'])
        {
            continue;
        }
        found.select_game(&apps.join("common").join(folder));
    }
}

pub fn detect() -> Discovery {
    detect_with_progress(&|_| {})
}

pub fn detect_with_progress(progress: crate::progress::Reporter<'_>) -> Discovery {
    crate::progress::phase(
        progress,
        "discover",
        "Detecting Steam libraries and the Uptime installation",
    );
    let roots = crate::platform::steam_roots();
    #[cfg(windows)]
    let mut roots = roots;
    #[cfg(windows)]
    if let Some(root) = registry_steam() {
        roots.push(root);
    }
    #[cfg(windows)]
    for name in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(path) = std::env::var_os(name) {
            roots.push(PathBuf::from(path).join("Steam"));
        }
    }
    #[cfg(windows)]
    for drive in b'A'..=b'Z' {
        for folder in ["Steam", "SteamLibrary", "Games/Steam"] {
            let path = PathBuf::from(format!("{}:/{folder}", drive as char));
            if path.is_dir() {
                roots.push(path);
            }
        }
    }
    let appdata = crate::platform::data_home();
    let roots: Vec<_> = roots
        .into_iter()
        .filter_map(|path| path.canonicalize().ok())
        .collect();
    #[cfg(target_os = "linux")]
    let additional = crate::platform::additional_steam_roots;
    #[cfg(not(target_os = "linux"))]
    let additional = Vec::new;
    from_libraries_with_progress(&roots, additional, &appdata, progress)
}

fn beta_root(path: &Path) -> Option<&Path> {
    path.ancestors()
        .skip(1)
        .take(4)
        .find(|p| p.ends_with("branches/beta"))
}
impl SaveEntry {
    pub fn run_key(&self) -> String {
        if beta_root(&self.path).is_some() {
            format!("beta:{}", self.thread_id)
        } else if self.thread_id.starts_with("beta:") || self.thread_id.starts_with("stable:") {
            format!("stable:{}", self.thread_id)
        } else {
            self.thread_id.clone()
        }
    }
}
pub fn list_saves(directory: &Path) -> Result<Vec<SaveEntry>> {
    regular_path(directory)?;
    let threads = read_json(&directory.join("threads.json"));
    let mut beta_threads = None;
    let mut queue = vec![(directory.to_owned(), 0)];
    let mut result = Vec::new();
    for cursor in 0..128 {
        let Some((folder, depth)) = queue.get(cursor).cloned() else {
            break;
        };
        let entries: Vec<_> = std::fs::read_dir(folder)?.take(4097).collect();
        ensure!(entries.len() <= 4096, "Too many save entries");
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if regular_path(&path).is_err() {
                continue;
            }
            if entry.file_type()?.is_dir() && depth < 3 {
                ensure!(queue.len() < 128, "Too many save subfolders");
                queue.push((path, depth + 1));
            } else if entry.file_type()?.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("save"))
            {
                ensure!(result.len() < 4096, "Too many saves");
                let metadata = entry.metadata()?;
                let modified_secs = metadata
                    .modified()?
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let relative = path.strip_prefix(directory).unwrap_or(&path);
                let label = format!(
                    "{}  ({:.1} KiB)",
                    relative.display(),
                    metadata.len() as f64 / 1024.0
                );
                let index: &serde_json::Value = if let Some(root) = beta_root(&path) {
                    beta_threads.get_or_insert_with(|| read_json(&root.join("threads.json")))
                } else {
                    &threads
                };
                result.push(describe(path, label, modified_secs, index));
            }
        }
    }
    result.sort_by(|a, b| {
        b.modified_secs
            .cmp(&a.modified_secs)
            .then(a.path.cmp(&b.path))
    });
    Ok(result)
}

fn read_json(path: &Path) -> serde_json::Value {
    bounded_read(path, 1024 * 1024)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn string(value: &serde_json::Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

pub fn describe(
    path: PathBuf,
    label: String,
    modified_secs: u64,
    threads: &serde_json::Value,
) -> SaveEntry {
    let metadata = read_json(&path.with_extension("meta.json"));
    let modified_secs = metadata["saved_at"]
        .as_u64()
        .filter(|value| *value > 0)
        .or_else(|| {
            metadata["saved_at"]
                .as_str()
                .and_then(|text| chrono::DateTime::parse_from_rfc3339(text).ok())
                .and_then(|date| u64::try_from(date.timestamp()).ok())
        })
        .unwrap_or(modified_secs);
    let name = string(&metadata, "note")
        .or_else(|| metadata["day"].as_u64().map(|day| format!("Day {day}")))
        .or_else(|| string(&metadata, "slot"))
        .unwrap_or_else(|| {
            path.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
    let thread_id = string(&metadata, "thread_id").unwrap_or_else(|| {
        format!(
            "legacy:{}",
            path.parent().unwrap_or(Path::new("")).display()
        )
    });
    let thread = &threads["threads"][&thread_id];
    let scenario = string(&metadata, "scenario_title")
        .or_else(|| string(&metadata, "scenario_id"))
        .unwrap_or_else(|| "Unknown scenario".into());
    let thread_name = string(thread, "name").unwrap_or_else(|| {
        if thread_id.starts_with("legacy:") {
            "Ungrouped saves".into()
        } else {
            scenario.clone()
        }
    });
    let thread_name = if beta_root(&path).is_some() {
        format!("[BETA] {thread_name}")
    } else {
        thread_name
    };
    SaveEntry {
        path,
        label,
        modified_secs,
        name,
        thread_id,
        thread_name,
        scenario,
        site: string(&metadata, "site").unwrap_or_else(|| "Unknown location".into()),
        cash: metadata["cash"].as_f64(),
        day: metadata["day"].as_u64(),
        modded: None,
        customer_count: metadata["customers"]
            .as_u64()
            .or_else(|| metadata["customer_count"].as_u64()),
    }
}

pub fn external_save(path: PathBuf) -> SaveEntry {
    let modified_secs = std::fs::metadata(&path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|m| m.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let threads = if let Some(root) = beta_root(&path) {
        read_json(&root.join("threads.json"))
    } else {
        path.ancestors()
            .skip(1)
            .take(5)
            .map(|p| read_json(&p.join("threads.json")))
            .find(|j| j["threads"].is_object())
            .unwrap_or_default()
    };
    describe(path, "External save".into(), modified_secs, &threads)
}

#[test]
fn separate_beta_library() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let beta = temp.path().join("branches/beta");
    std::fs::create_dir_all(&beta)?;
    for (root, name) in [(temp.path(), "Standard"), (beta.as_path(), "Other")] {
        std::fs::write(
            root.join("threads.json"),
            serde_json::json!({"threads":{"same":{"name":name}}}).to_string(),
        )?;
        std::fs::write(root.join("test.save"), [])?;
        std::fs::write(root.join("test.meta.json"), r#"{"thread_id":"same"}"#)?;
    }
    let entries = list_saves(temp.path())?;
    let groups = crate::library::groups(&entries);
    assert_eq!(groups.len(), 2);
    assert!(
        groups
            .iter()
            .any(|g| g.name == "Standard" && g.id == "same" && g.count == 1)
    );
    let entry = external_save(beta.join("test.save"));
    assert_eq!(entry.thread_id, "same");
    assert_eq!(entry.thread_name, "[BETA] Other");
    assert!(
        groups
            .iter()
            .any(|g| g.name == entry.thread_name && g.id == entry.run_key() && g.count == 1)
    );
    std::fs::write(beta.join("threads.json"), "{}")?;
    assert_eq!(
        external_save(beta.join("test.save")).thread_name,
        "[BETA] Unknown scenario"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_steam_library_and_preferred_game() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().canonicalize()?;
        let steam = root.join("steam");
        let external = root.join("Mounted Library");
        let apps = external.join("steamapps");
        std::fs::create_dir_all(steam.join("config"))?;
        std::fs::create_dir_all(&apps)?;
        #[cfg(unix)]
        let referred = {
            let alias = root.join("steam-alias");
            std::os::unix::fs::symlink(&external, &alias)?;
            alias
        };
        #[cfg(windows)]
        let referred = external.clone();
        std::fs::write(
            steam.join("config/libraryfolders.vdf"),
            format!(
                r#""Path" "{}""#,
                referred
                    .display()
                    .to_string()
                    .replace('\\', "/")
                    .trim_start_matches("//?/")
            ),
        )?;
        std::fs::write(
            apps.join(format!("appmanifest_{APP_ID}.acf")),
            r#""InstallDir" "Uptime""#,
        )?;
        let game = apps.join("common/Uptime");
        let custom = root.join("Other installation");
        for path in [&game, &custom] {
            let sdk = crate::platform::validator(path);
            std::fs::create_dir_all(sdk.parent().unwrap())?;
            std::fs::write(sdk, [])?;
            let frontend = path.join(if cfg!(windows) {
                "Uptime.exe"
            } else if cfg!(target_os = "macos") {
                "Uptime.app/Contents/MacOS/Uptime"
            } else {
                "Uptime.x86_64"
            });
            std::fs::create_dir_all(frontend.parent().unwrap())?;
            std::fs::write(frontend, [])?;
        }
        let detect =
            || from_libraries_with_progress(std::slice::from_ref(&steam), Vec::new, &root, &|_| {});
        let mut result = detect();
        assert_eq!(result.game, Some(game.canonicalize()?));
        assert!(!result.select_game(&root));
        assert_eq!(result.game, Some(game.canonicalize()?));
        assert!(result.select_game(&custom));
        assert_eq!(result.sdk, Some(crate::platform::validator(&custom)));
        #[cfg(target_os = "linux")]
        {
            std::fs::remove_file(apps.join(format!("appmanifest_{APP_ID}.acf")))?;
            assert_eq!(detect().game, Some(game.canonicalize()?));
        }
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn registered_installation_wins_before_looking_for_fallbacks() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let stale = root.join("a-stale");
        let primary = root.join("z-primary");
        let extra = root.join("b-extra");
        for library in [&stale, &primary, &extra] {
            let apps = library.join("steamapps");
            let game = apps.join("common/Uptime");
            std::fs::create_dir_all(game.join("ModSDK/bin"))?;
            std::fs::write(game.join("Uptime.x86_64"), [])?;
            std::fs::write(crate::platform::validator(&game), [])?;
            if library != &stale {
                std::fs::write(
                    apps.join(format!("appmanifest_{APP_ID}.acf")),
                    r#""installdir" "Uptime""#,
                )?;
            }
        }
        for roots in [
            [stale.clone(), primary.clone()],
            [primary.clone(), stale.clone()],
        ] {
            let result = from_libraries_with_progress(
                &roots,
                || panic!("existing installation must win"),
                root,
                &|_| {},
            );
            assert_eq!(result.game, Some(primary.join("steamapps/common/Uptime")));
        }
        let result = from_libraries_with_progress(&[stale], || vec![extra.clone()], root, &|_| {});
        assert_eq!(result.game, Some(extra.join("steamapps/common/Uptime")));
        Ok(())
    }

    #[test]
    fn steam_vdf_paths_decode_backslashes_and_ignore_other_fields() {
        let text =
            "\"libraryfolders\"\n{\n\t\"path\" \"D:\\\\Games\\\\Steam\"\n\"label\" \"Other\"\n}";
        assert_eq!(vdf_field(text, "path"), vec!["D:\\Games\\Steam"]);
        assert!(vdf_field(text, "installdir").is_empty());
    }
}

#[cfg(test)]
mod saved_date_tests {
    #[test]
    fn original_saved_timestamp_is_preferred_over_file_copy_time() {
        let directory = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-fixtures")
            .join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&directory).unwrap();
        let directory = directory.canonicalize().unwrap();
        let source = directory.join("source.save");
        std::fs::write(&source, b"fixture").unwrap();
        std::fs::write(
            source.with_extension("meta.json"),
            br#"{"saved_at":1787652312,"scenario_title":"Synthetic","customers":0}"#,
        )
        .unwrap();
        let entry = super::describe(
            source.clone(),
            "fixture".into(),
            9999999999,
            &serde_json::Value::Null,
        );
        assert_eq!(entry.modified_secs, 1787652312);
        assert_eq!(entry.customer_count, Some(0));
        std::fs::write(
            source.with_extension("meta.json"),
            br#"{"saved_at":"invalid"}"#,
        )
        .unwrap();
        let entry = super::describe(source, "fixture".into(), 42, &serde_json::Value::Null);
        assert_eq!(entry.modified_secs, 42);
        assert_eq!(entry.customer_count, None);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
