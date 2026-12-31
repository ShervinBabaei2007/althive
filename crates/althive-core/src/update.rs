use std::time::Duration;

use reqwest::Method;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::roblox::{read_json, status_error};

/// Latest-release endpoint for this project's GitHub repository.
/// Update checks are explicit and local: nothing else is sent anywhere.
pub const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/ShervinBabaei2007/althive/releases/latest";

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Full changelog bundled at build time so the update history works offline.
pub const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

/// Longest release summary shown in the update dialogs.
pub const MAX_RELEASE_NOTES_CHARS: usize = 4_000;

/// The newest published release, reduced to what the UI needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LatestRelease {
    pub version: String,
    pub download_url: String,
    /// Release summary from the GitHub release body; empty when none was written.
    pub release_notes: String,
}

/// Result of an update check, safe to show and to log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub download_url: Option<String>,
    pub release_notes: Option<String>,
}

#[derive(Deserialize)]
struct GitHubRelease {
    #[serde(rename = "tag_name", default)]
    tag_name: String,
    #[serde(rename = "html_url", default)]
    html_url: String,
    #[serde(default)]
    body: String,
}

/// Cleans untrusted release notes and caps their length for the UI.
pub fn sanitize_release_notes(raw: &str) -> String {
    let cleaned: String = raw
        .replace("\r\n", "\n")
        .chars()
        .filter(|character| *character == '\n' || *character == '\t' || !character.is_control())
        .take(MAX_RELEASE_NOTES_CHARS)
        .collect();
    cleaned.trim().to_string()
}

/// Parses `v1.2.3` / `1.2.3` into comparable numeric parts.
/// Returns `None` for anything that is not exactly three numeric parts.
pub fn parse_semver(tag: &str) -> Option<(u64, u64, u64)> {
    let trimmed = tag.trim().trim_start_matches(['v', 'V']);
    let mut parts = trimmed.split('.');
    let major = parts.next()?.trim().parse().ok()?;
    let minor = parts.next()?.trim().parse().ok()?;
    let patch = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Fetches the latest release; `Ok(None)` when the repository has no releases yet.
pub async fn fetch_latest_release(
    http: &reqwest::Client,
    url: &str,
) -> Result<Option<LatestRelease>, CoreError> {
    let response = http
        .request(Method::GET, url)
        .send()
        .await
        .map_err(|_| CoreError::Network("Could not reach the update service".into()))?;
    if response.status().as_u16() == 404 {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err(status_error(response.status()));
    }
    let release: GitHubRelease = read_json(response).await?;
    let version = release.tag_name.trim().to_string();
    if version.is_empty() || version.len() > 64 {
        return Err(CoreError::Parse(
            "The update service returned an unexpected response".into(),
        ));
    }
    Ok(Some(LatestRelease {
        version,
        download_url: release.html_url.trim().to_string(),
        release_notes: sanitize_release_notes(&release.body),
    }))
}

/// Compares a fetched release against the running version.
pub fn build_update_check(latest: Option<LatestRelease>) -> UpdateCheck {
    match latest {
        Some(release) => {
            let newer = match (
                parse_semver(CURRENT_VERSION),
                parse_semver(&release.version),
            ) {
                (Some(current), Some(latest_version)) => latest_version > current,
                _ => false,
            };
            UpdateCheck {
                current_version: CURRENT_VERSION.into(),
                latest_version: Some(release.version),
                update_available: newer,
                download_url: Some(release.download_url),
                release_notes: (!release.release_notes.is_empty()).then_some(release.release_notes),
            }
        }
        None => UpdateCheck {
            current_version: CURRENT_VERSION.into(),
            latest_version: None,
            update_available: false,
            download_url: None,
            release_notes: None,
        },
    }
}

/// Checks GitHub for a newer release. Fails with a network error only when
/// the service cannot be reached; "no releases" is a successful empty result.
pub async fn check_for_updates() -> Result<UpdateCheck, CoreError> {
    let http = reqwest::Client::builder()
        .user_agent(format!("AltHive/{CURRENT_VERSION}"))
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| CoreError::Network("Failed to initialize the update client".into()))?;
    let latest = fetch_latest_release(&http, GITHUB_LATEST_RELEASE_URL).await?;
    Ok(build_update_check(latest))
}

#[cfg(test)]
mod tests {
    use crate::roblox::mock_server::{MockResponse, MockServer};

    use super::*;
    use std::time::Duration as StdDuration;

    #[test]
    fn bundled_changelog_lists_current_release() {
        assert!(CHANGELOG.contains("## [Unreleased]"));
        assert!(CHANGELOG.contains(&format!("## [{}]", CURRENT_VERSION)));
    }

    #[test]
    fn semver_parsing_handles_tags_and_rejects_garbage() {
        assert_eq!(parse_semver("v0.13.0"), Some((0, 13, 0)));
        assert_eq!(parse_semver("0.14.1"), Some((0, 14, 1)));
        assert_eq!(parse_semver("  V1.2.3 "), Some((1, 2, 3)));
        assert_eq!(parse_semver("1.2"), None);
        assert_eq!(parse_semver("1.2.3.4"), None);
        assert_eq!(parse_semver("1.2.3-beta"), None);
        assert_eq!(parse_semver(""), None);
        assert_eq!(parse_semver("release"), None);
    }

    #[test]
    fn update_availability_compares_numerically() {
        let newer = build_update_check(Some(LatestRelease {
            version: "v9.9.9".into(),
            download_url: "https://example.com/release".into(),
            release_notes: "- Faster clicking".into(),
        }));
        assert!(newer.update_available);
        assert_eq!(newer.latest_version.as_deref(), Some("v9.9.9"));
        assert_eq!(newer.release_notes.as_deref(), Some("- Faster clicking"));

        let same = build_update_check(Some(LatestRelease {
            version: format!("v{CURRENT_VERSION}"),
            download_url: String::new(),
            release_notes: String::new(),
        }));
        assert!(!same.update_available);
        assert_eq!(same.release_notes, None);

        let older = build_update_check(Some(LatestRelease {
            version: "v0.1.0".into(),
            download_url: String::new(),
            release_notes: String::new(),
        }));
        assert!(!older.update_available);

        let none = build_update_check(None);
        assert!(!none.update_available);
        assert_eq!(none.latest_version, None);
        assert_eq!(none.release_notes, None);
    }

    #[test]
    fn unparseable_latest_version_does_not_claim_an_update() {
        let check = build_update_check(Some(LatestRelease {
            version: "nightly".into(),
            download_url: String::new(),
            release_notes: String::new(),
        }));
        assert!(!check.update_available);
    }

    #[test]
    fn release_notes_are_cleaned_and_capped() {
        assert_eq!(
            sanitize_release_notes("  - One\r\n- Two\u{0007} \n"),
            "- One\n- Two"
        );
        assert_eq!(sanitize_release_notes("\r\n \t"), "");
        let long = "a".repeat(MAX_RELEASE_NOTES_CHARS + 50);
        assert_eq!(
            sanitize_release_notes(&long).chars().count(),
            MAX_RELEASE_NOTES_CHARS
        );
    }

    fn client_for() -> reqwest::Client {
        reqwest::Client::builder()
            .timeout(StdDuration::from_secs(5))
            .build()
            .unwrap()
    }

    #[tokio::test]
    async fn fetches_latest_release_from_the_service() {
        let server = MockServer::start(|_| {
            MockResponse::json(
                "{\"tag_name\": \"v0.14.0\", \"html_url\": \"https://github.com/example/repo/releases/tag/v0.14.0\", \"body\": \"## Changes\\r\\n- Faster clicking\\r\\n\"}",
            )
        })
        .await;
        let release = fetch_latest_release(&client_for(), &server.base_url())
            .await
            .unwrap()
            .expect("release");
        assert_eq!(release.version, "v0.14.0");
        assert!(release.download_url.starts_with("https://github.com/"));
        assert_eq!(release.release_notes, "## Changes\n- Faster clicking");
    }

    #[tokio::test]
    async fn missing_releases_are_an_empty_result() {
        let server = MockServer::start(|_| MockResponse::empty(404)).await;
        let release = fetch_latest_release(&client_for(), &server.base_url())
            .await
            .unwrap();
        assert!(release.is_none());
    }

    #[tokio::test]
    async fn service_failures_become_network_or_status_errors() {
        let server = MockServer::start(|_| MockResponse::empty(503)).await;
        let error = fetch_latest_release(&client_for(), &server.base_url())
            .await
            .unwrap_err();
        assert!(matches!(error, CoreError::RobloxStatus { code: 503, .. }));
    }
}
