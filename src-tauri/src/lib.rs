mod commands;
mod state;
mod tray;

use state::{AppState, SharedState};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let state = AppState::initialize()?;
            let settings = state.settings_snapshot()?;
            let tray_enabled = settings.tray_enabled;
            let start_minimized = settings.start_minimized;
            app.manage(state);
            if tray_enabled {
                let tray_ready = tray::sync(app.handle(), true);
                // Never hide the window when the tray icon could not be created.
                if start_minimized && tray_ready {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.hide();
                    }
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let keep_in_tray = window
                    .app_handle()
                    .try_state::<SharedState>()
                    .and_then(|state| state.settings_snapshot().ok())
                    .map(|settings| settings.tray_enabled)
                    .unwrap_or(false);
                if keep_in_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::create_vault,
            commands::unlock_vault,
            commands::recover_vault_from_backup,
            commands::open_data_folder,
            commands::lock_vault,
            commands::change_vault_passphrase,
            commands::change_vault_passphrase_once,
            commands::get_recovery_status,
            commands::regenerate_recovery_code,
            commands::set_security_questions,
            commands::reset_passphrase_with_answers,
            commands::reset_passphrase_with_recovery_key,
            commands::list_accounts,
            commands::add_account,
            commands::update_account,
            commands::update_account_key,
            commands::remove_account,
            commands::remove_accounts,
            commands::bulk_update_accounts,
            commands::validate_accounts,
            commands::preview_import,
            commands::import_accounts,
            commands::export_backup,
            commands::get_auto_backup_status,
            commands::run_auto_backup_now,
            commands::get_avatar_thumbnails,
            commands::get_game_icons,
            commands::clear_avatar_cache,
            commands::search_games,
            commands::get_servers,
            commands::resolve_private_link,
            commands::launch_game,
            commands::open_in_roblox,
            commands::open_external_link,
            commands::scan_clients,
            commands::list_windows,
            commands::focus_window,
            commands::get_library,
            commands::toggle_favorite,
            commands::toggle_favorite_server,
            commands::record_recent,
            commands::record_last_played,
            commands::clear_recent,
            commands::save_place,
            commands::remove_saved_place,
            commands::get_settings,
            commands::update_settings,
            commands::get_capabilities,
            commands::check_for_updates,
            commands::get_changelog,
            commands::get_diagnostics_text,
            commands::export_diagnostics,
            commands::get_activity_log,
            commands::clear_activity_log,
            commands::get_autoclicker_status,
            commands::set_autoclicker,
            commands::get_presence
        ])
        .run(tauri::generate_context!())
        .expect("error while running AltHive");
}
