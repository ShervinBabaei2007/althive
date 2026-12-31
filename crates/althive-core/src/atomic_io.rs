use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::error::CoreError;

/// Returns the companion backup path (`<file>.bak`) for a persisted file.
pub fn backup_path_for(path: &Path) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(".bak");
    PathBuf::from(value)
}

/// Writes a file atomically with owner-only permissions and fsync.
pub fn write_private_file(path: &Path, data: &[u8]) -> Result<(), CoreError> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    fs::create_dir_all(parent)
        .map_err(|error| CoreError::Storage(format!("Failed to create data directory: {error}")))?;

    let mut temp = tempfile::NamedTempFile::new_in(parent)
        .map_err(|error| CoreError::Storage(format!("Failed to create temporary file: {error}")))?;

    temp.write_all(data)
        .map_err(|error| CoreError::Storage(format!("Failed to write file: {error}")))?;
    temp.as_file()
        .sync_all()
        .map_err(|error| CoreError::Storage(format!("Failed to flush file: {error}")))?;

    set_owner_only_permissions(temp.path())?;

    persist_temp_file(temp, path)
}

/// Replaces the target file; Windows retries briefly while a scanner or indexer holds the old file.
fn persist_temp_file(temp: tempfile::NamedTempFile, path: &Path) -> Result<(), CoreError> {
    #[cfg(windows)]
    {
        let mut temp = temp;
        const ATTEMPTS: u32 = 6;
        for attempt in 0..ATTEMPTS {
            match temp.persist(path) {
                Ok(_) => return Ok(()),
                Err(error)
                    if error.error.kind() == std::io::ErrorKind::PermissionDenied
                        && attempt + 1 < ATTEMPTS =>
                {
                    temp = error.file;
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
                Err(error) => {
                    return Err(CoreError::Storage(format!(
                        "Failed to persist file: {error}"
                    )))
                }
            }
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        temp.persist(path)
            .map_err(|error| CoreError::Storage(format!("Failed to persist file: {error}")))?;
        Ok(())
    }
}

/// Copies an existing file to its `.bak` companion. Returns `false` when there is no file yet.
pub fn rotate_backup(path: &Path) -> Result<bool, CoreError> {
    if !path.exists() {
        return Ok(false);
    }
    let data = fs::read(path)
        .map_err(|error| CoreError::Storage(format!("Failed to read file for backup: {error}")))?;
    write_private_file(&backup_path_for(path), &data)?;
    Ok(true)
}

/// Reads a file while enforcing a maximum size to avoid unbounded allocations.
pub fn read_bounded(path: &Path, max_bytes: u64) -> Result<Vec<u8>, CoreError> {
    let metadata = fs::metadata(path)
        .map_err(|error| CoreError::Storage(format!("Failed to inspect file: {error}")))?;
    if metadata.len() > max_bytes {
        return Err(CoreError::TooLarge(
            "The selected file is larger than the supported limit".into(),
        ));
    }
    let data = fs::read(path)
        .map_err(|error| CoreError::Storage(format!("Failed to read file: {error}")))?;
    if data.len() as u64 > max_bytes {
        return Err(CoreError::TooLarge(
            "The selected file is larger than the supported limit".into(),
        ));
    }
    Ok(data)
}

pub fn set_owner_only_permissions(path: &Path) -> Result<(), CoreError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .map_err(|error| CoreError::Storage(format!("Failed to set permissions: {error}")))?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_atomically_and_rotates_backup() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("data.json");

        write_private_file(&path, b"first").expect("write");
        assert_eq!(fs::read(&path).unwrap(), b"first");

        assert!(rotate_backup(&path).expect("rotate"));
        write_private_file(&path, b"second").expect("write");
        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert_eq!(
            fs::read(backup_path_for(&path)).unwrap(),
            b"first".as_slice()
        );

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    #[test]
    fn bounded_read_rejects_large_files() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("large.bin");
        fs::write(&path, vec![0u8; 32]).expect("write");
        assert!(matches!(
            read_bounded(&path, 16),
            Err(CoreError::TooLarge(_))
        ));
        assert_eq!(read_bounded(&path, 32).unwrap().len(), 32);
    }

    #[test]
    fn rotate_missing_file_is_noop() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("missing.json");
        assert!(!rotate_backup(&path).expect("rotate"));
    }
}
