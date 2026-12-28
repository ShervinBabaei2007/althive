use std::sync::{Arc, Mutex, MutexGuard};

use althive_core::instance::MultiInstanceGuard;
use althive_core::library::GameLibrary;
use althive_core::paths::AppPaths;
use althive_core::roblox::RobloxClient;
use althive_core::settings::{AppSettings, SettingsStore};
use althive_core::vault::Vault;
use althive_core::CoreError;

pub type SharedState = Arc<AppState>;

pub struct AppState {
    pub paths: AppPaths,
    pub settings: Mutex<SettingsStore>,
    pub library: Mutex<GameLibrary>,
    pub vault: Mutex<Option<Vault>>,
    pub client: RobloxClient,
    instance_guard: Mutex<Option<MultiInstanceGuard>>,
}

impl AppState {
    pub fn initialize() -> Result<SharedState, CoreError> {
        let paths = AppPaths::resolve();
        let settings = SettingsStore::load(&paths.settings_path())?;
        let library = GameLibrary::load(&paths.library_path())?;
        let client = RobloxClient::new()?;
        // Best effort at startup; launching and saving settings retry with a visible error.
        let instance_guard = if settings.get().multi_instance {
            MultiInstanceGuard::acquire().ok()
        } else {
            None
        };
        Ok(Arc::new(Self {
            paths,
            settings: Mutex::new(settings),
            library: Mutex::new(library),
            vault: Mutex::new(None),
            client,
            instance_guard: Mutex::new(instance_guard),
        }))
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

    /// Saves settings and keeps the multi-instance lock in sync with the new value.
    pub fn save_settings(&self, settings: AppSettings) -> Result<AppSettings, CoreError> {
        let was_enabled = self.lock_settings()?.get().multi_instance;
        if settings.multi_instance {
            self.ensure_multi_instance()?;
        }
        let result = self.lock_settings()?.update(settings);
        match result {
            Ok(updated) => {
                if !updated.multi_instance {
                    self.release_multi_instance()?;
                }
                Ok(updated)
            }
            Err(error) => {
                if !was_enabled {
                    let _ = self.release_multi_instance();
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

fn lock<T>(mutex: &Mutex<T>) -> Result<MutexGuard<'_, T>, CoreError> {
    mutex
        .lock()
        .map_err(|_| CoreError::Storage("Application state is temporarily unavailable".into()))
}
