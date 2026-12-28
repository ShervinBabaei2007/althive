use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::atomic_io;
use crate::error::CoreError;
use crate::validation;

pub const SUPPORTED_LANGUAGES: &[&str] = &["en", "de"];
pub const MIN_REFRESH_SECONDS: u32 = 1;
pub const MAX_REFRESH_SECONDS: u32 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    System,
    Dark,
    Light,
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

    #[test]
    fn missing_settings_use_defaults_and_updates_persist() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut store = SettingsStore::load(&path).unwrap();
        assert_eq!(store.get(), &AppSettings::default());
        assert!(!path.exists());

        let updated = AppSettings {
            theme: ThemePreference::Dark,
            language: "de".into(),
            launcher_command: "/usr/bin/sober".into(),
            confirm_before_launch: false,
            reduced_motion: true,
            client_refresh_seconds: 5,
            multi_instance: true,
            low_end_mode: true,
        };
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
    fn invalid_values_are_rejected_when_updating() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = SettingsStore::load(&dir.path().join("settings.json")).unwrap();
        let bad_refresh = AppSettings {
            client_refresh_seconds: 0,
            ..AppSettings::default()
        };
        assert!(matches!(
            store.update(bad_refresh),
            Err(CoreError::InvalidInput(_))
        ));
        let bad_launcher = AppSettings {
            launcher_command: "bad\npath".into(),
            ..AppSettings::default()
        };
        assert!(matches!(
            store.update(bad_launcher),
            Err(CoreError::InvalidInput(_))
        ));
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
