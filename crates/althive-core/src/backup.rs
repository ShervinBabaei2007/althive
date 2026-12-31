use std::collections::HashSet;

use serde_json::Value;

use crate::error::CoreError;
use crate::model::Account;
use crate::validation;
use crate::vault::{self, KdfConfig};

const LEGACY_RAM_HEADER_PREFIX: &[u8] = b"Roblox Account Manager created by ";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedImport {
    pub accounts: Vec<Account>,
    pub skipped: usize,
}

/// Backup bytes plus the one-time recovery code that can also open them.
pub struct ExportedBackup {
    pub bytes: Vec<u8>,
    pub recovery_code: String,
}

/// Serializes accounts into a password-encrypted AltHive backup envelope.
pub fn export_backup(accounts: &[Account], password: &str) -> Result<Vec<u8>, CoreError> {
    vault::encrypt_accounts_with_password(accounts, password, KdfConfig::default())
}

/// Exports a v2 backup with a passphrase slot and a recovery-code slot.
pub fn export_backup_with_recovery(
    accounts: &[Account],
    password: &str,
) -> Result<ExportedBackup, CoreError> {
    let (bytes, recovery_code) =
        vault::encrypt_accounts_with_recovery(accounts, password, KdfConfig::default())?;
    Ok(ExportedBackup {
        bytes,
        recovery_code,
    })
}

/// Opens an AltHive backup with its recovery code instead of the passphrase.
pub fn decode_import_with_recovery(
    data: &[u8],
    recovery_code: &str,
) -> Result<DecodedImport, CoreError> {
    if data.is_empty() {
        return Err(CoreError::InvalidInput("The backup file is empty".into()));
    }
    if data.starts_with(LEGACY_RAM_HEADER_PREFIX) {
        return Err(CoreError::LegacyEncryptedUnsupported);
    }
    if !vault::is_envelope_candidate(data) {
        return Err(CoreError::Parse(
            "The selected file is not an encrypted AltHive backup".into(),
        ));
    }
    let accounts = vault::decrypt_accounts_with_recovery_code(data, recovery_code)?;
    Ok(DecodedImport {
        accounts,
        skipped: 0,
    })
}

/// Decodes an AltHive encrypted backup, legacy plaintext `AccountData.json`, or plaintext account object.
pub fn decode_import(data: &[u8], password: Option<&str>) -> Result<DecodedImport, CoreError> {
    // Windows editors often add a UTF-8 byte order mark to exported JSON files.
    let data = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);
    if data.is_empty() {
        return Err(CoreError::InvalidInput("The backup file is empty".into()));
    }
    if data.starts_with(LEGACY_RAM_HEADER_PREFIX) {
        return Err(CoreError::LegacyEncryptedUnsupported);
    }

    let trimmed = trim_ascii_start(data);
    let Some(first) = trimmed.first() else {
        return Err(CoreError::InvalidInput("The backup file is empty".into()));
    };

    match first {
        b'{' => decode_json_object(data, password),
        b'[' => {
            let values: Vec<Value> = serde_json::from_slice(data).map_err(|_| {
                CoreError::Parse("The legacy account file is not valid JSON".into())
            })?;
            decode_top_level_array(values)
        }
        _ => Err(CoreError::Parse(
            "The selected file is not a recognized AltHive backup or legacy account export".into(),
        )),
    }
}

fn decode_json_object(data: &[u8], password: Option<&str>) -> Result<DecodedImport, CoreError> {
    if vault::is_envelope_candidate(data) {
        let password = password.ok_or(CoreError::BackupPasswordRequired)?;
        let accounts =
            vault::decrypt_accounts_with_password(data, password).map_err(|error| match error {
                CoreError::VaultAuthFailed(_) => {
                    CoreError::VaultAuthFailed("Incorrect password or damaged backup".into())
                }
                other => other,
            })?;
        return Ok(DecodedImport {
            accounts,
            skipped: 0,
        });
    }

    let value: Value = serde_json::from_slice(data)
        .map_err(|_| CoreError::Parse("The backup file is not valid JSON".into()))?;
    let Some(accounts_value) = value.get("accounts").and_then(Value::as_array) else {
        return Err(CoreError::Parse(
            "The backup file uses an unrecognized JSON structure".into(),
        ));
    };
    decode_top_level_array(accounts_value.clone())
}

fn decode_top_level_array(values: Vec<Value>) -> Result<DecodedImport, CoreError> {
    let mut accounts = Vec::new();
    let mut seen = HashSet::new();
    let mut skipped = 0usize;

    for value in values {
        let Some(account) = parse_account_record(value) else {
            skipped += 1;
            continue;
        };
        if !seen.insert(account.user_id) {
            skipped += 1;
            continue;
        }
        accounts.push(account);
    }

    Ok(DecodedImport { accounts, skipped })
}

fn parse_account_record(value: Value) -> Option<Account> {
    let mut account: Account = serde_json::from_value(value).ok()?;
    if account.user_id <= 0 {
        return None;
    }
    let token = validation::normalize_security_token(&account.security_token).ok()?;
    if account.username.trim().is_empty() {
        // Legacy exports occasionally omit the username; a placeholder keeps the record usable until validation refreshes it.
        account.username = format!("user{}", account.user_id);
    }
    account.normalize().ok().map(|normalized| Account {
        security_token: token,
        ..normalized
    })
}

fn trim_ascii_start(data: &[u8]) -> &[u8] {
    let start = data
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(data.len());
    &data[start..]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::ImportMode;

    fn cheap_kdf() -> KdfConfig {
        KdfConfig {
            memory_kib: 1_024,
            iterations: 1,
            parallelism: 1,
        }
    }

    fn synthetic_account(user_id: i64, name: &str, token: &str) -> Account {
        Account::new(
            user_id,
            name.to_string(),
            format!("{name} Display"),
            token.to_string(),
        )
        .expect("synthetic account")
    }

    fn encrypted_backup(accounts: &[Account], password: &str) -> Vec<u8> {
        vault::encrypt_accounts_with_password(accounts, password, cheap_kdf()).unwrap()
    }

    #[test]
    fn encrypted_backup_roundtrip() {
        let accounts = vec![
            synthetic_account(10, "Alice", "synthetic-token-alice"),
            synthetic_account(11, "Bob", "synthetic-token-bob"),
        ];
        let bytes = encrypted_backup(&accounts, "backup-password-1");

        assert!(matches!(
            decode_import(&bytes, None),
            Err(CoreError::BackupPasswordRequired)
        ));
        assert!(matches!(
            decode_import(&bytes, Some("wrong-password")),
            Err(CoreError::VaultAuthFailed(_))
        ));

        let decoded = decode_import(&bytes, Some("backup-password-1")).unwrap();
        assert_eq!(decoded.accounts.len(), 2);
        assert_eq!(decoded.skipped, 0);
        assert_eq!(decoded.accounts[0].username, "Alice");
        assert_eq!(decoded.accounts[1].security_token, "synthetic-token-bob");
    }

    #[test]
    fn legacy_plaintext_import_tolerates_fields_and_skips_bad_records() {
        let json = br#"[
          {
            "Valid": true,
            "SecurityToken": "_|WARNING:-DO-NOT-SHARE-THIS.--synthetic-token-1",
            "Username": "LegacyUser",
            "LastUse": "2024-03-05T12:34:56.1234567",
            "Alias": null,
            "Description": null,
            "Password": "ignored-password",
            "Group": null,
            "UserID": 12345,
            "Fields": { "Note": null, "Rank": "Admin" },
            "LastAttemptedRefresh": "2024-03-05T12:34:56",
            "BrowserTrackerID": null
          },
          {
            "Valid": true,
            "SecurityToken": "synthetic-token-duplicate",
            "Username": "Duplicate",
            "UserID": 12345
          },
          {
            "Valid": true,
            "SecurityToken": "",
            "Username": "MissingToken",
            "UserID": 222
          },
          {
            "Valid": true,
            "SecurityToken": "synthetic-token-zero",
            "Username": "ZeroId",
            "UserID": 0
          }
        ]"#;

        let decoded = decode_import(json, None).unwrap();
        assert_eq!(decoded.accounts.len(), 1);
        assert_eq!(decoded.skipped, 3);
        let account = &decoded.accounts[0];
        assert_eq!(account.user_id, 12345);
        assert_eq!(account.group, "Default");
        assert_eq!(account.alias, "");
        assert_eq!(account.username, "LegacyUser");
    }

    #[test]
    fn legacy_plaintext_imported_into_vault_merge() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut vault =
            vault::Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();
        let legacy = br#"[{
            "Valid": true,
            "SecurityToken": "synthetic-token-legacy",
            "Username": "LegacyUser",
            "UserID": 42
        }]"#;
        let decoded = decode_import(legacy, None).unwrap();
        let summary = vault
            .import_accounts(decoded.accounts, ImportMode::Merge)
            .unwrap();
        assert_eq!(summary.added, 1);
        assert_eq!(summary.total, 1);
        assert_eq!(vault.find(42).unwrap().username, "LegacyUser");
        assert_eq!(
            vault.find(42).unwrap().health(),
            crate::HealthStatus::Unchecked
        );
    }

    #[test]
    fn recovery_code_opens_an_exported_backup() {
        let accounts = vec![synthetic_account(10, "Alice", "synthetic-token-alice")];
        let (bytes, code) =
            vault::encrypt_accounts_with_recovery(&accounts, "backup-password-1", cheap_kdf())
                .unwrap();
        assert!(matches!(
            decode_import(&bytes, None),
            Err(CoreError::BackupPasswordRequired)
        ));
        let by_password = decode_import(&bytes, Some("backup-password-1")).unwrap();
        assert_eq!(by_password.accounts.len(), 1);
        let by_recovery = decode_import_with_recovery(&bytes, &code).unwrap();
        assert_eq!(
            by_recovery.accounts[0].security_token,
            "synthetic-token-alice"
        );
        assert!(
            decode_import_with_recovery(&bytes, "AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG-HHHH").is_err()
        );
        assert!(decode_import_with_recovery(b"[{}]", &code).is_err());

        let exported = export_backup_with_recovery(&accounts, "backup-password-1").unwrap();
        assert!(decode_import_with_recovery(&exported.bytes, &exported.recovery_code).is_ok());
        assert!(decode_import(&exported.bytes, Some("backup-password-1")).is_ok());
    }

    #[test]
    fn legacy_encrypted_file_is_reported_as_unsupported() {
        let mut bytes =
            b"Roblox Account Manager created by ic3w0lf22 @ github.com .......".to_vec();
        bytes.extend_from_slice(&[0u8; 64]);
        assert!(matches!(
            decode_import(&bytes, Some("password-1234")),
            Err(CoreError::LegacyEncryptedUnsupported)
        ));
    }

    #[test]
    fn malformed_inputs_are_rejected() {
        assert!(matches!(
            decode_import(b"", None),
            Err(CoreError::InvalidInput(_))
        ));
        assert!(matches!(
            decode_import(b"not json", None),
            Err(CoreError::Parse(_))
        ));
        assert!(matches!(
            decode_import(b"[{\"UserID\":", None),
            Err(CoreError::Parse(_))
        ));
        assert!(matches!(
            decode_import(br#"{"something": []}"#, None),
            Err(CoreError::Parse(_))
        ));
    }

    #[test]
    fn plaintext_account_object_is_supported() {
        let json = br#"{"accounts":[{"user_id": 5, "username":"Plain", "securityToken":"synthetic-token-plain"}]}"#;
        let decoded = decode_import(json, None).unwrap();
        assert_eq!(decoded.accounts.len(), 1);
        assert_eq!(decoded.accounts[0].group, "Default");
    }

    #[test]
    fn legacy_null_and_missing_fields_default_safely() {
        let json = br#"[{"UserID": "77", "SecurityToken": "synthetic-token-77"}]"#;
        let decoded = decode_import(json, None).unwrap();
        assert_eq!(decoded.accounts.len(), 1);
        let account = &decoded.accounts[0];
        assert_eq!(account.user_id, 77);
        assert_eq!(account.group, "Default");
        assert!(!account.valid);
        assert_eq!(account.health(), crate::HealthStatus::Expired);
    }

    #[test]
    fn legacy_file_with_utf8_bom_is_accepted() {
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(
            br#"[{"UserID": 88, "SecurityToken": "synthetic-token-88", "Username": "BomUser"}]"#,
        );
        let decoded = decode_import(&bytes, None).unwrap();
        assert_eq!(decoded.accounts.len(), 1);
        assert_eq!(decoded.accounts[0].user_id, 88);
    }
}
