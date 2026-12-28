use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::atomic_io;
use crate::error::CoreError;
use crate::library::LibraryGame;
use crate::validation;

pub const SUPPORTED_LANGUAGES: &[&str] = &["en", "de"];
pub const MIN_REFRESH_SECONDS: u32 = 1;
pub const MAX_REFRESH_SECONDS: u32 = 60;
/// Accepted idle values for auto-lock in minutes; 0 disables auto-lock.
pub const AUTO_LOCK_MINUTES_OPTIONS: &[u32] = &[0, 5, 15, 30];
pub const DEFAULT_AUTO_LOCK_MINUTES: u32 = 15;
pub const MAX_SKIPPED_VERSION_CHARS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    System,
    Dark,
    Light,
}

/// The last game launched with Play again; identifiers only, never secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastPlayedGame {
    pub universe_id: i64,
    pub place_id: i64,
    pub name: String,
    pub user_id: i64,
}

impl LastPlayedGame {
    pub fn new(
        universe_id: i64,
        place_id: i64,
        name: &str,
        user_id: i64,
    ) -> Result<Self, CoreError> {
        let game = LibraryGame::new(universe_id, place_id, name)?;
        Ok(Self {
            universe_id: game.universe_id,
            place_id: game.place_id,
            name: game.name,
            user_id: validation::validate_user_id(user_id)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub theme: ThemePreference,
    pub language: String,
    pub launcher_command: String,
    pub confirm_before_launch: bool,
    pub reduced_motion: bool,
    pub client_refresh_seconds: u32,
    pub multi_instance: bool,
    pub low_end_mode: bool,
    /// Hides technical panels (game IDs, server options, raw diagnostics).
    pub simple_mode: bool,
    /// Idle minutes before the vault locks; 0 disables auto-lock.
    pub auto_lock_minutes: u32,
    pub lock_on_minimize: bool,
    pub check_updates: bool,
    /// Version the user chose not to be reminded about again.
    pub skipped_update_version: String,
    /// Onboarding: the no-login "Open in Roblox" path has been used once.
    pub no_login_played: bool,
    pub last_played_game: Option<LastPlayedGame>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemePreference::System,
            language: "en".into(),
            launcher_command: String::new(),
            confirm_before_launch: true,
            reduced_motion: false,
            client_refresh_seconds: 2,
            multi_instance: false,
            low_end_mode: false,
            simple_mode: true,
            auto_lock_minutes: DEFAULT_AUTO_LOCK_MINUTES,
            lock_on_minimize: false,
            check_updates: true,
            skipped_update_version: String::new(),
            no_login_played: false,
            last_played_game: None,
        }
    }
}

impl AppSettings {
    /// Normalizes tolerant values loaded from disk.
    pub fn sanitized(mut self) -> Self {
        if !SUPPORTED_LANGUAGES.contains(&self.language.as_str()) {
            self.language = "en".into();
        }
        self.client_refresh_seconds = self
            .client_refresh_seconds
            .clamp(MIN_REFRESH_SECONDS, MAX_REFRESH_SECONDS);
        match validation::normalize_runner_command(&self.launcher_command) {
            Ok(Some(value)) => self.launcher_command = value,
            _ => self.launcher_command.clear(),
        }
        if !AUTO_LOCK_MINUTES_OPTIONS.contains(&self.auto_lock_minutes) {
            self.auto_lock_minutes = DEFAULT_AUTO_LOCK_MINUTES;
        }
        if self.skipped_update_version.chars().count() > MAX_SKIPPED_VERSION_CHARS {
            self.skipped_update_version.clear();
        }
        if let Some(last) = &self.last_played_game {
            if LastPlayedGame::new(last.universe_id, last.place_id, &last.name, last.user_id)
                .is_err()
            {
                self.last_played_game = None;
            }
        }
        self
    }

    /// Validates settings submitted by the user before persisting them.
    pub fn validate(&self) -> Result<(), CoreError> {
        if !SUPPORTED_LANGUAGES.contains(&self.language.as_str()) {
            return Err(CoreError::InvalidInput(
                "The selected language is not supported".into(),
            ));
        }
        if !(MIN_REFRESH_SECONDS..=MAX_REFRESH_SECONDS).contains(&self.client_refresh_seconds) {
            return Err(CoreError::InvalidInput(format!(
                "The refresh interval must be between {MIN_REFRESH_SECONDS} and {MAX_REFRESH_SECONDS} seconds"
            )));
        }
        validation::normalize_runner_command(&self.launcher_command)?;
        if !AUTO_LOCK_MINUTES_OPTIONS.contains(&self.auto_lock_minutes) {
            return Err(CoreError::InvalidInput(
                "Auto-lock must be off, 5, 15, or 30 minutes".into(),
            ));
        }
        if self.skipped_update_version.chars().count() > MAX_SKIPPED_VERSION_CHARS
            || self
                .skipped_update_version
                .chars()
                .any(|character| character.is_control())
        {
            return Err(CoreError::InvalidInput(
                "The skipped update version is not valid".into(),
            ));
        }
        if let Some(last) = &self.last_played_game {
            LastPlayedGame::new(last.universe_id, last.place_id, &last.name, last.user_id)?;
        }
        Ok(())
    }
}

pub struct SettingsStore {
    path: PathBuf,
    settings: AppSettings,
}

impl SettingsStore {
    pub fn load(path: &Path) -> Result<Self, CoreError> {
        if !path.exists() {
            return Ok(Self {
                path: path.to_path_buf(),
                settings: AppSettings::default(),
            });
        }
        let primary = read_settings(path);
        let settings = match primary {
            Ok(settings) => settings,
            Err(error) => {
                let backup = atomic_io::backup_path_for(path);
                match read_settings(&backup) {
                    Ok(settings) => settings,
                    Err(_) => return Err(error),
                }
            }
        };
        Ok(Self {
            path: path.to_path_buf(),
            settings,
        })
    }

    pub fn get(&self) -> &AppSettings {
        &self.settings
    }

    pub fn update(&mut self, settings: AppSettings) -> Result<AppSettings, CoreError> {
        settings.validate()?;
        let settings = settings.sanitized();
        let bytes = serde_json::to_vec_pretty(&settings)
            .map_err(|_| CoreError::Storage("Failed to serialize settings".into()))?;
        atomic_io::rotate_backup(&self.path)?;
        atomic_io::write_private_file(&self.path, &bytes)?;
        self.settings = settings.clone();
        Ok(settings)
    }
}

fn read_settings(path: &Path) -> Result<AppSettings, CoreError> {
    let data = fs::read(path)
        .map_err(|error| CoreError::Storage(format!("Failed to read settings: {error}")))?;
    let settings: AppSettings = serde_json::from_slice(&data)
        .map_err(|_| CoreError::Parse("The settings file is damaged".into()))?;
    Ok(settings.sanitized())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_settings() -> AppSettings {
        AppSettings {
            theme: ThemePreference::Dark,
            language: "de".into(),
            launcher_command: "/usr/bin/sober".into(),
            confirm_before_launch: false,
            reduced_motion: true,
            client_refresh_seconds: 5,
            multi_instance: true,
            low_end_mode: true,
            simple_mode: false,
            auto_lock_minutes: 30,
            lock_on_minimize: true,
            check_updates: false,
            skipped_update_version: "0.14.0".into(),
            no_login_played: true,
            last_played_game: Some(LastPlayedGame {
                universe_id: 500,
                place_id: 201,
                name: "Alpha Fixture".into(),
                user_id: 1001,
            }),
        }
    }

    #[test]
    fn missing_settings_use_defaults_and_updates_persist() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut store = SettingsStore::load(&path).unwrap();
        let defaults = AppSettings::default();
        assert_eq!(store.get(), &defaults);
        assert!(!path.exists());

        let updated = full_settings();
        store.update(updated.clone()).unwrap();
        let reloaded = SettingsStore::load(&path).unwrap();
        assert_eq!(reloaded.get(), &updated);

        store
            .update(AppSettings {
                language: "fr".into(),
                ..updated.clone()
            })
            .unwrap_err();
        assert_eq!(store.get(), &updated);
    }

    #[test]
    fn old_settings_files_receive_new_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        // A 0.12.x settings file without the 0.13 fields.
        fs::write(
            &path,
            br#"{"theme": "dark", "language": "de", "clientRefreshSeconds": 7}"#,
        )
        .unwrap();
        let store = SettingsStore::load(&path).unwrap();
        let loaded = store.get();
        assert_eq!(loaded.theme, ThemePreference::Dark);
        assert_eq!(loaded.language, "de");
        assert_eq!(loaded.client_refresh_seconds, 7);
        assert!(loaded.simple_mode);
        assert_eq!(loaded.auto_lock_minutes, DEFAULT_AUTO_LOCK_MINUTES);
        assert!(loaded.check_updates);
        assert!(loaded.last_played_game.is_none());
    }

    #[test]
    fn invalid_values_are_rejected_when_updating() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = SettingsStore::load(&dir.path().join("settings.json")).unwrap();
        let base = full_settings();
        let bad_refresh = AppSettings {
            client_refresh_seconds: 0,
            ..base.clone()
        };
        assert!(matches!(
            store.update(bad_refresh),
            Err(CoreError::InvalidInput(_))
        ));
        let bad_launcher = AppSettings {
            launcher_command: "bad\npath".into(),
            ..base.clone()
        };
        assert!(matches!(
            store.update(bad_launcher),
            Err(CoreError::InvalidInput(_))
        ));
        let bad_auto_lock = AppSettings {
            auto_lock_minutes: 7,
            ..base.clone()
        };
        assert!(matches!(
            store.update(bad_auto_lock),
            Err(CoreError::InvalidInput(_))
        ));
        let bad_last_played = AppSettings {
            last_played_game: Some(LastPlayedGame {
                universe_id: 0,
                place_id: 0,
                name: "x".into(),
                user_id: 0,
            }),
            ..base.clone()
        };
        assert!(matches!(
            store.update(bad_last_played),
            Err(CoreError::InvalidInput(_))
        ));
    }

    #[test]
    fn damaged_values_on_disk_fall_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let long_version = "a".repeat(MAX_SKIPPED_VERSION_CHARS + 1);
        fs::write(
            &path,
            format!(
                r#"{{"autoLockMinutes": 7, "skippedUpdateVersion": "{long_version}", "lastPlayedGame": {{"universeId": 0, "placeId": 0, "name": "", "userId": 0}}}}"#
            )
            .as_bytes(),
        )
        .unwrap();
        let store = SettingsStore::load(&path).unwrap();
        let loaded = store.get();
        assert_eq!(loaded.auto_lock_minutes, DEFAULT_AUTO_LOCK_MINUTES);
        assert!(loaded.skipped_update_version.is_empty());
        assert!(loaded.last_played_game.is_none());
    }

    #[test]
    fn damaged_primary_recovers_from_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut store = SettingsStore::load(&path).unwrap();
        store
            .update(AppSettings {
                theme: ThemePreference::Light,
                ..AppSettings::default()
            })
            .unwrap();
        store
            .update(AppSettings {
                theme: ThemePreference::Dark,
                ..AppSettings::default()
            })
            .unwrap();
        fs::write(&path, b"not json").unwrap();

        let recovered = SettingsStore::load(&path).unwrap();
        assert_eq!(recovered.get().theme, ThemePreference::Light);
    }

    #[test]
    fn unknown_language_on_disk_falls_back_to_english() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(
            &path,
            br#"{"language": "xx", "clientRefreshSeconds": 500, "unknown": true}"#,
        )
        .unwrap();
        let store = SettingsStore::load(&path).unwrap();
        assert_eq!(store.get().language, "en");
        assert_eq!(store.get().client_refresh_seconds, MAX_REFRESH_SECONDS);
    }
}
