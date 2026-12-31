use std::env;
use std::path::PathBuf;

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
        if let Some(base) = env::var_os("ALTHIVE_DATA_DIR") {
            if !base.is_empty() {
                return Self::rooted(PathBuf::from(base));
            }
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

#[cfg(target_os = "windows")]
fn platform_data_dir() -> PathBuf {
    env_path("LOCALAPPDATA")
        .map(|dir| dir.join("AltHive"))
        .unwrap_or_else(|| home_dir().join("AltHive"))
}

#[cfg(target_os = "windows")]
fn platform_cache_dir() -> PathBuf {
    platform_data_dir().join("cache")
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
}
