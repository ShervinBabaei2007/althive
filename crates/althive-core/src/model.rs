use std::collections::BTreeMap;
use std::fmt;

use chrono::{DateTime, Utc};
use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::CoreError;
use crate::validation;

pub const STALE_AFTER_DAYS: i64 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    Unchecked,
    Healthy,
    Expired,
}

/// Account record persisted in the encrypted vault.
///
/// `Debug` is implemented manually so the security token can never leak through logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    #[serde(
        alias = "UserID",
        alias = "user_id",
        default,
        deserialize_with = "i64_from_any"
    )]
    pub user_id: i64,
    #[serde(
        alias = "Username",
        alias = "username",
        default,
        deserialize_with = "string_or_default"
    )]
    pub username: String,
    #[serde(
        alias = "DisplayName",
        alias = "display_name",
        default,
        deserialize_with = "string_or_default"
    )]
    pub display_name: String,
    #[serde(
        alias = "Alias",
        alias = "alias",
        default,
        deserialize_with = "string_or_default"
    )]
    pub alias: String,
    #[serde(
        alias = "Description",
        alias = "description",
        default,
        deserialize_with = "string_or_default"
    )]
    pub description: String,
    #[serde(
        alias = "Group",
        alias = "group",
        default = "default_group",
        deserialize_with = "group_or_default"
    )]
    pub group: String,
    #[serde(
        alias = "SecurityToken",
        alias = "security_token",
        alias = "cookie",
        default,
        deserialize_with = "string_or_default"
    )]
    pub security_token: String,
    #[serde(alias = "Valid", alias = "valid", default)]
    pub valid: bool,
    #[serde(
        alias = "LastUse",
        alias = "last_use",
        alias = "last_used_at",
        default,
        deserialize_with = "optional_legacy_datetime"
    )]
    pub last_used_at: Option<DateTime<Utc>>,
    #[serde(
        alias = "LastValidatedAt",
        alias = "last_validated_at",
        default,
        deserialize_with = "optional_legacy_datetime"
    )]
    pub last_validated_at: Option<DateTime<Utc>>,
    #[serde(
        alias = "CreatedAt",
        alias = "created_at",
        default,
        deserialize_with = "optional_legacy_datetime"
    )]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(
        alias = "BrowserTrackerID",
        alias = "BrowserTrackerId",
        alias = "browser_tracker_id",
        default,
        deserialize_with = "string_or_default"
    )]
    pub browser_tracker_id: String,
    #[serde(
        alias = "Fields",
        alias = "fields",
        default,
        deserialize_with = "legacy_fields"
    )]
    pub fields: BTreeMap<String, String>,
    #[serde(alias = "Tags", alias = "tags", default)]
    pub tags: Vec<String>,
}

impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Account")
            .field("user_id", &self.user_id)
            .field("username", &self.username)
            .field("display_name", &self.display_name)
            .field("alias", &self.alias)
            .field("description", &self.description)
            .field("group", &self.group)
            .field("security_token", &"<redacted>")
            .field("valid", &self.valid)
            .field("last_used_at", &self.last_used_at)
            .field("last_validated_at", &self.last_validated_at)
            .field("created_at", &self.created_at)
            .field("fields", &self.fields)
            .field("tags", &self.tags)
            .finish()
    }
}

impl Account {
    pub fn new(
        user_id: i64,
        username: String,
        display_name: String,
        security_token: String,
    ) -> Result<Self, CoreError> {
        let account = Self {
            user_id,
            username: validation::normalize_username(&username)?,
            display_name: validation::normalize_display_name(&display_name)?,
            alias: String::new(),
            description: String::new(),
            group: validation::DEFAULT_GROUP.to_string(),
            security_token: validation::normalize_security_token(&security_token)?,
            valid: true,
            last_used_at: None,
            last_validated_at: Some(Utc::now()),
            created_at: Some(Utc::now()),
            browser_tracker_id: String::new(),
            fields: BTreeMap::new(),
            tags: Vec::new(),
        };
        Ok(account)
    }

    /// Normalizes user-editable fields and rejects unsafe values.
    pub fn normalize(mut self) -> Result<Self, CoreError> {
        self.user_id = validation::validate_user_id(self.user_id)?;
        self.security_token = validation::normalize_security_token(&self.security_token)?;
        self.username = validation::normalize_username(&self.username)?;
        self.display_name = validation::normalize_display_name(&self.display_name)?;
        self.alias = validation::normalize_alias(&self.alias)?;
        self.description = validation::normalize_description(&self.description)?;
        self.group = validation::normalize_group_name(&self.group)?;
        validation::validate_custom_fields(&self.fields)?;
        self.tags = validation::normalize_tags(&self.tags)?;
        validation::validate_browser_tracker_id(&self.browser_tracker_id)?;
        Ok(self)
    }

    pub fn health(&self) -> HealthStatus {
        if !self.valid {
            HealthStatus::Expired
        } else if self.last_validated_at.is_some() {
            HealthStatus::Healthy
        } else {
            HealthStatus::Unchecked
        }
    }

    pub fn is_stale(&self, now: DateTime<Utc>) -> bool {
        self.last_used_at
            .map(|used| (now - used).num_days() >= STALE_AFTER_DAYS)
            .unwrap_or(false)
    }

    pub fn summary(&self, now: DateTime<Utc>) -> AccountSummary {
        AccountSummary {
            user_id: self.user_id,
            username: self.username.clone(),
            display_name: self.display_name.clone(),
            alias: self.alias.clone(),
            description: self.description.clone(),
            group: self.group.clone(),
            tags: self.tags.clone(),
            fields: self.fields.clone(),
            valid: self.valid,
            health: self.health(),
            last_used_at: self.last_used_at,
            last_validated_at: self.last_validated_at,
            stale: self.is_stale(now),
        }
    }

    pub fn touch_launch(&mut self, now: DateTime<Utc>) {
        self.last_used_at = Some(now);
    }

    pub fn ensure_tracker_id(&mut self) -> String {
        if self.browser_tracker_id.is_empty() {
            self.browser_tracker_id = validation::generate_tracker_id();
        }
        self.browser_tracker_id.clone()
    }

    pub fn token_for_request(&self) -> Zeroizing<String> {
        Zeroizing::new(self.security_token.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    pub user_id: i64,
    pub username: String,
    pub display_name: String,
    pub alias: String,
    pub description: String,
    pub group: String,
    pub tags: Vec<String>,
    pub fields: BTreeMap<String, String>,
    pub valid: bool,
    pub health: HealthStatus,
    pub last_used_at: Option<DateTime<Utc>>,
    pub last_validated_at: Option<DateTime<Utc>>,
    pub stale: bool,
}

impl AccountSummary {
    pub fn display_label(&self) -> String {
        if self.alias.trim().is_empty() {
            self.username.clone()
        } else {
            self.alias.clone()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccountPatch {
    #[serde(default)]
    pub alias: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub fields: Option<BTreeMap<String, String>>,
}

fn default_group() -> String {
    validation::DEFAULT_GROUP.to_string()
}

fn string_or_default<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

fn group_or_default<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<String>::deserialize(deserializer)?;
    Ok(match value {
        Some(group) if !group.trim().is_empty() => group,
        _ => default_group(),
    })
}

fn legacy_fields<'de, D>(deserializer: D) -> Result<BTreeMap<String, String>, D::Error>
where
    D: Deserializer<'de>,
{
    let raw =
        Option::<BTreeMap<String, Option<String>>>::deserialize(deserializer)?.unwrap_or_default();
    Ok(raw
        .into_iter()
        .map(|(key, value)| (key, value.unwrap_or_default()))
        .collect())
}

fn i64_from_any<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: Deserializer<'de>,
{
    struct AnyInt;

    impl<'de> Visitor<'de> for AnyInt {
        type Value = i64;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("an integer or numeric string")
        }

        fn visit_i64<E: de::Error>(self, value: i64) -> Result<i64, E> {
            Ok(value)
        }

        fn visit_u64<E: de::Error>(self, value: u64) -> Result<i64, E> {
            i64::try_from(value).map_err(|_| E::custom("integer out of range"))
        }

        fn visit_f64<E: de::Error>(self, value: f64) -> Result<i64, E> {
            if value.is_finite() && value.fract() == 0.0 && value.abs() <= i64::MAX as f64 {
                Ok(value as i64)
            } else {
                Err(E::custom("invalid integer"))
            }
        }

        fn visit_str<E: de::Error>(self, value: &str) -> Result<i64, E> {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                return Ok(0);
            }
            trimmed
                .parse::<i64>()
                .map_err(|_| E::custom("invalid integer"))
        }

        fn visit_none<E: de::Error>(self) -> Result<i64, E> {
            Ok(0)
        }

        fn visit_unit<E: de::Error>(self) -> Result<i64, E> {
            Ok(0)
        }

        fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<i64, D::Error> {
            deserializer.deserialize_any(self)
        }
    }

    deserializer.deserialize_any(AnyInt)
}

fn optional_legacy_datetime<'de, D>(deserializer: D) -> Result<Option<DateTime<Utc>>, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    let Some(value) = raw else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    parse_legacy_datetime(trimmed)
        .map(Some)
        .ok_or_else(|| de::Error::custom("invalid timestamp"))
}

fn parse_legacy_datetime(value: &str) -> Option<DateTime<Utc>> {
    if let Ok(parsed) = DateTime::parse_from_rfc3339(value) {
        return Some(parsed.with_timezone(&Utc));
    }

    let without_z = value.strip_suffix('Z').unwrap_or(value);
    for format in [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S",
    ] {
        if let Ok(parsed) = chrono::NaiveDateTime::parse_from_str(without_z, format) {
            return Some(DateTime::from_naive_utc_and_offset(parsed, Utc));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_json_is_tolerated() {
        let legacy = r#"[
          {
            "Valid": true,
            "SecurityToken": ".ROBLOSECURITY=synthetic-token-value-123456",
            "Username": "LegacyUser",
            "LastUse": "2024-03-05T12:34:56.1234567",
            "Alias": null,
            "Description": null,
            "Password": "ignored-legacy-password",
            "Group": null,
            "UserID": 12345,
            "Fields": { "Note": null, "Rank": "Admin" },
            "LastAttemptedRefresh": "2024-03-05T12:34:56",
            "BrowserTrackerID": null
          }
        ]"#;

        let accounts: Vec<Account> = serde_json::from_str(legacy).expect("legacy parse");
        assert_eq!(accounts.len(), 1);
        let account = accounts[0].clone().normalize().expect("normalize");
        assert_eq!(account.user_id, 12345);
        assert_eq!(account.group, "Default");
        assert_eq!(account.alias, "");
        assert_eq!(account.security_token, "synthetic-token-value-123456");
        assert_eq!(account.fields.get("Note").map(String::as_str), Some(""));
        assert_eq!(
            account.fields.get("Rank").map(String::as_str),
            Some("Admin")
        );
        assert!(account.last_used_at.is_some());
        assert!(account.created_at.is_none());
        assert_eq!(account.health(), HealthStatus::Unchecked);
    }

    #[test]
    fn debug_never_exposes_security_token() {
        let account = Account::new(
            1,
            "user".into(),
            "User".into(),
            "very-secret-token-value".into(),
        )
        .expect("account");
        let debug = format!("{account:?}");
        assert!(!debug.contains("very-secret-token-value"));
        assert!(debug.contains("<redacted>"));
    }

    #[test]
    fn summary_health_and_staleness() {
        let mut account = Account::new(1, "user".into(), "User".into(), "token-12345678".into())
            .expect("account");
        let now = Utc::now();
        assert_eq!(account.health(), HealthStatus::Healthy);
        assert!(!account.is_stale(now));

        let old = now - chrono::Duration::days(25);
        account.touch_launch(old);
        assert!(account.is_stale(now));

        account.valid = false;
        assert_eq!(account.health(), HealthStatus::Expired);
    }

    #[test]
    fn tracker_id_is_generated_once() {
        let mut account =
            Account::new(1, "user".into(), "User".into(), "token-12345678".into()).expect("acct");
        let first = account.ensure_tracker_id();
        let second = account.ensure_tracker_id();
        assert_eq!(first, second);
        assert!(first.chars().all(|c| c.is_ascii_digit()));
        assert!((10..=18).contains(&first.len()));
    }
}
