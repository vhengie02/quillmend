mod ai;
mod fix;
mod input;
mod settings;

use settings::Settings;
use std::sync::{atomic::AtomicBool, Mutex};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, State, WindowEvent, Wry,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub struct AppState {
    pub settings: Mutex<Settings>,
    pub busy: AtomicBool,
    enabled_item: Mutex<Option<CheckMenuItem<Wry>>>,
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(app: AppHandle, state: State<AppState>, settings: Settings) -> Result<(), String> {
    let old_hotkey = state.settings.lock().unwrap().hotkey.clone();
    if settings.hotkey != old_hotkey {
        register_hotkey(&app, &settings.hotkey)?;
    }
    settings::save(&app, &settings)?;
    if let Some(item) = state.enabled_item.lock().unwrap().as_ref() {
        let _ = item.set_checked(settings.enabled);
    }
    *state.settings.lock().unwrap() = settings;
    Ok(())
}

#[tauri::command]
fn has_api_key() -> bool {
    settings::api_key().is_some()
}

#[tauri::command]
fn set_api_key(key: String) -> Result<(), String> {
    settings::set_api_key(key.trim())
}

#[tauri::command]
async fn try_fix(state: State<'_, AppState>, text: String) -> Result<String, String> {
    let key = settings::api_key().ok_or("No API key set")?;
    let model = state.settings.lock().unwrap().model.clone();
    ai::correct(&key, &model, &text).await
}

fn register_hotkey(app: &AppHandle, hotkey: &str) -> Result<(), String> {
    let shortcut: Shortcut = hotkey
        .parse()
        .map_err(|e| format!("Invalid hotkey \"{hotkey}\": {e}"))?;
    let gs = app.global_shortcut();
    gs.unregister_all().map_err(|e| e.to_string())?;
    gs.register(shortcut)
        .map_err(|e| format!("Could not register \"{hotkey}\" (in use by another app?): {e}"))
}

fn show_settings(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn set_enabled(app: &AppHandle, enabled: bool) {
    let state = app.state::<AppState>();
    let mut settings = state.settings.lock().unwrap();
    settings.enabled = enabled;
    let _ = settings::save(app, &settings);
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let hotkey = app.state::<AppState>().settings.lock().unwrap().hotkey.clone();
    let enabled = app.state::<AppState>().settings.lock().unwrap().enabled;

    let hint = MenuItem::with_id(app, "hint", format!("Fix selection: {hotkey}"), false, None::<&str>)?;
    let toggle = CheckMenuItem::with_id(app, "enabled", "Enabled", true, enabled, None::<&str>)?;
    let open = MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Quillmend", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&hint, &toggle, &open, &sep, &quit])?;

    *app.state::<AppState>().enabled_item.lock().unwrap() = Some(toggle.clone());

    TrayIconBuilder::with_id("main")
        .icon(app.default_window_icon().unwrap().clone())
        .tooltip("Quillmend")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "enabled" => set_enabled(app, toggle.is_checked().unwrap_or(true)),
            "settings" => show_settings(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_settings(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_settings(app)))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        fix::trigger(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            let handle = app.handle();
            let settings = settings::load(handle);
            let hotkey = settings.hotkey.clone();
            app.manage(AppState {
                settings: Mutex::new(settings),
                busy: AtomicBool::new(false),
                enabled_item: Mutex::new(None),
            });
            build_tray(handle)?;
            if let Err(e) = register_hotkey(handle, &hotkey) {
                eprintln!("{e}");
            }
            // First run: open settings so the user can paste an API key.
            if settings::api_key().is_none() {
                show_settings(handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the settings window hides it; the app lives in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            has_api_key,
            set_api_key,
            try_fix
        ])
        .run(tauri::generate_context!())
        .expect("error while running Quillmend");
}
