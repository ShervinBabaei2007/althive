use std::collections::BTreeMap;

use rand::rngs::OsRng;
use rand::Rng;

use crate::error::CoreError;

pub const DEFAULT_GROUP: &str = "Default";
pub const MAX_ALIAS_CHARS: usize = 64;
pub const MAX_DESCRIPTION_CHARS: usize = 4_000;
pub const MAX_GROUP_CHARS: usize = 48;
pub const MAX_USERNAME_CHARS: usize = 64;
pub const MAX_DISPLAY_NAME_CHARS: usize = 128;
pub const MAX_TOKEN_LEN: usize = 16_384;
pub const MIN_TOKEN_LEN: usize = 8;
pub const MIN_PASSWORD_CHARS: usize = 12;
pub const MIN_PASSPHRASE_WORDS: usize = 4;
pub const MAX_PASSWORD_CHARS: usize = 256;
pub const MAX_JOB_ID_LEN: usize = 128;
pub const MAX_PRIVATE_CODE_LEN: usize = 512;
pub const MAX_SEARCH_QUERY_CHARS: usize = 100;
pub const MAX_RUNNER_COMMAND_CHARS: usize = 512;
pub const MAX_TAGS: usize = 8;
pub const MAX_TAG_CHARS: usize = 24;
pub const MAX_CUSTOM_FIELDS: usize = 12;
pub const MAX_CUSTOM_FIELD_KEY_CHARS: usize = 40;
pub const MAX_CUSTOM_FIELD_VALUE_CHARS: usize = 500;

/// Small local blocklist of common passwords; the passphrase never leaves the computer.
const COMMON_PASSWORDS: &[&str] = &[
    "password",
    "password1",
    "password12",
    "password123",
    "passwort",
    "passwort123",
    "12345678",
    "123456789",
    "1234567890",
    "qwerty123",
    "letmein123",
    "welcome123",
    "admin1234",
    "iloveyou1",
    "dragon123",
    "monkey123",
    "football1",
    "sunshine1",
    "princess1",
    "hunter2",
    "roblox123",
    "abcdef123",
];

pub fn normalize_security_token(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    let without_prefix = trimmed
        .strip_prefix(".ROBLOSECURITY=")
        .unwrap_or(trimmed)
        .trim();

    if without_prefix.is_empty() {
        return Err(CoreError::InvalidInput(
            "A Roblox security cookie is required".into(),
        ));
    }
    if without_prefix.len() < MIN_TOKEN_LEN {
        return Err(CoreError::InvalidInput(
            "The Roblox security cookie is too short".into(),
        ));
    }
    if without_prefix.len() > MAX_TOKEN_LEN {
        return Err(CoreError::InvalidInput(
            "The Roblox security cookie is too long".into(),
        ));
    }
    if !without_prefix
        .bytes()
        .all(|byte| (0x21..=0x7e).contains(&byte))
    {
        return Err(CoreError::InvalidInput(
            "The Roblox security cookie contains unsupported characters".into(),
        ));
    }
    Ok(without_prefix.to_string())
}

pub fn validate_user_id(user_id: i64) -> Result<i64, CoreError> {
    if user_id <= 0 {
        return Err(CoreError::InvalidInput(
            "Account user ID must be a positive number".into(),
        ));
    }
    Ok(user_id)
}

pub fn normalize_username(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidInput(
            "Account username is required".into(),
        ));
    }
    if trimmed.chars().count() > MAX_USERNAME_CHARS {
        return Err(CoreError::InvalidInput(
            "Account username is too long".into(),
        ));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(CoreError::InvalidInput(
            "Account username contains unsupported characters".into(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn normalize_display_name(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > MAX_DISPLAY_NAME_CHARS {
        return Err(CoreError::InvalidInput("Display name is too long".into()));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(CoreError::InvalidInput(
            "Display name contains unsupported characters".into(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn normalize_alias(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > MAX_ALIAS_CHARS {
        return Err(CoreError::InvalidInput(format!(
            "Alias must be at most {MAX_ALIAS_CHARS} characters"
        )));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(CoreError::InvalidInput(
            "Alias contains unsupported characters".into(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn normalize_description(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > MAX_DESCRIPTION_CHARS {
        return Err(CoreError::InvalidInput(format!(
            "Description must be at most {MAX_DESCRIPTION_CHARS} characters"
        )));
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(CoreError::InvalidInput(
            "Description contains unsupported characters".into(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn normalize_group_name(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    let group = if trimmed.is_empty() {
        DEFAULT_GROUP
    } else {
        trimmed
    };
    if group.chars().count() > MAX_GROUP_CHARS {
        return Err(CoreError::InvalidInput(format!(
            "Group names must be at most {MAX_GROUP_CHARS} characters"
        )));
    }
    if group.chars().any(char::is_control) {
        return Err(CoreError::InvalidInput(
            "Group name contains unsupported characters".into(),
        ));
    }
    Ok(group.to_string())
}

/// Normalizes optional account tags: trimmed, unique, short, and printable.
pub fn normalize_tags(raw: &[String]) -> Result<Vec<String>, CoreError> {
    let mut tags: Vec<String> = Vec::new();
    for value in raw {
        let cleaned: String = value
            .trim()
            .trim_start_matches('#')
            .trim()
            .chars()
            .filter(|character| !character.is_control())
            .collect();
        if cleaned.is_empty() {
            continue;
        }
        if cleaned.chars().count() > MAX_TAG_CHARS {
            return Err(CoreError::InvalidInput(format!(
                "Tags must be at most {MAX_TAG_CHARS} characters"
            )));
        }
        if cleaned.contains(',') {
            return Err(CoreError::InvalidInput("Tags cannot contain commas".into()));
        }
        if tags
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&cleaned))
        {
            continue;
        }
        if tags.len() >= MAX_TAGS {
            return Err(CoreError::InvalidInput(format!(
                "An account can have at most {MAX_TAGS} tags"
            )));
        }
        tags.push(cleaned);
    }
    Ok(tags)
}

/// Rejects secret-like content in custom fields so account keys are not pasted there by mistake.
pub fn validate_custom_fields(fields: &BTreeMap<String, String>) -> Result<(), CoreError> {
    if fields.len() > MAX_CUSTOM_FIELDS {
        return Err(CoreError::InvalidInput(format!(
            "An account can have at most {MAX_CUSTOM_FIELDS} custom fields"
        )));
    }
    for (key, value) in fields {
        let trimmed_key = key.trim();
        if trimmed_key.is_empty() {
            return Err(CoreError::InvalidInput(
                "Custom field names cannot be empty".into(),
            ));
        }
        if trimmed_key.chars().count() > MAX_CUSTOM_FIELD_KEY_CHARS {
            return Err(CoreError::InvalidInput(format!(
                "Custom field names must be at most {MAX_CUSTOM_FIELD_KEY_CHARS} characters"
            )));
        }
        if key.chars().any(char::is_control) {
            return Err(CoreError::InvalidInput(
                "Custom field names cannot contain control characters".into(),
            ));
        }
        if value.chars().count() > MAX_CUSTOM_FIELD_VALUE_CHARS {
            return Err(CoreError::InvalidInput(format!(
                "Custom field values must be at most {MAX_CUSTOM_FIELD_VALUE_CHARS} characters"
            )));
        }
        if value
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\n' | '\r' | '\t'))
        {
            return Err(CoreError::InvalidInput(
                "Custom field values contain unsupported characters".into(),
            ));
        }
        let upper = value.to_uppercase();
        if upper.contains("ROBLOSECURITY")
            || upper.contains("_|WARNING")
            || upper.contains("SECURITYTOKEN")
            || upper.contains("COOKIE=")
        {
            return Err(CoreError::InvalidInput(
                "Do not store account keys or passwords in custom fields".into(),
            ));
        }
    }
    Ok(())
}

pub fn validate_browser_tracker_id(value: &str) -> Result<(), CoreError> {
    if value.is_empty() {
        return Ok(());
    }
    if value.len() > 32 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CoreError::InvalidInput(
            "Browser tracker ID must contain digits only".into(),
        ));
    }
    Ok(())
}

pub fn generate_tracker_id() -> String {
    let mut rng = OsRng;
    let value: u64 = rng.gen_range(100_000_000_000_000u64..1_000_000_000_000_000_000u64);
    value.to_string()
}

/// Validates a new vault or backup passphrase.
///
/// A passphrase is acceptable when it is at least `MIN_PASSWORD_CHARS`
/// characters long or a phrase of at least `MIN_PASSPHRASE_WORDS` words.
/// Existing vaults keep whatever passphrase they were created with; this rule
/// applies when creating a vault or choosing a new passphrase.
pub fn validate_password(password: &str) -> Result<(), CoreError> {
    let length = password.chars().count();
    let words = password.split_whitespace().count();
    if length < MIN_PASSWORD_CHARS && words < MIN_PASSPHRASE_WORDS {
        return Err(CoreError::InvalidInput(format!(
            "Use at least {MIN_PASSWORD_CHARS} characters or {MIN_PASSPHRASE_WORDS} words"
        )));
    }
    if length > MAX_PASSWORD_CHARS {
        return Err(CoreError::InvalidInput(format!(
            "Password must be at most {MAX_PASSWORD_CHARS} characters"
        )));
    }
    if password.chars().all(char::is_whitespace) {
        return Err(CoreError::InvalidInput(
            "Password cannot be only whitespace".into(),
        ));
    }
    if COMMON_PASSWORDS.contains(&password.trim().to_lowercase().as_str()) {
        return Err(CoreError::InvalidInput(
            "This password is too common. Try four random words.".into(),
        ));
    }
    Ok(())
}

pub fn validate_place_id(place_id: i64) -> Result<i64, CoreError> {
    if place_id <= 0 {
        return Err(CoreError::InvalidInput(
            "Place ID must be a positive number".into(),
        ));
    }
    Ok(place_id)
}

pub fn normalize_job_id(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidInput("Job ID cannot be empty".into()));
    }
    if trimmed.len() > MAX_JOB_ID_LEN {
        return Err(CoreError::InvalidInput("Job ID is too long".into()));
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(CoreError::InvalidInput(
            "Job ID contains unsupported characters".into(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn normalize_private_server_code(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidInput(
            "Private server code cannot be empty".into(),
        ));
    }
    if trimmed.len() > MAX_PRIVATE_CODE_LEN {
        return Err(CoreError::InvalidInput(
            "Private server code is too long".into(),
        ));
    }
    if !trimmed.bytes().all(|byte| (0x21..=0x7e).contains(&byte)) {
        return Err(CoreError::InvalidInput(
            "Private server code contains unsupported characters".into(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn normalize_search_query(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidInput(
            "Enter a game name to search".into(),
        ));
    }
    if trimmed.chars().count() > MAX_SEARCH_QUERY_CHARS {
        return Err(CoreError::InvalidInput(format!(
            "Search text must be at most {MAX_SEARCH_QUERY_CHARS} characters"
        )));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(CoreError::InvalidInput(
            "Search text contains unsupported characters".into(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn normalize_runner_command(raw: &str) -> Result<Option<String>, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > MAX_RUNNER_COMMAND_CHARS {
        return Err(CoreError::InvalidInput("Launcher path is too long".into()));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(CoreError::InvalidInput(
            "Launcher path contains unsupported characters".into(),
        ));
    }
    Ok(Some(trimmed.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_normalization_strips_cookie_prefix() {
        let token = normalize_security_token("  .ROBLOSECURITY=synthetic-token-12345 \n")
            .expect("valid token");
        assert_eq!(token, "synthetic-token-12345");
    }

    #[test]
    fn token_rejects_bad_values() {
        assert!(matches!(
            normalize_security_token("short"),
            Err(CoreError::InvalidInput(_))
        ));
        assert!(matches!(
            normalize_security_token("valid-token-value\r\nInjected: yes"),
            Err(CoreError::InvalidInput(_))
        ));
        assert!(matches!(
            normalize_security_token("   "),
            Err(CoreError::InvalidInput(_))
        ));
    }

    #[test]
    fn group_names_default_and_trim() {
        assert_eq!(normalize_group_name("").unwrap(), "Default");
        assert_eq!(normalize_group_name("  Farm  ").unwrap(), "Farm");
        assert!(normalize_group_name(&"x".repeat(49)).is_err());
    }

    #[test]
    fn job_id_is_restricted_to_safe_characters() {
        assert_eq!(normalize_job_id(" 1234-abcd_EF ").unwrap(), "1234-abcd_EF");
        assert!(normalize_job_id("job id").is_err());
        assert!(normalize_job_id("").is_err());
    }

    #[test]
    fn password_policy_requires_minimum_length() {
        assert!(validate_password("short").is_err());
        assert!(validate_password("        ").is_err());
        assert!(validate_password("long-enough-password").is_ok());
        assert!(validate_password("eleven char").is_err());
    }

    #[test]
    fn password_policy_accepts_word_phrases() {
        assert!(validate_password("aa bb cc dd").is_ok());
        assert!(validate_password("correct horse battery staple").is_ok());
        // A phrase of at least MIN_PASSWORD_CHARS is acceptable on length
        // even below the four-word recommendation.
        assert!(validate_password("long enough phrase").is_ok());
        assert!(validate_password("three words").is_err());
    }

    #[test]
    fn password_policy_rejects_common_passwords() {
        assert!(validate_password("password123").is_err());
        assert!(validate_password(" Passwort123 ").is_err());
        assert!(validate_password("banana123456").is_ok());
    }

    #[test]
    fn password_policy_keeps_maximum_length() {
        assert!(validate_password(&"x".repeat(256)).is_ok());
        assert!(validate_password(&"x".repeat(257)).is_err());
    }

    #[test]
    fn tags_are_trimmed_deduplicated_and_bounded() {
        let tags = normalize_tags(&[
            "  Main ".into(),
            "#main".into(),
            "Trade".into(),
            "#".into(),
            "".into(),
        ])
        .unwrap();
        assert_eq!(tags, vec!["Main".to_string(), "Trade".to_string()]);
        assert!(normalize_tags(&["x".repeat(MAX_TAG_CHARS + 1)]).is_err());
        assert!(normalize_tags(&["a,b".into()]).is_err());
        let too_many: Vec<String> = (0..MAX_TAGS + 1).map(|index| format!("t{index}")).collect();
        assert!(normalize_tags(&too_many).is_err());
    }

    #[test]
    fn custom_fields_reject_secret_like_values() {
        let mut fields = BTreeMap::new();
        fields.insert("Recovery email label".into(), "Backup mailbox".into());
        assert!(validate_custom_fields(&fields).is_ok());

        fields.insert("Note".into(), ".ROBLOSECURITY=synthetic-value".into());
        assert!(validate_custom_fields(&fields).is_err());

        let mut too_many = BTreeMap::new();
        for index in 0..=MAX_CUSTOM_FIELDS {
            too_many.insert(format!("Field {index}"), "value".into());
        }
        assert!(validate_custom_fields(&too_many).is_err());
    }
}
