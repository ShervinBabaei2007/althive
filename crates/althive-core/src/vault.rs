use std::collections::{HashMap, HashSet};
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
use crate::validation;

pub const VAULT_FORMAT: &str = "althive-vault";
pub const VAULT_VERSION: u32 = 1;
pub const MAX_VAULT_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_ACCOUNTS: usize = 5_000;

/// Upper bound on `memory_kib * iterations` accepted from an envelope.
/// Bounds the work a hostile or damaged file can request at unlock time.
pub const MAX_KDF_WORK: u64 = 512 * 1024;

const KDF_ALGORITHM: &str = "argon2id";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;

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
struct VaultEnvelope {
    format: String,
    version: u32,
    kdf: EnvelopeKdf,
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

pub struct Vault {
    path: PathBuf,
    key: Zeroizing<[u8; KEY_LEN]>,
    salt: Vec<u8>,
    kdf: KdfConfig,
    accounts: Vec<Account>,
    skip_next_backup_rotation: bool,
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault")
            .field("path", &self.path)
            .field("account_count", &self.accounts.len())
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
        validation::validate_password(password)?;
        if path.exists() {
            return Err(CoreError::Duplicate(
                "A vault already exists at this location".into(),
            ));
        }

        let salt = generate_salt();
        let key = derive_key(password, &salt, kdf)?;
        let mut vault = Self {
            path: path.to_path_buf(),
            key,
            salt,
            kdf,
            accounts: Vec::new(),
            skip_next_backup_rotation: false,
        };
        vault.save()?;
        Ok(vault)
    }

    pub fn open(path: &Path, password: &str) -> Result<Self, CoreError> {
        let data = read_vault_bytes(path)?;
        let opened = decrypt_envelope(&data, password)?;
        let data: VaultData = serde_json::from_slice(&opened.plaintext)
            .map_err(|_| CoreError::VaultCorrupt("The vault contents are damaged".into()))?;
        let accounts = validate_loaded_accounts(data.accounts)?;

        Ok(Self {
            path: path.to_path_buf(),
            key: opened.key,
            salt: opened.salt,
            kdf: opened.kdf,
            accounts,
            skip_next_backup_rotation: false,
        })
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
    /// the "make my vault stronger" treatment.
    pub fn change_passphrase(
        &mut self,
        current: &str,
        new_password: Option<&str>,
    ) -> Result<(), CoreError> {
        let candidate = derive_key(current, &self.salt, self.kdf)?;
        if *candidate != *self.key {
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
        self.key = derive_key(next, &salt, kdf)?;
        self.salt = salt;
        self.kdf = kdf;
        self.save()?;

        // Confirm the rewritten vault opens with the new settings.
        let verified = Vault::open(&self.path, next)?;
        if verified.accounts().len() != self.accounts.len() {
            return Err(CoreError::Storage(
                "The vault did not reopen after the password change".into(),
            ));
        }
        Ok(())
    }

    /// True when the vault was not created with the current default KDF settings.
    pub fn needs_kdf_upgrade(&self) -> bool {
        self.kdf != KdfConfig::default()
    }

    pub fn save(&mut self) -> Result<(), CoreError> {
        let data = VaultPayload {
            accounts: &self.accounts,
        };
        let plaintext = Zeroizing::new(
            serde_json::to_vec(&data)
                .map_err(|_| CoreError::Storage("Failed to serialize vault data".into()))?,
        );
        let envelope = encrypt_with_key(&plaintext, &self.key, &self.salt, self.kdf)?;

        if self.skip_next_backup_rotation {
            self.skip_next_backup_rotation = false;
        } else {
            atomic_io::rotate_backup(&self.path)?;
        }
        atomic_io::write_private_file(&self.path, &envelope)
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
                let mut added = 0usize;
                let mut replaced = 0usize;
                for account in deduped {
                    if let Some(&index) = index_by_user.get(&account.user_id) {
                        self.accounts[index] = account;
                        replaced += 1;
                    } else {
                        if self.accounts.len() >= MAX_ACCOUNTS {
                            return Err(CoreError::TooLarge(format!(
                                "The vault supports at most {MAX_ACCOUNTS} accounts"
                            )));
                        }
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

struct DecryptedEnvelope {
    plaintext: Zeroizing<Vec<u8>>,
    key: Zeroizing<[u8; KEY_LEN]>,
    salt: Vec<u8>,
    kdf: KdfConfig,
}

fn generate_salt() -> Vec<u8> {
    let mut salt = vec![0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);
    salt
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

fn associated_data(salt: &[u8], kdf: KdfConfig) -> String {
    format!(
        "{VAULT_FORMAT}:{VAULT_VERSION}:{KDF_ALGORITHM}:{}:{}:{}:{}",
        BASE64.encode(salt),
        kdf.memory_kib,
        kdf.iterations,
        kdf.parallelism
    )
}

fn encrypt_with_key(
    plaintext: &[u8],
    key: &[u8; KEY_LEN],
    salt: &[u8],
    kdf: KdfConfig,
) -> Result<Vec<u8>, CoreError> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let aad = associated_data(salt, kdf);

    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| CoreError::Crypto("Failed to encrypt data".into()))?;

    let envelope = VaultEnvelope {
        format: VAULT_FORMAT.to_string(),
        version: VAULT_VERSION,
        kdf: EnvelopeKdf {
            algorithm: KDF_ALGORITHM.to_string(),
            salt: BASE64.encode(salt),
            memory_kib: kdf.memory_kib,
            iterations: kdf.iterations,
            parallelism: kdf.parallelism,
        },
        nonce: BASE64.encode(nonce_bytes),
        ciphertext: BASE64.encode(ciphertext),
    };

    serde_json::to_vec(&envelope)
        .map_err(|_| CoreError::Crypto("Failed to serialize encrypted data".into()))
}

fn decrypt_envelope(data: &[u8], password: &str) -> Result<DecryptedEnvelope, CoreError> {
    let envelope: VaultEnvelope = serde_json::from_slice(data).map_err(|_| {
        CoreError::VaultCorrupt("The vault file is not a valid AltHive vault".into())
    })?;

    if envelope.format != VAULT_FORMAT {
        return Err(CoreError::VaultCorrupt(
            "The vault file uses an unrecognized format".into(),
        ));
    }
    if envelope.version != VAULT_VERSION {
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

    let salt = BASE64
        .decode(&envelope.kdf.salt)
        .map_err(|_| CoreError::VaultCorrupt("The vault salt is damaged".into()))?;
    if salt.len() != SALT_LEN {
        return Err(CoreError::VaultCorrupt("The vault salt is damaged".into()));
    }
    let nonce_bytes = BASE64
        .decode(&envelope.nonce)
        .map_err(|_| CoreError::VaultCorrupt("The vault nonce is damaged".into()))?;
    if nonce_bytes.len() != NONCE_LEN {
        return Err(CoreError::VaultCorrupt("The vault nonce is damaged".into()));
    }
    let ciphertext = BASE64
        .decode(&envelope.ciphertext)
        .map_err(|_| CoreError::VaultCorrupt("The vault data is damaged".into()))?;

    let key = derive_key(password, &salt, kdf)?;
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&key[..]));
    let aad = associated_data(&salt, kdf);
    let plaintext = cipher
        .decrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: &ciphertext,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| {
            CoreError::VaultAuthFailed("Incorrect password or damaged vault data".into())
        })?;

    Ok(DecryptedEnvelope {
        plaintext: Zeroizing::new(plaintext),
        key,
        salt,
        kdf,
    })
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
    encrypt_with_key(&plaintext, &key, &salt, kdf)
}

/// Decrypts an AltHive vault or backup envelope with a password.
pub fn decrypt_accounts_with_password(
    data: &[u8],
    password: &str,
) -> Result<Vec<Account>, CoreError> {
    let opened = decrypt_envelope(data, password)?;
    let data: VaultData = serde_json::from_slice(&opened.plaintext)
        .map_err(|_| CoreError::VaultCorrupt("The backup contents are damaged".into()))?;
    validate_loaded_accounts(data.accounts)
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
}
