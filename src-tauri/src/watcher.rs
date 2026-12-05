use crate::state::AppState;
use chrono::Utc;
use serde::Serialize;
use std::collections::HashSet;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize)]
pub struct InterceptionPayload {
    pub process_name: String,
    pub blocking_count: usize,
    pub access_denied: bool,
    pub intercepted_at: i64,
}

pub const DEFAULT_WINDOW_WIDTH: f64 = 356.0;
pub const DEFAULT_WINDOW_HEIGHT: f64 = 440.0;

pub fn show_and_focus_window(app: &AppHandle, keep_on_top: bool, reset_size_if_hidden: bool) {
    if let Some(win) = app.get_webview_window("main") {
        let was_visible = win.is_visible().unwrap_or(false);
        if reset_size_if_hidden && !was_visible {
            let _ = win.set_size(tauri::LogicalSize::new(
                DEFAULT_WINDOW_WIDTH,
                DEFAULT_WINDOW_HEIGHT,
            ));
        }
        let _ = win.unminimize();
        let _ = win.show();
        // Momentarily raise above other windows, then respect user's always_on_top setting
        let _ = win.set_always_on_top(true);
        let _ = win.set_focus();
        if !keep_on_top {
            let _ = win.set_always_on_top(false);
        }
    }
}

pub fn toggle_main_window(app: &AppHandle) {
    let keep_on_top = app
        .try_state::<Arc<AppState>>()
        .and_then(|s| s.config.lock().ok().map(|c| c.config.general.always_on_top))
        .unwrap_or(false);

    if let Some(win) = app.get_webview_window("main") {
        let is_visible = win.is_visible().unwrap_or(false);
        let is_minimized = win.is_minimized().unwrap_or(false);
        let is_focused = win.is_focused().unwrap_or(false);
        if is_visible && !is_minimized && is_focused {
            let _ = win.hide();
        } else {
            show_and_focus_window(app, keep_on_top, true);
            let _ = app.emit("window-activated", ());
        }
    }
}

pub fn spawn_process_watcher(app: AppHandle, state: Arc<AppState>) {
    thread::Builder::new()
        .name("focusgate-watcher".to_string())
        .spawn(move || {
            let mut last_popup: Option<Instant> = None;

            loop {
                let (poll_ms, targets_lower) = {
                    let mut cfg_mgr = match state.config.lock() {
                        Ok(g) => g,
                        Err(_) => {
                            thread::sleep(Duration::from_secs(1));
                            continue;
                        }
                    };
                    cfg_mgr.reload_if_changed();
                    let targets: HashSet<String> = cfg_mgr
                        .config
                        .blocker
                        .target_processes
                        .iter()
                        .map(|s| s.trim().to_ascii_lowercase())
                        .filter(|s| !s.is_empty())
                        .collect();
                    (cfg_mgr.config.blocker.poll_interval_ms, targets)
                };

                if !targets_lower.is_empty() {
                    let matched = find_matching_processes(&targets_lower);
                    if !matched.is_empty() {
                        let now = Utc::now().timestamp();
                        let blocking_count = {
                            if let Ok(db) = state.db.lock() {
                                let _ = db.restore_expired_skips(now);
                                db.count_blocking_tasks(now).unwrap_or(0)
                            } else {
                                0
                            }
                        };

                        if blocking_count > 0 {
                            let mut any_access_denied = false;
                            let mut primary_name = matched[0].1.clone();

                            for (pid, name) in &matched {
                                match terminate_pid(*pid) {
                                    TerminateOutcome::Terminated => {
                                        primary_name = name.clone();
                                    }
                                    TerminateOutcome::AccessDenied => {
                                        any_access_denied = true;
                                        primary_name = name.clone();
                                    }
                                    TerminateOutcome::AlreadyExited => {}
                                }
                            }

                            // Debounce logging & popup bursts (e.g. multiple LeagueClient child processes)
                            let should_notify = match last_popup {
                                None => true,
                                Some(prev) => prev.elapsed() >= Duration::from_secs(4),
                            };

                            if should_notify {
                                last_popup = Some(Instant::now());
                                if let Ok(db) = state.db.lock() {
                                    let _ = db.log_interception(
                                        &primary_name,
                                        blocking_count,
                                        any_access_denied,
                                        now,
                                    );
                                }
                                let keep_on_top = state
                                    .config
                                    .lock()
                                    .map(|c| c.config.general.always_on_top)
                                    .unwrap_or(false);
                                show_and_focus_window(&app, keep_on_top, true);
                                let _ = app.emit(
                                    "game-intercepted",
                                    InterceptionPayload {
                                        process_name: primary_name,
                                        blocking_count,
                                        access_denied: any_access_denied,
                                        intercepted_at: now,
                                    },
                                );
                            }
                        }
                    }
                }

                thread::sleep(Duration::from_millis(poll_ms));
            }
        })
        .ok();
}

enum TerminateOutcome {
    Terminated,
    AccessDenied,
    AlreadyExited,
}

#[cfg(windows)]
fn find_matching_processes(targets_lower: &HashSet<String>) -> Vec<(u32, String)> {
    use std::mem::size_of;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let mut matches = Vec::new();
    let self_pid = std::process::id();

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
            return matches;
        }

        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;

        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                if entry.th32ProcessID != self_pid {
                    let len = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                    if targets_lower.contains(&name.to_ascii_lowercase()) {
                        matches.push((entry.th32ProcessID, name));
                    }
                }
                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }

        CloseHandle(snapshot);
    }

    matches
}

#[cfg(windows)]
fn terminate_pid(pid: u32) -> TerminateOutcome {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED};
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if handle.is_null() {
            let err = GetLastError();
            if err == ERROR_ACCESS_DENIED {
                return TerminateOutcome::AccessDenied;
            }
            return TerminateOutcome::AlreadyExited;
        }

        let ok = TerminateProcess(handle, 1);
        let err = GetLastError();
        CloseHandle(handle);

        if ok != 0 {
            TerminateOutcome::Terminated
        } else if err == ERROR_ACCESS_DENIED {
            TerminateOutcome::AccessDenied
        } else {
            TerminateOutcome::AlreadyExited
        }
    }
}

#[cfg(not(windows))]
fn find_matching_processes(_targets_lower: &HashSet<String>) -> Vec<(u32, String)> {
    Vec::new()
}

#[cfg(not(windows))]
fn terminate_pid(_pid: u32) -> TerminateOutcome {
    TerminateOutcome::AlreadyExited
}
