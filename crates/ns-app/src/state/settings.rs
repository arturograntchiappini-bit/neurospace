//! Remembered choices: last vault, theme, transparency and text size (`app.json`).

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Smallest text size factor.
pub const MIN_ZOOM: f32 = 0.75;
/// Largest text size factor.
pub const MAX_ZOOM: f32 = 2.0;
/// One step of the text size keys and menu entries.
pub const ZOOM_STEP: f32 = 0.1;
/// Most vaults the recent list keeps.
pub const MAX_RECENT: usize = 8;

/// Which theme the user asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    /// Follow the operating system.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// The contents of `app.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The vault to reopen at start.
    pub last_vault: Option<PathBuf>,
    /// The chosen theme.
    pub theme: ThemeChoice,
    /// Draw every panel fully opaque.
    pub reduce_transparency: bool,
    /// Do not animate: the graph layout runs to rest at once.
    pub reduce_motion: bool,
    /// Text size factor, 0.75 to 2.0.
    pub zoom: f32,
    /// Vaults opened before, most recent first, at most `MAX_RECENT`.
    pub recent_vaults: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            last_vault: None,
            theme: ThemeChoice::System,
            reduce_transparency: false,
            reduce_motion: false,
            zoom: 1.0,
            recent_vaults: Vec::new(),
        }
    }
}

impl Settings {
    /// Reads `path`. A missing file gives the defaults and `None`; an unreadable or invalid
    /// file gives the defaults and the reason, so the caller can tell the user.
    pub fn load(path: &Path) -> (Settings, Option<String>) {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return (Settings::default(), None);
            }
            Err(error) => return (Settings::default(), Some(error.to_string())),
        };
        match serde_json::from_str::<Settings>(&text) {
            Ok(mut settings) => {
                settings.zoom = clamp_zoom(settings.zoom);
                (settings, None)
            }
            Err(error) => (Settings::default(), Some(error.to_string())),
        }
    }

    /// Puts `path` first in the recent list, without duplicates, within `MAX_RECENT`.
    pub fn remember_vault(&mut self, path: PathBuf) {
        self.recent_vaults.retain(|known| *known != path);
        self.recent_vaults.insert(0, path);
        self.recent_vaults.truncate(MAX_RECENT);
    }

    /// Takes `path` out of the recent list.
    pub fn forget_vault(&mut self, path: &Path) {
        self.recent_vaults.retain(|known| known != path);
        if self.last_vault.as_deref() == Some(path) {
            self.last_vault = None;
        }
    }

    /// Writes `path` through a temporary file, creating the parent folder.
    ///
    /// # Errors
    /// Any I/O error of creating the folder, writing or renaming.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("json.tmp");
        let mut file = fs::File::create(&temporary)?;
        file.write_all(&serde_json::to_vec_pretty(self)?)?;
        // Without this a crash right after the rename can leave an empty `app.json`.
        file.sync_all()?;
        fs::rename(&temporary, path)
    }

    /// Changes the text size by `delta`, in tenths, within the allowed range.
    pub fn step_zoom(&mut self, delta: f32) {
        self.zoom = clamp_zoom(((self.zoom + delta) * 10.0).round() / 10.0);
    }
}

fn clamp_zoom(zoom: f32) -> f32 {
    if zoom.is_nan() {
        return 1.0;
    }
    zoom.clamp(MIN_ZOOM, MAX_ZOOM)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_return_defaults_when_file_missing_or_invalid() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.json");
        assert_eq!(Settings::load(&path).0, Settings::default());
        fs::write(&path, "not json").unwrap();
        assert_eq!(Settings::load(&path).0, Settings::default());
        fs::write(&path, r#"{"zoom": "x"}"#).unwrap();
        assert_eq!(Settings::load(&path).0, Settings::default());
    }

    #[test]
    fn should_clamp_zoom_when_out_of_range() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.json");
        fs::write(&path, r#"{"zoom": 9.0}"#).unwrap();
        assert_eq!(Settings::load(&path).0.zoom, 2.0);
        fs::write(&path, r#"{"zoom": 0.1}"#).unwrap();
        assert_eq!(Settings::load(&path).0.zoom, 0.75);
    }

    #[test]
    fn should_round_trip_when_saved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("app.json");
        let settings = Settings {
            last_vault: Some(PathBuf::from("some/vault")),
            theme: ThemeChoice::Dark,
            reduce_transparency: true,
            reduce_motion: true,
            zoom: 1.5,
            recent_vaults: vec![PathBuf::from("a")],
        };
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path).0, settings);
        assert!(!path.with_extension("json.tmp").exists());
    }

    #[test]
    fn should_keep_motion_on_when_an_older_file_has_no_motion_setting() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.json");
        fs::write(
            &path,
            r#"{"theme": "dark", "reduce_transparency": true, "zoom": 1.5}"#,
        )
        .unwrap();
        let (settings, _) = Settings::load(&path);
        assert!(!settings.reduce_motion);
        assert_eq!(settings.theme, ThemeChoice::Dark);
    }

    #[test]
    fn should_step_zoom_in_tenths_within_range() {
        let mut settings = Settings::default();
        settings.step_zoom(ZOOM_STEP);
        settings.step_zoom(ZOOM_STEP);
        assert_eq!(settings.zoom, 1.2);
        settings.zoom = 0.8;
        settings.step_zoom(-ZOOM_STEP);
        settings.step_zoom(-ZOOM_STEP);
        assert_eq!(settings.zoom, 0.75);
        settings.zoom = 2.0;
        settings.step_zoom(ZOOM_STEP);
        assert_eq!(settings.zoom, 2.0);
    }

    #[test]
    fn should_remember_recent_vaults_most_recent_first_without_duplicates_capped_at_8() {
        let mut settings = Settings::default();
        for n in 0..10 {
            settings.remember_vault(PathBuf::from(format!("v{n}")));
        }
        settings.remember_vault(PathBuf::from("v5"));
        assert_eq!(settings.recent_vaults.len(), MAX_RECENT);
        assert_eq!(settings.recent_vaults[0], PathBuf::from("v5"));
        assert_eq!(settings.recent_vaults[1], PathBuf::from("v9"));
        let fives = settings.recent_vaults.iter().filter(|p| p.ends_with("v5"));
        assert_eq!(fives.count(), 1);
        assert!(!settings.recent_vaults.contains(&PathBuf::from("v0")));
    }

    #[test]
    fn should_forget_a_vault_from_the_recent_list() {
        let mut settings = Settings::default();
        settings.remember_vault(PathBuf::from("a"));
        settings.remember_vault(PathBuf::from("b"));
        settings.forget_vault(Path::new("a"));
        assert_eq!(settings.recent_vaults, vec![PathBuf::from("b")]);
    }

    #[test]
    fn should_load_an_old_file_without_recent_vaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.json");
        fs::write(&path, r#"{"theme": "light", "zoom": 1.2}"#).unwrap();
        let (settings, why) = Settings::load(&path);
        assert!(settings.recent_vaults.is_empty());
        assert_eq!(settings.theme, ThemeChoice::Light);
        assert_eq!(why, None);
    }

    #[test]
    fn should_report_why_an_existing_file_is_unusable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.json");
        assert_eq!(Settings::load(&path).1, None);
        fs::write(&path, "not json").unwrap();
        let (settings, why) = Settings::load(&path);
        assert_eq!(settings, Settings::default());
        assert!(why.is_some());
    }
}
