mod commands;
mod state;

use state::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let state = AppState::initialize()?;
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::create_vault,
            commands::unlock_vault,
            commands::lock_vault,
            commands::change_vault_passphrase,
            commands::list_accounts,
            commands::add_account,
            commands::update_account,
            commands::update_account_key,
            commands::remove_account,
            commands::validate_accounts,
            commands::import_accounts,
            commands::export_backup,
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
            commands::record_recent,
            commands::record_last_played,
            commands::clear_recent,
            commands::save_place,
            commands::remove_saved_place,
            commands::get_settings,
            commands::update_settings,
            commands::get_capabilities,
            commands::check_for_updates,
            commands::get_diagnostics_text,
            commands::export_diagnostics
        ])
        .run(tauri::generate_context!())
        .expect("error while running AltHive");
}
