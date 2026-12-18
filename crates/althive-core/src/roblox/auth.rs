use reqwest::header::HeaderMap;
use reqwest::{Method, Response, StatusCode};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::{read_json, status_error, RobloxClient};
use crate::error::CoreError;
use crate::validation;

const MAX_TICKET_LEN: usize = 4_096;

/// Roblox identity returned by cookie validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthenticatedUser {
    pub user_id: i64,
    pub username: String,
    pub display_name: String,
}

#[derive(Deserialize)]
struct UsersAuthenticatedResponse {
    id: i64,
    name: String,
    #[serde(rename = "displayName", default)]
    display_name: String,
}

#[derive(Deserialize)]
struct WebAccountResponse {
    #[serde(rename = "UserId", default)]
    user_id: i64,
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "DisplayName", default)]
    display_name: String,
}

impl RobloxClient {
    /// Checks whether a session cookie is still valid and returns the account identity.
    pub async fn validate_cookie(&self, token: &str) -> Result<AuthenticatedUser, CoreError> {
        let token = Zeroizing::new(validation::normalize_security_token(token)?);
        let headers = [("Cookie", cookie_header(&token))];
        let url = format!("{}/v1/users/authenticated", self.endpoints.users);
        let response = self.send(Method::GET, &url, &headers, None).await?;

        match response.status().as_u16() {
            200..=299 => {
                let parsed: UsersAuthenticatedResponse = read_json(response).await?;
                build_user(parsed.id, &parsed.name, &parsed.display_name)
            }
            401 | 403 => Err(CoreError::Auth(
                "This account cookie is invalid or has expired".into(),
            )),
            404 | 405 => {
                // Fall back to the web account endpoint when the API endpoint is unavailable.
                let fallback_url = format!("{}/my/account/json", self.endpoints.www);
                let fallback = self
                    .send(Method::GET, &fallback_url, &headers, None)
                    .await?;
                if !fallback.status().is_success() {
                    return Err(match fallback.status() {
                        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                            CoreError::Auth("This account cookie is invalid or has expired".into())
                        }
                        other => status_error(other),
                    });
                }
                let parsed: WebAccountResponse = read_json(fallback).await?;
                build_user(parsed.user_id, &parsed.name, &parsed.display_name)
            }
            other => Err(status_error(
                StatusCode::from_u16(other).unwrap_or(StatusCode::BAD_REQUEST),
            )),
        }
    }

    /// Exchanges a session cookie for a short-lived authentication ticket used to launch a game.
    pub async fn fetch_auth_ticket(&self, token: &str, place_id: i64) -> Result<String, CoreError> {
        let token = Zeroizing::new(validation::normalize_security_token(token)?);
        let place_id = validation::validate_place_id(place_id)?;
        let url = format!("{}/v1/authentication-ticket/", self.endpoints.auth);
        let referer = format!("https://www.roblox.com/games/{place_id}");
        let extra_headers = [
            ("Content-Type", "application/json".to_string()),
            ("RBXAuthenticationNegotiation", "1".to_string()),
        ];

        let response = self
            .send_authenticated(
                Method::POST,
                &url,
                &token,
                &referer,
                &extra_headers,
                Some(b"{}".to_vec()),
            )
            .await?;
        if !response.status().is_success() {
            return Err(status_error(response.status()));
        }

        let ticket = response
            .headers()
            .get("rbx-authentication-ticket")
            .and_then(|value| value.to_str().ok())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                CoreError::Auth("Roblox did not return an authentication ticket".into())
            })?;
        if ticket.len() > MAX_TICKET_LEN
            || !ticket
                .bytes()
                .all(|byte| byte.is_ascii_graphic() && !byte.is_ascii_whitespace())
        {
            return Err(CoreError::Auth(
                "Roblox returned an unsupported authentication ticket".into(),
            ));
        }
        Ok(ticket.to_string())
    }

    /// Sends a cookie-authenticated request, negotiating the CSRF token when Roblox asks for it.
    pub(crate) async fn send_authenticated(
        &self,
        method: Method,
        url: &str,
        token: &str,
        referer: &str,
        extra_headers: &[(&str, String)],
        body: Option<Vec<u8>>,
    ) -> Result<Response, CoreError> {
        let mut headers = Vec::with_capacity(extra_headers.len() + 2);
        headers.push(("Cookie", cookie_header(token)));
        headers.push(("Referer", referer.to_string()));
        headers.extend(extra_headers.iter().cloned());

        let response = self
            .send(method.clone(), url, &headers, body.clone())
            .await?;
        if response.status() != StatusCode::FORBIDDEN {
            return if response.status().is_success() {
                Ok(response)
            } else {
                Err(status_error(response.status()))
            };
        }

        let Some(csrf_token) = csrf_from_headers(response.headers()) else {
            return Err(status_error(response.status()));
        };
        headers.push(("X-CSRF-TOKEN", csrf_token));
        let retried = self.send(method, url, &headers, body).await?;
        if retried.status().is_success() {
            Ok(retried)
        } else {
            Err(status_error(retried.status()))
        }
    }
}

fn cookie_header(token: &str) -> String {
    format!(".ROBLOSECURITY={token}")
}

fn csrf_from_headers(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-csrf-token")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty() && value.len() <= 2_048)
        .map(str::to_string)
}

fn build_user(
    user_id: i64,
    name: &str,
    display_name: &str,
) -> Result<AuthenticatedUser, CoreError> {
    let user_id = validation::validate_user_id(user_id)?;
    let username = validation::normalize_username(name)?;
    let display_name = validation::normalize_display_name(display_name)?;
    Ok(AuthenticatedUser {
        user_id,
        display_name: if display_name.is_empty() {
            username.clone()
        } else {
            display_name
        },
        username,
    })
}

#[cfg(test)]
mod tests {
    use super::super::mock_server::{MockResponse, MockServer};
    use super::super::RobloxEndpoints;
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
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
    async fn validates_cookie_and_sends_cookie_header() {
        let server = MockServer::start(|request| {
            if request.path == "/v1/users/authenticated" {
                MockResponse::json(
                    r#"{"id": 12345, "name": "SyntheticUser", "displayName": "Synthetic Display"}"#,
                )
            } else {
                MockResponse::empty(404)
            }
        })
        .await;
        let client = client_for(&server);
        let user = client
            .validate_cookie(".ROBLOSECURITY=synthetic-token-abc123")
            .await
            .unwrap();
        assert_eq!(user.user_id, 12345);
        assert_eq!(user.username, "SyntheticUser");
        assert_eq!(user.display_name, "Synthetic Display");

        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].headers.get("cookie").map(String::as_str),
            Some(".ROBLOSECURITY=synthetic-token-abc123")
        );
    }

    #[tokio::test]
    async fn invalid_cookie_maps_to_auth_error_without_leaking_body() {
        let server = MockServer::start(|_| {
            MockResponse::json(r#"{"errors":[{"message":"secret-body-should-not-leak"}]}"#)
                .with_status(401)
        })
        .await;
        let client = client_for(&server);
        let error = client
            .validate_cookie("synthetic-token-invalid")
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::Auth(_)));
        assert!(!error.to_string().contains("secret-body-should-not-leak"));
    }

    #[tokio::test]
    async fn falls_back_to_web_account_endpoint() {
        let server = MockServer::start(|request| match request.path.as_str() {
            "/v1/users/authenticated" => MockResponse::empty(404),
            "/my/account/json" => MockResponse::json(
                r#"{"UserId": 77, "Name": "FallbackUser", "DisplayName": "Fallback"}"#,
            ),
            _ => MockResponse::empty(404),
        })
        .await;
        let client = client_for(&server);
        let user = client
            .validate_cookie("synthetic-token-fallback")
            .await
            .unwrap();
        assert_eq!(user.user_id, 77);
        assert_eq!(user.username, "FallbackUser");
        assert_eq!(user.display_name, "Fallback");
    }

    #[tokio::test]
    async fn fetch_auth_ticket_handles_csrf_challenge() {
        let csrf_requests = Arc::new(AtomicUsize::new(0));
        let counter = csrf_requests.clone();
        let server = MockServer::start(move |request| {
            let has_csrf = request
                .headers
                .get("x-csrf-token")
                .map(|value| value == "csrf-token-123")
                .unwrap_or(false);
            if !has_csrf {
                counter.fetch_add(1, Ordering::SeqCst);
                return MockResponse::empty(403)
                    .with_header("x-csrf-token", "csrf-token-123")
                    .with_header("content-type", "application/json");
            }
            MockResponse::empty(200)
                .with_header("rbx-authentication-ticket", "synthetic-ticket-value")
        })
        .await;
        let client = client_for(&server);
        let ticket = client
            .fetch_auth_ticket("synthetic-token-abc123", 920587237)
            .await
            .unwrap();
        assert_eq!(ticket, "synthetic-ticket-value");

        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(
            requests[0].headers.get("referer").map(String::as_str),
            Some("https://www.roblox.com/games/920587237")
        );
        assert_eq!(
            requests[1].headers.get("x-csrf-token").map(String::as_str),
            Some("csrf-token-123")
        );
        assert!(requests.iter().all(
            |request| request.method == "POST" && request.path == "/v1/authentication-ticket/"
        ));
    }

    #[tokio::test]
    async fn missing_auth_ticket_header_is_an_error() {
        let server = MockServer::start(|_| MockResponse::empty(200)).await;
        let client = client_for(&server);
        let error = client
            .fetch_auth_ticket("synthetic-token-abc123", 1)
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::Auth(_)));
    }
}
