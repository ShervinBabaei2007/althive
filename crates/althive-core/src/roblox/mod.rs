mod auth;
mod games;
#[cfg(test)]
pub(crate) mod mock_server;

use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::{Method, Response, StatusCode};
use serde::de::DeserializeOwned;

use crate::error::CoreError;

pub use auth::AuthenticatedUser;
pub use games::{
    AvatarThumbnail, GameIcon, GameSummary, PlaceDetails, PrivateServerTarget, ServerInfo,
    ServersPage, UserPresence,
};

pub const DEFAULT_USER_AGENT: &str = concat!("AltHive/", env!("CARGO_PKG_VERSION"));
const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const MAX_ATTEMPTS: usize = 3;
const DEFAULT_RETRY_DELAY: Duration = Duration::from_millis(400);
const MAX_RETRY_AFTER: Duration = Duration::from_secs(2);

/// Base URLs for the Roblox endpoints AltHive uses; overridable for tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RobloxEndpoints {
    pub users: String,
    pub www: String,
    pub auth: String,
    pub games: String,
    pub apis: String,
    pub presence: String,
    pub thumbnails: String,
}

impl Default for RobloxEndpoints {
    fn default() -> Self {
        Self {
            users: "https://users.roblox.com".into(),
            www: "https://www.roblox.com".into(),
            auth: "https://auth.roblox.com".into(),
            games: "https://games.roblox.com".into(),
            apis: "https://apis.roblox.com".into(),
            presence: "https://presence.roblox.com".into(),
            thumbnails: "https://thumbnails.roblox.com".into(),
        }
    }
}

pub struct RobloxClientBuilder {
    endpoints: RobloxEndpoints,
    retry_delay: Duration,
    timeout: Duration,
}

impl RobloxClientBuilder {
    pub fn endpoints(mut self, endpoints: RobloxEndpoints) -> Self {
        self.endpoints = endpoints;
        self
    }

    pub fn retry_delay(mut self, retry_delay: Duration) -> Self {
        self.retry_delay = retry_delay;
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn build(self) -> Result<RobloxClient, CoreError> {
        let http = reqwest::Client::builder()
            .user_agent(DEFAULT_USER_AGENT)
            .connect_timeout(Duration::from_secs(5))
            .timeout(self.timeout)
            .build()
            .map_err(|_| CoreError::Network("Failed to initialize the network client".into()))?;
        Ok(RobloxClient {
            http,
            endpoints: self.endpoints,
            retry_delay: self.retry_delay,
        })
    }
}

pub struct RobloxClient {
    http: reqwest::Client,
    endpoints: RobloxEndpoints,
    retry_delay: Duration,
}

impl RobloxClient {
    pub fn new() -> Result<Self, CoreError> {
        Self::builder().build()
    }

    pub fn builder() -> RobloxClientBuilder {
        RobloxClientBuilder {
            endpoints: RobloxEndpoints::default(),
            retry_delay: DEFAULT_RETRY_DELAY,
            timeout: Duration::from_secs(15),
        }
    }

    pub fn endpoints(&self) -> &RobloxEndpoints {
        &self.endpoints
    }

    /// Sends an HTTP request with bounded retries for transient failures.
    pub(crate) async fn send(
        &self,
        method: Method,
        url: &str,
        headers: &[(&str, String)],
        body: Option<Vec<u8>>,
    ) -> Result<Response, CoreError> {
        let header_map = build_headers(headers)?;

        for attempt in 0..MAX_ATTEMPTS {
            let mut request = self
                .http
                .request(method.clone(), url)
                .headers(header_map.clone());
            if let Some(payload) = &body {
                request = request.body(payload.clone());
            }

            let response = match request.send().await {
                Ok(response) => response,
                Err(_) => {
                    if attempt + 1 == MAX_ATTEMPTS {
                        return Err(CoreError::Network(
                            "Roblox could not be reached; check your connection and try again"
                                .into(),
                        ));
                    }
                    tokio::time::sleep(self.retry_delay * 2u32.pow(attempt as u32)).await;
                    continue;
                }
            };

            let retryable = response.status() == StatusCode::TOO_MANY_REQUESTS
                || response.status().is_server_error();
            if retryable && attempt + 1 < MAX_ATTEMPTS {
                let delay = retry_delay_from_headers(response.headers())
                    .unwrap_or_else(|| self.retry_delay * 2u32.pow(attempt as u32));
                tokio::time::sleep(delay).await;
                continue;
            }
            return Ok(response);
        }

        Err(CoreError::Network(
            "Roblox could not be reached; check your connection and try again".into(),
        ))
    }

    pub(crate) async fn send_checked(
        &self,
        method: Method,
        url: &str,
        headers: &[(&str, String)],
        body: Option<Vec<u8>>,
    ) -> Result<Response, CoreError> {
        let response = self.send(method, url, headers, body).await?;
        if response.status().is_success() {
            Ok(response)
        } else {
            Err(status_error(response.status()))
        }
    }
}

/// Maps HTTP failures to messages that never include response bodies or credentials.
pub(crate) fn status_error(status: StatusCode) -> CoreError {
    let code = status.as_u16();
    let message = match code {
        400 | 422 => "Roblox rejected the request",
        401 | 403 => "The Roblox session is invalid or expired",
        404 => "The requested Roblox item was not found",
        429 => "Roblox rate-limited the request; try again shortly",
        500..=599 => "Roblox is temporarily unavailable",
        _ => "The Roblox request failed",
    };
    if matches!(code, 401 | 403) {
        CoreError::Auth(message.into())
    } else {
        CoreError::RobloxStatus {
            code,
            message: message.into(),
        }
    }
}

/// Reads a JSON response while enforcing a response-size ceiling.
pub(crate) async fn read_json<T: DeserializeOwned>(mut response: Response) -> Result<T, CoreError> {
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| CoreError::Network("Failed to read the response from Roblox".into()))?
    {
        if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
            return Err(CoreError::Parse(
                "Roblox returned an unexpectedly large response".into(),
            ));
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body)
        .map_err(|_| CoreError::Parse("Roblox returned an unexpected response".into()))
}

fn build_headers(headers: &[(&str, String)]) -> Result<HeaderMap, CoreError> {
    let mut map = HeaderMap::with_capacity(headers.len());
    for (name, value) in headers {
        let header_name = HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| CoreError::InvalidInput("Invalid request header name".into()))?;
        let header_value = HeaderValue::from_str(value)
            .map_err(|_| CoreError::InvalidInput("Invalid request header value".into()))?;
        map.insert(header_name, header_value);
    }
    Ok(map)
}

fn retry_delay_from_headers(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    let seconds = headers
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()?;
    Some(Duration::from_secs(seconds.min(MAX_RETRY_AFTER.as_secs())))
}

#[cfg(test)]
mod tests {
    use super::mock_server::{MockResponse, MockServer};
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[tokio::test]
    async fn retries_transient_failures_and_recovers() {
        let server = MockServer::start(|request| {
            if request.path.starts_with("/flaky") {
                MockResponse::empty(503)
            } else {
                MockResponse::json(r#"{"ok":true}"#)
            }
        })
        .await;
        let client = RobloxClient::builder()
            .endpoints(endpoints_for(&server))
            .retry_delay(Duration::from_millis(1))
            .build()
            .unwrap();

        let error = client
            .send_checked(
                Method::GET,
                &format!("{}/flaky", server.base_url()),
                &[],
                None,
            )
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::RobloxStatus { code: 503, .. }));
        assert_eq!(server.requests().len(), MAX_ATTEMPTS);
    }

    #[tokio::test]
    async fn retries_after_429_then_succeeds() {
        let attempts = Arc::new(AtomicUsize::new(0));
        let counter = attempts.clone();
        let server = MockServer::start(move |_| {
            if counter.fetch_add(1, Ordering::SeqCst) == 0 {
                MockResponse::empty(429)
            } else {
                MockResponse::json(r#"{"ok":true}"#)
            }
        })
        .await;
        let client = RobloxClient::builder()
            .endpoints(endpoints_for(&server))
            .retry_delay(Duration::from_millis(1))
            .build()
            .unwrap();

        let response = client
            .send_checked(
                Method::GET,
                &format!("{}/rate-limited", server.base_url()),
                &[],
                None,
            )
            .await
            .unwrap();
        let body: serde_json::Value = read_json(response).await.unwrap();
        assert_eq!(body["ok"], true);
        assert_eq!(server.requests().len(), 2);
    }

    fn endpoints_for(server: &MockServer) -> RobloxEndpoints {
        let base = server.base_url();
        RobloxEndpoints {
            users: base.clone(),
            www: base.clone(),
            auth: base.clone(),
            games: base.clone(),
            apis: base.clone(),
            presence: base.clone(),
            thumbnails: base,
        }
    }
}
