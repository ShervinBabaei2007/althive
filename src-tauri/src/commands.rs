use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use althive_core::atomic_io;
use althive_core::backup;
use althive_core::client_settings;
use althive_core::diagnostics::{collect_report, export_report_text, CapabilityReport};
use althive_core::launch::{
    build_app_game_url, build_launch_uri, detect_runner, launch_uri, open_url,
    validate_external_url, LaunchTarget, ROBLOX_HOME_URL,
};
use althive_core::library::{GameLibraryData, LibraryGame, SavedPlace};
use althive_core::process::{self, RunningClient};
use althive_core::roblox::{GameSummary, PrivateServerTarget, ServersPage};
use althive_core::settings::{AppSettings, LastPlayedGame};
use althive_core::update;
use althive_core::validation;
use althive_core::vault::{
    AccountValidationUpdate, ImportMode, ImportSummary, Vault, MAX_VAULT_BYTES,
};
use althive_core::window::{self, ClientWindow};
use althive_core::{Account, AccountPatch, AccountSummary, CoreError};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tauri::State;
use zeroize::Zeroizing;

use crate::state::SharedState;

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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pid: u32,
    account: AccountSummary,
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
) -> Result<Vec<AccountSummary>, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let password = Zeroizing::new(password);
        let vault = Vault::create(&shared.paths.vault_path(), password.as_str())?;
        let summaries = vault.summaries();
        *shared.lock_vault()? = Some(vault);
        Ok(summaries)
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
        let (mut vault, recovered) =
            Vault::open_with_recovery(&shared.paths.vault_path(), password.as_str())?;
        if recovered {
            // Repairs the primary file while preserving the known-good backup.
            vault.save()?;
        }
        let summaries = vault.summaries();
        *shared.lock_vault()? = Some(vault);
        Ok(summaries)
    })
    .await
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
    let account = account.normalize()?;
    let user_id = account.user_id;

    run_blocking(move || {
        let mut guard = shared.lock_vault()?;
        let vault = guard.as_mut().ok_or(CoreError::VaultLocked)?;
        vault.upsert_validated(account)?;
        vault
            .find(user_id)
            .map(|stored| stored.summary(Utc::now()))
            .ok_or_else(|| CoreError::NotFound("Account not found".into()))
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
        let mut guard = shared.lock_vault()?;
        guard
            .as_mut()
            .ok_or(CoreError::VaultLocked)?
            .update_account(user_id, patch)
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
        let mut guard = shared.lock_vault()?;
        let vault = guard.as_mut().ok_or(CoreError::VaultLocked)?;
        vault.upsert_validated(account)?;
        vault
            .find(user_id)
            .map(|stored| stored.summary(Utc::now()))
            .ok_or_else(|| CoreError::NotFound("Account not found".into()))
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
            Ok(())
        } else {
            Err(CoreError::NotFound("Account not found".into()))
        }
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

    Ok(ValidationBatchResult { accounts, failures })
}

#[tauri::command]
pub async fn import_accounts(
    state: State<'_, SharedState>,
    path: String,
    password: Option<String>,
    mode: ImportMode,
) -> Result<ImportResult, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let password = password.map(Zeroizing::new);
        let data = atomic_io::read_bounded(Path::new(&path), MAX_IMPORT_BYTES)?;
        let decoded = backup::decode_import(&data, password.as_ref().map(|value| value.as_str()))?;

        let mut guard = shared.lock_vault()?;
        let vault = guard.as_mut().ok_or(CoreError::VaultLocked)?;
        let mut summary = vault.import_accounts(decoded.accounts, mode)?;
        summary.skipped += decoded.skipped;
        summary.total += decoded.skipped;
        Ok(ImportResult {
            accounts: vault.summaries(),
            summary,
        })
    })
    .await
}

#[tauri::command]
pub async fn export_backup(
    state: State<'_, SharedState>,
    path: String,
    password: String,
) -> Result<(), CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let password = Zeroizing::new(password);
        let accounts = {
            let guard = shared.lock_vault()?;
            require_unlocked(&guard)?.accounts().to_vec()
        };
        let bytes = backup::export_backup(&accounts, password.as_str())?;
        atomic_io::write_private_file(Path::new(&path), &bytes)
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
        require_unlocked(&guard)?
            .accounts()
            .first()
            .map(|account| account.token_for_request())
    };
    let token_ref = token.as_ref().map(|value| value.as_str());
    shared
        .client
        .get_servers(place_id, cursor.as_deref(), token_ref)
        .await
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

    if settings.low_end_mode {
        // Re-applies the flags in case Roblox updated since they were turned on.
        let _ = run_blocking(|| client_settings::set_low_end_mode(true)).await;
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

    let ticket = Zeroizing::new(
        shared
            .client
            .fetch_auth_ticket(token.as_str(), place_id)
            .await?,
    );
    let launch_time_ms = Utc::now().timestamp_millis().max(0) as u128;
    let uri = Zeroizing::new(build_launch_uri(
        &target,
        ticket.as_str(),
        &tracker,
        launch_time_ms,
    )?);
    let runner = detect_runner(Some(&settings.launcher_command), None)?;
    let pid = launch_uri(&runner, uri.as_str())?;

    let now = Utc::now();
    let record_state = Arc::clone(&shared);
    let account = run_blocking(move || -> Result<AccountSummary, CoreError> {
        let mut guard = record_state.lock_vault()?;
        guard
            .as_mut()
            .ok_or(CoreError::VaultLocked)?
            .record_launch(user_id, now)
    })
    .await?;
    Ok(LaunchResult { pid, account })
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
    state: State<'_, SharedState>,
    settings: AppSettings,
) -> Result<AppSettings, CoreError> {
    let shared = shared_state(&state);
    run_blocking(move || shared.save_settings(settings)).await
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
