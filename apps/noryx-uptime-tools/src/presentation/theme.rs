//! Shared, context-owned appearance and persisted desktop preferences.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Mode {
    #[default]
    System,
    Light,
    Dark,
}

impl Mode {
    pub fn dark(self, appearance: WindowAppearance) -> bool {
        match self {
            Self::Dark => true,
            Self::Light => false,
            Self::System => matches!(
                appearance,
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum RackView {
    Layout,
    #[default]
    Live,
    Scene,
    Design,
}
impl RackView {
    pub const OPTIONS: [(&'static str, Self); 4] = [
        ("Layout", Self::Layout),
        ("Live 3D", Self::Live),
        ("3D only", Self::Scene),
        ("3D Design", Self::Design),
    ];
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct Preferences {
    pub appearance: Mode,
    pub avatars: bool,
    pub game_folder: Option<PathBuf>,
    pub custom_mod_locations: Vec<PathBuf>,
    pub rack_view: RackView,
    pub rack_labels: Option<bool>,
    pub rack_labels_3d: Option<bool>,
    pub rack_interactive: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            appearance: Mode::System,
            avatars: true,
            game_folder: None,
            custom_mod_locations: Vec::new(),
            rack_view: RackView::default(),
            rack_labels: None,
            rack_labels_3d: None,
            rack_interactive: false,
        }
    }
}

impl Preferences {
    pub(super) fn labels_3d(&self) -> bool {
        self.rack_labels_3d.or(self.rack_labels).unwrap_or(true)
    }

    pub fn designer_view(&self) -> RackView {
        if self.rack_interactive && self.rack_view == RackView::Scene {
            RackView::Design
        } else {
            self.rack_view
        }
    }

    pub fn set_designer_view(&mut self, mode: RackView) {
        // Keep settings readable by the RC, which only knows the first three views.
        self.rack_interactive = mode == RackView::Design;
        self.rack_view = if self.rack_interactive {
            RackView::Scene
        } else {
            mode
        };
    }

    fn path() -> Option<PathBuf> {
        super::planner::storage::application_folder()
            .map(|directory| directory.join("settings.json"))
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|path| crate::save::bounded_read(&path, 65536).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        let path =
            Self::path().ok_or_else(|| anyhow::anyhow!("Local settings directory unavailable"))?;
        self.save_to(path)
    }

    pub fn save_to(&self, path: PathBuf) -> Result<()> {
        let directory = path
            .parent()
            .ok_or_else(|| anyhow::anyhow!("Settings directory missing"))?;
        std::fs::create_dir_all(directory)?;
        crate::save::regular_path(directory)?;
        let bytes = serde_json::to_vec_pretty(self)?;
        anyhow::ensure!(
            bytes.len() <= 65536,
            "Preferences exceed the settings size limit"
        );
        let temporary = directory.join(format!("settings-{}.tmp", uuid::Uuid::new_v4()));
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(temporary, path)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ui(pub noryx_ui::Theme);
impl Global for Ui {}
impl std::ops::Deref for Ui {
    type Target = noryx_ui::Theme;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl Ui {
    #[cfg(test)]
    pub fn new(dark: bool) -> Self {
        Self(noryx_ui::Theme::new(dark, noryx_ui::Accent::Blue))
    }
    pub fn install(self, cx: &mut App) {
        cx.set_global(self.0);
        cx.set_global(self);
    }
    pub fn brand(&self, width: f32, notice: Option<AnyElement>) -> Div {
        self.0.brand(width, notice, "Uptime Tools", "")
    }
}

#[cfg(test)]
mod tests {
    use super::{Mode, Preferences, Ui, WindowAppearance};
    use crate::presentation::{ACCENT, BG, BORDER, MUTED, SIDEBAR, SURFACE};

    fn luminance(value: u32) -> f64 {
        [16, 8, 0]
            .into_iter()
            .zip([0.2126, 0.7152, 0.0722])
            .map(|(shift, weight)| {
                let channel = ((value >> shift) & 255) as f64 / 255.;
                let linear = if channel <= 0.04045 {
                    channel / 12.92
                } else {
                    ((channel + 0.055) / 1.055).powf(2.4)
                };
                linear * weight
            })
            .sum()
    }

    #[test]
    fn small_mod_text_and_statuses_retain_readable_contrast_in_both_modes() {
        for dark in [true, false] {
            let ui = Ui::new(dark);
            for (foreground, background) in [
                (MUTED, BG),
                (MUTED, SURFACE),
                (MUTED, 0x2C2C32),
                (0x5BEBA3, 0x042113),
                (0xF59290, 0x290404),
                (0xFFDB7E, 0x352700),
                (if dark { SIDEBAR } else { 0xFFFFFF }, ACCENT),
            ] {
                let a = luminance(ui.resolve(foreground));
                let b = luminance(ui.resolve(background));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(
                    ratio >= 4.5,
                    "Insufficient contrast: {foreground:X}/{background:X} dark={dark}: {ratio}"
                );
            }
            assert_ne!(ui.resolve(BORDER), ui.resolve(BG));
        }
    }

    #[test]
    fn system_mode_tracks_appearance_and_explicit_modes_override_it() {
        assert!(Mode::System.dark(WindowAppearance::Dark));
        assert!(!Mode::System.dark(WindowAppearance::Light));
        assert!(!Mode::Light.dark(WindowAppearance::Dark));
        assert!(Mode::Dark.dark(WindowAppearance::Light));
    }

    #[test]
    fn new_profiles_start_live_and_custom_roots_survive_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut prefs = Preferences::default();
        assert_eq!(prefs.designer_view(), super::RackView::Live);
        prefs.game_folder = Some(dir.path().join("Uptime"));
        prefs.custom_mod_locations.push(dir.path().join("custom"));
        prefs.save_to(path.clone()).unwrap();
        let saved: Preferences = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(prefs.game_folder, saved.game_folder);
        assert_eq!(prefs.custom_mod_locations, saved.custom_mod_locations);
        assert_eq!(saved.designer_view(), super::RackView::Live);
    }

    #[test]
    fn legacy_system_typeface_is_ignored_and_not_written_back() {
        let preferences: Preferences =
            serde_json::from_str(r#"{"appearance":"dark","avatars":false,"typography":"system"}"#)
                .unwrap();
        assert_eq!(preferences.appearance, Mode::Dark);
        assert!(!preferences.avatars);
        assert_eq!(preferences.rack_view, super::RackView::Live);
        for (_, view) in super::RackView::OPTIONS {
            let mut settings = preferences.clone();
            settings.set_designer_view(view);
            settings.rack_labels = Some(false);
            let saved = serde_json::to_string(&settings).unwrap();
            let loaded = serde_json::from_str::<Preferences>(&saved).unwrap();
            assert_eq!(loaded.designer_view(), view);
            assert_eq!(loaded.rack_labels, Some(false));
            assert_ne!(loaded.rack_view, super::RackView::Design);
        }
        assert!(
            !serde_json::to_string(&preferences)
                .unwrap()
                .contains("typography")
        );
        assert_eq!(
            noryx_ui::Theme::new(true, noryx_ui::Accent::Blue).font_family(),
            "Exo 2"
        );
    }
    #[test]
    fn obsolete_column_sizes_do_not_affect_preferences() {
        let preferences: Preferences = serde_json::from_str(
            r#"{"savegames_width":460,"snapshots_width":220,"appearance":"light"}"#,
        )
        .unwrap();
        assert_eq!(preferences.appearance, Mode::Light);
        assert!(preferences.avatars);
        assert!(
            !serde_json::to_string(&preferences)
                .unwrap()
                .contains("width")
        );
    }
}
