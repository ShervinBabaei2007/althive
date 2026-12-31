use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::atomic_io;
use crate::error::CoreError;
use crate::roblox::GameSummary;

pub const MAX_FAVORITES: usize = 100;
pub const MAX_RECENT_GAMES: usize = 12;
pub const MAX_SAVED_PLACES: usize = 20;
pub const MAX_FAVORITE_SERVERS: usize = 50;
pub const MAX_LAST_SERVERS: usize = 500;
const MAX_GAME_NAME_CHARS: usize = 200;
const MAX_ICON_DATA_URL_LEN: usize = 512 * 1024;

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

/// A place ID launched manually, kept as a one-click shortcut with its icon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPlace {
    pub place_id: i64,
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
}

impl SavedPlace {
    pub fn new(place_id: i64, name: &str, icon: Option<String>) -> Result<Self, CoreError> {
        let place_id = crate::validation::validate_place_id(place_id)?;
        let cleaned: String = name
            .trim()
            .chars()
            .filter(|character| !character.is_control())
            .take(MAX_GAME_NAME_CHARS)
            .collect();
        let name = if cleaned.trim().is_empty() {
            format!("Place {place_id}")
        } else {
            cleaned.trim().to_string()
        };
        Ok(Self {
            place_id,
            name,
            icon: sanitize_icon(icon),
        })
    }
}

/// A pinned public server; only public identifiers are stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FavoriteServer {
    pub place_id: i64,
    pub job_id: String,
    #[serde(default)]
    pub name: String,
}

impl FavoriteServer {
    pub fn new(place_id: i64, job_id: &str, name: &str) -> Result<Self, CoreError> {
        let place_id = crate::validation::validate_place_id(place_id)?;
        let job_id = crate::validation::normalize_job_id(job_id)?;
        let name: String = name
            .trim()
            .chars()
            .filter(|character| !character.is_control())
            .take(MAX_GAME_NAME_CHARS)
            .collect();
        Ok(Self {
            place_id,
            job_id,
            name: name.trim().to_string(),
        })
    }
}

/// The last public server joined by one account, so it can be rejoined in one click.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastServer {
    pub user_id: i64,
    pub place_id: i64,
    pub job_id: String,
    #[serde(default)]
    pub name: String,
}

impl LastServer {
    pub fn new(user_id: i64, place_id: i64, job_id: &str, name: &str) -> Result<Self, CoreError> {
        let user_id = crate::validation::validate_user_id(user_id)?;
        let place_id = crate::validation::validate_place_id(place_id)?;
        let job_id = crate::validation::normalize_job_id(job_id)?;
        let name: String = name
            .trim()
            .chars()
            .filter(|character| !character.is_control())
            .take(MAX_GAME_NAME_CHARS)
            .collect();
        Ok(Self {
            user_id,
            place_id,
            job_id,
            name: name.trim().to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GameLibraryData {
    pub favorites: Vec<LibraryGame>,
    pub recent: Vec<LibraryGame>,
    pub saved_places: Vec<SavedPlace>,
    pub favorite_servers: Vec<FavoriteServer>,
    pub last_servers: Vec<LastServer>,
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

    /// Adds or refreshes a saved place; the list keeps the newest {MAX_SAVED_PLACES} entries.
    pub fn save_place(&mut self, place: SavedPlace) -> Result<(), CoreError> {
        self.data
            .saved_places
            .retain(|candidate| candidate.place_id != place.place_id);
        self.data.saved_places.insert(0, place);
        self.data.saved_places.truncate(MAX_SAVED_PLACES);
        self.save()
    }

    /// Adds or removes a pinned public server for a game.
    pub fn toggle_favorite_server(
        &mut self,
        place_id: i64,
        job_id: &str,
        name: &str,
    ) -> Result<bool, CoreError> {
        let server = FavoriteServer::new(place_id, job_id, name)?;
        if let Some(index) = self.data.favorite_servers.iter().position(|candidate| {
            candidate.place_id == server.place_id && candidate.job_id == server.job_id
        }) {
            self.data.favorite_servers.remove(index);
            self.save()?;
            return Ok(false);
        }
        if self.data.favorite_servers.len() >= MAX_FAVORITE_SERVERS {
            return Err(CoreError::TooLarge(format!(
                "Favorite servers are limited to {MAX_FAVORITE_SERVERS}"
            )));
        }
        self.data.favorite_servers.insert(0, server);
        self.save()?;
        Ok(true)
    }

    pub fn remove_favorite_server(&mut self, place_id: i64, job_id: &str) -> Result<(), CoreError> {
        let before = self.data.favorite_servers.len();
        self.data
            .favorite_servers
            .retain(|server| server.place_id != place_id || server.job_id != job_id);
        if self.data.favorite_servers.len() == before {
            return Ok(());
        }
        self.save()
    }

    /// Remembers the last server each account joined; one entry per account.
    pub fn record_last_server(
        &mut self,
        user_id: i64,
        place_id: i64,
        job_id: &str,
        name: &str,
    ) -> Result<(), CoreError> {
        let entry = LastServer::new(user_id, place_id, job_id, name)?;
        self.data
            .last_servers
            .retain(|candidate| candidate.user_id != entry.user_id);
        self.data.last_servers.insert(0, entry);
        self.data.last_servers.truncate(MAX_LAST_SERVERS);
        self.save()
    }

    pub fn remove_saved_place(&mut self, place_id: i64) -> Result<(), CoreError> {
        let before = self.data.saved_places.len();
        self.data
            .saved_places
            .retain(|candidate| candidate.place_id != place_id);
        if self.data.saved_places.len() == before {
            return Ok(());
        }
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
    let mut seen_places = std::collections::HashSet::new();
    let saved_places = raw
        .saved_places
        .into_iter()
        .filter_map(|place| SavedPlace::new(place.place_id, &place.name, place.icon).ok())
        .filter(|place| seen_places.insert(place.place_id))
        .take(MAX_SAVED_PLACES)
        .collect();

    let mut seen_servers = std::collections::HashSet::new();
    let favorite_servers = raw
        .favorite_servers
        .into_iter()
        .filter_map(|server| {
            FavoriteServer::new(server.place_id, &server.job_id, &server.name).ok()
        })
        .filter(|server| seen_servers.insert((server.place_id, server.job_id.clone())))
        .take(MAX_FAVORITE_SERVERS)
        .collect();
    let mut seen_last = std::collections::HashSet::new();
    let last_servers = raw
        .last_servers
        .into_iter()
        .filter_map(|server| {
            LastServer::new(
                server.user_id,
                server.place_id,
                &server.job_id,
                &server.name,
            )
            .ok()
        })
        .filter(|server| seen_last.insert(server.user_id))
        .take(MAX_LAST_SERVERS)
        .collect();

    Ok(GameLibraryData {
        favorites,
        recent,
        saved_places,
        favorite_servers,
        last_servers,
    })
}

fn sanitize_icon(icon: Option<String>) -> Option<String> {
    let icon = icon?;
    if icon.len() > MAX_ICON_DATA_URL_LEN {
        return None;
    }
    let payload = icon
        .strip_prefix("data:image/png;base64,")
        .or_else(|| icon.strip_prefix("data:image/jpeg;base64,"))?;
    if payload.is_empty()
        || !payload
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='))
    {
        return None;
    }
    Some(icon)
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
    fn saved_places_are_bounded_deduplicated_and_removable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let mut library = GameLibrary::load(&path).unwrap();

        for index in 0..25 {
            let place = SavedPlace::new(
                1000 + index,
                &format!("Place {index}"),
                Some("data:image/png;base64,UE5H".into()),
            )
            .unwrap();
            library.save_place(place).unwrap();
        }
        assert_eq!(library.data().saved_places.len(), MAX_SAVED_PLACES);
        assert_eq!(library.data().saved_places[0].place_id, 1024);

        // Saving an existing place refreshes it at the front without duplicating it.
        library
            .save_place(SavedPlace::new(1010, "Renamed", None).unwrap())
            .unwrap();
        assert_eq!(library.data().saved_places.len(), MAX_SAVED_PLACES);
        assert_eq!(library.data().saved_places[0].place_id, 1010);
        assert_eq!(library.data().saved_places[0].name, "Renamed");

        library.remove_saved_place(1024).unwrap();
        assert_eq!(library.data().saved_places.len(), MAX_SAVED_PLACES - 1);
        library.remove_saved_place(424242).unwrap();
        assert_eq!(library.data().saved_places.len(), MAX_SAVED_PLACES - 1);

        let reloaded = GameLibrary::load(&path).unwrap();
        assert_eq!(reloaded.data().saved_places[0].place_id, 1010);
        assert!(reloaded
            .data()
            .saved_places
            .iter()
            .all(|place| place.place_id != 1024));
    }

    #[test]
    fn saved_place_validation_sanitizes_name_and_icon() {
        let fallback = SavedPlace::new(1818, "  ", None).unwrap();
        assert_eq!(fallback.name, "Place 1818");
        let cleaned = SavedPlace::new(1818, "  Name\u{0007}  ", None).unwrap();
        assert_eq!(cleaned.name, "Name");
        assert!(matches!(
            SavedPlace::new(0, "Bad", None),
            Err(CoreError::InvalidInput(_))
        ));

        let bad_scheme =
            SavedPlace::new(1, "Place", Some("https://example.com/icon.png".into())).unwrap();
        assert_eq!(bad_scheme.icon, None);
        let bad_payload =
            SavedPlace::new(1, "Place", Some("data:image/png;base64,not valid!".into())).unwrap();
        assert_eq!(bad_payload.icon, None);
        let too_long = SavedPlace::new(
            1,
            "Place",
            Some(format!(
                "data:image/png;base64,{}",
                "A".repeat(MAX_ICON_DATA_URL_LEN)
            )),
        )
        .unwrap();
        assert_eq!(too_long.icon, None);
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
    fn favorite_and_last_servers_are_saved_and_bounded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let mut library = GameLibrary::load(&path).unwrap();

        assert!(library
            .toggle_favorite_server(10, "job-abc_1", "Main")
            .unwrap());
        assert!(!library
            .toggle_favorite_server(10, "job-abc_1", "Main")
            .unwrap());
        assert!(library.toggle_favorite_server(10, "job-abc_2", "").unwrap());
        assert_eq!(library.data().favorite_servers.len(), 1);

        library
            .record_last_server(7, 10, "job-abc_1", "Game")
            .unwrap();
        library
            .record_last_server(7, 10, "job-abc_2", "Game")
            .unwrap();
        library
            .record_last_server(8, 20, "job-xyz", "Other")
            .unwrap();
        assert_eq!(library.data().last_servers.len(), 2);
        assert_eq!(library.data().last_servers[0].user_id, 8);
        let latest_for_seven = library
            .data()
            .last_servers
            .iter()
            .find(|entry| entry.user_id == 7)
            .unwrap();
        assert_eq!(latest_for_seven.job_id, "job-abc_2");

        assert!(FavoriteServer::new(0, "job", "").is_err());
        assert!(FavoriteServer::new(1, "bad job", "").is_err());

        let reloaded = GameLibrary::load(&path).unwrap();
        assert_eq!(reloaded.data().favorite_servers.len(), 1);
        assert_eq!(reloaded.data().last_servers.len(), 2);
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
