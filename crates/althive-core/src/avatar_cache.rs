//! Small on-disk cache for public Roblox avatar headshots and game icons.
//!
//! Images are keyed by user or universe ID, capped in size, and stored only
//! after the thumbnail host and image type checks pass.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;

use crate::error::CoreError;
use crate::roblox::RobloxClient;

pub const MAX_AVATAR_BYTES: usize = 256 * 1024;
pub const MAX_AVATAR_CACHE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_AVATARS_PER_REQUEST: usize = 400;

pub struct AvatarCache {
    dir: PathBuf,
}

impl AvatarCache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Returns cached images as data URLs for the requested user IDs.
    pub fn cached(&self, user_ids: &[i64]) -> HashMap<i64, String> {
        let mut found = HashMap::new();
        for user_id in user_ids {
            if let Some(url) = self.read_cached(*user_id) {
                found.insert(*user_id, url);
            }
        }
        found
    }

    /// Loads cached avatars, fetches missing ones, and keeps network failures non-fatal.
    pub async fn load(
        &self,
        client: &RobloxClient,
        user_ids: &[i64],
    ) -> Result<HashMap<i64, String>, CoreError> {
        let mut result = HashMap::new();
        let mut missing = Vec::new();
        for user_id in user_ids.iter().take(MAX_AVATARS_PER_REQUEST) {
            if *user_id <= 0 {
                continue;
            }
            if let Some(url) = self.read_cached(*user_id) {
                result.insert(*user_id, url);
            } else {
                missing.push(*user_id);
            }
        }
        if missing.is_empty() {
            return Ok(result);
        }

        let shots = client.get_avatar_headshots(&missing).await?;
        for shot in shots {
            let Ok(Some((mime, bytes))) = client.fetch_thumbnail_image(&shot.image_url).await
            else {
                continue;
            };
            if self.store(shot.user_id, &mime, &bytes).is_ok() {
                result.insert(shot.user_id, data_url(&mime, &bytes));
            }
        }
        Ok(result)
    }

    /// Returns cached game icons as data URLs for the requested universe IDs.
    pub fn cached_game_icons(&self, universe_ids: &[i64]) -> HashMap<i64, String> {
        let mut found = HashMap::new();
        for universe_id in universe_ids {
            if let Some(url) = self.read_cached_key(&game_key(*universe_id)) {
                found.insert(*universe_id, url);
            }
        }
        found
    }

    /// Loads cached game icons, fetches missing ones, and keeps network failures non-fatal.
    pub async fn load_game_icons(
        &self,
        client: &RobloxClient,
        universe_ids: &[i64],
    ) -> Result<HashMap<i64, String>, CoreError> {
        let mut result = HashMap::new();
        let mut missing = Vec::new();
        for universe_id in universe_ids.iter().take(MAX_AVATARS_PER_REQUEST) {
            if *universe_id <= 0 {
                continue;
            }
            if let Some(url) = self.read_cached_key(&game_key(*universe_id)) {
                result.insert(*universe_id, url);
            } else {
                missing.push(*universe_id);
            }
        }
        if missing.is_empty() {
            return Ok(result);
        }

        let icons = client.get_game_icons(&missing).await?;
        for icon in icons {
            let Ok(Some((mime, bytes))) = client.fetch_thumbnail_image(&icon.image_url).await
            else {
                continue;
            };
            if self
                .store_key(&game_key(icon.universe_id), &mime, &bytes)
                .is_ok()
            {
                result.insert(icon.universe_id, data_url(&mime, &bytes));
            }
        }
        Ok(result)
    }

    /// Stores one validated game icon and prunes old files when the folder grows too large.
    pub fn store_game_icon(
        &self,
        universe_id: i64,
        mime: &str,
        bytes: &[u8],
    ) -> Result<(), CoreError> {
        if universe_id <= 0 {
            return Err(CoreError::InvalidInput("The game icon is not valid".into()));
        }
        self.store_key(&game_key(universe_id), mime, bytes)
    }

    /// Stores one validated image and prunes old files when the folder grows too large.
    pub fn store(&self, user_id: i64, mime: &str, bytes: &[u8]) -> Result<(), CoreError> {
        if user_id <= 0 {
            return Err(CoreError::InvalidInput(
                "The avatar image is not valid".into(),
            ));
        }
        self.store_key(&user_id.to_string(), mime, bytes)
    }

    fn store_key(&self, key: &str, mime: &str, bytes: &[u8]) -> Result<(), CoreError> {
        if bytes.is_empty() || bytes.len() > MAX_AVATAR_BYTES || !matches_mime(mime, bytes) {
            return Err(CoreError::InvalidInput(
                "The thumbnail image is not valid".into(),
            ));
        }
        fs::create_dir_all(&self.dir).map_err(|error| {
            CoreError::Storage(format!("Failed to create the image cache: {error}"))
        })?;
        let path = self.path_for_key(key);
        fs::write(&path, bytes)
            .map_err(|error| CoreError::Storage(format!("Failed to cache the image: {error}")))?;
        self.prune();
        Ok(())
    }

    /// Removes every cached avatar image.
    pub fn clear(&self) -> Result<(), CoreError> {
        if !self.dir.exists() {
            return Ok(());
        }
        let entries = fs::read_dir(&self.dir).map_err(|error| {
            CoreError::Storage(format!("Failed to read the avatar cache: {error}"))
        })?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|value| value.to_str()) == Some("img") {
                let _ = fs::remove_file(path);
            }
        }
        Ok(())
    }

    fn path_for_key(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{key}.img"))
    }

    fn read_cached(&self, user_id: i64) -> Option<String> {
        self.read_cached_key(&user_id.to_string())
    }

    fn read_cached_key(&self, key: &str) -> Option<String> {
        let path = self.path_for_key(key);
        let bytes = fs::read(&path).ok()?;
        if bytes.is_empty() || bytes.len() > MAX_AVATAR_BYTES {
            let _ = fs::remove_file(&path);
            return None;
        }
        if is_png(&bytes) {
            Some(data_url("image/png", &bytes))
        } else if is_jpeg(&bytes) {
            Some(data_url("image/jpeg", &bytes))
        } else {
            let _ = fs::remove_file(&path);
            None
        }
    }

    fn prune(&self) {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        let mut files: Vec<(PathBuf, SystemTime, u64)> = entries
            .flatten()
            .filter(|entry| {
                entry.path().extension().and_then(|value| value.to_str()) == Some("img")
            })
            .filter_map(|entry| {
                let path = entry.path();
                let metadata = fs::metadata(&path).ok()?;
                Some((
                    path,
                    metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    metadata.len(),
                ))
            })
            .collect();
        let mut total: u64 = files.iter().map(|(_, _, len)| *len).sum();
        if total <= MAX_AVATAR_CACHE_BYTES {
            return;
        }
        files.sort_by_key(|(_, modified, _)| *modified);
        for (path, _, len) in files {
            if total <= MAX_AVATAR_CACHE_BYTES {
                break;
            }
            if fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(len);
            }
        }
    }
}

fn game_key(universe_id: i64) -> String {
    format!("game-{universe_id}")
}

fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", BASE64.encode(bytes))
}

fn matches_mime(mime: &str, bytes: &[u8]) -> bool {
    (mime == "image/png" && is_png(bytes)) || (mime == "image/jpeg" && is_jpeg(bytes))
}

fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
}

fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xD8, 0xFF])
}

/// Exposes the cache folder so callers can check or display it.
pub fn cache_dir(base: &Path) -> PathBuf {
    base.join("avatars")
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];

    #[test]
    fn cached_images_round_trip_and_clear() {
        let dir = tempfile::tempdir().unwrap();
        let cache = AvatarCache::new(cache_dir(dir.path()));
        cache.store(42, "image/png", PNG).unwrap();
        let cached = cache.cached(&[42, 43]);
        assert_eq!(cached.len(), 1);
        assert!(cached[&42].starts_with("data:image/png;base64,"));

        cache.clear().unwrap();
        assert!(cache.cached(&[42]).is_empty());
        cache.clear().unwrap();
    }

    #[test]
    fn invalid_images_are_rejected_and_corrupt_files_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let cache = AvatarCache::new(cache_dir(dir.path()));
        assert!(cache.store(0, "image/png", PNG).is_err());
        assert!(cache.store(1, "image/png", b"not an image").is_err());
        assert!(cache.store(2, "image/jpeg", PNG).is_err());
        assert!(cache
            .store(3, "image/png", &vec![0u8; MAX_AVATAR_BYTES + 1])
            .is_err());

        fs::create_dir_all(cache_dir(dir.path())).unwrap();
        fs::write(cache_dir(dir.path()).join("9.img"), b"garbage").unwrap();
        assert!(cache.cached(&[9]).is_empty());
        assert!(!cache.path_for_key("9").exists());
    }

    #[test]
    fn game_icons_round_trip_without_colliding_with_avatars() {
        let dir = tempfile::tempdir().unwrap();
        let cache = AvatarCache::new(cache_dir(dir.path()));
        cache.store_game_icon(42, "image/png", PNG).unwrap();
        cache.store(42, "image/png", PNG).unwrap();
        let icons = cache.cached_game_icons(&[42, 43]);
        assert_eq!(icons.len(), 1);
        assert!(icons[&42].starts_with("data:image/png;base64,"));
        assert!(cache.cached(&[42]).contains_key(&42));
        assert!(cache.store_game_icon(0, "image/png", PNG).is_err());
        assert!(cache.store_game_icon(1, "image/png", b"nope").is_err());
        cache.clear().unwrap();
        assert!(cache.cached_game_icons(&[42]).is_empty());
        assert!(cache.cached(&[42]).is_empty());
    }
}
