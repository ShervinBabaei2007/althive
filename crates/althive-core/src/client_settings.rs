//! Opt-in low-end graphics profile for Roblox on Windows.
//!
//! Sets only Fast Flags from Roblox's public allowlist in Roblox's own
//! `ClientAppSettings.json` files. Other user flags in those files are kept.
//! Flags take effect the next time Roblox starts and stay until the option is turned off.

use crate::error::CoreError;

#[cfg(target_os = "windows")]
use std::path::PathBuf;

/// Applies or removes the low-end flags in every Roblox settings file.
/// Returns the number of files that changed.
pub fn set_low_end_mode(enabled: bool) -> Result<usize, CoreError> {
    #[cfg(target_os = "windows")]
    {
        set_low_end_mode_in(&roblox_root()?, enabled)
    }
    #[cfg(not(target_os = "windows"))]
    {
        if enabled {
            Err(CoreError::Unsupported(
                "Low-end graphics mode is only supported on Windows".into(),
            ))
        } else {
            Ok(0)
        }
    }
}

#[cfg(target_os = "windows")]
fn roblox_root() -> Result<PathBuf, CoreError> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .filter(|value| !value.is_empty())
        .ok_or_else(|| CoreError::Unsupported("Roblox was not found on this computer".into()))?;
    let root = PathBuf::from(local_app_data).join("Roblox");
    if root.is_dir() {
        Ok(root)
    } else {
        Err(CoreError::Unsupported(
            "Roblox was not found on this computer".into(),
        ))
    }
}

#[cfg(target_os = "windows")]
use flags::set_low_end_mode_in;

#[cfg(any(target_os = "windows", test))]
mod flags {
    use std::fs;
    use std::path::{Path, PathBuf};

    use serde_json::{Map, Value};

    use crate::atomic_io;
    use crate::error::CoreError;

    /// Allowlisted flags that lower Roblox graphics quality, memory, and heat.
    fn low_end_flags() -> Vec<(&'static str, Value)> {
        vec![
            ("DFFlagTextureQualityOverrideEnabled", Value::Bool(true)),
            ("DFIntTextureQualityOverride", Value::from(0i32)),
            ("DFIntDebugFRMQualityLevelOverride", Value::from(1i32)),
            (
                "DFIntCSGLevelOfDetailSwitchingDistance",
                Value::from(100i32),
            ),
            (
                "DFIntCSGLevelOfDetailSwitchingDistanceL12",
                Value::from(75i32),
            ),
            (
                "DFIntCSGLevelOfDetailSwitchingDistanceL23",
                Value::from(100i32),
            ),
            (
                "DFIntCSGLevelOfDetailSwitchingDistanceL34",
                Value::from(150i32),
            ),
            ("FIntDebugForceMSAASamples", Value::from(1i32)),
            ("FIntFRMMinGrassDistance", Value::from(0i32)),
            ("FIntFRMMaxGrassDistance", Value::from(0i32)),
            ("FIntGrassMovementReducedMotionFactor", Value::from(0i32)),
            ("DFFlagDebugPauseVoxelizer", Value::Bool(true)),
            ("FFlagDebugSkyGray", Value::Bool(true)),
            ("FFlagDebugGraphicsPreferD3D11", Value::Bool(true)),
        ]
    }

    pub fn set_low_end_mode_in(root: &Path, enabled: bool) -> Result<usize, CoreError> {
        let mut changed = 0;
        for path in settings_paths(root) {
            let file_changed = if enabled {
                write_flags(&path)?
            } else {
                remove_flags(&path)?
            };
            if file_changed {
                changed += 1;
            }
        }
        Ok(changed)
    }

    /// The shared settings file plus one per installed Roblox client.
    fn settings_paths(root: &Path) -> Vec<PathBuf> {
        let mut paths = vec![root.join("ClientSettings").join("ClientAppSettings.json")];
        if let Ok(entries) = fs::read_dir(root.join("Versions")) {
            for entry in entries.flatten() {
                let version_dir = entry.path();
                if version_dir.join("RobloxPlayerBeta.exe").is_file() {
                    paths.push(
                        version_dir
                            .join("ClientSettings")
                            .join("ClientAppSettings.json"),
                    );
                }
            }
        }
        paths
    }

    fn write_flags(path: &Path) -> Result<bool, CoreError> {
        let mut settings = read_settings(path)?;
        let mut changed = false;
        for (name, value) in low_end_flags() {
            if settings.get(name) != Some(&value) {
                settings.insert(name.to_string(), value);
                changed = true;
            }
        }
        if changed {
            write_settings(path, &settings)?;
        }
        Ok(changed)
    }

    fn remove_flags(path: &Path) -> Result<bool, CoreError> {
        if !path.exists() {
            return Ok(false);
        }
        let mut settings = read_settings(path)?;
        let mut changed = false;
        for (name, _) in low_end_flags() {
            if settings.remove(name).is_some() {
                changed = true;
            }
        }
        if !changed {
            return Ok(false);
        }
        if settings.is_empty() {
            fs::remove_file(path).map_err(|error| {
                CoreError::Storage(format!("Failed to remove Roblox settings: {error}"))
            })?;
        } else {
            write_settings(path, &settings)?;
        }
        Ok(true)
    }

    fn read_settings(path: &Path) -> Result<Map<String, Value>, CoreError> {
        if !path.exists() {
            return Ok(Map::new());
        }
        let data = atomic_io::read_bounded(path, 128 * 1024)?;
        if data.iter().all(u8::is_ascii_whitespace) {
            return Ok(Map::new());
        }
        match serde_json::from_slice::<Value>(&data) {
            Ok(Value::Object(map)) => Ok(map),
            Ok(_) => Err(CoreError::Parse(
                "Roblox's ClientAppSettings.json is not a JSON object".into(),
            )),
            Err(_) => Err(CoreError::Parse(
                "Roblox's ClientAppSettings.json is not valid JSON".into(),
            )),
        }
    }

    fn write_settings(path: &Path, settings: &Map<String, Value>) -> Result<(), CoreError> {
        let bytes = serde_json::to_vec_pretty(settings)
            .map_err(|_| CoreError::Storage("Failed to write Roblox settings".into()))?;
        atomic_io::write_private_file(path, &bytes)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn temp_roblox_root() -> tempfile::TempDir {
            let dir = tempfile::tempdir().expect("temp dir");
            let version = dir.path().join("Versions").join("version-test");
            fs::create_dir_all(&version).expect("version dir");
            fs::write(version.join("RobloxPlayerBeta.exe"), b"stub").expect("client stub");
            dir
        }

        fn read_json(path: &Path) -> Map<String, Value> {
            let data = fs::read(path).expect("read settings");
            match serde_json::from_slice::<Value>(&data).expect("json") {
                Value::Object(map) => map,
                _ => panic!("expected object"),
            }
        }

        #[test]
        fn low_end_mode_merges_and_removes_flags() {
            let dir = temp_roblox_root();
            let global = dir
                .path()
                .join("ClientSettings")
                .join("ClientAppSettings.json");
            fs::create_dir_all(global.parent().unwrap()).unwrap();
            fs::write(&global, br#"{"MyOwnFlag": true}"#).unwrap();
            let version = dir
                .path()
                .join("Versions")
                .join("version-test")
                .join("ClientSettings")
                .join("ClientAppSettings.json");

            assert_eq!(set_low_end_mode_in(dir.path(), true).unwrap(), 2);
            let merged = read_json(&global);
            assert_eq!(merged.get("MyOwnFlag"), Some(&Value::Bool(true)));
            assert_eq!(
                merged
                    .get("DFIntTextureQualityOverride")
                    .and_then(Value::as_i64),
                Some(0)
            );
            assert_eq!(
                read_json(&version).get("FFlagDebugSkyGray"),
                Some(&Value::Bool(true))
            );

            assert_eq!(set_low_end_mode_in(dir.path(), true).unwrap(), 0);

            assert_eq!(set_low_end_mode_in(dir.path(), false).unwrap(), 2);
            assert_eq!(
                read_json(&global).get("MyOwnFlag"),
                Some(&Value::Bool(true))
            );
            assert!(!read_json(&global).contains_key("DFIntTextureQualityOverride"));
            assert!(!version.exists());
            assert_eq!(set_low_end_mode_in(dir.path(), false).unwrap(), 0);
        }

        #[test]
        fn low_end_mode_rejects_invalid_json_without_overwriting() {
            let dir = temp_roblox_root();
            let global = dir
                .path()
                .join("ClientSettings")
                .join("ClientAppSettings.json");
            fs::create_dir_all(global.parent().unwrap()).unwrap();
            fs::write(&global, b"not json").unwrap();

            assert!(matches!(
                set_low_end_mode_in(dir.path(), true),
                Err(CoreError::Parse(_))
            ));
            assert_eq!(fs::read(&global).unwrap(), b"not json");
        }
    }
}
