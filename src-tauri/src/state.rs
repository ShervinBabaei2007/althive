use std::sync::{Arc, Mutex, MutexGuard};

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
}

impl AppState {
    pub fn initialize() -> Result<SharedState, CoreError> {
        let paths = AppPaths::resolve();
        let settings = SettingsStore::load(&paths.settings_path())?;
        let library = GameLibrary::load(&paths.library_path())?;
        let client = RobloxClient::new()?;
        Ok(Arc::new(Self {
            paths,
            settings: Mutex::new(settings),
            library: Mutex::new(library),
            vault: Mutex::new(None),
            client,
        }))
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
