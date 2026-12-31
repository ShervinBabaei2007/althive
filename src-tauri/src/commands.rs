use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use althive_core::activity_log::ActivityEntry;
use althive_core::atomic_io;
use althive_core::autoclicker::{AutoClickerStatus, AutoClickerTarget};
use althive_core::avatar_cache::{self, AvatarCache};
use althive_core::backup;
use althive_core::client_settings;
use althive_core::diagnostics::{collect_report, export_report_text, CapabilityReport};
use althive_core::launch::{
    build_app_game_url, build_launch_uri, detect_runner, launch_uri, open_folder, open_url,
    validate_external_url, LaunchTarget, ROBLOX_HOME_URL,
};
use althive_core::library::{GameLibraryData, LibraryGame, SavedPlace};
use althive_core::process::{self, RunningClient};
use althive_core::roblox::{GameSummary, PrivateServerTarget, ServersPage, UserPresence};
use althive_core::security_questions::SecurityAnswer;
use althive_core::settings::{AppSettings, LastPlayedGame};
use althive_core::update;
use althive_core::validation;
use althive_core::vault::{
    self, AccountValidationUpdate, ImportMode, ImportSummary, RecoveryStatus, Vault,
    MAX_VAULT_BYTES,
};
use althive_core::window::{self, ClientWindow};
use althive_core::{Account, AccountPatch, AccountSummary, CoreError};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tauri::State;
use zeroize::Zeroizing;

use crate::state::{AutoBackupStatus, SharedState};

const MAX_IMPORT_BYTES: u64 = MAX_VAULT_BYTES;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapState {
    vault_exists: bool,
    unlocked: bool,
    settings: AppSettings,
    capabilities: CapabilityReport,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationFailure {
    user_id: i64,
    message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationBatchResult {
    accounts: Vec<AccountSummary>,
    failures: Vec<ValidationFailure>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    accounts: Vec<AccountSummary>,
    summary: ImportSummary,
}

/// One row in the import preview; never includes account keys.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreviewAccount {
    user_id: i64,
    username: String,
    display_name: String,
    alias: String,
    group: String,
    /// True when this user ID already exists and would be replaced by a merge.
    exists: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    accounts: Vec<ImportPreviewAccount>,
    skipped: usize,
}

/// Result of a manual backup export; only the one-time recovery code is returned.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportBackupResult {
    recovery_code: String,
}

/// New vault contents plus the one-time offline recovery code.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedVault {
    accounts: Vec<AccountSummary>,
    recovery_code: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pid: u32,
    account: AccountSummary,
    /// Set when Roblox started but low-end graphics flags could not be applied.
    warning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenResult {
    pid: u32,
    url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountInput {
    #[serde(default)]
    security_token: String,
    #[serde(default)]
    alias: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    group: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    fields: std::collections::BTreeMap<String, String>,
}

fn shared_state(state: &State<'_, SharedState>) -> SharedState {
    Arc::clone(state.inner())
}

fn require_unlocked(guard: &Option<Vault>) -> Result<&Vault, CoreError> {
    guard.as_ref().ok_or(CoreError::VaultLocked)
}

/// Runs filesystem, crypto, and process work off the async runtime workers.
async fn run_blocking<T, F>(task: F) -> Result<T, CoreError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, CoreError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|_| CoreError::Storage("A background task did not complete".into()))?
}

/// Writes an automatic backup when enabled; failures go to the activity log only.
fn maybe_auto_backup(shared: &SharedState) {
    match shared.run_auto_backup() {
        Ok(Some(name)) => {
            shared.record_activity("backup", &format!("Saved automatic backup {name}"))
        }
        Err(_) => shared.record_activity("backup", "Automatic backup could not be saved"),
        Ok(None) => {}
    }
}

fn decode_import_bytes(
    data: &[u8],
    password: Option<&str>,
    recovery_code: Option<&str>,
) -> Result<backup::DecodedImport, CoreError> {
    match recovery_code
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(code) => backup::decode_import_with_recovery(data, code),
        None => backup::decode_import(data, password),
    }
}

#[tauri::command(async)]
pub fn bootstrap(state: State<'_, SharedState>) -> Result<BootstrapState, CoreError> {
    let shared = state.inner();
    let settings = shared.settings_snapshot()?;
    let unlocked = shared.lock_vault()?.is_some();
    let capabilities = collect_report(&shared.paths, &settings.launcher_command);
    Ok(BootstrapState {
        vault_exists: shared.paths.vault_path().exists(),
        unlocked,
        settings,
        capabilities,
    })
}

#[tauri::command]
pub async fn create_vault(
    state: State<'_, SharedState>,
    password: String,
) -> Result<CreatedVault, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let password = Zeroizing::new(password);
        let (vault, recovery_code) = Vault::create_with_recovery_code(
            &shared.paths.vault_path(),
            password.as_str(),
            althive_core::vault::KdfConfig::default(),
        )?;
        let accounts = vault.summaries();
        *shared.lock_vault()? = Some(vault);
        shared.record_activity("vault", "Created a new vault");
        Ok(CreatedVault {
            accounts,
            recovery_code,
        })
    })
    .await
}

#[tauri::command]
pub async fn unlock_vault(
    state: State<'_, SharedState>,
    password: String,
) -> Result<Vec<AccountSummary>, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let password = Zeroizing::new(password);
        let vault = Vault::open(&shared.paths.vault_path(), password.as_str())?;
        let summaries = vault.summaries();
        *shared.lock_vault()? = Some(vault);
        Ok(summaries)
    })
    .await
}

/// Restores the `.bak` copy after the user confirms their passphrase; the broken
/// primary file is moved aside and never deleted.
#[tauri::command]
pub async fn recover_vault_from_backup(
    state: State<'_, SharedState>,
    password: String,
) -> Result<Vec<AccountSummary>, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let password = Zeroizing::new(password);
        let vault = Vault::recover_from_backup(&shared.paths.vault_path(), password.as_str())?;
        let summaries = vault.summaries();
        *shared.lock_vault()? = Some(vault);
        shared.record_activity("vault", "Restored the vault from its backup copy");
        Ok(summaries)
    })
    .await
}

/// Opens the AltHive data folder in the system file manager.
#[tauri::command(async)]
pub fn open_data_folder(state: State<'_, SharedState>) -> Result<(), CoreError> {
    open_folder(&state.inner().paths.data_dir)
}

#[tauri::command(async)]
pub fn lock_vault(state: State<'_, SharedState>) -> Result<(), CoreError> {
    let shared = state.inner();
    *shared.lock_vault()? = None;
    Ok(())
}

/// Re-encrypts the vault with a new passphrase; `None` keeps the current one
/// while still rotating the salt and upgrading the KDF settings.
#[tauri::command]
pub async fn change_vault_passphrase(
    state: State<'_, SharedState>,
    current: String,
    new_password: Option<String>,
) -> Result<(), CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let current = Zeroizing::new(current);
        let new_password = new_password.map(Zeroizing::new);
        let replacement = new_password.as_ref().map(|value| value.as_str());
        let mut guard = shared.lock_vault()?;
        guard
            .as_mut()
            .ok_or(CoreError::VaultLocked)?
            .change_passphrase(current.as_str(), replacement)
    })
    .await
}

/// Changes the passphrase once without the old one, while the vault is unlocked
/// and no security questions are set.
#[tauri::command]
pub async fn change_vault_passphrase_once(
    state: State<'_, SharedState>,
    new_password: String,
) -> Result<(), CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let new_password = Zeroizing::new(new_password);
        let mut guard = shared.lock_vault()?;
        guard
            .as_mut()
            .ok_or(CoreError::VaultLocked)?
            .change_passphrase_once(new_password.as_str())?;
        shared.record_activity("vault", "Changed the passphrase once without the old one");
        Ok(())
    })
    .await
}

/// Reports whether the vault has security questions set up; no secrets are returned.
#[tauri::command(async)]
pub fn get_recovery_status(state: State<'_, SharedState>) -> Result<RecoveryStatus, CoreError> {
    vault::recovery_status(&state.inner().paths.vault_path())
}

/// Replaces the offline recovery code; requires the unlocked vault and current passphrase.
#[tauri::command]
pub async fn regenerate_recovery_code(
    state: State<'_, SharedState>,
    current_password: String,
) -> Result<String, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let current_password = Zeroizing::new(current_password);
        let mut guard = shared.lock_vault()?;
        let code = guard
            .as_mut()
            .ok_or(CoreError::VaultLocked)?
            .regenerate_recovery_code(current_password.as_str())?;
        shared.record_activity("vault", "Created a new recovery code");
        Ok(code)
    })
    .await
}

/// Replaces the three security questions; requires the unlocked vault and current passphrase.
#[tauri::command]
pub async fn set_security_questions(
    state: State<'_, SharedState>,
    current_password: String,
    answers: Vec<SecurityAnswer>,
) -> Result<(), CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let current_password = Zeroizing::new(current_password);
        let mut guard = shared.lock_vault()?;
        guard
            .as_mut()
            .ok_or(CoreError::VaultLocked)?
            .set_security_questions(current_password.as_str(), &answers)?;
        shared.record_activity("vault", "Updated security questions");
        Ok(())
    })
    .await
}

/// Resets a forgotten passphrase after the security answers check out, then unlocks.
#[tauri::command]
pub async fn reset_passphrase_with_answers(
    state: State<'_, SharedState>,
    answers: Vec<SecurityAnswer>,
    new_password: String,
) -> Result<Vec<AccountSummary>, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let new_password = Zeroizing::new(new_password);
        let vault = vault::reset_with_security_answers(
            &shared.paths.vault_path(),
            &answers,
            new_password.as_str(),
        )?;
        let summaries = vault.summaries();
        *shared.lock_vault()? = Some(vault);
        shared.record_activity("vault", "Reset the passphrase with security questions");
        Ok(summaries)
    })
    .await
}

/// Resets a forgotten passphrase with the offline recovery code, then unlocks.
#[tauri::command]
pub async fn reset_passphrase_with_recovery_key(
    state: State<'_, SharedState>,
    recovery_code: String,
    new_password: String,
) -> Result<Vec<AccountSummary>, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let new_password = Zeroizing::new(new_password);
        let recovery_code = Zeroizing::new(recovery_code);
        let vault = vault::reset_with_recovery_key(
            &shared.paths.vault_path(),
            recovery_code.as_str(),
            new_password.as_str(),
        )?;
        let summaries = vault.summaries();
        *shared.lock_vault()? = Some(vault);
        shared.record_activity("vault", "Reset the passphrase with a recovery code");
        Ok(summaries)
    })
    .await
}

#[tauri::command(async)]
pub fn list_accounts(state: State<'_, SharedState>) -> Result<Vec<AccountSummary>, CoreError> {
    let shared = state.inner();
    let guard = shared.lock_vault()?;
    Ok(require_unlocked(&guard)?.summaries())
}

#[tauri::command]
pub async fn add_account(
    state: State<'_, SharedState>,
    input: AccountInput,
) -> Result<AccountSummary, CoreError> {
    let shared = shared_state(&state);
    let AccountInput {
        security_token,
        alias,
        description,
        group,
        tags,
        fields,
    } = input;
    let token = Zeroizing::new(security_token);
    let user = shared.client.validate_cookie(token.as_str()).await?;

    let mut account = Account::new(
        user.user_id,
        user.username,
        user.display_name,
        token.as_str().to_string(),
    )?;
    account.alias = alias;
    account.description = description;
    account.group = group;
    account.tags = tags;
    account.fields = fields;
    let account = account.normalize()?;
    let user_id = account.user_id;

    run_blocking(move || {
        let summary = {
            let mut guard = shared.lock_vault()?;
            let vault = guard.as_mut().ok_or(CoreError::VaultLocked)?;
            vault.upsert_validated(account)?;
            vault
                .find(user_id)
                .map(|stored| stored.summary(Utc::now()))
                .ok_or_else(|| CoreError::NotFound("Account not found".into()))?
        };
        maybe_auto_backup(&shared);
        Ok(summary)
    })
    .await
}

#[tauri::command]
pub async fn update_account(
    state: State<'_, SharedState>,
    user_id: i64,
    patch: AccountPatch,
) -> Result<AccountSummary, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let summary = {
            let mut guard = shared.lock_vault()?;
            guard
                .as_mut()
                .ok_or(CoreError::VaultLocked)?
                .update_account(user_id, patch)?
        };
        maybe_auto_backup(&shared);
        Ok(summary)
    })
    .await
}

/// Replaces an account's session key after proving the key belongs to the same account.
#[tauri::command]
pub async fn update_account_key(
    state: State<'_, SharedState>,
    user_id: i64,
    token: String,
) -> Result<AccountSummary, CoreError> {
    let shared = shared_state(&state);
    let user_id = validation::validate_user_id(user_id)?;
    let token = Zeroizing::new(token);
    let user = shared.client.validate_cookie(token.as_str()).await?;
    if user.user_id != user_id {
        return Err(CoreError::InvalidInput(
            "This account key belongs to a different account. Check that you copied the right key."
                .into(),
        ));
    }

    let (alias, description, group) = {
        let guard = shared.lock_vault()?;
        let vault = guard.as_ref().ok_or(CoreError::VaultLocked)?;
        let stored = vault
            .find(user_id)
            .ok_or_else(|| CoreError::NotFound("Account not found".into()))?;
        (
            stored.alias.clone(),
            stored.description.clone(),
            stored.group.clone(),
        )
    };

    let mut account = Account::new(
        user.user_id,
        user.username,
        user.display_name,
        token.as_str().to_string(),
    )?;
    account.alias = alias;
    account.description = description;
    account.group = group;
    let account = account.normalize()?;

    run_blocking(move || {
        let summary = {
            let mut guard = shared.lock_vault()?;
            let vault = guard.as_mut().ok_or(CoreError::VaultLocked)?;
            vault.upsert_validated(account)?;
            vault
                .find(user_id)
                .map(|stored| stored.summary(Utc::now()))
                .ok_or_else(|| CoreError::NotFound("Account not found".into()))?
        };
        maybe_auto_backup(&shared);
        Ok(summary)
    })
    .await
}

#[tauri::command]
pub async fn remove_account(state: State<'_, SharedState>, user_id: i64) -> Result<(), CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let removed = shared
            .lock_vault()?
            .as_mut()
            .ok_or(CoreError::VaultLocked)?
            .remove_account(user_id)?;
        if removed {
            maybe_auto_backup(&shared);
            Ok(())
        } else {
            Err(CoreError::NotFound("Account not found".into()))
        }
    })
    .await
}

/// Removes several accounts in one save after the confirmation step.
#[tauri::command]
pub async fn remove_accounts(
    state: State<'_, SharedState>,
    user_ids: Vec<i64>,
) -> Result<(), CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let removed = shared
            .lock_vault()?
            .as_mut()
            .ok_or(CoreError::VaultLocked)?
            .remove_accounts(&user_ids)?;
        if removed == 0 {
            return Err(CoreError::NotFound("Account not found".into()));
        }
        maybe_auto_backup(&shared);
        shared.record_activity("accounts", &format!("Removed {removed} accounts"));
        Ok(())
    })
    .await
}

/// Moves accounts to a group and adds or removes one tag in one save.
#[tauri::command]
pub async fn bulk_update_accounts(
    state: State<'_, SharedState>,
    user_ids: Vec<i64>,
    group: Option<String>,
    add_tag: Option<String>,
    remove_tag: Option<String>,
) -> Result<Vec<AccountSummary>, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let updated = shared
            .lock_vault()?
            .as_mut()
            .ok_or(CoreError::VaultLocked)?
            .bulk_update_accounts(
                &user_ids,
                group.as_deref(),
                add_tag.as_deref(),
                remove_tag.as_deref(),
            )?;
        maybe_auto_backup(&shared);
        Ok(updated)
    })
    .await
}

#[tauri::command]
pub async fn validate_accounts(
    state: State<'_, SharedState>,
    user_ids: Option<Vec<i64>>,
) -> Result<ValidationBatchResult, CoreError> {
    let shared = shared_state(&state);
    let mut failures = Vec::new();
    let mut targets: Vec<(i64, Zeroizing<String>)> = Vec::new();

    {
        let guard = shared.lock_vault()?;
        let vault = require_unlocked(&guard)?;
        match user_ids {
            Some(ids) => {
                let mut seen = HashSet::new();
                for user_id in ids {
                    if !seen.insert(user_id) {
                        continue;
                    }
                    match vault.find(user_id) {
                        Some(account) => targets.push((user_id, account.token_for_request())),
                        None => failures.push(ValidationFailure {
                            user_id,
                            message: "Account not found".into(),
                        }),
                    }
                }
            }
            None => {
                for account in vault.accounts() {
                    targets.push((account.user_id, account.token_for_request()));
                }
            }
        }
    }

    let mut updates = Vec::new();
    for (user_id, token) in &targets {
        match shared.client.validate_cookie(token.as_str()).await {
            Ok(user) => {
                updates.push((
                    *user_id,
                    AccountValidationUpdate {
                        valid: true,
                        checked_at: Some(Utc::now()),
                        username: Some(user.username),
                        display_name: Some(user.display_name),
                    },
                ));
            }
            Err(error) => {
                // Only an authentication failure proves the cookie is invalid;
                // transport failures leave the stored health state untouched.
                if matches!(error, CoreError::Auth(_)) {
                    updates.push((
                        *user_id,
                        AccountValidationUpdate {
                            valid: false,
                            checked_at: Some(Utc::now()),
                            username: None,
                            display_name: None,
                        },
                    ));
                }
                failures.push(ValidationFailure {
                    user_id: *user_id,
                    message: error.message(),
                });
            }
        }
    }
    drop(targets);

    let changed = !updates.is_empty();
    let write_state = Arc::clone(&shared);
    let accounts = run_blocking(move || -> Result<Vec<AccountSummary>, CoreError> {
        let mut guard = write_state.lock_vault()?;
        let vault = guard.as_mut().ok_or(CoreError::VaultLocked)?;
        if !updates.is_empty() {
            vault.apply_validation_results(&updates)?;
        }
        let now = Utc::now();
        let mut accounts = Vec::with_capacity(updates.len());
        for (user_id, _) in &updates {
            if let Some(account) = vault.find(*user_id) {
                accounts.push(account.summary(now));
            }
        }
        Ok(accounts)
    })
    .await?;
    if changed {
        maybe_auto_backup(&shared);
    }

    shared.record_activity(
        "accounts",
        &format!(
            "Checked account keys: {} updated, {} failed",
            accounts.len(),
            failures.len()
        ),
    );
    Ok(ValidationBatchResult { accounts, failures })
}

#[tauri::command]
pub async fn preview_import(
    state: State<'_, SharedState>,
    path: String,
    password: Option<String>,
    recovery_code: Option<String>,
) -> Result<ImportPreview, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let password = password.map(Zeroizing::new);
        let recovery_code = recovery_code.map(Zeroizing::new);
        let data = atomic_io::read_bounded(Path::new(&path), MAX_IMPORT_BYTES)?;
        let decoded = decode_import_bytes(
            &data,
            password.as_ref().map(|value| value.as_str()),
            recovery_code.as_ref().map(|value| value.as_str()),
        )?;
        let guard = shared.lock_vault()?;
        let vault = require_unlocked(&guard)?;
        let accounts = decoded
            .accounts
            .iter()
            .map(|account| ImportPreviewAccount {
                user_id: account.user_id,
                username: account.username.clone(),
                display_name: account.display_name.clone(),
                alias: account.alias.clone(),
                group: account.group.clone(),
                exists: vault.find(account.user_id).is_some(),
            })
            .collect();
        Ok(ImportPreview {
            accounts,
            skipped: decoded.skipped,
        })
    })
    .await
}

#[tauri::command]
pub async fn import_accounts(
    state: State<'_, SharedState>,
    path: String,
    password: Option<String>,
    recovery_code: Option<String>,
    mode: ImportMode,
    user_ids: Option<Vec<i64>>,
) -> Result<ImportResult, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let password = password.map(Zeroizing::new);
        let recovery_code = recovery_code.map(Zeroizing::new);
        let data = atomic_io::read_bounded(Path::new(&path), MAX_IMPORT_BYTES)?;
        let mut decoded = decode_import_bytes(
            &data,
            password.as_ref().map(|value| value.as_str()),
            recovery_code.as_ref().map(|value| value.as_str()),
        )?;
        if let Some(selected) = user_ids {
            let allowed: HashSet<i64> = selected.into_iter().collect();
            let before = decoded.accounts.len();
            decoded
                .accounts
                .retain(|account| allowed.contains(&account.user_id));
            if decoded.accounts.is_empty() {
                return Err(CoreError::InvalidInput(
                    "Select at least one account to import".into(),
                ));
            }
            decoded.skipped += before - decoded.accounts.len();
        }

        let (accounts, summary) = {
            let mut guard = shared.lock_vault()?;
            let vault = guard.as_mut().ok_or(CoreError::VaultLocked)?;
            let mut summary = vault.import_accounts(decoded.accounts, mode)?;
            summary.skipped += decoded.skipped;
            summary.total += decoded.skipped;
            (vault.summaries(), summary)
        };
        maybe_auto_backup(&shared);
        shared.record_activity(
            "backup",
            &format!(
                "Imported accounts: {} new, {} updated, {} skipped",
                summary.added, summary.replaced, summary.skipped
            ),
        );
        Ok(ImportResult { accounts, summary })
    })
    .await
}

#[tauri::command]
pub async fn export_backup(
    state: State<'_, SharedState>,
    path: String,
    password: String,
) -> Result<ExportBackupResult, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let password = Zeroizing::new(password);
        let accounts = {
            let guard = shared.lock_vault()?;
            require_unlocked(&guard)?.accounts().to_vec()
        };
        let exported = backup::export_backup_with_recovery(&accounts, password.as_str())?;
        atomic_io::write_private_file(Path::new(&path), &exported.bytes)?;
        shared.record_activity("backup", "Exported an encrypted backup");
        Ok(ExportBackupResult {
            recovery_code: exported.recovery_code,
        })
    })
    .await
}

#[tauri::command]
pub async fn search_games(
    state: State<'_, SharedState>,
    query: String,
) -> Result<Vec<GameSummary>, CoreError> {
    let shared = shared_state(&state);
    shared.client.search_games(&query).await
}

#[tauri::command]
pub async fn get_servers(
    state: State<'_, SharedState>,
    place_id: i64,
    cursor: Option<String>,
) -> Result<ServersPage, CoreError> {
    let shared = shared_state(&state);
    let token = {
        let guard = shared.lock_vault()?;
        let vault = require_unlocked(&guard)?;
        vault
            .accounts()
            .iter()
            .find(|account| account.valid)
            .or_else(|| vault.accounts().first())
            .map(|account| account.token_for_request())
    };
    let token_ref = token.as_ref().map(|value| value.as_str());
    match shared
        .client
        .get_servers(place_id, cursor.as_deref(), token_ref)
        .await
    {
        // An expired saved key must not block loading public servers.
        Err(CoreError::Auth(_)) if token_ref.is_some() => {
            shared
                .client
                .get_servers(place_id, cursor.as_deref(), None)
                .await
        }
        other => other,
    }
}

#[tauri::command]
pub async fn resolve_private_link(
    state: State<'_, SharedState>,
    user_id: i64,
    link: String,
) -> Result<PrivateServerTarget, CoreError> {
    let shared = shared_state(&state);
    let token = {
        let guard = shared.lock_vault()?;
        require_unlocked(&guard)?.token_for(user_id)?
    };
    shared
        .client
        .resolve_private_link(token.as_str(), link.as_str())
        .await
}

#[tauri::command]
pub async fn launch_game(
    state: State<'_, SharedState>,
    user_id: i64,
    target: LaunchTarget,
) -> Result<LaunchResult, CoreError> {
    let shared = shared_state(&state);
    let place_id = match &target {
        LaunchTarget::Place { place_id, .. } | LaunchTarget::Private { place_id, .. } => *place_id,
    };
    let settings = shared.settings_snapshot()?;
    if settings.multi_instance {
        let instance_state = Arc::clone(&shared);
        run_blocking(move || instance_state.ensure_multi_instance()).await?;
    }

    let mut warning = None;
    if settings.low_end_mode {
        // Re-applies the flags in case Roblox updated since they were turned on.
        if run_blocking(|| client_settings::set_low_end_mode(true))
            .await
            .is_err()
        {
            warning = Some("low_end_failed".to_string());
        }
    }

    let setup_state = Arc::clone(&shared);
    let (token, tracker) =
        run_blocking(move || -> Result<(Zeroizing<String>, String), CoreError> {
            let mut guard = setup_state.lock_vault()?;
            let vault = guard.as_mut().ok_or(CoreError::VaultLocked)?;
            let token = vault.token_for(user_id)?;
            let tracker = vault.ensure_tracker_for(user_id)?;
            Ok((token, tracker))
        })
        .await?;

    let ticket = match shared
        .client
        .fetch_auth_ticket(token.as_str(), place_id)
        .await
    {
        Ok(ticket) => Zeroizing::new(ticket),
        Err(error) => {
            shared.record_activity("launch", "Launch failed before Roblox started");
            return Err(error);
        }
    };
    let launch_time_ms = Utc::now().timestamp_millis().max(0) as u128;
    let uri = Zeroizing::new(build_launch_uri(
        &target,
        ticket.as_str(),
        &tracker,
        launch_time_ms,
    )?);
    let runner = detect_runner(Some(&settings.launcher_command), None)?;
    let pid = match launch_uri(&runner, uri.as_str()) {
        Ok(pid) => pid,
        Err(error) => {
            shared.record_activity("launch", "Could not start the Roblox launcher");
            return Err(error);
        }
    };

    let now = Utc::now();
    let last_server = match &target {
        LaunchTarget::Place {
            place_id,
            job_id: Some(job_id),
        } if !job_id.trim().is_empty() => Some((
            validation::validate_place_id(*place_id)?,
            validation::normalize_job_id(job_id)?,
        )),
        _ => None,
    };
    let record_state = Arc::clone(&shared);
    let account = run_blocking(move || -> Result<AccountSummary, CoreError> {
        let account = {
            let mut guard = record_state.lock_vault()?;
            guard
                .as_mut()
                .ok_or(CoreError::VaultLocked)?
                .record_launch(user_id, now)?
        };
        if let Some((place_id, job_id)) = last_server {
            let mut library = record_state.lock_library()?;
            let name = library
                .data()
                .favorites
                .iter()
                .chain(library.data().recent.iter())
                .find(|game| game.place_id == place_id)
                .map(|game| game.name.clone())
                .unwrap_or_else(|| format!("Place {place_id}"));
            let _ = library.record_last_server(user_id, place_id, &job_id, &name);
        }
        Ok(account)
    })
    .await?;
    shared.record_activity("launch", "Launched Roblox for a saved account");
    Ok(LaunchResult {
        pid,
        account,
        warning,
    })
}

/// Opens a game in the installed Roblox app without any AltHive account.
///
/// Uses the documented `roblox://placeId=` deep link through the detected
/// system runner; `None` opens the Roblox web home instead. No vault access
/// is required, so this works while locked.
#[tauri::command]
pub async fn open_in_roblox(
    state: State<'_, SharedState>,
    place_id: Option<i64>,
) -> Result<OpenResult, CoreError> {
    let shared = shared_state(&state);
    let url = match place_id {
        Some(id) => build_app_game_url(id)?,
        None => ROBLOX_HOME_URL.to_string(),
    };
    let settings = shared.settings_snapshot()?;
    let runner = detect_runner(Some(&settings.launcher_command), None)?;
    let pid = open_url(&runner, &url)?;

    // Onboarding: remember that the no-login path has been used once.
    let mark_state = Arc::clone(&shared);
    run_blocking(move || {
        let mut store = mark_state.lock_settings()?;
        let mut next = store.get().clone();
        if !next.no_login_played {
            next.no_login_played = true;
            store.update(next)?;
        }
        Ok(())
    })
    .await?;

    Ok(OpenResult { pid, url })
}

/// Opens an external https link (for example a release download page).
#[tauri::command]
pub async fn open_external_link(
    state: State<'_, SharedState>,
    url: String,
) -> Result<u32, CoreError> {
    let shared = shared_state(&state);
    validate_external_url(&url)?;
    let settings = shared.settings_snapshot()?;
    let runner = detect_runner(Some(&settings.launcher_command), None)?;
    open_url(&runner, &url)
}

#[tauri::command]
pub async fn scan_clients() -> Result<Vec<RunningClient>, CoreError> {
    run_blocking(|| Ok(process::scan_clients())).await
}

#[tauri::command]
pub async fn list_windows() -> Result<Vec<ClientWindow>, CoreError> {
    run_blocking(window::list_windows).await
}

#[tauri::command]
pub async fn focus_window(window_id: String) -> Result<(), CoreError> {
    run_blocking(move || window::focus_window(&window_id)).await
}

#[tauri::command(async)]
pub fn get_library(state: State<'_, SharedState>) -> Result<GameLibraryData, CoreError> {
    let shared = state.inner();
    Ok(shared.lock_library()?.data().clone())
}

#[tauri::command]
pub async fn toggle_favorite(
    state: State<'_, SharedState>,
    game: LibraryGame,
) -> Result<bool, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let game = LibraryGame::new(game.universe_id, game.place_id, &game.name)?;
        shared.lock_library()?.toggle_favorite(game)
    })
    .await
}

/// Pins or unpins a public server; only place ID, job ID, and label are stored.
#[tauri::command]
pub async fn toggle_favorite_server(
    state: State<'_, SharedState>,
    place_id: i64,
    job_id: String,
    name: String,
) -> Result<GameLibraryData, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let mut library = shared.lock_library()?;
        library.toggle_favorite_server(place_id, &job_id, &name)?;
        Ok(library.data().clone())
    })
    .await
}

#[tauri::command]
pub async fn record_recent(
    state: State<'_, SharedState>,
    game: LibraryGame,
) -> Result<(), CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let game = LibraryGame::new(game.universe_id, game.place_id, &game.name)?;
        shared.lock_library()?.record_recent(game)
    })
    .await
}

#[tauri::command]
pub async fn clear_recent(state: State<'_, SharedState>) -> Result<(), CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || shared.lock_library()?.clear_recent()).await
}

#[tauri::command]
pub async fn save_place(
    state: State<'_, SharedState>,
    place_id: i64,
) -> Result<GameLibraryData, CoreError> {
    let shared = shared_state(&state);
    let place_id = validation::validate_place_id(place_id)?;
    // Metadata enrichment is best effort; the place ID is always saved.
    let place = match shared.client.resolve_place(place_id).await {
        Ok(details) => SavedPlace::new(details.place_id, &details.name, details.icon)?,
        Err(_) => SavedPlace::new(place_id, &format!("Place {place_id}"), None)?,
    };
    run_blocking(move || {
        let mut library = shared.lock_library()?;
        library.save_place(place)?;
        Ok(library.data().clone())
    })
    .await
}

#[tauri::command]
pub async fn remove_saved_place(
    state: State<'_, SharedState>,
    place_id: i64,
) -> Result<GameLibraryData, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let mut library = shared.lock_library()?;
        library.remove_saved_place(place_id)?;
        Ok(library.data().clone())
    })
    .await
}

#[tauri::command(async)]
pub fn get_settings(state: State<'_, SharedState>) -> Result<AppSettings, CoreError> {
    state.inner().settings_snapshot()
}

#[tauri::command]
pub async fn update_settings(
    app: tauri::AppHandle,
    state: State<'_, SharedState>,
    settings: AppSettings,
) -> Result<AppSettings, CoreError> {
    let shared = shared_state(&state);
    let updated = run_blocking(move || shared.save_settings(settings)).await?;
    crate::tray::sync(&app, updated.tray_enabled);
    Ok(updated)
}

#[tauri::command(async)]
pub fn get_capabilities(state: State<'_, SharedState>) -> Result<CapabilityReport, CoreError> {
    let shared = state.inner();
    let settings = shared.settings_snapshot()?;
    Ok(collect_report(&shared.paths, &settings.launcher_command))
}

#[tauri::command(async)]
pub fn get_diagnostics_text(state: State<'_, SharedState>) -> Result<String, CoreError> {
    let shared = state.inner();
    let settings = shared.settings_snapshot()?;
    let report = collect_report(&shared.paths, &settings.launcher_command);
    export_report_text(&report)
}

#[tauri::command]
pub async fn export_diagnostics(
    state: State<'_, SharedState>,
    path: String,
) -> Result<(), CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let settings = shared.settings_snapshot()?;
        let report = collect_report(&shared.paths, &settings.launcher_command);
        let text = export_report_text(&report)?;
        atomic_io::write_private_file(Path::new(&path), text.as_bytes())
    })
    .await
}

/// Asks GitHub for the newest published release. Explicit and local; the
/// frontend decides when to call this and how to present the result.
#[tauri::command]
pub async fn check_for_updates() -> Result<update::UpdateCheck, CoreError> {
    update::check_for_updates().await
}

/// Returns the bundled `CHANGELOG.md` so the update history works offline.
#[tauri::command(async)]
pub fn get_changelog() -> Result<String, CoreError> {
    Ok(update::CHANGELOG.to_string())
}

/// Records the game and account of the most recent launch for "Play again".
#[tauri::command]
pub async fn record_last_played(
    state: State<'_, SharedState>,
    user_id: i64,
    game: Option<LibraryGame>,
) -> Result<(), CoreError> {
    let shared = shared_state(&state);
    let user_id = validation::validate_user_id(user_id)?;
    let last = match game {
        Some(game) => {
            let game = LibraryGame::new(game.universe_id, game.place_id, &game.name)?;
            Some(LastPlayedGame::new(
                game.universe_id,
                game.place_id,
                &game.name,
                user_id,
            )?)
        }
        None => None,
    };
    run_blocking(move || {
        let mut store = shared.lock_settings()?;
        let mut next = store.get().clone();
        next.last_played_game = last;
        store.update(next)?;
        Ok(())
    })
    .await
}

#[tauri::command(async)]
pub fn get_activity_log(state: State<'_, SharedState>) -> Result<Vec<ActivityEntry>, CoreError> {
    let shared = state.inner();
    let log = shared
        .activity_log
        .lock()
        .map_err(|_| CoreError::Storage("The activity log is temporarily unavailable".into()))?;
    Ok(log.entries())
}

#[tauri::command]
pub async fn clear_activity_log(state: State<'_, SharedState>) -> Result<(), CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        shared
            .activity_log
            .lock()
            .map_err(|_| CoreError::Storage("The activity log is temporarily unavailable".into()))?
            .clear()
    })
    .await
}

#[tauri::command(async)]
pub fn get_autoclicker_status(
    state: State<'_, SharedState>,
) -> Result<AutoClickerStatus, CoreError> {
    Ok(state.inner().autoclicker.status())
}

/// Fetches Roblox presence for account IDs using a stored session, because Roblox now requires sign-in for this call.
#[tauri::command]
pub async fn get_presence(
    state: State<'_, SharedState>,
    user_ids: Vec<i64>,
) -> Result<Vec<UserPresence>, CoreError> {
    let shared = shared_state(&state);
    let mut seen = HashSet::new();
    let ids: Vec<i64> = user_ids.into_iter().filter(|id| seen.insert(*id)).collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let tokens: Vec<Zeroizing<String>> = {
        let guard = shared.lock_vault()?;
        let vault = require_unlocked(&guard)?;
        // Prefer keys that last worked so expired keys do not use up the retries.
        let mut ordered: Vec<&Account> = vault.accounts().iter().collect();
        ordered.sort_by_key(|account| !account.valid);
        ordered
            .iter()
            .take(3)
            .map(|account| account.token_for_request())
            .collect()
    };
    let mut auth_error = None;
    for token in &tokens {
        match shared.client.get_presence(&ids, Some(token.as_str())).await {
            Ok(presence) => return Ok(presence),
            Err(CoreError::Auth(message)) => auth_error = Some(CoreError::Auth(message)),
            Err(other) => return Err(other),
        }
    }
    Err(auth_error
        .unwrap_or_else(|| CoreError::Auth("Add an account session to check online status".into())))
}

#[tauri::command]
pub async fn set_autoclicker(
    state: State<'_, SharedState>,
    enabled: bool,
    interval_ms: Option<u32>,
    target: Option<AutoClickerTarget>,
    point_x: Option<u32>,
    point_y: Option<u32>,
    duration_seconds: Option<u32>,
) -> Result<AutoClickerStatus, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let clicker = &shared.autoclicker;
        let settings = shared.settings_snapshot()?;
        let interval = interval_ms.unwrap_or(settings.autoclicker_interval_ms);
        let target = target.unwrap_or(settings.autoclicker_target);
        let point_x = point_x.unwrap_or(settings.autoclicker_point_x);
        let point_y = point_y.unwrap_or(settings.autoclicker_point_y);
        let duration = duration_seconds.unwrap_or(settings.autoclicker_duration_seconds);
        clicker.configure(interval, target, point_x, point_y, duration)?;
        let status = clicker.set_running(enabled)?;
        shared.record_activity(
            "autoclicker",
            if status.running {
                "Auto clicker turned on"
            } else {
                "Auto clicker turned off"
            },
        );
        Ok(status)
    })
    .await
}

/// Returns cached avatar data URLs and fetches missing public headshots.
#[tauri::command]
pub async fn get_avatar_thumbnails(
    state: State<'_, SharedState>,
    user_ids: Vec<i64>,
) -> Result<HashMap<i64, String>, CoreError> {
    let shared = shared_state(&state);
    let mut seen = HashSet::new();
    let ids: Vec<i64> = user_ids
        .into_iter()
        .filter(|id| *id > 0 && seen.insert(*id))
        .take(400)
        .collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let cache = AvatarCache::new(avatar_cache::cache_dir(&shared.paths.cache_dir));
    let mut result = cache.cached(&ids);
    let missing: Vec<i64> = ids
        .iter()
        .copied()
        .filter(|id| !result.contains_key(id))
        .collect();
    if !missing.is_empty() {
        if let Ok(fetched) = cache.load(&shared.client, &missing).await {
            result.extend(fetched);
        }
    }
    Ok(result)
}

/// Returns cached game icons and fetches missing public icons for the given games.
#[tauri::command]
pub async fn get_game_icons(
    state: State<'_, SharedState>,
    universe_ids: Vec<i64>,
) -> Result<HashMap<i64, String>, CoreError> {
    let shared = shared_state(&state);
    let mut seen = HashSet::new();
    let ids: Vec<i64> = universe_ids
        .into_iter()
        .filter(|id| *id > 0 && seen.insert(*id))
        .take(400)
        .collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let cache = AvatarCache::new(avatar_cache::cache_dir(&shared.paths.cache_dir));
    let mut result = cache.cached_game_icons(&ids);
    let missing: Vec<i64> = ids
        .iter()
        .copied()
        .filter(|id| !result.contains_key(id))
        .collect();
    if !missing.is_empty() {
        if let Ok(fetched) = cache.load_game_icons(&shared.client, &missing).await {
            result.extend(fetched);
        }
    }
    Ok(result)
}

/// Clears every cached avatar image.
#[tauri::command]
pub async fn clear_avatar_cache(state: State<'_, SharedState>) -> Result<(), CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || AvatarCache::new(avatar_cache::cache_dir(&shared.paths.cache_dir)).clear())
        .await
}

#[tauri::command(async)]
pub fn get_auto_backup_status(
    state: State<'_, SharedState>,
) -> Result<AutoBackupStatus, CoreError> {
    state.inner().auto_backup_status()
}

/// Writes a backup to the configured folder right now.
#[tauri::command]
pub async fn run_auto_backup_now(
    state: State<'_, SharedState>,
) -> Result<AutoBackupStatus, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let file = shared.backup_now()?;
        shared.record_activity("backup", &format!("Saved a backup {file}"));
        shared.auto_backup_status()
    })
    .await
}
