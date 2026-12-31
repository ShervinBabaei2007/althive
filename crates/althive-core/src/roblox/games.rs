use std::collections::HashSet;

use base64::Engine as _;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zeroize::Zeroizing;

use super::{read_json, RobloxClient};
use crate::error::CoreError;
use crate::validation;

const MAX_GAMES: usize = 60;
const MAX_SEARCH_PAGE_CURSOR: usize = 1_024;
const PRESENCE_BATCH_SIZE: usize = 100;
const MAX_ICON_BYTES: usize = 256 * 1024;
const ICON_SIZE: &str = "128x128";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSummary {
    pub universe_id: i64,
    pub place_id: i64,
    pub name: String,
    pub player_count: i64,
    pub like_percentage: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    pub id: String,
    pub playing: i64,
    pub max_players: i64,
    pub fps: Option<f64>,
    pub ping: Option<i64>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServersPage {
    pub servers: Vec<ServerInfo>,
    pub next_page_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserPresence {
    pub user_id: i64,
    pub presence_type: i32,
    pub place_id: Option<i64>,
    pub root_place_id: Option<i64>,
    pub game_id: Option<String>,
    pub universe_id: Option<i64>,
    pub last_location: String,
    pub last_online: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvatarThumbnail {
    pub user_id: i64,
    pub image_url: String,
}

/// Public game icon image URL for one universe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameIcon {
    pub universe_id: i64,
    pub image_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivateServerTarget {
    pub place_id: i64,
    pub link_code: String,
}

/// Game metadata for a place ID, including a cached icon as a data URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaceDetails {
    pub place_id: i64,
    pub universe_id: i64,
    pub name: String,
    pub icon: Option<String>,
}

impl RobloxClient {
    /// Searches games, or returns curated games when the query is empty.
    pub async fn search_games(&self, query: &str) -> Result<Vec<GameSummary>, CoreError> {
        let session_id = format!("{:016x}", rand::random::<u64>());
        let trimmed = query.trim();
        let searching = !trimmed.is_empty();

        let url = if searching {
            let normalized = validation::normalize_search_query(trimmed)?;
            format!(
                "{}/search-api/omni-search?searchQuery={}&sessionId={session_id}",
                self.endpoints.apis,
                urlencoding::encode(&normalized)
            )
        } else {
            format!(
                "{}/explore-api/v1/get-sorts?sessionId={session_id}",
                self.endpoints.apis
            )
        };

        let response = self.send_checked(Method::GET, &url, &[], None).await?;
        let body: Value = read_json(response).await?;

        let mut games = Vec::new();
        let mut seen = HashSet::new();
        if searching {
            if let Some(results) = body.get("searchResults").and_then(Value::as_array) {
                for group in results {
                    let Some(contents) = group.get("contents").and_then(Value::as_array) else {
                        continue;
                    };
                    for item in contents {
                        if item.get("contentType").and_then(Value::as_str) == Some("Game") {
                            push_game(&mut games, &mut seen, parse_game(item));
                        }
                    }
                }
            }
        } else if let Some(sorts) = body.get("sorts").and_then(Value::as_array) {
            for sort in sorts {
                let Some(items) = sort.get("games").and_then(Value::as_array) else {
                    continue;
                };
                for item in items {
                    push_game(&mut games, &mut seen, parse_game(item));
                }
            }
        }

        Ok(games)
    }

    /// Resolves a place ID to its game name and icon for saved-place shortcuts.
    pub async fn resolve_place(&self, place_id: i64) -> Result<PlaceDetails, CoreError> {
        let place_id = validation::validate_place_id(place_id)?;
        let universe_url = format!(
            "{}/universes/v1/places/{place_id}/universe",
            self.endpoints.apis
        );
        let response = self
            .send_checked(Method::GET, &universe_url, &[], None)
            .await?;
        let body: Value = read_json(response).await?;
        let universe_id = i64_field(&body, &["universeId"])
            .filter(|id| *id > 0)
            .ok_or_else(|| {
                CoreError::Parse("Roblox did not return a game for this place".into())
            })?;

        let details_url = format!(
            "{}/v1/games?universeIds={universe_id}",
            self.endpoints.games
        );
        let response = self
            .send_checked(Method::GET, &details_url, &[], None)
            .await?;
        let body: Value = read_json(response).await?;
        let name = body
            .get("data")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .and_then(|item| optional_text(item, "name", 200))
            .unwrap_or_else(|| format!("Place {place_id}"));
        let icon = self.fetch_game_icon(universe_id).await.unwrap_or(None);

        Ok(PlaceDetails {
            place_id,
            universe_id,
            name,
            icon,
        })
    }

    async fn fetch_game_icon(&self, universe_id: i64) -> Result<Option<String>, CoreError> {
        let url = format!(
            "{}/v1/games/icons?universeIds={universe_id}&returnPolicy=PlaceHolder&size={ICON_SIZE}&format=Png&isCircular=false",
            self.endpoints.thumbnails
        );
        let response = self.send_checked(Method::GET, &url, &[], None).await?;
        let body: Value = read_json(response).await?;
        let Some(image_url) = body
            .get("data")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .and_then(|item| item.get("imageUrl"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|url| is_allowed_thumbnail_url(url, &self.endpoints.thumbnails))
        else {
            return Ok(None);
        };

        let response = self.send_checked(Method::GET, image_url, &[], None).await?;
        let mime = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(|value| {
                value
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase()
            });
        let mime = match mime.as_deref() {
            Some("image/png") => "image/png",
            Some("image/jpeg") => "image/jpeg",
            _ => return Ok(None),
        };
        let bytes = read_bytes_limited(response, MAX_ICON_BYTES).await?;
        if bytes.is_empty() {
            return Ok(None);
        }
        let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
        Ok(Some(format!("data:{mime};base64,{encoded}")))
    }

    /// Returns the root place ID for a universe from the public games API.
    pub async fn root_place_for_universe(
        &self,
        universe_id: i64,
        token: Option<&str>,
    ) -> Result<i64, CoreError> {
        validation::validate_place_id(universe_id)?;
        let url = format!(
            "{}/v1/games?universeIds={universe_id}",
            self.endpoints.games
        );
        let headers = cookie_headers(token)?;
        let response = self.send_checked(Method::GET, &url, &headers, None).await?;
        let body: Value = read_json(response).await?;
        body.get("data")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .and_then(|item| i64_field(item, &["rootPlaceId"]))
            .filter(|id| *id > 0)
            .ok_or_else(|| CoreError::Parse("Roblox did not return a place for this game".into()))
    }

    /// Lists public servers for a place, optionally continuing from a page cursor.
    pub async fn get_servers(
        &self,
        place_id: i64,
        cursor: Option<&str>,
        token: Option<&str>,
    ) -> Result<ServersPage, CoreError> {
        let place_id = validation::validate_place_id(place_id)?;
        let mut url = format!(
            "{}/v1/games/{place_id}/servers/Public?sortOrder=Asc&limit=100",
            self.endpoints.games
        );
        if let Some(cursor) = cursor.map(str::trim).filter(|value| !value.is_empty()) {
            if cursor.len() > MAX_SEARCH_PAGE_CURSOR || cursor.chars().any(char::is_control) {
                return Err(CoreError::InvalidInput(
                    "The server page cursor is not valid".into(),
                ));
            }
            url.push_str("&cursor=");
            url.push_str(&urlencoding::encode(cursor));
        }

        let headers = cookie_headers(token)?;
        let response = self.send_checked(Method::GET, &url, &headers, None).await?;
        let body: Value = read_json(response).await?;

        let mut servers = Vec::new();
        if let Some(items) = body.get("data").and_then(Value::as_array) {
            for item in items {
                let Some(id) = item
                    .get("id")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|id| !id.is_empty() && id.len() <= 128)
                else {
                    continue;
                };
                servers.push(ServerInfo {
                    id: id.to_string(),
                    playing: i64_field(item, &["playing"]).unwrap_or(0).max(0),
                    max_players: i64_field(item, &["maxPlayers"]).unwrap_or(0).max(0),
                    fps: f64_field(item, &["fps"]).filter(|fps| fps.is_finite() && *fps >= 0.0),
                    ping: i64_field(item, &["ping"]).filter(|ping| *ping >= 0),
                    name: optional_text(item, "name", 120),
                });
            }
        }
        let next_page_cursor = body
            .get("nextPageCursor")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|cursor| !cursor.is_empty() && cursor.len() <= MAX_SEARCH_PAGE_CURSOR)
            .map(str::to_string);

        Ok(ServersPage {
            servers,
            next_page_cursor,
        })
    }

    /// Fetches presence for accounts in bounded batches.
    /// Roblox requires a signed-in session for this call; without one it returns 401.
    pub async fn get_presence(
        &self,
        user_ids: &[i64],
        token: Option<&str>,
    ) -> Result<Vec<UserPresence>, CoreError> {
        if user_ids.is_empty() {
            return Ok(Vec::new());
        }
        for user_id in user_ids {
            validation::validate_user_id(*user_id)?;
        }

        let url = format!("{}/v1/presence/users", self.endpoints.presence);
        let mut presence = Vec::with_capacity(user_ids.len());
        for chunk in user_ids.chunks(PRESENCE_BATCH_SIZE) {
            let body = serde_json::json!({ "userIds": chunk })
                .to_string()
                .into_bytes();
            let response = match token {
                Some(token) => {
                    let token = Zeroizing::new(validation::normalize_security_token(token)?);
                    self.send_authenticated(
                        Method::POST,
                        &url,
                        token.as_str(),
                        "https://www.roblox.com/",
                        &[("Content-Type", "application/json".to_string())],
                        Some(body),
                    )
                    .await?
                }
                None => {
                    let headers = cookie_headers(None)?;
                    self.send_checked(Method::POST, &url, &headers, Some(body))
                        .await?
                }
            };
            let payload: Value = read_json(response).await?;
            let Some(items) = payload.get("userPresences").and_then(Value::as_array) else {
                continue;
            };
            for item in items {
                let Some(user_id) = i64_field(item, &["userId"]).filter(|id| *id > 0) else {
                    continue;
                };
                presence.push(UserPresence {
                    user_id,
                    presence_type: i64_field(item, &["userPresenceType"])
                        .unwrap_or(0)
                        .clamp(0, 10) as i32,
                    place_id: i64_field(item, &["placeId"]).filter(|id| *id > 0),
                    root_place_id: i64_field(item, &["rootPlaceId"]).filter(|id| *id > 0),
                    game_id: optional_text(item, "gameId", 128),
                    universe_id: i64_field(item, &["universeId"]).filter(|id| *id > 0),
                    last_location: optional_text(item, "lastLocation", 120).unwrap_or_default(),
                    last_online: optional_text(item, "lastOnline", 64).unwrap_or_default(),
                });
            }
        }
        Ok(presence)
    }

    /// Fetches public avatar headshot image URLs for saved user IDs in bounded batches.
    pub async fn get_avatar_headshots(
        &self,
        user_ids: &[i64],
    ) -> Result<Vec<AvatarThumbnail>, CoreError> {
        if user_ids.is_empty() {
            return Ok(Vec::new());
        }
        for user_id in user_ids {
            validation::validate_user_id(*user_id)?;
        }
        let mut thumbnails = Vec::with_capacity(user_ids.len());
        for chunk in user_ids.chunks(PRESENCE_BATCH_SIZE) {
            let ids = chunk
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let url = format!(
                "{}/v1/users/avatar-headshot?userIds={ids}&size=150x150&format=Png&isCircular=true",
                self.endpoints.thumbnails
            );
            let response = self.send_checked(Method::GET, &url, &[], None).await?;
            let body: Value = read_json(response).await?;
            let Some(items) = body.get("data").and_then(Value::as_array) else {
                continue;
            };
            for item in items {
                let Some(user_id) = i64_field(item, &["targetId"]).filter(|id| *id > 0) else {
                    continue;
                };
                if item.get("state").and_then(Value::as_str) != Some("Completed") {
                    continue;
                }
                let Some(image_url) = item
                    .get("imageUrl")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|url| is_allowed_thumbnail_url(url, &self.endpoints.thumbnails))
                else {
                    continue;
                };
                thumbnails.push(AvatarThumbnail {
                    user_id,
                    image_url: image_url.to_string(),
                });
            }
        }
        Ok(thumbnails)
    }

    /// Fetches public game icon image URLs for saved universe IDs in bounded batches.
    pub async fn get_game_icons(&self, universe_ids: &[i64]) -> Result<Vec<GameIcon>, CoreError> {
        if universe_ids.is_empty() {
            return Ok(Vec::new());
        }
        for universe_id in universe_ids {
            if *universe_id <= 0 {
                return Err(CoreError::InvalidInput("The game ID is not valid".into()));
            }
        }
        let mut icons = Vec::with_capacity(universe_ids.len());
        for chunk in universe_ids.chunks(PRESENCE_BATCH_SIZE) {
            let ids = chunk
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let url = format!(
                "{}/v1/games/icons?universeIds={ids}&returnPolicy=PlaceHolder&size={ICON_SIZE}&format=Png&isCircular=false",
                self.endpoints.thumbnails
            );
            let response = self.send_checked(Method::GET, &url, &[], None).await?;
            let body: Value = read_json(response).await?;
            let Some(items) = body.get("data").and_then(Value::as_array) else {
                continue;
            };
            for item in items {
                let Some(universe_id) = i64_field(item, &["targetId"]).filter(|id| *id > 0) else {
                    continue;
                };
                if item.get("state").and_then(Value::as_str) != Some("Completed") {
                    continue;
                }
                let Some(image_url) = item
                    .get("imageUrl")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|url| is_allowed_thumbnail_url(url, &self.endpoints.thumbnails))
                else {
                    continue;
                };
                icons.push(GameIcon {
                    universe_id,
                    image_url: image_url.to_string(),
                });
            }
        }
        Ok(icons)
    }

    /// Downloads one public thumbnail image after the host allowlist and type checks.
    pub async fn fetch_thumbnail_image(
        &self,
        image_url: &str,
    ) -> Result<Option<(String, Vec<u8>)>, CoreError> {
        if !is_allowed_thumbnail_url(image_url, &self.endpoints.thumbnails) {
            return Ok(None);
        }
        let response = self.send_checked(Method::GET, image_url, &[], None).await?;
        let mime = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(|value| {
                value
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase()
            });
        let mime = match mime.as_deref() {
            Some("image/png") => "image/png",
            Some("image/jpeg") => "image/jpeg",
            _ => return Ok(None),
        };
        let bytes = read_bytes_limited(response, MAX_ICON_BYTES).await?;
        if bytes.is_empty() {
            return Ok(None);
        }
        Ok(Some((mime.to_string(), bytes)))
    }

    /// Resolves a Roblox private server share link or code into a launch target.
    pub async fn resolve_private_link(
        &self,
        token: &str,
        raw_link: &str,
    ) -> Result<PrivateServerTarget, CoreError> {
        let token = Zeroizing::new(validation::normalize_security_token(token)?);
        let input_code = normalize_private_link_input(raw_link)?;

        let url = format!("{}/sharelinks/v1/resolve-link", self.endpoints.apis);
        let extra_headers = [
            ("Content-Type", "application/json".to_string()),
            ("Origin", "https://www.roblox.com".to_string()),
        ];
        let body = serde_json::json!({
            "linkId": input_code,
            "linkType": "Server",
        })
        .to_string()
        .into_bytes();
        let response = self
            .send_authenticated(
                Method::POST,
                &url,
                &token,
                "https://www.roblox.com/share-links",
                &extra_headers,
                Some(body),
            )
            .await?;
        let payload: Value = read_json(response).await?;

        let server_data = payload
            .get("privateServerInviteData")
            .filter(|value| value.is_object())
            .or_else(|| payload.get("serverData"))
            .ok_or_else(|| {
                CoreError::Parse("Roblox did not return private server details".into())
            })?;

        let status = server_data
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_ascii_lowercase();
        let Some(resolved_code) = server_data
            .get("linkCode")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|code| !code.is_empty())
        else {
            if !status.is_empty() && status != "valid" && status != "expired" {
                return Err(CoreError::Auth(
                    "This private server link is not valid for this account".into(),
                ));
            }
            return Err(CoreError::Parse(
                "Roblox did not return a private server access code".into(),
            ));
        };
        let link_code = validation::normalize_private_server_code(resolved_code)?;

        let place_id = match i64_field(server_data, &["placeId"]).filter(|id| *id > 0) {
            Some(place_id) => place_id,
            None => {
                let universe_id = i64_field(server_data, &["universeId"])
                    .filter(|id| *id > 0)
                    .ok_or_else(|| {
                        CoreError::Parse(
                            "Roblox did not return a place for this private server".into(),
                        )
                    })?;
                self.root_place_for_universe(universe_id, Some(&token))
                    .await?
            }
        };

        Ok(PrivateServerTarget {
            place_id,
            link_code,
        })
    }
}

fn push_game(games: &mut Vec<GameSummary>, seen: &mut HashSet<i64>, game: Option<GameSummary>) {
    let Some(game) = game else {
        return;
    };
    if games.len() >= MAX_GAMES {
        return;
    }
    let key = if game.universe_id > 0 {
        game.universe_id
    } else {
        -game.place_id
    };
    if seen.insert(key) {
        games.push(game);
    }
}

fn parse_game(value: &Value) -> Option<GameSummary> {
    let universe_id = i64_field(value, &["universeId", "contentId", "id"]).unwrap_or(0);
    let place_id = i64_field(value, &["rootPlaceId", "placeId"]).unwrap_or(0);
    if universe_id <= 0 && place_id <= 0 {
        return None;
    }

    let name = optional_text(value, "name", 200).unwrap_or_else(|| "Untitled".into());
    let player_count = i64_field(value, &["playerCount", "playing"])
        .unwrap_or(0)
        .max(0);
    let up = f64_field(value, &["totalUpVotes"]).unwrap_or(0.0).max(0.0);
    let down = f64_field(value, &["totalDownVotes"])
        .unwrap_or(0.0)
        .max(0.0);
    let total = up + down;
    let like_percentage = if total > 0.0 {
        Some(((up / total) * 100.0).round().clamp(0.0, 100.0) as u32)
    } else {
        None
    };

    Some(GameSummary {
        universe_id,
        place_id,
        name,
        player_count,
        like_percentage,
    })
}

fn cookie_headers(token: Option<&str>) -> Result<Vec<(&'static str, String)>, CoreError> {
    match token {
        Some(token) => {
            let token = Zeroizing::new(validation::normalize_security_token(token)?);
            Ok(vec![(
                "Cookie",
                format!(".ROBLOSECURITY={}", token.as_str()),
            )])
        }
        None => Ok(Vec::new()),
    }
}

fn is_allowed_thumbnail_url(url: &str, thumbnail_base: &str) -> bool {
    if !thumbnail_base.is_empty() && url.starts_with(thumbnail_base) {
        return true;
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let host = host.split(':').next().unwrap_or("");
    host == "rbxcdn.com"
        || host.ends_with(".rbxcdn.com")
        || host == "roblox.com"
        || host.ends_with(".roblox.com")
}

async fn read_bytes_limited(
    mut response: reqwest::Response,
    max_bytes: usize,
) -> Result<Vec<u8>, CoreError> {
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| CoreError::Network("Failed to read the response from Roblox".into()))?
    {
        if body.len() + chunk.len() > max_bytes {
            return Err(CoreError::Parse(
                "Roblox returned an unexpectedly large response".into(),
            ));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn optional_text(value: &Value, key: &str, max_chars: usize) -> Option<String> {
    let text = value.get(key).and_then(Value::as_str)?.trim();
    if text.is_empty() {
        return None;
    }
    Some(text.chars().take(max_chars).collect())
}

fn i64_field(value: &Value, keys: &[&str]) -> Option<i64> {
    keys.iter().find_map(|key| {
        let field = value.get(*key)?;
        if let Some(number) = field.as_i64() {
            return Some(number);
        }
        if let Some(number) = field.as_u64() {
            return i64::try_from(number).ok();
        }
        if let Some(number) = field.as_f64() {
            if number.is_finite() && number.fract() == 0.0 {
                return Some(number as i64);
            }
        }
        field.as_str()?.trim().parse::<i64>().ok()
    })
}

fn f64_field(value: &Value, keys: &[&str]) -> Option<f64> {
    keys.iter().find_map(|key| {
        let field = value.get(*key)?;
        if let Some(number) = field.as_f64() {
            return Some(number);
        }
        field.as_str()?.trim().parse::<f64>().ok()
    })
}

fn normalize_private_link_input(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidInput(
            "Enter a private server link or code".into(),
        ));
    }

    let lower = trimmed.to_ascii_lowercase();
    let share_like = lower.starts_with("code=")
        || lower.contains("/share?")
        || lower.contains("/share-links")
        || lower.contains("type=server")
        || lower.contains("pid=server");

    let extracted = if let Some(code) = extract_param_recursive(trimmed, "privateServerLinkCode") {
        code
    } else if let Some(code) = extract_param_recursive(trimmed, "linkCode") {
        code
    } else if share_like {
        extract_param_recursive(trimmed, "code").unwrap_or_else(|| decode_component(trimmed))
    } else if trimmed
        .get(..4)
        .map(|head| head.eq_ignore_ascii_case("vip:"))
        .unwrap_or(false)
    {
        decode_component(trimmed[4..].trim())
    } else {
        decode_component(trimmed)
    };

    let value = if extracted.contains("://") || extracted.contains('?') {
        extract_param_recursive(&extracted, "privateServerLinkCode")
            .or_else(|| extract_param_recursive(&extracted, "linkCode"))
            .or_else(|| extract_param_recursive(&extracted, "code"))
            .unwrap_or(extracted)
    } else {
        extracted
    };

    validation::normalize_private_server_code(&value)
}

fn extract_param_recursive(input: &str, key: &str) -> Option<String> {
    if let Some(value) = extract_param(input, key) {
        return Some(value);
    }
    let decoded = decode_component(input);
    if decoded != input {
        if let Some(value) = extract_param(&decoded, key) {
            return Some(value);
        }
        let decoded_twice = decode_component(&decoded);
        if decoded_twice != decoded {
            return extract_param(&decoded_twice, key);
        }
    }
    None
}

fn extract_param(input: &str, key: &str) -> Option<String> {
    for part in input.split(['?', '&']) {
        let pair = part.split('#').next().unwrap_or(part);
        let Some((name, value)) = pair.split_once('=') else {
            continue;
        };
        if !name.eq_ignore_ascii_case(key) {
            continue;
        }
        let decoded = decode_component(value.trim());
        let cleaned = decoded.trim();
        if cleaned.is_empty()
            || cleaned.eq_ignore_ascii_case("null")
            || cleaned.eq_ignore_ascii_case("undefined")
        {
            continue;
        }
        return Some(cleaned.to_string());
    }
    None
}

fn decode_component(value: &str) -> String {
    urlencoding::decode(value)
        .map(|decoded| decoded.into_owned())
        .unwrap_or_else(|_| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::super::mock_server::{MockResponse, MockServer};
    use super::super::RobloxEndpoints;
    use super::*;
    use std::time::Duration;

    fn client_for(server: &MockServer) -> RobloxClient {
        let base = server.base_url();
        RobloxClient::builder()
            .endpoints(RobloxEndpoints {
                users: base.clone(),
                www: base.clone(),
                auth: base.clone(),
                games: base.clone(),
                apis: base.clone(),
                presence: base.clone(),
                thumbnails: base,
            })
            .retry_delay(Duration::from_millis(1))
            .build()
            .unwrap()
    }

    #[tokio::test]
    async fn search_filters_non_games_and_deduplicates() {
        let server = MockServer::start(|request| {
            assert!(request.path.starts_with("/search-api/omni-search?searchQuery=obby"));
            MockResponse::json(
                r#"{
                  "searchResults": [
                    { "contents": [
                      { "contentType": "Game", "universeId": 10, "rootPlaceId": 100, "name": "Obby One", "playerCount": 1200, "totalUpVotes": 75, "totalDownVotes": 25 },
                      { "contentType": "Game", "universeId": 10, "rootPlaceId": 100, "name": "Obby One Duplicate", "playerCount": 1 },
                      { "contentType": "User", "universeId": 11, "name": "NotAGame" },
                      { "contentType": "Game", "universeId": 12, "rootPlaceId": 120, "name": "  Obby Two  " }
                    ] }
                  ]
                }"#,
            )
        })
        .await;
        let client = client_for(&server);
        let games = client.search_games("obby").await.unwrap();
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].universe_id, 10);
        assert_eq!(games[0].place_id, 100);
        assert_eq!(games[0].like_percentage, Some(75));
        assert_eq!(games[0].player_count, 1200);
        assert_eq!(games[1].name, "Obby Two");
        assert_eq!(games[1].like_percentage, None);
    }

    #[tokio::test]
    async fn empty_query_uses_explore_sorts() {
        let server = MockServer::start(|request| {
            assert!(request.path.starts_with("/explore-api/v1/get-sorts?sessionId="));
            MockResponse::json(
                r#"{"sorts":[{"games":[{"universeId": 5, "rootPlaceId": 50, "name": "Popular", "playerCount": 999}]}]}"#,
            )
        })
        .await;
        let client = client_for(&server);
        let games = client.search_games("   ").await.unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].place_id, 50);
    }

    #[tokio::test]
    async fn servers_parse_page_and_encode_cursor() {
        let server = MockServer::start(|request| {
            assert!(request
                .path
                .starts_with("/v1/games/100/servers/Public?sortOrder=Asc&limit=100"));
            assert!(request.path.contains("cursor=abc%2B123"));
            MockResponse::json(
                r#"{
                  "data": [
                    { "id": "job-1", "playing": 5, "maxPlayers": 10, "fps": 59.8, "ping": 42, "name": "Server One" },
                    { "id": "job-2", "playing": "2", "maxPlayers": 10 },
                    { "playing": 3 }
                  ],
                  "nextPageCursor": "next-page"
                }"#,
            )
        })
        .await;
        let client = client_for(&server);
        let page = client
            .get_servers(100, Some("abc+123"), Some("synthetic-token-abc"))
            .await
            .unwrap();
        assert_eq!(page.servers.len(), 2);
        assert_eq!(page.servers[0].id, "job-1");
        assert_eq!(page.servers[0].fps, Some(59.8));
        assert_eq!(page.servers[1].playing, 2);
        assert_eq!(page.next_page_cursor.as_deref(), Some("next-page"));
        assert_eq!(
            server.requests()[0]
                .headers
                .get("cookie")
                .map(String::as_str),
            Some(".ROBLOSECURITY=synthetic-token-abc")
        );
    }

    #[tokio::test]
    async fn presence_parses_entries_and_batches_requests() {
        let server = MockServer::start(|_| {
            MockResponse::json(
                r#"{"userPresences":[
                  {"userId": 1, "userPresenceType": 2, "placeId": 10, "rootPlaceId": 11, "gameId": "job-1", "universeId": 9, "lastLocation": "Obby", "lastOnline": "2024-01-01T00:00:00Z"},
                  {"userId": 2, "userPresenceType": "1", "placeId": null},
                  {"userPresenceType": 0}
                ]}"#,
            )
        })
        .await;
        let client = client_for(&server);
        let ids: Vec<i64> = (0..150)
            .collect::<Vec<i64>>()
            .into_iter()
            .map(|value| value + 1)
            .collect();
        let presence = client.get_presence(&ids, None).await.unwrap();
        assert_eq!(presence.len(), 4);
        assert_eq!(presence[0].presence_type, 2);
        assert_eq!(presence[0].game_id.as_deref(), Some("job-1"));
        assert_eq!(presence[1].presence_type, 1);
        assert_eq!(presence[1].place_id, None);
        assert_eq!(server.requests().len(), 2);
        assert!(client.get_presence(&[], None).await.unwrap().is_empty());
        assert!(matches!(
            client.get_presence(&[0], None).await,
            Err(CoreError::InvalidInput(_))
        ));
    }

    #[tokio::test]
    async fn presence_sends_cookie_and_csrf_token_when_signed_in() {
        let server = MockServer::start(|request| {
            let has_cookie = request
                .headers
                .get("cookie")
                .map(|value| value == ".ROBLOSECURITY=synthetic-token-abc")
                .unwrap_or(false);
            let has_csrf = request
                .headers
                .get("x-csrf-token")
                .map(|value| value == "csrf-token")
                .unwrap_or(false);
            if has_cookie && has_csrf {
                MockResponse::json(r#"{"userPresences":[{"userId": 1, "userPresenceType": 1}]}"#)
            } else {
                MockResponse::empty(403).with_header("x-csrf-token", "csrf-token")
            }
        })
        .await;
        let client = client_for(&server);
        let presence = client
            .get_presence(&[1], Some("synthetic-token-abc"))
            .await
            .unwrap();
        assert_eq!(presence.len(), 1);
        assert_eq!(presence[0].presence_type, 1);
        assert_eq!(server.requests().len(), 2);
    }

    #[tokio::test]
    async fn avatar_headshots_are_fetched_and_downloaded() {
        let server = MockServer::start(|request| {
            if request.path.starts_with("/v1/users/avatar-headshot?userIds=1,2&") {
                let host = request.headers.get("host").cloned().unwrap_or_default();
                return MockResponse::json(format!(
                    r#"{{"data":[
                        {{"targetId": 1, "state": "Completed", "imageUrl": "http://{host}/head1.png"}},
                        {{"targetId": 2, "state": "Pending", "imageUrl": "http://{host}/head2.png"}},
                        {{"targetId": 3, "state": "Completed", "imageUrl": "https://evil.example/x.png"}}
                    ]}}"#
                ));
            }
            match request.path.as_str() {
                "/head1.png" => MockResponse {
                    status: 200,
                    headers: vec![("Content-Type".into(), "image/png".into())],
                    body: "PNGDATA".into(),
                },
                _ => MockResponse::empty(404),
            }
        })
        .await;
        let client = client_for(&server);
        let shots = client.get_avatar_headshots(&[1, 2]).await.unwrap();
        assert_eq!(shots.len(), 1);
        assert_eq!(shots[0].user_id, 1);
        let (mime, bytes) = client
            .fetch_thumbnail_image(&shots[0].image_url)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(mime, "image/png");
        assert_eq!(bytes, b"PNGDATA");
        assert!(client
            .fetch_thumbnail_image("https://evil.example/x.png")
            .await
            .unwrap()
            .is_none());
        assert!(client.get_avatar_headshots(&[]).await.unwrap().is_empty());
        assert!(matches!(
            client.get_avatar_headshots(&[0]).await,
            Err(CoreError::InvalidInput(_))
        ));
    }

    #[tokio::test]
    async fn game_icons_are_fetched_and_untrusted_ones_dropped() {
        let server = MockServer::start(|request| {
            if request
                .path
                .starts_with("/v1/games/icons?universeIds=10,20&")
            {
                let host = request.headers.get("host").cloned().unwrap_or_default();
                return MockResponse::json(format!(
                    r#"{{"data":[
                        {{"targetId": 10, "state": "Completed", "imageUrl": "http://{host}/icon10.png"}},
                        {{"targetId": 20, "state": "Pending", "imageUrl": "http://{host}/icon20.png"}},
                        {{"targetId": 30, "state": "Completed", "imageUrl": "https://evil.example/x.png"}}
                    ]}}"#
                ));
            }
            MockResponse::empty(404)
        })
        .await;
        let client = client_for(&server);
        let icons = client.get_game_icons(&[10, 20]).await.unwrap();
        assert_eq!(icons.len(), 1);
        assert_eq!(icons[0].universe_id, 10);
        assert!(icons[0].image_url.ends_with("/icon10.png"));
        assert!(client.get_game_icons(&[]).await.unwrap().is_empty());
        assert!(matches!(
            client.get_game_icons(&[0]).await,
            Err(CoreError::InvalidInput(_))
        ));
    }

    #[tokio::test]
    async fn resolves_private_link_with_csrf_and_root_place_fallback() {
        let server = MockServer::start(|request| {
            if request.path == "/v1/games?universeIds=555" {
                return MockResponse::json(r#"{"data":[{"rootPlaceId":777}]}"#);
            }
            if request
                .headers
                .get("x-csrf-token")
                .map(|value| value == "csrf-token")
                .unwrap_or(false)
            {
                match request.path.as_str() {
                    "/sharelinks/v1/resolve-link" => MockResponse::json(
                        r#"{"privateServerInviteData":{"status":"Valid","linkCode":"synthetic-link-code","universeId":555}}"#,
                    ),
                    _ => MockResponse::empty(404),
                }
            } else {
                MockResponse::empty(403).with_header("x-csrf-token", "csrf-token")
            }
        })
        .await;
        let client = client_for(&server);
        let target = client
            .resolve_private_link(
                "synthetic-token-abc",
                "https://www.roblox.com/share-links?code=synthetic-link-code&type=Server",
            )
            .await
            .unwrap();
        assert_eq!(target.place_id, 777);
        assert_eq!(target.link_code, "synthetic-link-code");
        let requests = server.requests();
        assert_eq!(requests.len(), 3);
        assert!(requests[1]
            .body
            .contains(r#""linkId":"synthetic-link-code""#));
    }

    #[tokio::test]
    async fn resolves_place_with_icon_data_url() {
        let server = MockServer::start(|request| match request.path.as_str() {
            "/universes/v1/places/1818/universe" => MockResponse::json(r#"{"universeId": 42}"#),
            "/v1/games?universeIds=42" => {
                MockResponse::json(r#"{"data":[{"rootPlaceId":1818,"name":"  Crossroads  "}]}"#)
            }
            "/v1/games/icons?universeIds=42&returnPolicy=PlaceHolder&size=128x128&format=Png&isCircular=false" => {
                let host = request.headers.get("host").cloned().unwrap_or_default();
                MockResponse::json(format!(
                    r#"{{"data":[{{"imageUrl":"http://{host}/icon.png"}}]}}"#
                ))
            }
            "/icon.png" => MockResponse {
                status: 200,
                headers: vec![("Content-Type".into(), "image/png".into())],
                body: "PNGDATA".into(),
            },
            _ => MockResponse::empty(404),
        })
        .await;
        let client = client_for(&server);
        let details = client.resolve_place(1818).await.unwrap();
        assert_eq!(details.place_id, 1818);
        assert_eq!(details.universe_id, 42);
        assert_eq!(details.name, "Crossroads");
        assert_eq!(
            details.icon.as_deref(),
            Some("data:image/png;base64,UE5HREFUQQ==")
        );
    }

    #[tokio::test]
    async fn place_resolution_rejects_untrusted_icon_urls() {
        let server = MockServer::start(|request| match request.path.as_str() {
            "/universes/v1/places/99/universe" => MockResponse::json(r#"{"universeId": 7}"#),
            "/v1/games?universeIds=7" => {
                MockResponse::json(r#"{"data":[{"rootPlaceId":99,"name":""}]}"#)
            }
            "/v1/games/icons?universeIds=7&returnPolicy=PlaceHolder&size=128x128&format=Png&isCircular=false" => {
                MockResponse::json(r#"{"data":[{"imageUrl":"http://evil.example/icon.png"}]}"#)
            }
            _ => MockResponse::empty(404),
        })
        .await;
        let client = client_for(&server);
        let details = client.resolve_place(99).await.unwrap();
        assert_eq!(details.name, "Place 99");
        assert_eq!(details.icon, None);
    }

    #[test]
    fn private_link_input_normalization_handles_supported_forms() {
        assert_eq!(
            normalize_private_link_input("vip:abc123").unwrap(),
            "abc123"
        );
        assert_eq!(
            normalize_private_link_input(
                "https://www.roblox.com/games/123?privateServerLinkCode=code-456"
            )
            .unwrap(),
            "code-456"
        );
        assert_eq!(
            normalize_private_link_input("https://www.roblox.com/share?code=code-789&type=Server")
                .unwrap(),
            "code-789"
        );
        assert_eq!(
            normalize_private_link_input("  plain-code  ").unwrap(),
            "plain-code"
        );
        assert!(normalize_private_link_input("   ").is_err());
    }
}
