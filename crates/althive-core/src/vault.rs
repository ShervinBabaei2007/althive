use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chrono::Utc;
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::atomic_io;
use crate::error::CoreError;
use crate::model::{Account, AccountPatch, AccountSummary};
use crate::recovery_key;
use crate::security_questions::{self, SecurityAnswer};
use crate::validation;

pub const VAULT_FORMAT: &str = "althive-vault";
/// Current envelope version: a random data key wrapped by a passphrase slot and
/// an optional security-question slot.
pub const VAULT_VERSION: u32 = 2;
/// First envelope version; the passphrase key encrypted the payload directly.
const LEGACY_VAULT_VERSION: u32 = 1;
pub const MAX_VAULT_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_ACCOUNTS: usize = 5_000;

/// Upper bound on `memory_kib * iterations` accepted from an envelope.
/// Bounds the work a hostile or damaged file can request at unlock time.
pub const MAX_KDF_WORK: u64 = 512 * 1024;

const KDF_ALGORITHM: &str = "argon2id";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;
const GCM_TAG_LEN: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KdfConfig {
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

impl Default for KdfConfig {
    fn default() -> Self {
        // Raised from the OWASP interactive baseline (19 MiB, t=2) after the
        // 0.13.0 calibration; see product-notes/spike-results.md.
        Self {
            memory_kib: 65_536,
            iterations: 3,
            parallelism: 1,
        }
    }
}

impl KdfConfig {
    pub fn validate(&self) -> Result<(), CoreError> {
        if !(1_024..=262_144).contains(&self.memory_kib) {
            return Err(CoreError::Crypto(
                "Unsupported key derivation memory setting".into(),
            ));
        }
        if !(1..=10).contains(&self.iterations) {
            return Err(CoreError::Crypto(
                "Unsupported key derivation iteration setting".into(),
            ));
        }
        if !(1..=8).contains(&self.parallelism) {
            return Err(CoreError::Crypto(
                "Unsupported key derivation parallelism setting".into(),
            ));
        }
        Ok(())
    }

    /// Total derivation work requested by this configuration.
    pub fn work(&self) -> u64 {
        u64::from(self.memory_kib) * u64::from(self.iterations)
    }

    /// Rejects configurations whose work exceeds the envelope ceiling.
    ///
    /// Reads use this to reject hostile or damaged files; AltHive itself only
    /// ever writes configurations well below the ceiling.
    pub fn validate_work_cap(&self) -> Result<(), CoreError> {
        if self.work() > MAX_KDF_WORK {
            return Err(CoreError::VaultCorrupt(
                "The vault file has key derivation settings that are too large".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EnvelopeKdf {
    algorithm: String,
    salt: String,
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EnvelopeWrappedKey {
    nonce: String,
    wrapped_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EnvelopeSecuritySlot {
    nonce: String,
    wrapped_key: String,
    salt: String,
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
    question_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EnvelopeRecoverySlot {
    nonce: String,
    wrapped_key: String,
    salt: String,
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EnvelopeKeySlots {
    passphrase: EnvelopeWrappedKey,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    security: Option<EnvelopeSecuritySlot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recovery: Option<EnvelopeRecoverySlot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VaultEnvelope {
    format: String,
    version: u32,
    kdf: EnvelopeKdf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key_slots: Option<EnvelopeKeySlots>,
    /// True after the vault's one-time passphrase change without the old passphrase.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    one_time_passphrase_change_used: bool,
    nonce: String,
    ciphertext: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct VaultData {
    pub accounts: Vec<Account>,
}

/// Borrowed view used when serializing vault contents without cloning account secrets.
#[derive(Serialize)]
struct VaultPayload<'a> {
    accounts: &'a [Account],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImportMode {
    Merge,
    Replace,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub total: usize,
    pub added: usize,
    pub replaced: usize,
    pub skipped: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpsertOutcome {
    Added,
    Updated,
}

/// Public summary of the recovery setup; never includes answers or codes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryStatus {
    pub configured: bool,
    pub question_ids: Vec<String>,
    pub recovery_key_configured: bool,
    /// True until the one-time change without the old passphrase is used.
    pub one_time_passphrase_change_available: bool,
}

struct SecuritySlotMaterial {
    question_ids: Vec<String>,
    salt: Vec<u8>,
    kdf: KdfConfig,
    nonce: [u8; NONCE_LEN],
    wrapped_key: Vec<u8>,
}

struct RecoverySlotMaterial {
    salt: Vec<u8>,
    kdf: KdfConfig,
    nonce: [u8; NONCE_LEN],
    wrapped_key: Vec<u8>,
}

pub struct Vault {
    path: PathBuf,
    /// Random key that encrypts the account payload.
    data_key: Zeroizing<[u8; KEY_LEN]>,
    /// Passphrase-derived key that wraps `data_key` in the passphrase slot.
    wrap_key: Zeroizing<[u8; KEY_LEN]>,
    salt: Vec<u8>,
    kdf: KdfConfig,
    /// Optional slot that wraps `data_key` with a key derived from security answers.
    security: Option<SecuritySlotMaterial>,
    /// Optional slot that wraps `data_key` with a key derived from a recovery code.
    recovery: Option<RecoverySlotMaterial>,
    /// Set after the single passphrase change that does not ask for the old one.
    one_time_passphrase_change_used: bool,
    accounts: Vec<Account>,
    skip_next_backup_rotation: bool,
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault")
            .field("path", &self.path)
            .field("account_count", &self.accounts.len())
            .field("has_security_questions", &self.security.is_some())
            .field("has_recovery_key", &self.recovery.is_some())
            .finish()
    }
}

impl Vault {
    pub fn create(path: &Path, password: &str) -> Result<Self, CoreError> {
        Self::create_with_config(path, password, KdfConfig::default())
    }

    pub fn create_with_config(
        path: &Path,
        password: &str,
        kdf: KdfConfig,
    ) -> Result<Self, CoreError> {
        let (vault, _code) = Self::create_with_recovery_code(path, password, kdf)?;
        Ok(vault)
    }

    /// Creates a vault and returns its one-time offline recovery code.
    pub fn create_with_recovery_code(
        path: &Path,
        password: &str,
        kdf: KdfConfig,
    ) -> Result<(Self, String), CoreError> {
        validation::validate_password(password)?;
        if path.exists() {
            return Err(CoreError::Duplicate(
                "A vault already exists at this location".into(),
            ));
        }
        kdf.validate()?;
        kdf.validate_work_cap()?;

        let salt = generate_salt();
        let wrap_key = derive_key(password, &salt, kdf)?;
        let data_key = Zeroizing::new(random_bytes::<KEY_LEN>());
        let recovery_code = recovery_key::generate();
        let recovery = build_recovery_slot(&data_key, &recovery_code, kdf)?;
        let mut vault = Self {
            path: path.to_path_buf(),
            data_key,
            wrap_key,
            salt,
            kdf,
            security: None,
            recovery: Some(recovery),
            one_time_passphrase_change_used: false,
            accounts: Vec::new(),
            skip_next_backup_rotation: false,
        };
        vault.save()?;
        Ok((vault, recovery_code))
    }

    /// Replaces the recovery code; requires the current passphrase and returns
    /// the new code once so it can be shown to the user.
    pub fn regenerate_recovery_code(
        &mut self,
        current_password: &str,
    ) -> Result<String, CoreError> {
        let candidate = derive_key(current_password, &self.salt, self.kdf)?;
        if *candidate != *self.wrap_key {
            return Err(CoreError::VaultAuthFailed(
                "The current password is not right".into(),
            ));
        }
        let code = recovery_key::generate();
        let slot = build_recovery_slot(&self.data_key, &code, KdfConfig::default())?;
        let previous = self.recovery.replace(slot);
        if let Err(error) = self.save() {
            self.recovery = previous;
            return Err(error);
        }
        Ok(code)
    }

    pub fn open(path: &Path, password: &str) -> Result<Self, CoreError> {
        let data = read_vault_bytes(path)?;
        let envelope = parse_envelope(&data)?;
        let kdf = parse_envelope_kdf(&envelope)?;
        let salt = decode_envelope_salt(&envelope.kdf.salt)?;
        match envelope.version {
            LEGACY_VAULT_VERSION => open_legacy(path, &envelope, salt, kdf, password),
            VAULT_VERSION => open_v2(path, &envelope, salt, kdf, password),
            other => Err(CoreError::Unsupported(format!(
                "Unsupported vault version {other}"
            ))),
        }
    }

    /// Restores the `.bak` copy after the user confirms the passphrase, moving
    /// the unreadable primary file aside instead of deleting it.
    pub fn recover_from_backup(path: &Path, password: &str) -> Result<Self, CoreError> {
        let backup = atomic_io::backup_path_for(path);
        if !backup.exists() {
            return Err(CoreError::NotFound(
                "No backup copy of the vault was found".into(),
            ));
        }
        let mut vault = Self::open(&backup, password)?;
        if path.exists() {
            let stamp = Utc::now().format("%Y%m%d-%H%M%S");
            let aside = path.with_file_name(format!("vault.corrupt-{stamp}.json"));
            fs::rename(path, &aside).map_err(|error| {
                CoreError::Storage(format!("Failed to move the broken vault aside: {error}"))
            })?;
        }
        vault.path = path.to_path_buf();
        vault.skip_next_backup_rotation = true;
        vault.save()?;
        Ok(vault)
    }

    /// Opens the primary vault, falling back to its `.bak` companion when the primary is unreadable.
    pub fn open_with_recovery(path: &Path, password: &str) -> Result<(Self, bool), CoreError> {
        match Self::open(path, password) {
            Ok(vault) => Ok((vault, false)),
            Err(primary_error) => {
                let backup = atomic_io::backup_path_for(path);
                if !backup.exists() {
                    return Err(primary_error);
                }
                match Self::open(&backup, password) {
                    Ok(mut vault) => {
                        vault.path = path.to_path_buf();
                        // Preserve the known-good backup until the primary is rewritten.
                        vault.skip_next_backup_rotation = true;
                        Ok((vault, true))
                    }
                    Err(_) => Err(primary_error),
                }
            }
        }
    }

    /// Re-encrypts the vault with a new passphrase and fresh salt.
    ///
    /// `new_password` of `None` keeps the current passphrase but still rotates
    /// the salt and upgrades the KDF settings, which is how older vaults get
    /// the "make my vault stronger" treatment. Security questions stay valid.
    pub fn change_passphrase(
        &mut self,
        current: &str,
        new_password: Option<&str>,
    ) -> Result<(), CoreError> {
        let candidate = derive_key(current, &self.salt, self.kdf)?;
        if *candidate != *self.wrap_key {
            return Err(CoreError::VaultAuthFailed(
                "The current password is not right".into(),
            ));
        }
        let next = new_password.unwrap_or(current);
        if let Some(password) = new_password {
            validation::validate_password(password)?;
        }

        let salt = generate_salt();
        let kdf = KdfConfig::default();
        let wrap_key = derive_key(next, &salt, kdf)?;
        let previous_salt = std::mem::replace(&mut self.salt, salt);
        let previous_kdf = std::mem::replace(&mut self.kdf, kdf);
        let previous_wrap_key = std::mem::replace(&mut self.wrap_key, wrap_key);
        let previous_one_time = std::mem::replace(&mut self.one_time_passphrase_change_used, true);
        if let Err(error) = self.save() {
            self.salt = previous_salt;
            self.kdf = previous_kdf;
            self.wrap_key = previous_wrap_key;
            self.one_time_passphrase_change_used = previous_one_time;
            return Err(error);
        }

        // Confirm the rewritten vault opens with the new settings.
        let verified = Vault::open(&self.path, next)?;
        if verified.accounts().len() != self.accounts.len() {
            return Err(CoreError::Storage(
                "The vault did not reopen after the password change".into(),
            ));
        }
        Ok(())
    }

    /// Changes the passphrase once without asking for the old one.
    ///
    /// The vault must already be unlocked, have no security questions set, and
    /// never have used this one-time change. Later changes require the current
    /// passphrase.
    pub fn change_passphrase_once(&mut self, new_password: &str) -> Result<(), CoreError> {
        if self.security.is_some() {
            return Err(CoreError::InvalidInput(
                "Security questions are already set up; use the normal passphrase change".into(),
            ));
        }
        if self.one_time_passphrase_change_used {
            return Err(CoreError::InvalidInput(
                "The one-time passphrase change was already used".into(),
            ));
        }
        validation::validate_password(new_password)?;

        let salt = generate_salt();
        let kdf = KdfConfig::default();
        let wrap_key = derive_key(new_password, &salt, kdf)?;
        let previous_salt = std::mem::replace(&mut self.salt, salt);
        let previous_kdf = std::mem::replace(&mut self.kdf, kdf);
        let previous_wrap_key = std::mem::replace(&mut self.wrap_key, wrap_key);
        let previous_one_time = std::mem::replace(&mut self.one_time_passphrase_change_used, true);
        if let Err(error) = self.save() {
            self.salt = previous_salt;
            self.kdf = previous_kdf;
            self.wrap_key = previous_wrap_key;
            self.one_time_passphrase_change_used = previous_one_time;
            return Err(error);
        }

        let verified = Vault::open(&self.path, new_password)?;
        if verified.accounts().len() != self.accounts.len() {
            return Err(CoreError::Storage(
                "The vault did not reopen after the password change".into(),
            ));
        }
        Ok(())
    }

    /// Replaces the security questions and answers; requires the current passphrase.
    pub fn set_security_questions(
        &mut self,
        current_password: &str,
        answers: &[SecurityAnswer],
    ) -> Result<(), CoreError> {
        let candidate = derive_key(current_password, &self.salt, self.kdf)?;
        if *candidate != *self.wrap_key {
            return Err(CoreError::VaultAuthFailed(
                "The current password is not right".into(),
            ));
        }
        let normalized = security_questions::normalize_answers(answers)?;
        let salt = generate_salt();
        let kdf = KdfConfig::default();
        let answer_key = derive_key(&normalized.canonical, &salt, kdf)?;
        let nonce = random_bytes::<NONCE_LEN>();
        let wrapped_key = encrypt_bytes(
            &answer_key,
            &nonce,
            &self.data_key[..],
            &aad_security(&salt, kdf, &normalized.question_ids),
        )?;
        let previous = self.security.replace(SecuritySlotMaterial {
            question_ids: normalized.question_ids,
            salt,
            kdf,
            nonce,
            wrapped_key,
        });
        if let Err(error) = self.save() {
            self.security = previous;
            return Err(error);
        }
        Ok(())
    }

    /// True when the vault was not created with the current default KDF settings.
    pub fn needs_kdf_upgrade(&self) -> bool {
        self.kdf != KdfConfig::default()
    }

    pub fn save(&mut self) -> Result<(), CoreError> {
        let bytes = self.build_envelope()?;
        if self.skip_next_backup_rotation {
            self.skip_next_backup_rotation = false;
        } else {
            atomic_io::rotate_backup(&self.path)?;
        }
        atomic_io::write_private_file(&self.path, &bytes)
    }

    /// Builds a standalone encrypted backup that keeps the vault passphrase slot,
    /// recovery slot, and security slot so the same secrets open it.
    pub fn export_backup_bytes(&self) -> Result<Vec<u8>, CoreError> {
        self.build_envelope()
    }

    fn build_envelope(&self) -> Result<Vec<u8>, CoreError> {
        let data = VaultPayload {
            accounts: &self.accounts,
        };
        let plaintext = Zeroizing::new(
            serde_json::to_vec(&data)
                .map_err(|_| CoreError::Storage("Failed to serialize vault data".into()))?,
        );
        let payload_nonce = random_bytes::<NONCE_LEN>();
        let ciphertext = encrypt_bytes(&self.data_key, &payload_nonce, &plaintext, &aad_payload())?;

        let passphrase_nonce = random_bytes::<NONCE_LEN>();
        let wrapped_data_key = encrypt_bytes(
            &self.wrap_key,
            &passphrase_nonce,
            &self.data_key[..],
            &aad_passphrase(&self.salt, self.kdf),
        )?;
        let security = self.security.as_ref().map(|material| EnvelopeSecuritySlot {
            nonce: BASE64.encode(material.nonce),
            wrapped_key: BASE64.encode(&material.wrapped_key),
            salt: BASE64.encode(&material.salt),
            memory_kib: material.kdf.memory_kib,
            iterations: material.kdf.iterations,
            parallelism: material.kdf.parallelism,
            question_ids: material.question_ids.clone(),
        });
        let recovery = self.recovery.as_ref().map(|material| EnvelopeRecoverySlot {
            nonce: BASE64.encode(material.nonce),
            wrapped_key: BASE64.encode(&material.wrapped_key),
            salt: BASE64.encode(&material.salt),
            memory_kib: material.kdf.memory_kib,
            iterations: material.kdf.iterations,
            parallelism: material.kdf.parallelism,
        });

        let envelope = VaultEnvelope {
            format: VAULT_FORMAT.to_string(),
            version: VAULT_VERSION,
            kdf: EnvelopeKdf {
                algorithm: KDF_ALGORITHM.to_string(),
                salt: BASE64.encode(&self.salt),
                memory_kib: self.kdf.memory_kib,
                iterations: self.kdf.iterations,
                parallelism: self.kdf.parallelism,
            },
            key_slots: Some(EnvelopeKeySlots {
                passphrase: EnvelopeWrappedKey {
                    nonce: BASE64.encode(passphrase_nonce),
                    wrapped_key: BASE64.encode(&wrapped_data_key),
                },
                security,
                recovery,
            }),
            one_time_passphrase_change_used: self.one_time_passphrase_change_used,
            nonce: BASE64.encode(payload_nonce),
            ciphertext: BASE64.encode(ciphertext),
        };
        serde_json::to_vec(&envelope)
            .map_err(|_| CoreError::Crypto("Failed to serialize encrypted data".into()))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn accounts(&self) -> &[Account] {
        &self.accounts
    }

    pub fn summaries(&self) -> Vec<AccountSummary> {
        let now = Utc::now();
        self.accounts
            .iter()
            .map(|account| account.summary(now))
            .collect()
    }

    pub fn find(&self, user_id: i64) -> Option<&Account> {
        self.accounts
            .iter()
            .find(|account| account.user_id == user_id)
    }

    pub fn token_for(&self, user_id: i64) -> Result<Zeroizing<String>, CoreError> {
        let account = self
            .find(user_id)
            .ok_or_else(|| CoreError::NotFound("Account not found".into()))?;
        Ok(account.token_for_request())
    }

    /// Inserts a validated account or refreshes the existing record for the same user ID.
    pub fn upsert_validated(&mut self, account: Account) -> Result<UpsertOutcome, CoreError> {
        let account = account.normalize()?;
        if let Some(existing) = self
            .accounts
            .iter_mut()
            .find(|candidate| candidate.user_id == account.user_id)
        {
            existing.security_token = account.security_token;
            existing.username = account.username;
            existing.display_name = account.display_name;
            existing.valid = account.valid;
            existing.last_validated_at = account.last_validated_at;
            if existing.alias.is_empty() && !account.alias.is_empty() {
                existing.alias = account.alias;
            }
            if existing.group == validation::DEFAULT_GROUP && !account.group.is_empty() {
                existing.group = account.group;
            }
            if existing.tags.is_empty() && !account.tags.is_empty() {
                existing.tags = account.tags;
            }
            if existing.fields.is_empty() && !account.fields.is_empty() {
                existing.fields = account.fields;
            }
            self.save()?;
            return Ok(UpsertOutcome::Updated);
        }

        if self.accounts.len() >= MAX_ACCOUNTS {
            return Err(CoreError::TooLarge(format!(
                "The vault supports at most {MAX_ACCOUNTS} accounts"
            )));
        }
        self.accounts.push(account);
        self.save()?;
        Ok(UpsertOutcome::Added)
    }

    pub fn update_account(
        &mut self,
        user_id: i64,
        patch: AccountPatch,
    ) -> Result<AccountSummary, CoreError> {
        let index = self
            .accounts
            .iter()
            .position(|account| account.user_id == user_id)
            .ok_or_else(|| CoreError::NotFound("Account not found".into()))?;

        let account = &mut self.accounts[index];
        if let Some(alias) = patch.alias {
            account.alias = validation::normalize_alias(&alias)?;
        }
        if let Some(description) = patch.description {
            account.description = validation::normalize_description(&description)?;
        }
        if let Some(group) = patch.group {
            account.group = validation::normalize_group_name(&group)?;
        }
        if let Some(tags) = patch.tags {
            account.tags = validation::normalize_tags(&tags)?;
        }
        if let Some(fields) = patch.fields {
            validation::validate_custom_fields(&fields)?;
            account.fields = fields;
        }
        self.save()?;
        Ok(self.accounts[index].summary(Utc::now()))
    }

    pub fn ensure_tracker_for(&mut self, user_id: i64) -> Result<String, CoreError> {
        let index = self
            .accounts
            .iter()
            .position(|account| account.user_id == user_id)
            .ok_or_else(|| CoreError::NotFound("Account not found".into()))?;
        let was_empty = self.accounts[index].browser_tracker_id.is_empty();
        let tracker = self.accounts[index].ensure_tracker_id();
        if was_empty {
            self.save()?;
        }
        Ok(tracker)
    }

    pub fn record_launch(
        &mut self,
        user_id: i64,
        timestamp: chrono::DateTime<Utc>,
    ) -> Result<AccountSummary, CoreError> {
        let index = self
            .accounts
            .iter()
            .position(|account| account.user_id == user_id)
            .ok_or_else(|| CoreError::NotFound("Account not found".into()))?;
        self.accounts[index].touch_launch(timestamp);
        let summary = self.accounts[index].summary(timestamp);
        self.save()?;
        Ok(summary)
    }

    pub fn remove_account(&mut self, user_id: i64) -> Result<bool, CoreError> {
        let before = self.accounts.len();
        self.accounts.retain(|account| account.user_id != user_id);
        if self.accounts.len() == before {
            return Ok(false);
        }
        self.save()?;
        Ok(true)
    }

    /// Removes several accounts in one save.
    pub fn remove_accounts(&mut self, user_ids: &[i64]) -> Result<usize, CoreError> {
        let before = self.accounts.len();
        self.accounts
            .retain(|account| !user_ids.contains(&account.user_id));
        let removed = before - self.accounts.len();
        if removed > 0 {
            self.save()?;
        }
        Ok(removed)
    }

    /// Moves accounts to a group and adds or removes one tag, saving once.
    pub fn bulk_update_accounts(
        &mut self,
        user_ids: &[i64],
        group: Option<&str>,
        add_tag: Option<&str>,
        remove_tag: Option<&str>,
    ) -> Result<Vec<AccountSummary>, CoreError> {
        let group = match group {
            Some(name) => Some(validation::normalize_group_name(name)?),
            None => None,
        };
        let add_tag = match add_tag {
            Some(tag) => {
                validation::normalize_tags(&[tag.to_string()]).map(|tags| tags.into_iter().next())
            }
            None => Ok(None),
        }?;
        let remove_tag = remove_tag.map(str::trim).filter(|tag| !tag.is_empty());
        let ids: HashSet<i64> = user_ids.iter().copied().collect();
        if ids.is_empty() {
            return Err(CoreError::InvalidInput(
                "Select at least one account".into(),
            ));
        }
        if let Some(tag) = &add_tag {
            let limit = validation::MAX_TAGS;
            let over_limit = self.accounts.iter().any(|account| {
                ids.contains(&account.user_id)
                    && account.tags.len() >= limit
                    && !account
                        .tags
                        .iter()
                        .any(|existing| existing.eq_ignore_ascii_case(tag))
            });
            if over_limit {
                return Err(CoreError::InvalidInput(format!(
                    "An account can have at most {limit} tags"
                )));
            }
        }
        let mut changed = 0usize;
        for account in &mut self.accounts {
            if !ids.contains(&account.user_id) {
                continue;
            }
            let mut touched = false;
            if let Some(group) = &group {
                account.group = group.clone();
                touched = true;
            }
            if let Some(tag) = &add_tag {
                if !account
                    .tags
                    .iter()
                    .any(|existing| existing.eq_ignore_ascii_case(tag))
                {
                    account.tags.push(tag.clone());
                    touched = true;
                }
            }
            if let Some(tag) = remove_tag {
                let before = account.tags.len();
                account
                    .tags
                    .retain(|existing| !existing.eq_ignore_ascii_case(tag));
                if account.tags.len() != before {
                    touched = true;
                }
            }
            if touched {
                changed += 1;
            }
        }
        if changed > 0 {
            self.save()?;
        }
        let now = Utc::now();
        Ok(self
            .accounts
            .iter()
            .filter(|account| ids.contains(&account.user_id))
            .map(|account| account.summary(now))
            .collect())
    }

    /// Applies account updates produced by validation without re-reading secrets.
    pub fn apply_validation_results(
        &mut self,
        updates: &[(i64, AccountValidationUpdate)],
    ) -> Result<usize, CoreError> {
        let mut changed = 0usize;
        for (user_id, update) in updates {
            let Some(account) = self
                .accounts
                .iter_mut()
                .find(|candidate| candidate.user_id == *user_id)
            else {
                continue;
            };
            account.valid = update.valid;
            account.last_validated_at = update.checked_at;
            if let Some(username) = &update.username {
                account.username = username.clone();
            }
            if let Some(display_name) = &update.display_name {
                account.display_name = display_name.clone();
            }
            changed += 1;
        }
        if changed > 0 {
            self.save()?;
        }
        Ok(changed)
    }

    pub fn import_accounts(
        &mut self,
        accounts: Vec<Account>,
        mode: ImportMode,
    ) -> Result<ImportSummary, CoreError> {
        if accounts.is_empty() {
            return Err(CoreError::InvalidInput(
                "No accounts were found to import".into(),
            ));
        }
        let mut deduped: Vec<Account> = Vec::with_capacity(accounts.len());
        let mut seen = HashSet::new();
        let mut duplicates = 0usize;
        for account in accounts {
            let account = account.normalize()?;
            if seen.insert(account.user_id) {
                deduped.push(account);
            } else {
                duplicates += 1;
            }
        }

        match mode {
            ImportMode::Replace => {
                if deduped.len() > MAX_ACCOUNTS {
                    return Err(CoreError::TooLarge(format!(
                        "The vault supports at most {MAX_ACCOUNTS} accounts"
                    )));
                }
                self.accounts = deduped;
                self.save()?;
                Ok(ImportSummary {
                    total: self.accounts.len() + duplicates,
                    added: self.accounts.len(),
                    replaced: 0,
                    skipped: duplicates,
                })
            }
            ImportMode::Merge => {
                let mut index_by_user: HashMap<i64, usize> = self
                    .accounts
                    .iter()
                    .enumerate()
                    .map(|(index, account)| (account.user_id, index))
                    .collect();
                let new_count = deduped
                    .iter()
                    .filter(|account| !index_by_user.contains_key(&account.user_id))
                    .count();
                if self.accounts.len() + new_count > MAX_ACCOUNTS {
                    return Err(CoreError::TooLarge(format!(
                        "The vault supports at most {MAX_ACCOUNTS} accounts"
                    )));
                }
                let mut added = 0usize;
                let mut replaced = 0usize;
                for account in deduped {
                    if let Some(&index) = index_by_user.get(&account.user_id) {
                        self.accounts[index] = account;
                        replaced += 1;
                    } else {
                        index_by_user.insert(account.user_id, self.accounts.len());
                        self.accounts.push(account);
                        added += 1;
                    }
                }
                self.save()?;
                Ok(ImportSummary {
                    total: added + replaced + duplicates,
                    added,
                    replaced,
                    skipped: duplicates,
                })
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountValidationUpdate {
    pub valid: bool,
    pub checked_at: Option<chrono::DateTime<Utc>>,
    pub username: Option<String>,
    pub display_name: Option<String>,
}

/// Reports whether security questions are configured without needing the passphrase.
pub fn recovery_status(path: &Path) -> Result<RecoveryStatus, CoreError> {
    if !path.exists() {
        return Ok(RecoveryStatus {
            configured: false,
            question_ids: Vec::new(),
            recovery_key_configured: false,
            one_time_passphrase_change_available: false,
        });
    }
    let data = read_vault_bytes(path)?;
    let envelope = parse_envelope(&data)?;
    if envelope.version == VAULT_VERSION {
        let slots = envelope.key_slots.as_ref();
        let recovery_key_configured = slots.map(|slots| slots.recovery.is_some()).unwrap_or(false);
        if let Some(slot) = slots.and_then(|slots| slots.security.as_ref()) {
            let question_ids = security_questions::validate_question_ids(&slot.question_ids)
                .map_err(|error| CoreError::VaultCorrupt(error.message()))?;
            return Ok(RecoveryStatus {
                configured: true,
                question_ids,
                recovery_key_configured,
                one_time_passphrase_change_available: false,
            });
        }
        return Ok(RecoveryStatus {
            configured: false,
            question_ids: Vec::new(),
            recovery_key_configured,
            one_time_passphrase_change_available: !envelope.one_time_passphrase_change_used,
        });
    }
    Ok(RecoveryStatus {
        configured: false,
        question_ids: Vec::new(),
        recovery_key_configured: false,
        one_time_passphrase_change_available: false,
    })
}

/// Resets a forgotten passphrase with the offline recovery code shown at setup.
///
/// The code unwraps the data key from the recovery slot; the passphrase slot is
/// replaced while the recovery and security slots keep working.
pub fn reset_with_recovery_key(
    path: &Path,
    recovery_code: &str,
    new_password: &str,
) -> Result<Vault, CoreError> {
    validation::validate_password(new_password)?;
    let code_guard = Zeroizing::new(recovery_code.to_string());
    let canonical = recovery_key::canonical(&code_guard)?;
    let data = read_vault_bytes(path)?;
    let envelope = parse_envelope(&data)?;
    if envelope.version != VAULT_VERSION {
        return Err(CoreError::InvalidInput(
            "This vault has no recovery key set up".into(),
        ));
    }
    let slots = envelope
        .key_slots
        .as_ref()
        .ok_or_else(|| CoreError::VaultCorrupt("The vault key slots are missing".into()))?;
    let slot = slots
        .recovery
        .as_ref()
        .ok_or_else(|| CoreError::InvalidInput("This vault has no recovery key set up".into()))?;
    let material = parse_recovery_slot(slot)?;
    let data_key = unwrap_recovery_slot(&material, &canonical, "The recovery code is not right")?;

    let payload_nonce = decode_fixed::<NONCE_LEN>(&envelope.nonce, "The vault nonce is damaged")?;
    let ciphertext = BASE64
        .decode(&envelope.ciphertext)
        .map_err(|_| CoreError::VaultCorrupt("The vault data is damaged".into()))?;
    let plaintext = decrypt_bytes(
        &data_key,
        &payload_nonce,
        &ciphertext,
        &aad_payload(),
        "The vault data is damaged",
    )?;
    let vault_data: VaultData = serde_json::from_slice(&plaintext)
        .map_err(|_| CoreError::VaultCorrupt("The vault contents are damaged".into()))?;
    let accounts = validate_loaded_accounts(vault_data.accounts)?;
    let security = slots
        .security
        .as_ref()
        .map(parse_security_slot)
        .transpose()?;

    let salt = generate_salt();
    let kdf = KdfConfig::default();
    let wrap_key = derive_key(new_password, &salt, kdf)?;
    let mut vault = Vault {
        path: path.to_path_buf(),
        data_key,
        wrap_key,
        salt,
        kdf,
        security,
        recovery: Some(material),
        one_time_passphrase_change_used: envelope.one_time_passphrase_change_used,
        accounts,
        skip_next_backup_rotation: false,
    };
    vault.save()?;

    let verified = Vault::open(path, new_password)?;
    if verified.accounts().len() != vault.accounts.len() {
        return Err(CoreError::Storage(
            "The vault did not reopen after the password reset".into(),
        ));
    }
    Ok(vault)
}

/// Resets a forgotten passphrase after the three security answers check out.
///
/// The answers unwrap the data key from the security slot; only the passphrase
/// slot is replaced, so the same questions keep working for later resets.
pub fn reset_with_security_answers(
    path: &Path,
    answers: &[SecurityAnswer],
    new_password: &str,
) -> Result<Vault, CoreError> {
    validation::validate_password(new_password)?;
    let data = read_vault_bytes(path)?;
    let envelope = parse_envelope(&data)?;
    if envelope.version != VAULT_VERSION {
        return Err(CoreError::InvalidInput(
            "This vault has no security questions set up".into(),
        ));
    }
    let slots = envelope
        .key_slots
        .as_ref()
        .ok_or_else(|| CoreError::VaultCorrupt("The vault key slots are missing".into()))?;
    let slot = slots.security.as_ref().ok_or_else(|| {
        CoreError::InvalidInput("This vault has no security questions set up".into())
    })?;
    let material = parse_security_slot(slot)?;
    let normalized = security_questions::normalize_answers(answers)?;
    if normalized.question_ids != material.question_ids {
        return Err(CoreError::InvalidInput(
            "Answer all three security questions".into(),
        ));
    }

    let answer_key = derive_key(&normalized.canonical, &material.salt, material.kdf)?;
    let unwrapped = decrypt_bytes(
        &answer_key,
        &material.nonce,
        &material.wrapped_key,
        &aad_security(&material.salt, material.kdf, &material.question_ids),
        "One or more answers are not right",
    )?;
    if unwrapped.len() != KEY_LEN {
        return Err(CoreError::VaultCorrupt(
            "The security question data is damaged".into(),
        ));
    }
    let mut data_key = Zeroizing::new([0u8; KEY_LEN]);
    data_key.copy_from_slice(&unwrapped);

    let payload_nonce = decode_fixed::<NONCE_LEN>(&envelope.nonce, "The vault nonce is damaged")?;
    let ciphertext = BASE64
        .decode(&envelope.ciphertext)
        .map_err(|_| CoreError::VaultCorrupt("The vault data is damaged".into()))?;
    let plaintext = decrypt_bytes(
        &data_key,
        &payload_nonce,
        &ciphertext,
        &aad_payload(),
        "The vault data is damaged",
    )?;
    let vault_data: VaultData = serde_json::from_slice(&plaintext)
        .map_err(|_| CoreError::VaultCorrupt("The vault contents are damaged".into()))?;
    let accounts = validate_loaded_accounts(vault_data.accounts)?;

    let salt = generate_salt();
    let kdf = KdfConfig::default();
    let wrap_key = derive_key(new_password, &salt, kdf)?;
    let recovery = slots
        .recovery
        .as_ref()
        .map(parse_recovery_slot)
        .transpose()?;
    let mut vault = Vault {
        path: path.to_path_buf(),
        data_key,
        wrap_key,
        salt,
        kdf,
        security: Some(material),
        recovery,
        one_time_passphrase_change_used: envelope.one_time_passphrase_change_used,
        accounts,
        skip_next_backup_rotation: false,
    };
    vault.save()?;

    let verified = Vault::open(path, new_password)?;
    if verified.accounts().len() != vault.accounts.len() {
        return Err(CoreError::Storage(
            "The vault did not reopen after the password reset".into(),
        ));
    }
    Ok(vault)
}

fn open_legacy(
    path: &Path,
    envelope: &VaultEnvelope,
    salt: Vec<u8>,
    kdf: KdfConfig,
    password: &str,
) -> Result<Vault, CoreError> {
    let nonce = decode_fixed::<NONCE_LEN>(&envelope.nonce, "The vault nonce is damaged")?;
    let ciphertext = BASE64
        .decode(&envelope.ciphertext)
        .map_err(|_| CoreError::VaultCorrupt("The vault data is damaged".into()))?;
    let wrap_key = derive_key(password, &salt, kdf)?;
    let plaintext = decrypt_bytes(
        &wrap_key,
        &nonce,
        &ciphertext,
        &legacy_aad(&salt, kdf),
        "Incorrect password or damaged vault data",
    )?;
    let data: VaultData = serde_json::from_slice(&plaintext)
        .map_err(|_| CoreError::VaultCorrupt("The vault contents are damaged".into()))?;
    let accounts = validate_loaded_accounts(data.accounts)?;

    // Upgrade in memory to a random data key; the next save rewrites the file.
    let data_key = Zeroizing::new(random_bytes::<KEY_LEN>());
    Ok(Vault {
        path: path.to_path_buf(),
        data_key,
        wrap_key,
        salt,
        kdf,
        security: None,
        recovery: None,
        one_time_passphrase_change_used: false,
        accounts,
        skip_next_backup_rotation: false,
    })
}

fn open_v2(
    path: &Path,
    envelope: &VaultEnvelope,
    salt: Vec<u8>,
    kdf: KdfConfig,
    password: &str,
) -> Result<Vault, CoreError> {
    let slots = envelope
        .key_slots
        .as_ref()
        .ok_or_else(|| CoreError::VaultCorrupt("The vault key slots are missing".into()))?;
    let wrap_key = derive_key(password, &salt, kdf)?;
    let passphrase_nonce =
        decode_fixed::<NONCE_LEN>(&slots.passphrase.nonce, "The vault key data is damaged")?;
    let passphrase_wrapped = decode_wrapped(
        &slots.passphrase.wrapped_key,
        "The vault key data is damaged",
    )?;
    let unwrapped = decrypt_bytes(
        &wrap_key,
        &passphrase_nonce,
        &passphrase_wrapped,
        &aad_passphrase(&salt, kdf),
        "Incorrect password or damaged vault data",
    )?;
    if unwrapped.len() != KEY_LEN {
        return Err(CoreError::VaultCorrupt(
            "The vault key data is damaged".into(),
        ));
    }
    let mut data_key = Zeroizing::new([0u8; KEY_LEN]);
    data_key.copy_from_slice(&unwrapped);

    let payload_nonce = decode_fixed::<NONCE_LEN>(&envelope.nonce, "The vault nonce is damaged")?;
    let ciphertext = BASE64
        .decode(&envelope.ciphertext)
        .map_err(|_| CoreError::VaultCorrupt("The vault data is damaged".into()))?;
    let plaintext = decrypt_bytes(
        &data_key,
        &payload_nonce,
        &ciphertext,
        &aad_payload(),
        "Incorrect password or damaged vault data",
    )?;
    let data: VaultData = serde_json::from_slice(&plaintext)
        .map_err(|_| CoreError::VaultCorrupt("The vault contents are damaged".into()))?;
    let accounts = validate_loaded_accounts(data.accounts)?;
    let security = slots
        .security
        .as_ref()
        .map(parse_security_slot)
        .transpose()?;
    let recovery = slots
        .recovery
        .as_ref()
        .map(parse_recovery_slot)
        .transpose()?;

    Ok(Vault {
        path: path.to_path_buf(),
        data_key,
        wrap_key,
        salt,
        kdf,
        security,
        recovery,
        one_time_passphrase_change_used: envelope.one_time_passphrase_change_used,
        accounts,
        skip_next_backup_rotation: false,
    })
}

fn parse_security_slot(slot: &EnvelopeSecuritySlot) -> Result<SecuritySlotMaterial, CoreError> {
    let damaged = || CoreError::VaultCorrupt("The security question data is damaged".into());
    let question_ids = security_questions::validate_question_ids(&slot.question_ids)
        .map_err(|error| CoreError::VaultCorrupt(error.message()))?;
    let salt = BASE64.decode(&slot.salt).map_err(|_| damaged())?;
    if salt.len() != SALT_LEN {
        return Err(damaged());
    }
    let kdf = KdfConfig {
        memory_kib: slot.memory_kib,
        iterations: slot.iterations,
        parallelism: slot.parallelism,
    };
    if kdf.validate().is_err() || kdf.validate_work_cap().is_err() {
        return Err(damaged());
    }
    let nonce = decode_fixed::<NONCE_LEN>(&slot.nonce, "The security question data is damaged")?;
    let wrapped_key = decode_wrapped(&slot.wrapped_key, "The security question data is damaged")?;
    Ok(SecuritySlotMaterial {
        question_ids,
        salt,
        kdf,
        nonce,
        wrapped_key,
    })
}

fn parse_recovery_slot(slot: &EnvelopeRecoverySlot) -> Result<RecoverySlotMaterial, CoreError> {
    let damaged = || CoreError::VaultCorrupt("The recovery key data is damaged".into());
    let salt = BASE64.decode(&slot.salt).map_err(|_| damaged())?;
    if salt.len() != SALT_LEN {
        return Err(damaged());
    }
    let kdf = KdfConfig {
        memory_kib: slot.memory_kib,
        iterations: slot.iterations,
        parallelism: slot.parallelism,
    };
    if kdf.validate().is_err() || kdf.validate_work_cap().is_err() {
        return Err(damaged());
    }
    let nonce = decode_fixed::<NONCE_LEN>(&slot.nonce, "The recovery key data is damaged")?;
    let wrapped_key = decode_wrapped(&slot.wrapped_key, "The recovery key data is damaged")?;
    Ok(RecoverySlotMaterial {
        salt,
        kdf,
        nonce,
        wrapped_key,
    })
}

fn build_recovery_slot(
    data_key: &[u8; KEY_LEN],
    recovery_code: &str,
    kdf: KdfConfig,
) -> Result<RecoverySlotMaterial, CoreError> {
    let canonical = recovery_key::canonical(recovery_code)?;
    let salt = generate_salt();
    let key = derive_key(&canonical, &salt, kdf)?;
    let nonce = random_bytes::<NONCE_LEN>();
    let wrapped_key = encrypt_bytes(&key, &nonce, &data_key[..], &aad_recovery(&salt, kdf))?;
    Ok(RecoverySlotMaterial {
        salt,
        kdf,
        nonce,
        wrapped_key,
    })
}

fn parse_envelope(data: &[u8]) -> Result<VaultEnvelope, CoreError> {
    let envelope: VaultEnvelope = serde_json::from_slice(data).map_err(|_| {
        CoreError::VaultCorrupt("The vault file is not a valid AltHive vault".into())
    })?;
    if envelope.format != VAULT_FORMAT {
        return Err(CoreError::VaultCorrupt(
            "The vault file uses an unrecognized format".into(),
        ));
    }
    if envelope.version != LEGACY_VAULT_VERSION && envelope.version != VAULT_VERSION {
        return Err(CoreError::Unsupported(format!(
            "Unsupported vault version {}",
            envelope.version
        )));
    }
    if envelope.kdf.algorithm != KDF_ALGORITHM {
        return Err(CoreError::Unsupported(
            "Unsupported vault key derivation algorithm".into(),
        ));
    }
    Ok(envelope)
}

fn parse_envelope_kdf(envelope: &VaultEnvelope) -> Result<KdfConfig, CoreError> {
    let kdf = KdfConfig {
        memory_kib: envelope.kdf.memory_kib,
        iterations: envelope.kdf.iterations,
        parallelism: envelope.kdf.parallelism,
    };
    if kdf.validate().is_err() {
        return Err(CoreError::VaultCorrupt(
            "The vault file has invalid key derivation settings".into(),
        ));
    }
    kdf.validate_work_cap()?;
    Ok(kdf)
}

fn decode_envelope_salt(encoded: &str) -> Result<Vec<u8>, CoreError> {
    let salt = BASE64
        .decode(encoded)
        .map_err(|_| CoreError::VaultCorrupt("The vault salt is damaged".into()))?;
    if salt.len() != SALT_LEN {
        return Err(CoreError::VaultCorrupt("The vault salt is damaged".into()));
    }
    Ok(salt)
}

fn generate_salt() -> Vec<u8> {
    let mut salt = vec![0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);
    salt
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    OsRng.fill_bytes(&mut bytes);
    bytes
}

fn derive_key(
    password: &str,
    salt: &[u8],
    kdf: KdfConfig,
) -> Result<Zeroizing<[u8; KEY_LEN]>, CoreError> {
    kdf.validate()?;
    kdf.validate_work_cap()?;
    if salt.len() < 8 {
        return Err(CoreError::Crypto("Invalid key derivation salt".into()));
    }
    let params = Params::new(
        kdf.memory_kib,
        kdf.iterations,
        kdf.parallelism,
        Some(KEY_LEN),
    )
    .map_err(|_| CoreError::Crypto("Invalid key derivation parameters".into()))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    argon2
        .hash_password_into(password.as_bytes(), salt, &mut key[..])
        .map_err(|_| CoreError::Crypto("Failed to derive encryption key".into()))?;
    Ok(key)
}

fn legacy_aad(salt: &[u8], kdf: KdfConfig) -> String {
    format!(
        "{VAULT_FORMAT}:{LEGACY_VAULT_VERSION}:{KDF_ALGORITHM}:{}:{}:{}:{}",
        BASE64.encode(salt),
        kdf.memory_kib,
        kdf.iterations,
        kdf.parallelism
    )
}

fn aad_payload() -> String {
    format!("{VAULT_FORMAT}:{VAULT_VERSION}:payload")
}

fn aad_passphrase(salt: &[u8], kdf: KdfConfig) -> String {
    format!(
        "{VAULT_FORMAT}:{VAULT_VERSION}:passphrase:{}:{}:{}:{}",
        BASE64.encode(salt),
        kdf.memory_kib,
        kdf.iterations,
        kdf.parallelism
    )
}

fn aad_security(salt: &[u8], kdf: KdfConfig, question_ids: &[String]) -> String {
    format!(
        "{VAULT_FORMAT}:{VAULT_VERSION}:security:{}:{}:{}:{}:{}",
        BASE64.encode(salt),
        kdf.memory_kib,
        kdf.iterations,
        kdf.parallelism,
        question_ids.join(",")
    )
}

fn aad_recovery(salt: &[u8], kdf: KdfConfig) -> String {
    format!(
        "{VAULT_FORMAT}:{VAULT_VERSION}:recovery:{}:{}:{}:{}",
        BASE64.encode(salt),
        kdf.memory_kib,
        kdf.iterations,
        kdf.parallelism
    )
}

fn encrypt_bytes(
    key: &[u8; KEY_LEN],
    nonce: &[u8; NONCE_LEN],
    plaintext: &[u8],
    aad: &str,
) -> Result<Vec<u8>, CoreError> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    cipher
        .encrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: plaintext,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| CoreError::Crypto("Failed to encrypt data".into()))
}

fn decrypt_bytes(
    key: &[u8; KEY_LEN],
    nonce: &[u8],
    ciphertext: &[u8],
    aad: &str,
    auth_message: &str,
) -> Result<Vec<u8>, CoreError> {
    if nonce.len() != NONCE_LEN {
        return Err(CoreError::VaultCorrupt("The vault nonce is damaged".into()));
    }
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    cipher
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: ciphertext,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| CoreError::VaultAuthFailed(auth_message.into()))
}

fn decode_fixed<const N: usize>(value: &str, message: &str) -> Result<[u8; N], CoreError> {
    let bytes = BASE64
        .decode(value)
        .map_err(|_| CoreError::VaultCorrupt(message.into()))?;
    if bytes.len() != N {
        return Err(CoreError::VaultCorrupt(message.into()));
    }
    let mut output = [0u8; N];
    output.copy_from_slice(&bytes);
    Ok(output)
}

fn decode_wrapped(value: &str, message: &str) -> Result<Vec<u8>, CoreError> {
    let bytes = BASE64
        .decode(value)
        .map_err(|_| CoreError::VaultCorrupt(message.into()))?;
    if bytes.len() != KEY_LEN + GCM_TAG_LEN {
        return Err(CoreError::VaultCorrupt(message.into()));
    }
    Ok(bytes)
}

fn validate_loaded_accounts(accounts: Vec<Account>) -> Result<Vec<Account>, CoreError> {
    let mut checked = Vec::with_capacity(accounts.len());
    let mut seen = HashSet::with_capacity(accounts.len());
    for account in accounts {
        let account = account
            .normalize()
            .map_err(|error| CoreError::VaultCorrupt(error.to_string()))?;
        if !seen.insert(account.user_id) {
            return Err(CoreError::VaultCorrupt(
                "The vault contains duplicate account records".into(),
            ));
        }
        checked.push(account);
    }
    Ok(checked)
}

fn read_vault_bytes(path: &Path) -> Result<Vec<u8>, CoreError> {
    if !path.exists() {
        return Err(CoreError::NotFound("No vault has been created yet".into()));
    }
    let data = atomic_io::read_bounded(path, MAX_VAULT_BYTES)?;
    if data.is_empty() {
        return Err(CoreError::VaultCorrupt("The vault file is empty".into()));
    }
    Ok(data)
}

fn unwrap_recovery_slot(
    material: &RecoverySlotMaterial,
    canonical_code: &str,
    auth_message: &str,
) -> Result<Zeroizing<[u8; KEY_LEN]>, CoreError> {
    let recovery_password_key = derive_key(canonical_code, &material.salt, material.kdf)?;
    let unwrapped = decrypt_bytes(
        &recovery_password_key,
        &material.nonce,
        &material.wrapped_key,
        &aad_recovery(&material.salt, material.kdf),
        auth_message,
    )?;
    if unwrapped.len() != KEY_LEN {
        return Err(CoreError::VaultCorrupt(
            "The recovery key data is damaged".into(),
        ));
    }
    let mut data_key = Zeroizing::new([0u8; KEY_LEN]);
    data_key.copy_from_slice(&unwrapped);
    Ok(data_key)
}

/// Encrypts accounts into a v2 backup envelope with a passphrase slot and a
/// one-time recovery code that can also open the backup.
pub fn encrypt_accounts_with_recovery(
    accounts: &[Account],
    password: &str,
    kdf: KdfConfig,
) -> Result<(Vec<u8>, String), CoreError> {
    validation::validate_password(password)?;
    let data = VaultPayload { accounts };
    let plaintext = Zeroizing::new(
        serde_json::to_vec(&data)
            .map_err(|_| CoreError::Storage("Failed to serialize backup data".into()))?,
    );
    let data_key = Zeroizing::new(random_bytes::<KEY_LEN>());
    let salt = generate_salt();
    let wrap_key = derive_key(password, &salt, kdf)?;
    let passphrase_nonce = random_bytes::<NONCE_LEN>();
    let wrapped_data_key = encrypt_bytes(
        &wrap_key,
        &passphrase_nonce,
        &data_key[..],
        &aad_passphrase(&salt, kdf),
    )?;
    let recovery_code = recovery_key::generate();
    let recovery = build_recovery_slot(&data_key, &recovery_code, kdf)?;
    let payload_nonce = random_bytes::<NONCE_LEN>();
    let ciphertext = encrypt_bytes(&data_key, &payload_nonce, &plaintext, &aad_payload())?;
    let envelope = VaultEnvelope {
        format: VAULT_FORMAT.to_string(),
        version: VAULT_VERSION,
        kdf: EnvelopeKdf {
            algorithm: KDF_ALGORITHM.to_string(),
            salt: BASE64.encode(&salt),
            memory_kib: kdf.memory_kib,
            iterations: kdf.iterations,
            parallelism: kdf.parallelism,
        },
        key_slots: Some(EnvelopeKeySlots {
            passphrase: EnvelopeWrappedKey {
                nonce: BASE64.encode(passphrase_nonce),
                wrapped_key: BASE64.encode(&wrapped_data_key),
            },
            security: None,
            recovery: Some(EnvelopeRecoverySlot {
                nonce: BASE64.encode(recovery.nonce),
                wrapped_key: BASE64.encode(&recovery.wrapped_key),
                salt: BASE64.encode(&recovery.salt),
                memory_kib: recovery.kdf.memory_kib,
                iterations: recovery.kdf.iterations,
                parallelism: recovery.kdf.parallelism,
            }),
        }),
        one_time_passphrase_change_used: false,
        nonce: BASE64.encode(payload_nonce),
        ciphertext: BASE64.encode(ciphertext),
    };
    let bytes = serde_json::to_vec(&envelope)
        .map_err(|_| CoreError::Crypto("Failed to serialize encrypted data".into()))?;
    Ok((bytes, recovery_code))
}

/// Opens a v2 backup with its recovery code instead of the passphrase.
pub fn decrypt_accounts_with_recovery_code(
    data: &[u8],
    recovery_code: &str,
) -> Result<Vec<Account>, CoreError> {
    let code_guard = Zeroizing::new(recovery_code.to_string());
    let canonical = recovery_key::canonical(&code_guard)?;
    let envelope = parse_envelope(data)?;
    if envelope.version != VAULT_VERSION {
        return Err(CoreError::InvalidInput(
            "This backup has no recovery code set up".into(),
        ));
    }
    let slots = envelope
        .key_slots
        .as_ref()
        .ok_or_else(|| CoreError::VaultCorrupt("The backup key slots are missing".into()))?;
    let slot = slots
        .recovery
        .as_ref()
        .ok_or_else(|| CoreError::InvalidInput("This backup has no recovery code set up".into()))?;
    let material = parse_recovery_slot(slot)?;
    let data_key = unwrap_recovery_slot(&material, &canonical, "The recovery code is not right")?;
    let nonce = decode_fixed::<NONCE_LEN>(&envelope.nonce, "The backup nonce is damaged")?;
    let ciphertext = BASE64
        .decode(&envelope.ciphertext)
        .map_err(|_| CoreError::VaultCorrupt("The backup data is damaged".into()))?;
    let plaintext = decrypt_bytes(
        &data_key,
        &nonce,
        &ciphertext,
        &aad_payload(),
        "Incorrect recovery code or damaged backup data",
    )?;
    let vault_data: VaultData = serde_json::from_slice(&plaintext)
        .map_err(|_| CoreError::VaultCorrupt("The backup contents are damaged".into()))?;
    validate_loaded_accounts(vault_data.accounts)
}

/// Encrypts an account list into a standalone AltHive backup envelope.
pub fn encrypt_accounts_with_password(
    accounts: &[Account],
    password: &str,
    kdf: KdfConfig,
) -> Result<Vec<u8>, CoreError> {
    validation::validate_password(password)?;
    let data = VaultPayload { accounts };
    let plaintext = Zeroizing::new(
        serde_json::to_vec(&data)
            .map_err(|_| CoreError::Storage("Failed to serialize backup data".into()))?,
    );
    let salt = generate_salt();
    let key = derive_key(password, &salt, kdf)?;
    let nonce = random_bytes::<NONCE_LEN>();
    let ciphertext = encrypt_bytes(&key, &nonce, &plaintext, &legacy_aad(&salt, kdf))?;
    let envelope = VaultEnvelope {
        format: VAULT_FORMAT.to_string(),
        version: LEGACY_VAULT_VERSION,
        kdf: EnvelopeKdf {
            algorithm: KDF_ALGORITHM.to_string(),
            salt: BASE64.encode(&salt),
            memory_kib: kdf.memory_kib,
            iterations: kdf.iterations,
            parallelism: kdf.parallelism,
        },
        key_slots: None,
        one_time_passphrase_change_used: false,
        nonce: BASE64.encode(nonce),
        ciphertext: BASE64.encode(ciphertext),
    };
    serde_json::to_vec(&envelope)
        .map_err(|_| CoreError::Crypto("Failed to serialize encrypted data".into()))
}

/// Decrypts an AltHive vault or backup envelope with a password.
pub fn decrypt_accounts_with_password(
    data: &[u8],
    password: &str,
) -> Result<Vec<Account>, CoreError> {
    let envelope = parse_envelope(data)?;
    let kdf = parse_envelope_kdf(&envelope)?;
    let salt = decode_envelope_salt(&envelope.kdf.salt)?;
    match envelope.version {
        LEGACY_VAULT_VERSION => {
            let nonce = decode_fixed::<NONCE_LEN>(&envelope.nonce, "The backup nonce is damaged")?;
            let ciphertext = BASE64
                .decode(&envelope.ciphertext)
                .map_err(|_| CoreError::VaultCorrupt("The backup data is damaged".into()))?;
            let key = derive_key(password, &salt, kdf)?;
            let plaintext = decrypt_bytes(
                &key,
                &nonce,
                &ciphertext,
                &legacy_aad(&salt, kdf),
                "Incorrect password or damaged backup data",
            )?;
            let vault_data: VaultData = serde_json::from_slice(&plaintext)
                .map_err(|_| CoreError::VaultCorrupt("The backup contents are damaged".into()))?;
            validate_loaded_accounts(vault_data.accounts)
        }
        VAULT_VERSION => {
            let slots = envelope.key_slots.as_ref().ok_or_else(|| {
                CoreError::VaultCorrupt("The backup key slots are missing".into())
            })?;
            let wrap_key = derive_key(password, &salt, kdf)?;
            let passphrase_nonce = decode_fixed::<NONCE_LEN>(
                &slots.passphrase.nonce,
                "The backup key data is damaged",
            )?;
            let passphrase_wrapped = decode_wrapped(
                &slots.passphrase.wrapped_key,
                "The backup key data is damaged",
            )?;
            let unwrapped = decrypt_bytes(
                &wrap_key,
                &passphrase_nonce,
                &passphrase_wrapped,
                &aad_passphrase(&salt, kdf),
                "Incorrect password or damaged backup data",
            )?;
            if unwrapped.len() != KEY_LEN {
                return Err(CoreError::VaultCorrupt(
                    "The backup key data is damaged".into(),
                ));
            }
            let mut data_key = Zeroizing::new([0u8; KEY_LEN]);
            data_key.copy_from_slice(&unwrapped);
            let nonce = decode_fixed::<NONCE_LEN>(&envelope.nonce, "The backup nonce is damaged")?;
            let ciphertext = BASE64
                .decode(&envelope.ciphertext)
                .map_err(|_| CoreError::VaultCorrupt("The backup data is damaged".into()))?;
            let plaintext = decrypt_bytes(
                &data_key,
                &nonce,
                &ciphertext,
                &aad_payload(),
                "Incorrect password or damaged backup data",
            )?;
            let vault_data: VaultData = serde_json::from_slice(&plaintext)
                .map_err(|_| CoreError::VaultCorrupt("The backup contents are damaged".into()))?;
            validate_loaded_accounts(vault_data.accounts)
        }
        other => Err(CoreError::Unsupported(format!(
            "Unsupported vault version {other}"
        ))),
    }
}

/// Reads the KDF settings from a vault envelope header without a password.
///
/// Used by diagnostics to tell users when an older vault can be upgraded.
pub fn read_envelope_kdf(path: &Path) -> Option<KdfConfig> {
    let data = atomic_io::read_bounded(path, MAX_VAULT_BYTES).ok()?;
    let envelope: serde_json::Value = serde_json::from_slice(&data).ok()?;
    let kdf = envelope.get("kdf")?;
    Some(KdfConfig {
        memory_kib: kdf.get("memoryKib")?.as_u64()? as u32,
        iterations: kdf.get("iterations")?.as_u64()? as u32,
        parallelism: kdf.get("parallelism")?.as_u64()? as u32,
    })
}

/// Returns true when the JSON bytes look like an AltHive vault envelope.
pub fn is_envelope_candidate(data: &[u8]) -> bool {
    let trimmed = trim_ascii_start(data);
    trimmed.first() == Some(&b'{')
        && data
            .windows(VAULT_FORMAT.len())
            .any(|w| w == VAULT_FORMAT.as_bytes())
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
    use std::fs;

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

    fn sample_answers() -> Vec<SecurityAnswer> {
        vec![
            SecurityAnswer {
                question_id: "first_pet".into(),
                answer: "  Rex ".into(),
            },
            SecurityAnswer {
                question_id: "first_job".into(),
                answer: "Bakery".into(),
            },
            SecurityAnswer {
                question_id: "favorite_food".into(),
                answer: "Pizza".into(),
            },
        ]
    }

    #[test]
    fn default_kdf_parameters_are_valid() {
        KdfConfig::default().validate().unwrap();
        KdfConfig::default().validate_work_cap().unwrap();
        assert!(KdfConfig::default().work() <= MAX_KDF_WORK);
    }

    #[test]
    fn oversized_envelope_kdf_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let password = "strong-password-1";
        Vault::create_with_config(&path, password, cheap_kdf()).unwrap();

        // Claim the old maximum work: 262,144 KiB x 10 passes exceeds the cap.
        let mut envelope: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        envelope["kdf"]["memoryKib"] = serde_json::Value::from(262_144u32);
        envelope["kdf"]["iterations"] = serde_json::Value::from(10u32);
        fs::write(&path, serde_json::to_vec(&envelope).unwrap()).unwrap();

        let error = Vault::open(&path, password).unwrap_err();
        assert!(matches!(error, CoreError::VaultCorrupt(_)));
    }

    #[test]
    fn change_passphrase_rotates_salt_and_upgrades_kdf() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut vault = Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();
        vault
            .upsert_validated(synthetic_account(1, "First", "synthetic-token-111"))
            .unwrap();
        let old_salt = vault.salt.clone();
        assert!(vault.needs_kdf_upgrade());

        vault
            .change_passphrase("strong-password-1", Some("four random words here"))
            .unwrap();
        assert!(!vault.needs_kdf_upgrade());
        assert_ne!(vault.salt, old_salt);

        let reopened = Vault::open(&path, "four random words here").unwrap();
        assert_eq!(reopened.accounts().len(), 1);
        assert_eq!(reopened.kdf, KdfConfig::default());

        let wrong = Vault::open(&path, "strong-password-1").unwrap_err();
        assert!(matches!(wrong, CoreError::VaultAuthFailed(_)));
    }

    #[test]
    fn change_passphrase_without_new_password_keeps_the_passphrase() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut vault = Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();

        vault.change_passphrase("strong-password-1", None).unwrap();
        assert!(!vault.needs_kdf_upgrade());

        let wrong = vault
            .change_passphrase("not-the-password", None)
            .unwrap_err();
        assert!(matches!(wrong, CoreError::VaultAuthFailed(_)));

        let reopened = Vault::open(&path, "strong-password-1").unwrap();
        assert_eq!(reopened.kdf, KdfConfig::default());
    }

    #[test]
    fn change_passphrase_once_works_one_time_without_questions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut vault = Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();
        vault
            .upsert_validated(synthetic_account(1, "First", "synthetic-token-111"))
            .unwrap();
        assert!(
            recovery_status(&path)
                .unwrap()
                .one_time_passphrase_change_available
        );

        vault
            .change_passphrase_once("four random words here")
            .unwrap();
        assert!(
            !recovery_status(&path)
                .unwrap()
                .one_time_passphrase_change_available
        );
        let reopened = Vault::open(&path, "four random words here").unwrap();
        assert_eq!(reopened.accounts().len(), 1);
        assert!(matches!(
            Vault::open(&path, "strong-password-1").unwrap_err(),
            CoreError::VaultAuthFailed(_)
        ));

        // The second free change is rejected; the vault still opens with the new passphrase.
        let error = vault
            .change_passphrase_once("another strong passphrase")
            .unwrap_err();
        assert!(matches!(error, CoreError::InvalidInput(_)));
        assert!(Vault::open(&path, "four random words here").is_ok());
    }

    #[test]
    fn change_passphrase_once_is_unavailable_after_security_questions_exist() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut vault = Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();
        vault
            .set_security_questions("strong-password-1", &sample_answers())
            .unwrap();
        assert!(
            !recovery_status(&path)
                .unwrap()
                .one_time_passphrase_change_available
        );
        let error = vault
            .change_passphrase_once("four random words here")
            .unwrap_err();
        assert!(matches!(error, CoreError::InvalidInput(_)));
        assert!(Vault::open(&path, "strong-password-1").is_ok());
    }

    #[test]
    fn change_passphrase_rejects_weak_new_passwords() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut vault = Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();

        let error = vault
            .change_passphrase("strong-password-1", Some("password123"))
            .unwrap_err();
        assert!(matches!(error, CoreError::InvalidInput(_)));
        // The vault must be untouched after a rejected change.
        assert!(Vault::open(&path, "strong-password-1").is_ok());
    }

    #[test]
    fn security_questions_allow_passphrase_reset() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let password = "strong-password-1";
        let mut vault = Vault::create_with_config(&path, password, cheap_kdf()).unwrap();
        vault
            .upsert_validated(synthetic_account(1, "First", "synthetic-token-111"))
            .unwrap();

        assert!(!recovery_status(&path).unwrap().configured);
        let error = vault
            .set_security_questions("wrong-password-2", &sample_answers())
            .unwrap_err();
        assert!(matches!(error, CoreError::VaultAuthFailed(_)));

        vault
            .set_security_questions(password, &sample_answers())
            .unwrap();
        let status = recovery_status(&path).unwrap();
        assert!(status.configured);
        assert_eq!(
            status.question_ids,
            vec!["favorite_food", "first_job", "first_pet"]
        );
        // Answers must never appear in the envelope.
        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("Rex"));
        assert!(!raw.contains("Bakery"));

        let wrong_answers = vec![
            SecurityAnswer {
                question_id: "first_pet".into(),
                answer: "Spot".into(),
            },
            SecurityAnswer {
                question_id: "first_job".into(),
                answer: "Bakery".into(),
            },
            SecurityAnswer {
                question_id: "favorite_food".into(),
                answer: "Pizza".into(),
            },
        ];
        let error = reset_with_security_answers(&path, &wrong_answers, "new-strong-password-2")
            .unwrap_err();
        assert!(matches!(error, CoreError::VaultAuthFailed(_)));

        let missing = vec![SecurityAnswer {
            question_id: "first_pet".into(),
            answer: "Rex".into(),
        }];
        assert!(matches!(
            reset_with_security_answers(&path, &missing, "new-strong-password-2"),
            Err(CoreError::InvalidInput(_))
        ));

        // Order, case, and spacing of the answers do not matter.
        let reordered = vec![
            SecurityAnswer {
                question_id: "favorite_food".into(),
                answer: "  pizza ".into(),
            },
            SecurityAnswer {
                question_id: "first_pet".into(),
                answer: "REX".into(),
            },
            SecurityAnswer {
                question_id: "first_job".into(),
                answer: "bakery".into(),
            },
        ];
        let reset =
            reset_with_security_answers(&path, &reordered, "new-strong-password-2").unwrap();
        assert_eq!(reset.accounts().len(), 1);

        assert!(matches!(
            Vault::open(&path, password),
            Err(CoreError::VaultAuthFailed(_))
        ));
        let reopened = Vault::open(&path, "new-strong-password-2").unwrap();
        assert_eq!(reopened.accounts().len(), 1);
        assert_eq!(reopened.accounts()[0].security_token, "synthetic-token-111");

        // The questions stay valid after the reset and after a passphrase change.
        let mut reopened = reopened;
        reopened
            .change_passphrase("new-strong-password-2", Some("another-strong-password-3"))
            .unwrap();
        assert!(recovery_status(&path).unwrap().configured);
        reset_with_security_answers(&path, &sample_answers(), "final-strong-password-4").unwrap();
        assert!(Vault::open(&path, "final-strong-password-4").is_ok());
    }

    #[test]
    fn reset_without_questions_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();
        assert!(!recovery_status(&path).unwrap().configured);
        let error = reset_with_security_answers(&path, &sample_answers(), "new-strong-password-2")
            .unwrap_err();
        assert!(matches!(error, CoreError::InvalidInput(_)));
    }

    #[test]
    fn wrong_current_password_cannot_replace_security_questions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut vault = Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();
        vault
            .set_security_questions("strong-password-1", &sample_answers())
            .unwrap();
        let replacement = vec![
            SecurityAnswer {
                question_id: "first_car".into(),
                answer: "Civic".into(),
            },
            SecurityAnswer {
                question_id: "favorite_book".into(),
                answer: "Dune".into(),
            },
            SecurityAnswer {
                question_id: "childhood_street".into(),
                answer: "Elm".into(),
            },
        ];
        assert!(matches!(
            vault.set_security_questions("wrong-password-2", &replacement),
            Err(CoreError::VaultAuthFailed(_))
        ));
        // Original answers still work.
        reset_with_security_answers(&path, &sample_answers(), "new-strong-password-2").unwrap();
    }

    #[test]
    fn legacy_v1_vault_opens_and_upgrades_on_next_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let password = "strong-password-1";

        // A v1 vault has no key slots; the passphrase key encrypts the payload.
        let accounts = vec![synthetic_account(11, "Legacy", "synthetic-token-111")];
        let legacy = encrypt_accounts_with_password(&accounts, password, cheap_kdf()).unwrap();
        fs::write(&path, legacy).unwrap();
        assert!(decrypt_accounts_with_password(&fs::read(&path).unwrap(), password).is_ok());

        let mut vault = Vault::open(&path, password).unwrap();
        assert_eq!(vault.accounts().len(), 1);
        assert!(!recovery_status(&path).unwrap().configured);
        // Saving rewrites the envelope in the current format.
        vault
            .upsert_validated(synthetic_account(12, "Second", "synthetic-token-222"))
            .unwrap();

        let upgraded: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(upgraded["version"], serde_json::Value::from(VAULT_VERSION));
        assert!(upgraded["keySlots"]["passphrase"].is_object());
        let reopened = Vault::open(&path, password).unwrap();
        assert_eq!(reopened.accounts().len(), 2);
        assert!(matches!(
            Vault::open(&path, "wrong-password-2"),
            Err(CoreError::VaultAuthFailed(_))
        ));
    }

    #[test]
    fn create_add_reopen_roundtrip_and_ciphertext_hides_token() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let password = "correct horse battery staple";

        let mut vault = Vault::create_with_config(&path, password, cheap_kdf()).unwrap();
        let outcome = vault
            .upsert_validated(synthetic_account(101, "TestUser", "synthetic-token-abcdef"))
            .unwrap();
        assert_eq!(outcome, UpsertOutcome::Added);

        let raw = fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("synthetic-token-abcdef"));
        assert!(!String::from_utf8_lossy(&raw).contains("TestUser"));

        let reopened = Vault::open(&path, password).unwrap();
        assert_eq!(reopened.accounts().len(), 1);
        assert_eq!(reopened.accounts()[0].user_id, 101);
        assert_eq!(
            reopened.accounts()[0].security_token,
            "synthetic-token-abcdef"
        );
    }

    #[test]
    fn wrong_password_fails_without_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();
        let error = Vault::open(&path, "wrong-password-2").unwrap_err();
        assert!(matches!(error, CoreError::VaultAuthFailed(_)));
    }

    #[test]
    fn tampered_envelope_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let password = "strong-password-1";
        let mut vault = Vault::create_with_config(&path, password, cheap_kdf()).unwrap();
        vault
            .upsert_validated(synthetic_account(7, "User", "synthetic-token-123"))
            .unwrap();

        let mut envelope: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let ciphertext = envelope["ciphertext"].as_str().unwrap().to_string();
        let mut bytes = BASE64.decode(ciphertext).unwrap();
        bytes[0] ^= 0x01;
        envelope["ciphertext"] = serde_json::Value::String(BASE64.encode(bytes));
        fs::write(&path, serde_json::to_vec(&envelope).unwrap()).unwrap();

        assert!(matches!(
            Vault::open(&path, password),
            Err(CoreError::VaultAuthFailed(_))
        ));
    }

    #[test]
    fn tampered_security_questions_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut vault = Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();
        vault
            .set_security_questions("strong-password-1", &sample_answers())
            .unwrap();

        let mut envelope: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        envelope["keySlots"]["security"]["questionIds"] = serde_json::json!(["unknown"]);
        fs::write(&path, serde_json::to_vec(&envelope).unwrap()).unwrap();
        assert!(matches!(
            Vault::open(&path, "strong-password-1"),
            Err(CoreError::VaultCorrupt(_))
        ));
    }

    #[test]
    fn recovery_uses_backup_and_preserves_it_on_next_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let password = "strong-password-1";

        let mut vault = Vault::create_with_config(&path, password, cheap_kdf()).unwrap();
        vault
            .upsert_validated(synthetic_account(1, "First", "synthetic-token-111"))
            .unwrap();
        vault
            .upsert_validated(synthetic_account(2, "Second", "synthetic-token-222"))
            .unwrap();

        // `.bak` now holds the one-account state; corrupt the primary.
        fs::write(&path, b"not a vault").unwrap();

        let (mut recovered, used_backup) = Vault::open_with_recovery(&path, password).unwrap();
        assert!(used_backup);
        assert_eq!(recovered.accounts().len(), 1);
        assert_eq!(recovered.accounts()[0].username, "First");

        recovered
            .update_account(
                1,
                AccountPatch {
                    alias: Some("Recovered".into()),
                    description: None,
                    group: None,
                    tags: None,
                    fields: None,
                },
            )
            .unwrap();

        // The known-good backup must not be replaced by the corrupted primary.
        let backup = Vault::open(&atomic_io::backup_path_for(&path), password).unwrap();
        assert_eq!(backup.accounts().len(), 1);
        assert_eq!(backup.accounts()[0].alias, "");
        assert!(Vault::open(&path, password).is_ok());
    }

    #[test]
    fn upsert_refreshes_secret_and_preserves_user_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut vault = Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();
        vault
            .upsert_validated(synthetic_account(5, "Name", "synthetic-token-old"))
            .unwrap();
        vault
            .update_account(
                5,
                AccountPatch {
                    alias: Some("Main".into()),
                    description: Some("note".into()),
                    group: Some("Farm".into()),
                    tags: None,
                    fields: None,
                },
            )
            .unwrap();

        let outcome = vault
            .upsert_validated(synthetic_account(5, "Name2", "synthetic-token-new"))
            .unwrap();
        assert_eq!(outcome, UpsertOutcome::Updated);
        let account = vault.find(5).unwrap();
        assert_eq!(account.alias, "Main");
        assert_eq!(account.group, "Farm");
        assert_eq!(account.username, "Name2");
        assert_eq!(account.security_token, "synthetic-token-new");
    }

    #[test]
    fn updates_and_removals_are_validated() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut vault = Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();
        vault
            .upsert_validated(synthetic_account(9, "User", "synthetic-token-999"))
            .unwrap();

        let rejected = vault.update_account(
            9,
            AccountPatch {
                alias: Some("x".repeat(100)),
                description: None,
                group: None,
                tags: None,
                fields: None,
            },
        );
        assert!(matches!(rejected, Err(CoreError::InvalidInput(_))));

        assert!(vault.remove_account(9).unwrap());
        assert!(!vault.remove_account(9).unwrap());
        assert!(vault.accounts().is_empty());
    }

    #[test]
    fn import_merge_and_replace_handle_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut vault = Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();
        vault
            .upsert_validated(synthetic_account(1, "Original", "synthetic-token-111"))
            .unwrap();

        let imported = vec![
            synthetic_account(1, "Updated", "synthetic-token-222"),
            synthetic_account(2, "New", "synthetic-token-333"),
            synthetic_account(2, "Duplicate", "synthetic-token-444"),
        ];
        let summary = vault.import_accounts(imported, ImportMode::Merge).unwrap();
        assert_eq!(summary.total, 3);
        assert_eq!(summary.replaced, 1);
        assert_eq!(summary.added, 1);
        assert_eq!(summary.skipped, 1);
        assert_eq!(vault.accounts().len(), 2);
        assert_eq!(vault.find(1).unwrap().username, "Updated");

        let summary = vault
            .import_accounts(
                vec![synthetic_account(3, "Only", "synthetic-token-555")],
                ImportMode::Replace,
            )
            .unwrap();
        assert_eq!(summary.added, 1);
        assert_eq!(vault.accounts().len(), 1);
        assert_eq!(vault.find(3).unwrap().username, "Only");
    }

    #[test]
    fn empty_import_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut vault = Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();
        assert!(matches!(
            vault.import_accounts(Vec::new(), ImportMode::Replace),
            Err(CoreError::InvalidInput(_))
        ));
    }

    #[test]
    fn duplicate_creation_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();
        assert!(matches!(
            Vault::create_with_config(&path, "strong-password-1", cheap_kdf()),
            Err(CoreError::Duplicate(_))
        ));
    }

    #[test]
    fn envelope_helper_detects_format() {
        let bytes = encrypt_accounts_with_password(&[], "strong-password-1", cheap_kdf()).unwrap();
        assert!(is_envelope_candidate(&bytes));
        assert!(!is_envelope_candidate(br#"[{"UserID": 1}]"#));
    }

    #[test]
    fn launch_bookkeeping_persists_tracker_and_last_launched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut vault = Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();
        vault
            .upsert_validated(synthetic_account(42, "Player", "synthetic-token-42"))
            .unwrap();
        let tracker = vault.ensure_tracker_for(42).unwrap();
        assert!(!tracker.is_empty());
        assert_eq!(vault.ensure_tracker_for(42).unwrap(), tracker);
        assert!(matches!(
            vault.ensure_tracker_for(999),
            Err(CoreError::NotFound(_))
        ));

        let timestamp = chrono::DateTime::from_timestamp(1_700_000_000, 0).unwrap();
        let summary = vault.record_launch(42, timestamp).unwrap();
        assert_eq!(summary.last_used_at, Some(timestamp));
        assert!(matches!(
            vault.record_launch(999, timestamp),
            Err(CoreError::NotFound(_))
        ));

        let reopened = Vault::open(&path, "strong-password-1").unwrap();
        assert_eq!(reopened.find(42).unwrap().browser_tracker_id, tracker);
        assert_eq!(reopened.find(42).unwrap().last_used_at, Some(timestamp));
    }

    #[test]
    fn tampered_recovery_slot_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let (_vault, code) =
            Vault::create_with_recovery_code(&path, "strong-password-1", cheap_kdf()).unwrap();

        let mut envelope: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let original = envelope["keySlots"]["recovery"]["wrappedKey"].clone();
        envelope["keySlots"]["recovery"]["wrappedKey"] = serde_json::json!("AAAA");
        fs::write(&path, serde_json::to_vec(&envelope).unwrap()).unwrap();
        assert!(matches!(
            reset_with_recovery_key(&path, &code, "new-strong-password-2"),
            Err(CoreError::VaultCorrupt(_))
        ));

        envelope["keySlots"]["recovery"]["wrappedKey"] = original;
        envelope["keySlots"]["recovery"]["salt"] = serde_json::json!("AAAA");
        fs::write(&path, serde_json::to_vec(&envelope).unwrap()).unwrap();
        assert!(matches!(
            reset_with_recovery_key(&path, &code, "new-strong-password-2"),
            Err(CoreError::VaultCorrupt(_))
        ));
    }

    #[test]
    fn backup_export_keeps_recovery_ability_and_restores_backup_flow() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let password = "strong-password-1";
        let (mut vault, code) =
            Vault::create_with_recovery_code(&path, password, cheap_kdf()).unwrap();
        vault
            .upsert_validated(synthetic_account(1, "First", "synthetic-token-111"))
            .unwrap();

        let backup_bytes = vault.export_backup_bytes().unwrap();
        let by_password = decrypt_accounts_with_password(&backup_bytes, password).unwrap();
        assert_eq!(by_password.len(), 1);
        let by_recovery = decrypt_accounts_with_recovery_code(&backup_bytes, &code).unwrap();
        assert_eq!(by_recovery.len(), 1);
        assert!(decrypt_accounts_with_recovery_code(
            &backup_bytes,
            "AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG-HHHH"
        )
        .is_err());

        // Corrupt the primary vault, then recover from `.bak`; the broken file is kept aside.
        vault
            .upsert_validated(synthetic_account(2, "Second", "synthetic-token-222"))
            .unwrap();
        fs::write(&path, b"not a vault").unwrap();
        let recovered = Vault::recover_from_backup(&path, password).unwrap();
        assert_eq!(recovered.accounts().len(), 1);
        assert!(Vault::open(&path, password).is_ok());
        let aside: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("vault.corrupt-")
            })
            .collect();
        assert_eq!(aside.len(), 1);
        assert_eq!(fs::read(aside[0].path()).unwrap(), b"not a vault");
        assert!(Vault::recover_from_backup(&dir.path().join("missing.json"), password).is_err());
    }

    #[test]
    fn recovery_key_resets_passphrase_and_can_be_regenerated() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let password = "strong-password-1";
        let (mut vault, code) =
            Vault::create_with_recovery_code(&path, password, cheap_kdf()).unwrap();
        vault
            .upsert_validated(synthetic_account(1, "First", "synthetic-token-111"))
            .unwrap();
        let status = recovery_status(&path).unwrap();
        assert!(status.recovery_key_configured);
        assert!(!status.configured);
        // The code is never stored in the envelope.
        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.contains(&code.replace('-', "")));

        let wrong = reset_with_recovery_key(
            &path,
            "AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG-HHHH",
            "new-strong-password-2",
        )
        .unwrap_err();
        assert!(matches!(
            wrong,
            CoreError::VaultAuthFailed(_) | CoreError::InvalidInput(_)
        ));

        // Case and dashes do not matter.
        let reset =
            reset_with_recovery_key(&path, &code.to_lowercase(), "new-strong-password-2").unwrap();
        assert_eq!(reset.accounts().len(), 1);
        assert!(Vault::open(&path, "new-strong-password-2").is_ok());
        assert!(Vault::open(&path, password).is_err());

        let mut opened = Vault::open(&path, "new-strong-password-2").unwrap();
        let new_code = opened
            .regenerate_recovery_code("new-strong-password-2")
            .unwrap();
        assert!(recovery_key::is_valid(&new_code));
        assert!(opened.regenerate_recovery_code(password).is_err());
        assert!(reset_with_recovery_key(&path, &code, "another-password-3").is_err());
        let _ = reset_with_recovery_key(&path, &new_code, "another-password-3").unwrap();
    }

    #[test]
    fn bulk_tag_limit_leaves_vault_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut vault = Vault::create_with_config(&path, "strong-password-1", cheap_kdf()).unwrap();
        let tags: Vec<String> = (0..validation::MAX_TAGS)
            .map(|index| format!("tag{index}"))
            .collect();
        for id in [1, 2] {
            let mut account = synthetic_account(id, "User", &format!("synthetic-token-{id}"));
            account.tags = tags.clone();
            vault.upsert_validated(account).unwrap();
        }

        let error = vault
            .bulk_update_accounts(&[1, 2], Some("Farm"), Some("extra"), None)
            .unwrap_err();
        assert!(matches!(error, CoreError::InvalidInput(_)));
        assert!(vault
            .accounts()
            .iter()
            .all(|account| account.group == "Default"));
        assert!(vault
            .accounts()
            .iter()
            .all(|account| account.tags.len() == validation::MAX_TAGS));
    }
}
