use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::SharedState;

const TRAY_ID: &str = "main";

/// Creates or removes the optional tray icon to match the saved setting.
/// Returns true when the tray icon exists after the call.
pub fn sync(app: &AppHandle, enabled: bool) -> bool {
    let exists = app.tray_by_id(TRAY_ID).is_some();
    if enabled {
        if !exists && build(app).is_err() {
            return false;
        }
        true
    } else {
        if exists {
            let _ = app.remove_tray_by_id(TRAY_ID);
        }
        false
    }
}

fn build(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open AltHive", true, None::<&str>)?;
    let lock = MenuItem::with_id(app, "lock", "Lock vault now", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit AltHive", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &lock, &quit])?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("AltHive")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main(app),
            "lock" => {
                lock_vault(app);
                show_main(app);
            }
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn lock_vault(app: &AppHandle) {
    if let Some(state) = app.try_state::<SharedState>() {
        if let Ok(mut guard) = state.lock_vault() {
            *guard = None;
        }
    }
    let _ = app.emit("vault-locked", ());
}
