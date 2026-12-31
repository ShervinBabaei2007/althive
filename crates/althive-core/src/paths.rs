use std::env;
use std::io;
use std::path::PathBuf;

#[cfg(any(target_os = "windows", test))]
const LEGACY_DATA_FILES: &[&str] = &[
    "vault.json",
    "vault.json.bak",
    "library.json",
    "library.json.bak",
    "activity.json",
];

/// Filesystem locations used by AltHive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl AppPaths {
    /// Resolves platform-standard paths, honoring `ALTHIVE_DATA_DIR` for portable installs.
    pub fn resolve() -> Self {
        if let Some(base) = env_path("ALTHIVE_DATA_DIR") {
            return Self::rooted(base);
        }

        Self {
            config_dir: platform_config_dir(),
            data_dir: platform_data_dir(),
            cache_dir: platform_cache_dir(),
        }
    }

    pub fn rooted(base: PathBuf) -> Self {
        Self {
            config_dir: base.clone(),
            data_dir: base.clone(),
            cache_dir: base.join("cache"),
        }
    }

    pub fn vault_path(&self) -> PathBuf {
        self.data_dir.join("vault.json")
    }

    pub fn settings_path(&self) -> PathBuf {
        self.config_dir.join("settings.json")
    }

    pub fn library_path(&self) -> PathBuf {
        self.data_dir.join("library.json")
    }

    pub fn activity_log_path(&self) -> PathBuf {
        self.data_dir.join("activity.json")
    }

    /// Moves saved data out of the old Windows install folder on first start.
    pub fn migrate_legacy_windows_data(&self) -> io::Result<()> {
        #[cfg(target_os = "windows")]
        {
            if env_path("ALTHIVE_DATA_DIR").is_some() {
                return Ok(());
            }
            let Some(legacy) = env_path("LOCALAPPDATA").map(|dir| dir.join("AltHive")) else {
                return Ok(());
            };
            migrate_data_files(&legacy, &self.data_dir)?;
        }
        Ok(())
    }
}

/// Moves each known data file to `to` when the destination has no copy yet.
#[cfg(any(target_os = "windows", test))]
fn migrate_data_files(from: &std::path::Path, to: &std::path::Path) -> io::Result<()> {
    if from == to || !from.is_dir() {
        return Ok(());
    }
    for name in LEGACY_DATA_FILES {
        let source = from.join(name);
        let target = to.join(name);
        if !source.is_file() || target.exists() {
            continue;
        }
        std::fs::create_dir_all(to)?;
        move_file(&source, &target)?;
    }
    Ok(())
}

#[cfg(any(target_os = "windows", test))]
fn move_file(source: &std::path::Path, target: &std::path::Path) -> io::Result<()> {
    if std::fs::rename(source, target).is_ok() {
        return Ok(());
    }
    // Copy through a temporary name so a failure never leaves a half-written file.
    let temp = target.with_extension("migrating");
    std::fs::copy(source, &temp)?;
    if let Err(error) = std::fs::rename(&temp, target) {
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }
    let _ = std::fs::remove_file(source);
    Ok(())
}

fn env_path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn home_dir() -> PathBuf {
    env_path("HOME")
        .or_else(|| env_path("USERPROFILE"))
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(target_os = "windows")]
fn platform_config_dir() -> PathBuf {
    env_path("APPDATA")
        .map(|dir| dir.join("AltHive"))
        .unwrap_or_else(|| home_dir().join("AltHive"))
}

/// Stays out of the install folder (`%LOCALAPPDATA%\AltHive`) so uninstall can delete it.
#[cfg(target_os = "windows")]
fn platform_data_dir() -> PathBuf {
    platform_config_dir()
}

/// Uses a subfolder of the WebView data folder, which the installer also removes.
#[cfg(target_os = "windows")]
fn platform_cache_dir() -> PathBuf {
    env_path("LOCALAPPDATA")
        .map(|dir| dir.join("io.althive.desktop").join("cache"))
        .unwrap_or_else(|| platform_data_dir().join("cache"))
}

#[cfg(target_os = "macos")]
fn platform_config_dir() -> PathBuf {
    home_dir()
        .join("Library")
        .join("Application Support")
        .join("AltHive")
}

#[cfg(target_os = "macos")]
fn platform_data_dir() -> PathBuf {
    platform_config_dir()
}

#[cfg(target_os = "macos")]
fn platform_cache_dir() -> PathBuf {
    home_dir().join("Library").join("Caches").join("AltHive")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn platform_config_dir() -> PathBuf {
    env_path("XDG_CONFIG_HOME")
        .unwrap_or_else(|| home_dir().join(".config"))
        .join("althive")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn platform_data_dir() -> PathBuf {
    env_path("XDG_DATA_HOME")
        .unwrap_or_else(|| home_dir().join(".local").join("share"))
        .join("althive")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn platform_cache_dir() -> PathBuf {
    env_path("XDG_CACHE_HOME")
        .unwrap_or_else(|| home_dir().join(".cache"))
        .join("althive")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooted_paths_stay_under_base() {
        let base = PathBuf::from("/tmp/example-althive");
        let paths = AppPaths::rooted(base.clone());
        assert_eq!(paths.vault_path(), base.join("vault.json"));
        assert_eq!(paths.settings_path(), base.join("settings.json"));
        assert_eq!(paths.library_path(), base.join("library.json"));
        assert_eq!(paths.cache_dir, base.join("cache"));
    }

    #[test]
    fn migrates_legacy_data_files_without_overwriting() {
        let legacy = tempfile::tempdir().unwrap();
        let current = tempfile::tempdir().unwrap();
        std::fs::write(legacy.path().join("vault.json"), b"old vault").unwrap();
        std::fs::write(legacy.path().join("vault.json.bak"), b"old backup").unwrap();
        std::fs::write(legacy.path().join("library.json"), b"old library").unwrap();
        std::fs::write(current.path().join("library.json"), b"new library").unwrap();
        std::fs::write(legacy.path().join("unknown.txt"), b"keep").unwrap();

        migrate_data_files(legacy.path(), current.path()).unwrap();

        assert_eq!(
            std::fs::read(current.path().join("vault.json")).unwrap(),
            b"old vault"
        );
        assert_eq!(
            std::fs::read(current.path().join("vault.json.bak")).unwrap(),
            b"old backup"
        );
        assert_eq!(
            std::fs::read(current.path().join("library.json")).unwrap(),
            b"new library"
        );
        assert!(!legacy.path().join("vault.json").exists());
        assert!(!legacy.path().join("vault.json.bak").exists());
        assert!(legacy.path().join("library.json").exists());
        assert!(legacy.path().join("unknown.txt").exists());
    }

    #[test]
    fn migration_without_legacy_folder_is_a_noop() {
        let current = tempfile::tempdir().unwrap();
        migrate_data_files(&current.path().join("missing"), current.path()).unwrap();
        assert!(!current.path().join("vault.json").exists());
    }
}
