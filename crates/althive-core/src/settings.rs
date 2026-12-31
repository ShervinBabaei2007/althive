use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::atomic_io;
use crate::autoclicker::{self, AutoClickerTarget};
use crate::error::CoreError;
use crate::library::LibraryGame;
use crate::shortcut::{self, ShortcutScope};
use crate::validation;

pub const SUPPORTED_LANGUAGES: &[&str] = &["en", "de", "es", "pt", "fr"];
pub const AUTO_BACKUP_KEEP_OPTIONS: std::ops::RangeInclusive<u32> = 1..=50;
pub const MAX_SETTINGS_PATH_CHARS: usize = 1024;
pub const MIN_REFRESH_SECONDS: u32 = 1;
pub const MAX_REFRESH_SECONDS: u32 = 60;
/// Accepted idle values for auto-lock in minutes; 0 disables auto-lock.
pub const AUTO_LOCK_MINUTES_OPTIONS: &[u32] = &[0, 5, 15, 30];
pub const DEFAULT_AUTO_LOCK_MINUTES: u32 = 15;
pub const MAX_SKIPPED_VERSION_CHARS: usize = 64;
pub const ACCENT_PRESETS: &[&str] = &["amber", "blue", "green", "violet"];
pub const DENSITY_OPTIONS: &[&str] = &["comfortable", "compact"];
pub const TEXT_SIZE_OPTIONS: &[&str] = &["normal", "large"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    System,
    Dark,
    Light,
}

/// Key combos for in-app actions and the global auto clicker toggle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Keybindings {
    pub command_palette: String,
    pub search_accounts: String,
    pub lock_vault: String,
    pub show_shortcuts: String,
    #[serde(rename = "toggleAutoClicker", alias = "toggleAutoclicker")]
    pub toggle_auto_clicker: String,
}

impl Default for Keybindings {
    fn default() -> Self {
        Self {
            command_palette: "Mod+K".into(),
            search_accounts: "Mod+F".into(),
            lock_vault: "Mod+L".into(),
            show_shortcuts: "?".into(),
            toggle_auto_clicker: "Ctrl+Alt+C".into(),
        }
    }
}

impl Keybindings {
    /// Normalizes each binding and resets invalid or conflicting ones to defaults.
    pub fn sanitized(mut self) -> Self {
        let defaults = Self::default();
        let fix = |value: &str, fallback: &str, scope: ShortcutScope| {
            shortcut::normalize(value, scope).unwrap_or_else(|_| fallback.to_string())
        };
        self.command_palette = fix(
            &self.command_palette,
            &defaults.command_palette,
            ShortcutScope::InApp,
        );
        self.search_accounts = fix(
            &self.search_accounts,
            &defaults.search_accounts,
            ShortcutScope::InApp,
        );
        self.lock_vault = fix(&self.lock_vault, &defaults.lock_vault, ShortcutScope::InApp);
        self.show_shortcuts = fix(
            &self.show_shortcuts,
            &defaults.show_shortcuts,
            ShortcutScope::InApp,
        );
        self.toggle_auto_clicker = fix(
            &self.toggle_auto_clicker,
            &defaults.toggle_auto_clicker,
            ShortcutScope::Global,
        );

        let in_app = [
            &self.command_palette,
            &self.search_accounts,
            &self.lock_vault,
            &self.show_shortcuts,
        ];
        let unique = (0..in_app.len())
            .all(|left| (left + 1..in_app.len()).all(|right| in_app[left] != in_app[right]));
        if !unique {
            self.command_palette = defaults.command_palette;
            self.search_accounts = defaults.search_accounts;
            self.lock_vault = defaults.lock_vault;
            self.show_shortcuts = defaults.show_shortcuts;
        }
        self
    }

    /// Validates user-submitted bindings before they are persisted.
    pub fn validate(&self) -> Result<(), CoreError> {
        let normalized = [
            shortcut::normalize(&self.command_palette, ShortcutScope::InApp)?,
            shortcut::normalize(&self.search_accounts, ShortcutScope::InApp)?,
            shortcut::normalize(&self.lock_vault, ShortcutScope::InApp)?,
            shortcut::normalize(&self.show_shortcuts, ShortcutScope::InApp)?,
        ];
        shortcut::normalize(&self.toggle_auto_clicker, ShortcutScope::Global)?;
        let unique = (0..normalized.len()).all(|left| {
            (left + 1..normalized.len()).all(|right| normalized[left] != normalized[right])
        });
        if !unique {
            return Err(CoreError::InvalidInput(
                "Each shortcut must use different keys".into(),
            ));
        }
        Ok(())
    }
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
    /// Last app version this computer ran, used to show what changed after an update.
    pub last_seen_version: String,
    /// Onboarding: the no-login "Open in Roblox" path has been used once.
    pub no_login_played: bool,
    pub last_played_game: Option<LastPlayedGame>,
    /// Appearance: accent preset name, layout density, text size, high contrast.
    pub accent: String,
    pub density: String,
    pub text_size: String,
    pub high_contrast: bool,
    /// Auto clicker delay between clicks, where the clicks land, and the auto-stop timer.
    pub autoclicker_interval_ms: u32,
    pub autoclicker_target: AutoClickerTarget,
    /// Click point: percent for a point inside each window, pixels for a fixed screen point.
    pub autoclicker_point_x: u32,
    pub autoclicker_point_y: u32,
    /// Seconds before the clicker stops by itself; 0 means no timer.
    pub autoclicker_duration_seconds: u32,
    /// User-chosen keyboard shortcuts.
    pub shortcuts: Keybindings,
    /// Clear the system clipboard after a new account key is saved.
    pub clear_clipboard_after_save: bool,
    /// Automatic encrypted backups to a folder the user chooses.
    pub auto_backup_enabled: bool,
    pub auto_backup_folder: String,
    pub auto_backup_keep: u32,
    /// Optional tray icon; off by default.
    pub tray_enabled: bool,
    pub start_minimized: bool,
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
            last_seen_version: String::new(),
            no_login_played: false,
            last_played_game: None,
            accent: "amber".into(),
            density: "comfortable".into(),
            text_size: "normal".into(),
            high_contrast: false,
            autoclicker_interval_ms: autoclicker::DEFAULT_INTERVAL_MS,
            autoclicker_target: AutoClickerTarget::default(),
            autoclicker_point_x: autoclicker::DEFAULT_POINT_PERCENT,
            autoclicker_point_y: autoclicker::DEFAULT_POINT_PERCENT,
            autoclicker_duration_seconds: 0,
            shortcuts: Keybindings::default(),
            clear_clipboard_after_save: false,
            auto_backup_enabled: false,
            auto_backup_folder: String::new(),
            auto_backup_keep: 10,
            tray_enabled: false,
            start_minimized: false,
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
        if self.last_seen_version.chars().count() > MAX_SKIPPED_VERSION_CHARS
            || self
                .last_seen_version
                .chars()
                .any(|character| character.is_control())
        {
            self.last_seen_version.clear();
        }
        if let Some(last) = &self.last_played_game {
            if LastPlayedGame::new(last.universe_id, last.place_id, &last.name, last.user_id)
                .is_err()
            {
                self.last_played_game = None;
            }
        }
        if !ACCENT_PRESETS.contains(&self.accent.as_str()) {
            self.accent = "amber".into();
        }
        if !DENSITY_OPTIONS.contains(&self.density.as_str()) {
            self.density = "comfortable".into();
        }
        if !TEXT_SIZE_OPTIONS.contains(&self.text_size.as_str()) {
            self.text_size = "normal".into();
        }
        self.autoclicker_interval_ms = autoclicker::clamp_interval(self.autoclicker_interval_ms);
        self.autoclicker_point_x =
            autoclicker::clamp_point(self.autoclicker_target, self.autoclicker_point_x);
        self.autoclicker_point_y =
            autoclicker::clamp_point(self.autoclicker_target, self.autoclicker_point_y);
        self.autoclicker_duration_seconds =
            autoclicker::clamp_duration(self.autoclicker_duration_seconds);
        self.shortcuts = self.shortcuts.sanitized();
        self.auto_backup_folder = self
            .auto_backup_folder
            .chars()
            .filter(|character| !character.is_control())
            .take(MAX_SETTINGS_PATH_CHARS)
            .collect::<String>()
            .trim()
            .to_string();
        self.auto_backup_keep = if AUTO_BACKUP_KEEP_OPTIONS.contains(&self.auto_backup_keep) {
            self.auto_backup_keep
        } else {
            AUTO_BACKUP_KEEP_OPTIONS.end().to_owned()
        };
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
        if self.last_seen_version.chars().count() > MAX_SKIPPED_VERSION_CHARS
            || self
                .last_seen_version
                .chars()
                .any(|character| character.is_control())
        {
            return Err(CoreError::InvalidInput(
                "The last seen version is not valid".into(),
            ));
        }
        if let Some(last) = &self.last_played_game {
            LastPlayedGame::new(last.universe_id, last.place_id, &last.name, last.user_id)?;
        }
        if !ACCENT_PRESETS.contains(&self.accent.as_str()) {
            return Err(CoreError::InvalidInput(
                "The selected accent color is not supported".into(),
            ));
        }
        if !DENSITY_OPTIONS.contains(&self.density.as_str()) {
            return Err(CoreError::InvalidInput(
                "The selected layout density is not supported".into(),
            ));
        }
        if !TEXT_SIZE_OPTIONS.contains(&self.text_size.as_str()) {
            return Err(CoreError::InvalidInput(
                "The selected text size is not supported".into(),
            ));
        }
        if !(autoclicker::MIN_INTERVAL_MS..=autoclicker::MAX_INTERVAL_MS)
            .contains(&self.autoclicker_interval_ms)
        {
            return Err(CoreError::InvalidInput(format!(
                "The auto clicker interval must be between {} and {} milliseconds",
                autoclicker::MIN_INTERVAL_MS,
                autoclicker::MAX_INTERVAL_MS
            )));
        }
        if let Some(limit) = self.autoclicker_target.point_limit() {
            if self.autoclicker_point_x > limit || self.autoclicker_point_y > limit {
                return Err(CoreError::InvalidInput(format!(
                    "The auto clicker click point must be between 0 and {limit}"
                )));
            }
        }
        if self.autoclicker_duration_seconds > autoclicker::MAX_DURATION_SECONDS {
            return Err(CoreError::InvalidInput(format!(
                "The auto clicker timer must be 0 or up to {} seconds",
                autoclicker::MAX_DURATION_SECONDS
            )));
        }
        self.shortcuts.validate()?;
        if self.auto_backup_folder.chars().count() > MAX_SETTINGS_PATH_CHARS
            || self.auto_backup_folder.chars().any(char::is_control)
        {
            return Err(CoreError::InvalidInput(
                "The backup folder path is not valid".into(),
            ));
        }
        if self.auto_backup_enabled && self.auto_backup_folder.trim().is_empty() {
            return Err(CoreError::InvalidInput(
                "Choose a folder for automatic backups".into(),
            ));
        }
        if !AUTO_BACKUP_KEEP_OPTIONS.contains(&self.auto_backup_keep) {
            return Err(CoreError::InvalidInput(
                "Keep between 1 and 50 automatic backups".into(),
            ));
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
            last_seen_version: format!("v{}", env!("CARGO_PKG_VERSION")),
            no_login_played: true,
            last_played_game: Some(LastPlayedGame {
                universe_id: 500,
                place_id: 201,
                name: "Alpha Fixture".into(),
                user_id: 1001,
            }),
            accent: "blue".into(),
            density: "compact".into(),
            text_size: "large".into(),
            high_contrast: true,
            autoclicker_interval_ms: 250,
            autoclicker_target: AutoClickerTarget::ScreenCenter,
            autoclicker_point_x: 640,
            autoclicker_point_y: 360,
            autoclicker_duration_seconds: 30,
            shortcuts: Keybindings {
                command_palette: "Mod+P".into(),
                search_accounts: "Mod+Shift+F".into(),
                lock_vault: "Mod+Shift+L".into(),
                show_shortcuts: "F1".into(),
                toggle_auto_clicker: "Ctrl+Shift+X".into(),
            },
            clear_clipboard_after_save: true,
            auto_backup_enabled: true,
            auto_backup_folder: "/tmp/althive-backups".into(),
            auto_backup_keep: 5,
            tray_enabled: true,
            start_minimized: true,
        }
    }

    #[test]
    fn auto_backup_folder_and_keep_are_validated() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = SettingsStore::load(&dir.path().join("settings.json")).unwrap();
        let base = AppSettings::default();
        let enabled_without_folder = AppSettings {
            auto_backup_enabled: true,
            ..base.clone()
        };
        assert!(matches!(
            store.update(enabled_without_folder),
            Err(CoreError::InvalidInput(_))
        ));
        let bad_keep = AppSettings {
            auto_backup_keep: 0,
            ..base.clone()
        };
        assert!(matches!(
            store.update(bad_keep),
            Err(CoreError::InvalidInput(_))
        ));
        let saved = store
            .update(AppSettings {
                auto_backup_enabled: true,
                auto_backup_folder: "/tmp/althive-backups".into(),
                auto_backup_keep: 3,
                tray_enabled: true,
                start_minimized: true,
                clear_clipboard_after_save: true,
                ..base
            })
            .unwrap();
        assert!(saved.auto_backup_enabled);
        assert_eq!(saved.auto_backup_keep, 3);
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
                language: "xx".into(),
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
        assert!(loaded.last_seen_version.is_empty());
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
    fn invalid_or_duplicate_shortcuts_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = SettingsStore::load(&dir.path().join("settings.json")).unwrap();
        let base = AppSettings::default();

        let bad_binding = AppSettings {
            shortcuts: Keybindings {
                command_palette: "K".into(),
                ..base.shortcuts.clone()
            },
            ..base.clone()
        };
        assert!(matches!(
            store.update(bad_binding),
            Err(CoreError::InvalidInput(_))
        ));

        let duplicate = AppSettings {
            shortcuts: Keybindings {
                command_palette: "Mod+F".into(),
                search_accounts: "Mod+F".into(),
                ..base.shortcuts.clone()
            },
            ..base.clone()
        };
        assert!(matches!(
            store.update(duplicate),
            Err(CoreError::InvalidInput(_))
        ));

        let bad_global = AppSettings {
            shortcuts: Keybindings {
                toggle_auto_clicker: "C".into(),
                ..base.shortcuts.clone()
            },
            ..base
        };
        assert!(matches!(
            store.update(bad_global),
            Err(CoreError::InvalidInput(_))
        ));
    }

    #[test]
    fn autoclicker_point_and_timer_are_validated_and_sanitized() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = SettingsStore::load(&dir.path().join("settings.json")).unwrap();
        let base = AppSettings::default();

        let bad_window_point = AppSettings {
            autoclicker_target: AutoClickerTarget::RobloxWindowsPoint,
            autoclicker_point_x: 101,
            ..base.clone()
        };
        assert!(matches!(
            store.update(bad_window_point),
            Err(CoreError::InvalidInput(_))
        ));

        let bad_screen_point = AppSettings {
            autoclicker_target: AutoClickerTarget::ScreenPoint,
            autoclicker_point_y: autoclicker::MAX_SCREEN_POINT + 1,
            ..base.clone()
        };
        assert!(matches!(
            store.update(bad_screen_point),
            Err(CoreError::InvalidInput(_))
        ));

        let bad_timer = AppSettings {
            autoclicker_duration_seconds: autoclicker::MAX_DURATION_SECONDS + 1,
            ..base.clone()
        };
        assert!(matches!(
            store.update(bad_timer),
            Err(CoreError::InvalidInput(_))
        ));

        let saved = store
            .update(AppSettings {
                autoclicker_target: AutoClickerTarget::RobloxWindowsPoint,
                autoclicker_point_x: 60,
                autoclicker_point_y: 80,
                autoclicker_duration_seconds: 30,
                ..base
            })
            .unwrap();
        assert_eq!(saved.autoclicker_point_x, 60);
        assert_eq!(saved.autoclicker_point_y, 80);
        assert_eq!(saved.autoclicker_duration_seconds, 30);
    }

    #[test]
    fn broken_shortcuts_on_disk_fall_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(
            &path,
            br#"{"shortcuts": {"commandPalette": "", "searchAccounts": "Mod+K", "lockVault": "Mod+K", "showShortcuts": "Mod+K", "toggleAutoClicker": "???"}}"#,
        )
        .unwrap();
        let store = SettingsStore::load(&path).unwrap();
        assert_eq!(store.get().shortcuts, Keybindings::default());
    }

    #[test]
    fn shortcuts_serialize_with_frontend_field_names() {
        let value = serde_json::to_value(Keybindings::default()).unwrap();
        assert_eq!(value["toggleAutoClicker"], "Ctrl+Alt+C");
        assert!(value.get("toggleAutoclicker").is_none());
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
