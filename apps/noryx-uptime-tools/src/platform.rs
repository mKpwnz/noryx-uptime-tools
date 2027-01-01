//! Desktop platform definitions. macOS paths/backends are prepared, not release-certified.
use std::path::{Path, PathBuf};
mod display;
pub use display::display_path;
#[cfg(target_os = "linux")]
pub(crate) mod launcher;

#[derive(Clone, Copy)]
pub enum DesktopOs {
    Windows,
    Linux,
    MacOs,
}
pub fn host() -> DesktopOs {
    match std::env::consts::OS {
        "windows" => DesktopOs::Windows,
        "macos" => DesktopOs::MacOs,
        _ => DesktopOs::Linux,
    }
}
struct Layout {
    label: &'static str,
    data: &'static str,
    cache: &'static str,
    validator: &'static str,
    runners: &'static [&'static str],
    frontends: &'static [&'static str],
    steam: &'static [&'static str],
}
fn layout(os: DesktopOs) -> Layout {
    match os {
        DesktopOs::Windows => Layout {
            label: "Windows 64-bit",
            data: "AppData/Roaming",
            cache: "AppData/Local",
            validator: "ModSDK/bin/uptime-mod.exe",
            runners: &["bin/x86_64-pc-windows-gnu/sim-runner.exe"],
            frontends: &["Uptime.exe"],
            steam: &[],
        },
        DesktopOs::Linux => Layout {
            label: "Linux 64-bit",
            data: ".local/share",
            cache: ".cache",
            validator: "ModSDK/bin/uptime-mod",
            runners: &[
                "bin/x86_64-unknown-linux-gnu/sim-runner",
                "bin/x86_64-unknown-linux-musl/sim-runner",
                "bin/sim-runner",
                "sim-runner",
            ],
            frontends: &["Uptime", "Uptime.x86_64", "uptime"],
            steam: &[
                ".steam/steam",
                ".local/share/Steam",
                ".var/app/com.valvesoftware.Steam/.local/share/Steam",
            ],
        },
        DesktopOs::MacOs => Layout {
            label: "macOS",
            data: "Library/Application Support",
            cache: "Library/Caches",
            validator: "ModSDK/bin/uptime-mod",
            runners: &[
                "Uptime.app/Contents/MacOS/bin/aarch64-apple-darwin/sim-runner",
                "Uptime.app/Contents/MacOS/bin/x86_64-apple-darwin/sim-runner",
                "Contents/MacOS/bin/aarch64-apple-darwin/sim-runner",
                "Contents/MacOS/bin/x86_64-apple-darwin/sim-runner",
                "bin/aarch64-apple-darwin/sim-runner",
                "bin/x86_64-apple-darwin/sim-runner",
                "Contents/MacOS/sim-runner",
            ],
            frontends: &["Uptime.app/Contents/MacOS/Uptime", "Contents/MacOS/Uptime"],
            steam: &["Library/Application Support/Steam"],
        },
    }
}
fn home() -> PathBuf {
    PathBuf::from(
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .unwrap_or_default(),
    )
}
pub fn data_home() -> PathBuf {
    if let Some(path) = std::env::var_os("APPDATA") {
        return PathBuf::from(path);
    }
    if matches!(host(), DesktopOs::Linux)
        && let Some(path) = std::env::var_os("XDG_DATA_HOME")
    {
        return PathBuf::from(path);
    }
    home().join(layout(host()).data)
}
pub fn cache_home() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("LOCALAPPDATA") {
        return Some(PathBuf::from(path));
    }
    if matches!(host(), DesktopOs::Linux)
        && let Some(path) = std::env::var_os("XDG_CACHE_HOME")
    {
        return Some(PathBuf::from(path));
    }
    Some(home().join(layout(host()).cache))
}
pub fn validator(game: &Path) -> PathBuf {
    game.join(layout(host()).validator)
}
pub fn runner(game: &Path) -> PathBuf {
    runner_for(game, host(), std::env::consts::ARCH)
}
fn runner_for(game: &Path, os: DesktopOs, architecture: &str) -> PathBuf {
    let paths = layout(os).runners;
    let target = if architecture == "x86_64" {
        "x86_64-apple-darwin"
    } else {
        "aarch64-apple-darwin"
    };
    let candidates = paths.iter().filter(|name| {
        !matches!(os, DesktopOs::MacOs) || !name.contains("-apple-darwin/") || name.contains(target)
    });
    let fallback = candidates.clone().next().unwrap_or(&paths[0]);
    candidates
        .map(|name| game.join(name))
        .find(|path| path.is_file())
        .unwrap_or_else(|| game.join(fallback))
}
pub fn game_present(game: &Path) -> bool {
    layout(host())
        .frontends
        .iter()
        .any(|name| game.join(name).is_file())
}
pub fn steam_roots() -> Vec<PathBuf> {
    layout(host())
        .steam
        .iter()
        .map(|name| home().join(name))
        .collect()
}

#[cfg(target_os = "linux")]
pub fn additional_steam_roots() -> Vec<PathBuf> {
    let home = home();
    [
        home.join(".steam/root"),
        home.join(".steam/debian-installation"),
        home.join(".var/app/com.valvesoftware.Steam/.steam/steam"),
        data_home().join("Steam"),
    ]
    .into_iter()
    .filter_map(|path| path.canonicalize().ok())
    .collect()
}
pub fn platform_label() -> &'static str {
    layout(host()).label
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_layouts_keep_macos_separate_from_linux() {
        let mac = layout(DesktopOs::MacOs);
        assert_eq!(mac.data, "Library/Application Support");
        assert_eq!(mac.cache, "Library/Caches");
        assert!(
            mac.runners
                .iter()
                .all(|p| !p.contains("linux") && !p.ends_with(".exe"))
        );
        assert_eq!(
            layout(DesktopOs::Windows).validator,
            "ModSDK/bin/uptime-mod.exe"
        );
        assert_eq!(layout(DesktopOs::Linux).validator, "ModSDK/bin/uptime-mod");
    }
}

#[cfg(test)]
mod macos_runner_tests {
    use super::*;

    fn root() -> PathBuf {
        let parent = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/macos-runner-tests");
        std::fs::create_dir_all(&parent).unwrap();
        let root = parent
            .canonicalize()
            .unwrap()
            .join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&root).unwrap();
        root
    }
    fn clean(root: &Path) {
        let parent = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/macos-runner-tests")
            .canonicalize()
            .unwrap();
        assert_eq!(root.parent(), Some(parent.as_path()));
        assert!(
            root.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .parse::<uuid::Uuid>()
                .is_ok()
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    fn file(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"synthetic path fixture; never executed").unwrap();
    }
    #[test]
    fn bundle_install_bundle_root_and_legacy_layout_resolve_native_architecture() {
        let root = root();
        for (index, bundle) in ["Uptime.app/Contents/MacOS", "Contents/MacOS", ""]
            .into_iter()
            .enumerate()
        {
            let game = root.join(format!(
                "case-{index}/Library/Application Support/Steam/steamapps/common/Uptime"
            ));
            let arm = game
                .join(bundle)
                .join("bin/aarch64-apple-darwin/sim-runner");
            let intel = game.join(bundle).join("bin/x86_64-apple-darwin/sim-runner");
            file(&arm);
            file(&intel);
            assert_eq!(runner_for(&game, DesktopOs::MacOs, "aarch64"), arm);
            assert_eq!(runner_for(&game, DesktopOs::MacOs, "x86_64"), intel);
        }
        clean(&root);
    }
    #[test]
    fn missing_native_macos_runner_never_selects_the_other_architecture() {
        let root = root();
        let arm = root.join("Uptime.app/Contents/MacOS/bin/aarch64-apple-darwin/sim-runner");
        file(&arm);
        let intel = runner_for(&root, DesktopOs::MacOs, "x86_64");
        assert_ne!(intel, arm);
        assert!(!intel.exists());
        let legacy = root.join("Contents/MacOS/sim-runner");
        file(&legacy);
        assert_eq!(runner_for(&root, DesktopOs::MacOs, "x86_64"), legacy);
        clean(&root);
    }
}
