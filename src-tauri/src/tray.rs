use crate::proof::proofs_root;
use crate::state::AppState;
use crate::watcher::toggle_main_window;
use std::process::Command;
use std::sync::Arc;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter};

pub fn setup_tray(app: &AppHandle, state: Arc<AppState>) -> tauri::Result<()> {
    let toggle_item = MenuItem::with_id(app, "toggle", "显示 / 隐藏 Clear", true, None::<&str>)?;
    let config_item = MenuItem::with_id(app, "open_config", "打开配置 (config.toml)", true, None::<&str>)?;
    let proofs_item = MenuItem::with_id(app, "open_proofs", "打开证据目录 (proofs)", true, None::<&str>)?;
    let reload_item = MenuItem::with_id(app, "reload_config", "重新加载配置", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出 Clear", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &toggle_item,
            &config_item,
            &proofs_item,
            &reload_item,
            &sep,
            &quit_item,
        ],
    )?;

    let icon = Image::from_bytes(include_bytes!("../icons/32x32.png"))?;

    let state_for_menu = Arc::clone(&state);
    TrayIconBuilder::with_id("clear-tray")
        .icon(icon)
        .tooltip("Clear")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main_window(tray.app_handle());
            }
        })
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "toggle" => toggle_main_window(app),
            "open_config" => {
                if let Ok(cfg) = state_for_menu.config.lock() {
                    let path = cfg.path.clone();
                    let _ = Command::new("notepad.exe").arg(path).spawn();
                }
            }
            "open_proofs" => {
                let dir = proofs_root(&state_for_menu.data_dir);
                let _ = Command::new("explorer.exe").arg(dir).spawn();
            }
            "reload_config" => {
                if let Ok(mut cfg) = state_for_menu.config.lock() {
                    cfg.force_reload();
                }
                let _ = app.emit("state-refresh", ());
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;

    Ok(())
}
