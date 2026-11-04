//! Hotkey flow: copy the selection, correct it with the AI, paste it back.

use crate::{ai, input, settings, AppState};
use std::{
    sync::atomic::Ordering,
    thread::sleep,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;

const SENTINEL: &str = "\u{200B}quillmend-empty\u{200B}";

pub fn trigger(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !state.settings.lock().unwrap().enabled {
        return;
    }
    // Ignore repeat presses while a fix is in flight.
    if state.busy.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        set_status(&app, "Fixing…");
        let status = match fix_selection(&app) {
            Ok(msg) => msg.to_string(),
            Err(e) => format!("Error: {e}"),
        };
        set_status(&app, &status);
        app.state::<AppState>().busy.store(false, Ordering::SeqCst);
    });
}

fn fix_selection(app: &AppHandle) -> Result<&'static str, String> {
    let api_key = settings::api_key().ok_or("No API key set. Open Quillmend settings.")?;
    let model = app.state::<AppState>().settings.lock().unwrap().model.clone();

    input::wait_for_modifiers_released(Duration::from_millis(1500));

    let clipboard = app.clipboard();
    let saved = clipboard.read_text().ok();
    let restore = || {
        if let Some(text) = &saved {
            let _ = clipboard.write_text(text.clone());
        }
    };

    // Nothing selected: fall back to the text before the caret on this line.
    let mut auto_selected = false;
    let original = match copy_selection(app)? {
        Some(text) => text,
        None => {
            input::select_to_line_start();
            auto_selected = true;
            match copy_selection(app)? {
                Some(text) => text,
                None => {
                    restore();
                    return Ok("Nothing to fix");
                }
            }
        }
    };

    let fixed = match tauri::async_runtime::block_on(ai::correct(&api_key, &model, &original)) {
        Ok(fixed) => fixed,
        Err(e) => {
            if auto_selected {
                input::collapse_selection_right();
            }
            restore();
            return Err(e);
        }
    };

    if fixed == original || !ai::is_plausible_fix(&original, &fixed) {
        if auto_selected {
            input::collapse_selection_right();
        }
        restore();
        return Ok(if fixed == original { "Already correct" } else { "Skipped: change too large" });
    }

    clipboard.write_text(fixed).map_err(|e| e.to_string())?;
    input::paste();
    // Give the target app time to read the clipboard before we restore it.
    sleep(Duration::from_millis(250));
    restore();
    Ok("Fixed")
}

/// Sends Ctrl+C and waits for the clipboard to change.
/// Returns `None` when nothing was selected.
fn copy_selection(app: &AppHandle) -> Result<Option<String>, String> {
    let clipboard = app.clipboard();
    clipboard.write_text(SENTINEL).map_err(|e| e.to_string())?;
    input::copy();

    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(400) {
        sleep(Duration::from_millis(20));
        if let Ok(text) = clipboard.read_text() {
            if text != SENTINEL {
                return Ok((!text.trim().is_empty()).then_some(text));
            }
        }
    }
    Ok(None)
}

fn set_status(app: &AppHandle, status: &str) {
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_tooltip(Some(format!("Quillmend — {status}")));
    }
    let _ = app.emit("status", status);
}
