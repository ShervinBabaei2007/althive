use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::atomic_io;
use crate::error::CoreError;
use crate::roblox::GameSummary;

pub const MAX_FAVORITES: usize = 100;
pub const MAX_RECENT_GAMES: usize = 12;
const MAX_GAME_NAME_CHARS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryGame {
    pub universe_id: i64,
    pub place_id: i64,
    pub name: String,
}

impl LibraryGame {
    pub fn from_summary(game: &GameSummary) -> Result<Self, CoreError> {
        Self::new(game.universe_id, game.place_id, &game.name)
    }

    pub fn new(universe_id: i64, place_id: i64, name: &str) -> Result<Self, CoreError> {
        if universe_id <= 0 && place_id <= 0 {
            return Err(CoreError::InvalidInput(
                "A game needs a universe or place identifier".into(),
            ));
        }
        if universe_id < 0 || place_id < 0 {
            return Err(CoreError::InvalidInput(
                "Game identifiers must be positive numbers".into(),
            ));
        }
        let cleaned: String = name
            .trim()
            .chars()
            .filter(|character| !character.is_control())
            .take(MAX_GAME_NAME_CHARS)
            .collect();
        let cleaned = if cleaned.trim().is_empty() {
            "Untitled".to_string()
        } else {
            cleaned.trim().to_string()
        };
        Ok(Self {
            universe_id,
            place_id,
            name: cleaned,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GameLibraryData {
    pub favorites: Vec<LibraryGame>,
    pub recent: Vec<LibraryGame>,
}

pub struct GameLibrary {
    path: PathBuf,
    data: GameLibraryData,
}

impl GameLibrary {
    pub fn load(path: &Path) -> Result<Self, CoreError> {
        if !path.exists() {
            return Ok(Self {
                path: path.to_path_buf(),
                data: GameLibraryData::default(),
            });
        }
        let data = match read_library(path) {
            Ok(data) => data,
            Err(primary_error) => match read_library(&atomic_io::backup_path_for(path)) {
                Ok(data) => data,
                Err(_) => return Err(primary_error),
            },
        };
        Ok(Self {
            path: path.to_path_buf(),
            data,
        })
    }

    pub fn data(&self) -> &GameLibraryData {
        &self.data
    }

    /// Adds or removes a favorite and reports whether the game is now favorited.
    pub fn toggle_favorite(&mut self, game: LibraryGame) -> Result<bool, CoreError> {
        if let Some(index) = self
            .data
            .favorites
            .iter()
            .position(|candidate| same_game(candidate, &game))
        {
            self.data.favorites.remove(index);
            self.save()?;
            return Ok(false);
        }
        if self.data.favorites.len() >= MAX_FAVORITES {
            return Err(CoreError::TooLarge(format!(
                "Favorites are limited to {MAX_FAVORITES} games"
            )));
        }
        self.data.favorites.insert(0, game);
        self.save()?;
        Ok(true)
    }

    pub fn record_recent(&mut self, game: LibraryGame) -> Result<(), CoreError> {
        self.data
            .recent
            .retain(|candidate| !same_game(candidate, &game));
        self.data.recent.insert(0, game);
        self.data.recent.truncate(MAX_RECENT_GAMES);
        self.save()
    }

    pub fn clear_recent(&mut self) -> Result<(), CoreError> {
        if self.data.recent.is_empty() {
            return Ok(());
        }
        self.data.recent.clear();
        self.save()
    }

    fn save(&mut self) -> Result<(), CoreError> {
        let bytes = serde_json::to_vec_pretty(&self.data)
            .map_err(|_| CoreError::Storage("Failed to serialize the game library".into()))?;
        atomic_io::rotate_backup(&self.path)?;
        atomic_io::write_private_file(&self.path, &bytes)
    }
}

fn same_game(left: &LibraryGame, right: &LibraryGame) -> bool {
    if left.universe_id > 0 && right.universe_id > 0 {
        left.universe_id == right.universe_id
    } else {
        left.place_id > 0 && left.place_id == right.place_id
    }
}

fn read_library(path: &Path) -> Result<GameLibraryData, CoreError> {
    let bytes = fs::read(path)
        .map_err(|error| CoreError::Storage(format!("Failed to read the game library: {error}")))?;
    let raw: GameLibraryData = serde_json::from_slice(&bytes)
        .map_err(|_| CoreError::Parse("The game library file is damaged".into()))?;

    let mut seen_favorites = std::collections::HashSet::new();
    let favorites = raw
        .favorites
        .into_iter()
        .filter_map(|game| sanitize_loaded(game).ok())
        .filter(|game| seen_favorites.insert(unique_key(game)))
        .take(MAX_FAVORITES)
        .collect();
    let mut seen_recent = std::collections::HashSet::new();
    let recent = raw
        .recent
        .into_iter()
        .filter_map(|game| sanitize_loaded(game).ok())
        .filter(|game| seen_recent.insert(unique_key(game)))
        .take(MAX_RECENT_GAMES)
        .collect();

    Ok(GameLibraryData { favorites, recent })
}

fn sanitize_loaded(game: LibraryGame) -> Result<LibraryGame, CoreError> {
    LibraryGame::new(game.universe_id, game.place_id, &game.name)
}

fn unique_key(game: &LibraryGame) -> i64 {
    if game.universe_id > 0 {
        game.universe_id
    } else {
        game.place_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(universe_id: i64, place_id: i64, name: &str) -> LibraryGame {
        LibraryGame::new(universe_id, place_id, name).unwrap()
    }

    #[test]
    fn favorites_toggle_and_recent_is_bounded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let mut library = GameLibrary::load(&path).unwrap();

        assert!(library.toggle_favorite(game(1, 10, "Game One")).unwrap());
        assert!(!library.toggle_favorite(game(1, 10, "Renamed")).unwrap());
        assert!(library.data().favorites.is_empty());

        for index in 0..20 {
            library
                .record_recent(game(index + 1, 100 + index, &format!("Game {index}")))
                .unwrap();
        }
        assert_eq!(library.data().recent.len(), MAX_RECENT_GAMES);
        assert_eq!(library.data().recent[0].universe_id, 20);

        // Recording an existing game moves it to the front without duplicating it.
        library.record_recent(game(5, 104, "Game 4")).unwrap();
        assert_eq!(library.data().recent[0].universe_id, 5);
        assert_eq!(library.data().recent.len(), MAX_RECENT_GAMES);

        let reloaded = GameLibrary::load(&path).unwrap();
        assert_eq!(reloaded.data().recent[0].universe_id, 5);
    }

    #[test]
    fn favorite_limit_is_enforced() {
        let dir = tempfile::tempdir().unwrap();
        let mut library = GameLibrary::load(&dir.path().join("library.json")).unwrap();
        for index in 0..MAX_FAVORITES {
            library
                .toggle_favorite(game(index as i64 + 1, 0, "Favorite"))
                .unwrap();
        }
        let extra = library
            .toggle_favorite(game(9999, 0, "Overflow"))
            .unwrap_err();
        assert!(matches!(extra, CoreError::TooLarge(_)));
    }

    #[test]
    fn damaged_primary_falls_back_to_backup_and_bad_entries_are_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let mut library = GameLibrary::load(&path).unwrap();
        library.toggle_favorite(game(1, 10, "One")).unwrap();
        library.toggle_favorite(game(2, 20, "Two")).unwrap();
        fs::write(&path, b"broken").unwrap();

        let recovered = GameLibrary::load(&path).unwrap();
        assert_eq!(recovered.data().favorites.len(), 1);
        assert_eq!(recovered.data().favorites[0].universe_id, 1);

        fs::write(
            &path,
            br#"{"favorites":[{"universeId":0,"placeId":0,"name":"Bad"},{"universeId":7,"placeId":70,"name":"Good"}],"recent":[]}"#,
        )
        .unwrap();
        fs::remove_file(atomic_io::backup_path_for(&path)).unwrap();
        let sanitized = GameLibrary::load(&path).unwrap();
        assert_eq!(sanitized.data().favorites.len(), 1);
        assert_eq!(sanitized.data().favorites[0].universe_id, 7);
    }

    #[test]
    fn invalid_game_metadata_is_rejected_or_sanitized() {
        assert!(matches!(
            LibraryGame::new(0, 0, "None"),
            Err(CoreError::InvalidInput(_))
        ));
        assert!(matches!(
            LibraryGame::new(-1, 2, "Bad"),
            Err(CoreError::InvalidInput(_))
        ));
        let cleaned = LibraryGame::new(1, 2, "  Name\u{0007}  ").unwrap();
        assert_eq!(cleaned.name, "Name");
        let untitled = LibraryGame::new(1, 2, "   ").unwrap();
        assert_eq!(untitled.name, "Untitled");
    }
}
