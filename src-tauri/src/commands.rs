use crate::policy::{self, AppSnapshot};
use crate::proof::capture_region_via_snipping_tool;
use crate::state::AppState;
use crate::watcher::show_and_focus_window;
use chrono::Utc;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

#[tauri::command]
pub fn get_snapshot(state: State<'_, Arc<AppState>>) -> Result<AppSnapshot, String> {
    let now = Utc::now().timestamp();
    let cfg = {
        let mut mgr = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
        mgr.reload_if_changed();
        mgr.config.clone()
    };
    let db = state.db.lock().map_err(|_| "数据库锁异常".to_string())?;
    policy::build_snapshot(&db, &cfg, now)
}

#[tauri::command]
pub fn create_task(
    state: State<'_, Arc<AppState>>,
    title: String,
    priority: String,
    weight: i64,
    effective_at: Option<i64>,
) -> Result<AppSnapshot, String> {
    let now = Utc::now().timestamp();
    let cfg = {
        let mut mgr = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
        mgr.reload_if_changed();
        mgr.config.clone()
    };
    let db = state.db.lock().map_err(|_| "数据库锁异常".to_string())?;
    policy::create_task(&db, &cfg, &title, &priority, weight, effective_at, now)?;
    policy::build_snapshot(&db, &cfg, now)
}

#[tauri::command]
pub fn update_task(
    state: State<'_, Arc<AppState>>,
    id: i64,
    title: String,
    priority: String,
    weight: i64,
) -> Result<AppSnapshot, String> {
    let now = Utc::now().timestamp();
    let cfg = {
        let mgr = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
        mgr.config.clone()
    };
    let db = state.db.lock().map_err(|_| "数据库锁异常".to_string())?;
    policy::update_task(&db, id, &title, &priority, weight, now)?;
    policy::build_snapshot(&db, &cfg, now)
}

#[tauri::command]
pub fn delete_task(state: State<'_, Arc<AppState>>, id: i64) -> Result<AppSnapshot, String> {
    let now = Utc::now().timestamp();
    let cfg = {
        let mgr = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
        mgr.config.clone()
    };
    let db = state.db.lock().map_err(|_| "数据库锁异常".to_string())?;
    policy::delete_task(&db, id, now)?;
    policy::build_snapshot(&db, &cfg, now)
}

#[tauri::command]
pub fn complete_task(
    state: State<'_, Arc<AppState>>,
    id: i64,
    text_note: Option<String>,
    image_base64: Option<String>,
) -> Result<AppSnapshot, String> {
    let now = Utc::now().timestamp();
    let cfg = {
        let mgr = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
        mgr.config.clone()
    };
    let mut db = state.db.lock().map_err(|_| "数据库锁异常".to_string())?;
    policy::complete_task(&mut db, &cfg, &state.data_dir, id, text_note, image_base64, now)?;
    policy::build_snapshot(&db, &cfg, now)
}

#[tauri::command]
pub fn skip_task(state: State<'_, Arc<AppState>>, id: i64) -> Result<AppSnapshot, String> {
    let now = Utc::now().timestamp();
    let cfg = {
        let mgr = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
        mgr.config.clone()
    };
    let mut db = state.db.lock().map_err(|_| "数据库锁异常".to_string())?;
    policy::skip_task(&mut db, &cfg, id, now)?;
    policy::build_snapshot(&db, &cfg, now)
}

#[tauri::command]
pub fn emergency_void_task(
    state: State<'_, Arc<AppState>>,
    id: i64,
    reason: String,
) -> Result<AppSnapshot, String> {
    let now = Utc::now().timestamp();
    let cfg = {
        let mgr = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
        mgr.config.clone()
    };
    let db = state.db.lock().map_err(|_| "数据库锁异常".to_string())?;
    policy::emergency_void_task(&db, id, &reason, now)?;
    policy::build_snapshot(&db, &cfg, now)
}

#[tauri::command]
pub fn set_busy_overlay(state: State<'_, Arc<AppState>>, busy: bool) {
    state.busy_overlay.store(busy, Ordering::SeqCst);
}

#[tauri::command]
pub fn hide_window(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}

#[tauri::command]
pub fn minimize_window(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.minimize();
    }
}

#[tauri::command]
pub fn update_preferences(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    theme: Option<String>,
    always_on_top: Option<bool>,
) -> Result<AppSnapshot, String> {
    let now = Utc::now().timestamp();
    let cfg = {
        let mut mgr = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
        if let Some(t) = theme {
            if t == "light" || t == "dark" {
                mgr.config.general.theme = t;
            }
        }
        if let Some(pin) = always_on_top {
            mgr.config.general.always_on_top = pin;
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_always_on_top(pin);
            }
        }
        mgr.save()?;
        mgr.config.clone()
    };
    let db = state.db.lock().map_err(|_| "数据库锁异常".to_string())?;
    policy::build_snapshot(&db, &cfg, now)
}

#[tauri::command]
pub async fn trigger_screen_snip(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<Option<String>, String> {
    state.busy_overlay.store(true, Ordering::SeqCst);

    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }

    let result = tauri::async_runtime::spawn_blocking(|| {
        // Let the floating card vanish before Windows Snipping Tool freezes the screen.
        std::thread::sleep(std::time::Duration::from_millis(180));
        capture_region_via_snipping_tool(35)
    })
    .await
    .map_err(|e| format!("截屏任务异常: {e}"))?;

    let keep_on_top = state
        .config
        .lock()
        .map(|c| c.config.general.always_on_top)
        .unwrap_or(false);
    show_and_focus_window(&app, keep_on_top, false);
    result
}
