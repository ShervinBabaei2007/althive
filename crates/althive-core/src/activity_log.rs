//! Small rolling log of non-secret events for troubleshooting.
//!
//! Entries never contain account keys, cookies, auth tickets, or private
//! server links; callers pass short, fixed event descriptions.

use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::atomic_io;
use crate::error::CoreError;

pub const MAX_ENTRIES: usize = 100;
const MAX_MESSAGE_CHARS: usize = 200;
const MAX_KIND_CHARS: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEntry {
    pub timestamp: String,
    pub kind: String,
    pub message: String,
}

pub struct ActivityLog {
    path: PathBuf,
    entries: VecDeque<ActivityEntry>,
}

impl ActivityLog {
    /// Loads the log, treating a missing or damaged file as empty.
    pub fn load(path: &Path) -> Self {
        let entries = fs::read(path)
            .ok()
            .and_then(|data| serde_json::from_slice::<Vec<ActivityEntry>>(&data).ok())
            .map(|loaded| loaded.into_iter().take(MAX_ENTRIES).collect())
            .unwrap_or_default();
        Self {
            path: path.to_path_buf(),
            entries,
        }
    }

    /// Appends one sanitized entry and keeps only the newest `MAX_ENTRIES`.
    pub fn record(&mut self, kind: &str, message: &str) -> Result<(), CoreError> {
        let entry = ActivityEntry {
            timestamp: Utc::now().to_rfc3339(),
            kind: sanitize(kind, MAX_KIND_CHARS),
            message: sanitize(message, MAX_MESSAGE_CHARS),
        };
        self.entries.push_front(entry);
        while self.entries.len() > MAX_ENTRIES {
            self.entries.pop_back();
        }
        self.save()
    }

    /// Newest entries first.
    pub fn entries(&self) -> Vec<ActivityEntry> {
        self.entries.iter().cloned().collect()
    }

    pub fn clear(&mut self) -> Result<(), CoreError> {
        self.entries.clear();
        self.save()
    }

    fn save(&self) -> Result<(), CoreError> {
        let ordered: Vec<&ActivityEntry> = self.entries.iter().collect();
        let bytes = serde_json::to_vec_pretty(&ordered)
            .map_err(|_| CoreError::Storage("Failed to serialize the activity log".into()))?;
        atomic_io::write_private_file(&self.path, &bytes)
    }
}

/// Strips control characters and bounds the length so a bad value cannot bloat the log.
fn sanitize(value: &str, max_chars: usize) -> String {
    value
        .chars()
        .filter(|character| !character.is_control())
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_newest_entries_and_caps_the_log() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("activity.json");
        let mut log = ActivityLog::load(&path);
        for index in 0..(MAX_ENTRIES + 15) {
            log.record("launch", &format!("Launch {index}")).unwrap();
        }
        let entries = log.entries();
        assert_eq!(entries.len(), MAX_ENTRIES);
        assert_eq!(entries[0].message, format!("Launch {}", MAX_ENTRIES + 14));

        let reloaded = ActivityLog::load(&path);
        assert_eq!(reloaded.entries().len(), MAX_ENTRIES);
        assert_eq!(
            reloaded.entries()[0].message,
            format!("Launch {}", MAX_ENTRIES + 14)
        );
        assert_eq!(reloaded.entries()[MAX_ENTRIES - 1].message, "Launch 15");
    }

    #[test]
    fn sanitizes_and_bounds_untrusted_text() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("activity.json");
        let mut log = ActivityLog::load(&path);
        let long = "x".repeat(MAX_MESSAGE_CHARS + 50);
        log.record("bad\nkind", &format!("line\nbreak {long}"))
            .unwrap();
        let entry = &log.entries()[0];
        assert_eq!(entry.kind, "badkind");
        assert!(!entry.message.contains('\n'));
        assert!(entry.message.chars().count() <= MAX_MESSAGE_CHARS);
    }

    #[test]
    fn clear_empties_the_log_and_survives_reload() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("activity.json");
        let mut log = ActivityLog::load(&path);
        log.record("backup", "Backup saved").unwrap();
        log.clear().unwrap();
        assert!(log.entries().is_empty());
        assert!(ActivityLog::load(&path).entries().is_empty());
    }

    #[test]
    fn damaged_file_loads_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("activity.json");
        fs::write(&path, b"not json").unwrap();
        assert!(ActivityLog::load(&path).entries().is_empty());
    }
}
