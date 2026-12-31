use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use althive_core::activity_log::ActivityLog;
use althive_core::autoclicker::AutoClicker;
use althive_core::client_settings;
use althive_core::instance::MultiInstanceGuard;
use althive_core::library::GameLibrary;
use althive_core::paths::AppPaths;
use althive_core::roblox::RobloxClient;
use althive_core::settings::{AppSettings, SettingsStore};
use althive_core::vault::Vault;
use althive_core::CoreError;

pub type SharedState = Arc<AppState>;

const AUTO_BACKUP_PREFIX: &str = "althive-backup-";
const AUTO_BACKUP_SUFFIX: &str = ".json";

/// Public summary of automatic backups; never includes backup contents.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoBackupStatus {
    pub folder: String,
    pub last_backup_at: Option<String>,
    pub last_file: Option<String>,
    pub count: usize,
}

pub struct AppState {
    pub paths: AppPaths,
    pub settings: Mutex<SettingsStore>,
    pub library: Mutex<GameLibrary>,
    pub vault: Mutex<Option<Vault>>,
    pub client: RobloxClient,
    pub activity_log: Mutex<ActivityLog>,
    pub autoclicker: AutoClicker,
    instance_guard: Mutex<Option<MultiInstanceGuard>>,
}

impl AppState {
    pub fn initialize() -> Result<SharedState, CoreError> {
        let paths = AppPaths::resolve();
        paths.migrate_legacy_windows_data().map_err(|error| {
            CoreError::Storage(format!("Failed to move saved AltHive data: {error}"))
        })?;
        let settings = SettingsStore::load(&paths.settings_path())?;
        let library = GameLibrary::load(&paths.library_path())?;
        let client = RobloxClient::new()?;
        let activity_log = ActivityLog::load(&paths.activity_log_path());
        let autoclicker = AutoClicker::new();
        autoclicker.configure(
            settings.get().autoclicker_interval_ms,
            settings.get().autoclicker_target,
            settings.get().autoclicker_point_x,
            settings.get().autoclicker_point_y,
            settings.get().autoclicker_duration_seconds,
        )?;
        // Apply a saved custom hotkey first; errors keep the default combo.
        let _ = autoclicker.set_hotkey(&settings.get().shortcuts.toggle_auto_clicker);
        // Best effort; the hotkey simply stays unavailable if Windows refuses it.
        autoclicker.install_hotkey();
        // Best effort at startup; launching and saving settings retry with a visible error.
        let instance_guard = if settings.get().multi_instance {
            MultiInstanceGuard::acquire().ok()
        } else {
            None
        };
        // Re-applies the low-end flags after a Roblox update; errors show when the user saves settings.
        if settings.get().low_end_mode {
            let _ = client_settings::set_low_end_mode(true);
        }
        Ok(Arc::new(Self {
            paths,
            settings: Mutex::new(settings),
            library: Mutex::new(library),
            vault: Mutex::new(None),
            client,
            activity_log: Mutex::new(activity_log),
            autoclicker,
            instance_guard: Mutex::new(instance_guard),
        }))
    }

    /// Saves an encrypted backup to the chosen folder when automatic backups are on.
    pub fn run_auto_backup(&self) -> Result<Option<String>, CoreError> {
        let settings = self.settings_snapshot()?;
        if !settings.auto_backup_enabled || settings.auto_backup_folder.trim().is_empty() {
            return Ok(None);
        }
        let guard = self.lock_vault()?;
        let vault = guard.as_ref().ok_or(CoreError::VaultLocked)?;
        let name = write_auto_backup(
            &vault.export_backup_bytes()?,
            &settings.auto_backup_folder,
            settings.auto_backup_keep,
        )?;
        Ok(Some(name))
    }

    /// Writes a backup now to the configured folder, even if automatic backups are off.
    pub fn backup_now(&self) -> Result<String, CoreError> {
        let settings = self.settings_snapshot()?;
        let folder = settings.auto_backup_folder.trim();
        if folder.is_empty() {
            return Err(CoreError::InvalidInput(
                "Choose a backup folder first".into(),
            ));
        }
        let guard = self.lock_vault()?;
        let vault = guard.as_ref().ok_or(CoreError::VaultLocked)?;
        write_auto_backup(
            &vault.export_backup_bytes()?,
            folder,
            settings.auto_backup_keep,
        )
    }

    pub fn auto_backup_status(&self) -> Result<AutoBackupStatus, CoreError> {
        let settings = self.settings_snapshot()?;
        let folder = settings.auto_backup_folder.trim().to_string();
        let (last_backup_at, last_file, count) = scan_auto_backups(Path::new(&folder));
        Ok(AutoBackupStatus {
            folder,
            last_backup_at,
            last_file,
            count,
        })
    }

    /// Adds a short, non-secret event to the rolling activity log.
    pub fn record_activity(&self, kind: &str, message: &str) {
        if let Ok(mut log) = self.activity_log.lock() {
            let _ = log.record(kind, message);
        }
    }

    /// Takes the Roblox singleton lock so a new client is not blocked.
    pub fn ensure_multi_instance(&self) -> Result<(), CoreError> {
        let mut guard = lock(&self.instance_guard)?;
        if guard.is_none() {
            *guard = Some(MultiInstanceGuard::acquire()?);
        }
        Ok(())
    }

    pub fn release_multi_instance(&self) -> Result<(), CoreError> {
        *lock(&self.instance_guard)? = None;
        Ok(())
    }

    /// Saves settings and keeps the multi-instance lock and Roblox low-end flags in sync.
    pub fn save_settings(&self, settings: AppSettings) -> Result<AppSettings, CoreError> {
        let (multi_was_enabled, low_end_was_enabled) = {
            let current = self.lock_settings()?;
            let current = current.get();
            (current.multi_instance, current.low_end_mode)
        };
        let enable_low_end = settings.low_end_mode;

        if settings.multi_instance {
            self.ensure_multi_instance()?;
        }
        if enable_low_end != low_end_was_enabled {
            client_settings::set_low_end_mode(enable_low_end)?;
        }

        let result = self.lock_settings()?.update(settings);
        match result {
            Ok(updated) => {
                if !updated.multi_instance {
                    self.release_multi_instance()?;
                }
                let _ = self.autoclicker.configure(
                    updated.autoclicker_interval_ms,
                    updated.autoclicker_target,
                    updated.autoclicker_point_x,
                    updated.autoclicker_point_y,
                    updated.autoclicker_duration_seconds,
                );
                let _ = self
                    .autoclicker
                    .set_hotkey(&updated.shortcuts.toggle_auto_clicker);
                Ok(updated)
            }
            Err(error) => {
                if !multi_was_enabled {
                    let _ = self.release_multi_instance();
                }
                if enable_low_end != low_end_was_enabled {
                    let _ = client_settings::set_low_end_mode(low_end_was_enabled);
                }
                Err(error)
            }
        }
    }

    pub fn lock_settings(&self) -> Result<MutexGuard<'_, SettingsStore>, CoreError> {
        lock(&self.settings)
    }

    pub fn lock_library(&self) -> Result<MutexGuard<'_, GameLibrary>, CoreError> {
        lock(&self.library)
    }

    pub fn lock_vault(&self) -> Result<MutexGuard<'_, Option<Vault>>, CoreError> {
        lock(&self.vault)
    }

    pub fn settings_snapshot(&self) -> Result<AppSettings, CoreError> {
        Ok(self.lock_settings()?.get().clone())
    }
}

fn write_auto_backup(bytes: &[u8], folder: &str, keep: u32) -> Result<String, CoreError> {
    let dir = Path::new(folder.trim());
    fs::create_dir_all(dir).map_err(|error| {
        CoreError::Storage(format!("Failed to open the backup folder: {error}"))
    })?;
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S-%3f");
    let name = format!("{AUTO_BACKUP_PREFIX}{stamp}{AUTO_BACKUP_SUFFIX}");
    althive_core::atomic_io::write_private_file(&dir.join(&name), bytes)?;
    prune_auto_backups(dir, keep);
    Ok(name)
}

fn auto_backup_files(dir: &Path) -> Vec<(String, std::path::PathBuf, std::time::SystemTime)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with(AUTO_BACKUP_PREFIX) || !name.ends_with(AUTO_BACKUP_SUFFIX) {
                return None;
            }
            let modified = entry
                .metadata()
                .ok()
                .and_then(|meta| meta.modified().ok())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            Some((name, entry.path(), modified))
        })
        .collect();
    files.sort_by(|left, right| right.0.cmp(&left.0));
    files
}

fn prune_auto_backups(dir: &Path, keep: u32) {
    let keep = keep.max(1) as usize;
    for (_, path, _) in auto_backup_files(dir).into_iter().skip(keep) {
        let _ = fs::remove_file(path);
    }
}

fn scan_auto_backups(dir: &Path) -> (Option<String>, Option<String>, usize) {
    let files = auto_backup_files(dir);
    let count = files.len();
    let Some((name, path, _)) = files.first() else {
        return (None, None, 0);
    };
    let modified = fs::metadata(path)
        .ok()
        .and_then(|meta| meta.modified().ok())
        .map(chrono::DateTime::<chrono::Utc>::from)
        .map(|time| time.to_rfc3339());
    (modified, Some(name.clone()), count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backups_are_pruned_and_scanned() {
        let dir = tempfile::tempdir().unwrap();
        for index in 0..4 {
            let name = format!("{AUTO_BACKUP_PREFIX}000{index}{AUTO_BACKUP_SUFFIX}");
            fs::write(dir.path().join(name), b"backup").unwrap();
        }
        fs::write(dir.path().join("other.json"), b"x").unwrap();
        prune_auto_backups(dir.path(), 2);
        let (_, last, count) = scan_auto_backups(dir.path());
        assert_eq!(count, 2);
        assert_eq!(last.as_deref(), Some("althive-backup-0003.json"));
        assert!(dir.path().join("other.json").exists());
        let written = write_auto_backup(b"data", dir.path().to_str().unwrap(), 2).unwrap();
        assert!(dir.path().join(&written).exists());
        assert_eq!(scan_auto_backups(dir.path()).2, 2);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> Result<MutexGuard<'_, T>, CoreError> {
    mutex
        .lock()
        .map_err(|_| CoreError::Storage("Application state is temporarily unavailable".into()))
}
