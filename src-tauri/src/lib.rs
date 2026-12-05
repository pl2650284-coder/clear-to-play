mod commands;
mod config;
mod db;
mod policy;
mod proof;
mod state;
mod tray;
mod watcher;

use state::AppState;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{Emitter, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use watcher::{show_and_focus_window, spawn_process_watcher, toggle_main_window};

pub fn run() {
    let app_state = Arc::new(AppState::init().expect("Clear 初始化失败"));
    let state_for_setup = Arc::clone(&app_state);
    let state_for_events = Arc::clone(&app_state);

    let start_hidden = std::env::args().any(|a| a == "--silent" || a == "--background");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if args.iter().any(|a| a == "--hide") {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            } else if args.iter().any(|a| a == "--show") {
                let keep_on_top = app
                    .try_state::<Arc<AppState>>()
                    .and_then(|s| s.config.lock().ok().map(|c| c.config.general.always_on_top))
                    .unwrap_or(false);
                show_and_focus_window(app, keep_on_top, true);
                let _ = app.emit("window-activated", ());
            } else {
                // Default & `--toggle` behavior for AutoHotkey rapid toggling
                toggle_main_window(app);
            }
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        toggle_main_window(app);
                    }
                })
                .build(),
        )
        .manage(app_state)
        .setup(move |app| {
            let handle = app.handle().clone();

            tray::setup_tray(&handle, Arc::clone(&state_for_setup))?;

            // Optional built-in global shortcut (disabled by default when hotkey == "" for AHK users)
            let (configured_hotkey, always_on_top, auto_start) = state_for_setup
                .config
                .lock()
                .map(|c| {
                    (
                        c.config.general.hotkey.trim().to_string(),
                        c.config.general.always_on_top,
                        c.config.general.auto_start,
                    )
                })
                .unwrap_or_default();
            sync_windows_autostart(auto_start);
            if !configured_hotkey.is_empty() {
                let _ = app.global_shortcut().register(configured_hotkey.as_str());
            }

            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_always_on_top(always_on_top);
                if start_hidden {
                    let _ = win.hide();
                } else {
                    let _ = win.unminimize();
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }

            spawn_process_watcher(handle, Arc::clone(&state_for_setup));

            Ok(())
        })
        .on_window_event(move |window, event| {
            if window.label() != "main" {
                return;
            }
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = window.hide();
                }
                WindowEvent::Focused(false) => {
                    let hide_on_blur = state_for_events
                        .config
                        .lock()
                        .map(|c| c.config.general.hide_on_blur)
                        .unwrap_or(false);
                    let busy = state_for_events.busy_overlay.load(Ordering::SeqCst);
                    if hide_on_blur && !busy {
                        let _ = window.hide();
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::create_task,
            commands::update_task,
            commands::delete_task,
            commands::complete_task,
            commands::skip_task,
            commands::emergency_void_task,
            commands::set_busy_overlay,
            commands::hide_window,
            commands::minimize_window,
            commands::update_preferences,
            commands::trigger_screen_snip,
        ])
        .run(tauri::generate_context!())
        .expect("运行 Clear 失败");
}

#[cfg(windows)]
fn sync_windows_autostart(enabled: bool) {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE_NAME: &str = "Clear";

    // Never register debug dev binaries into Windows startup
    if cfg!(debug_assertions) {
        return;
    }

    if enabled {
        if let Ok(exe) = std::env::current_exe() {
            let cmd = format!("\"{}\" --silent", exe.to_string_lossy());
            let _ = Command::new("reg.exe")
                .args(["add", RUN_KEY, "/v", VALUE_NAME, "/t", "REG_SZ", "/d", &cmd, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
    } else {
        let _ = Command::new("reg.exe")
            .args(["delete", RUN_KEY, "/v", VALUE_NAME, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
}

#[cfg(not(windows))]
fn sync_windows_autostart(_enabled: bool) {}
