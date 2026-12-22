pub mod agent;
mod codexbar;
pub mod models;
mod nudges;
mod pacer;
mod scoring;
pub mod storage;

use chrono::{Duration as ChronoDuration, Utc};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::Duration;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, Size, State, WindowEvent};

use crate::models::{
    AppConfig, AppError, CreditBalance, CycleHistoryEntry, HudMode, LastSeenWindow, NudgeState,
    QuotaSnapshot, RawQuotaWindow, SourceMode, SourceStatus,
};

const TRAY_ID: &str = "burnrate-tray";
const SNAPSHOT_EVENT: &str = "burnrate://snapshot";
const HUD_MODE_EVENT: &str = "burnrate://hud-mode";
const SLIM_WIDTH: f64 = 368.0;
const SLIM_HEIGHT: f64 = 276.0;
const EXPANDED_WIDTH: f64 = 420.0;
const EXPANDED_HEIGHT: f64 = 620.0;

struct AppState {
    config: AppConfig,
    nudges: NudgeState,
    history: Vec<CycleHistoryEntry>,
    last_seen: HashMap<String, LastSeenWindow>,
    latest_snapshot: Option<QuotaSnapshot>,
}

impl AppState {
    fn load() -> Self {
        let _ = storage::ensure_config_dir();
        let config = storage::load_config();
        let nudges = storage::load_nudges();
        let mut history = storage::load_history();
        let last_seen = storage::load_last_seen();

        // Seed cycle history from CodexBar's local read-only history logs if present.
        let cb_cycles = codexbar::read_codexbar_completed_cycles(Utc::now());
        if storage::sync_codexbar_history_entries(&mut history, cb_cycles) {
            let _ = storage::save_history(&history);
        }

        Self {
            config,
            nudges,
            history,
            last_seen,
            latest_snapshot: None,
        }
    }
}

fn build_snapshot(state: &mut AppState) -> (QuotaSnapshot, Vec<nudges::PendingNudge>) {
    let now = Utc::now();
    let custom_path = storage::custom_models_file_path();
    let custom_exists = custom_path.is_file();

    let codexbar_result = codexbar::read_codexbar_snapshot();
    let (codexbar_detected, codexbar_path, codexbar_generated_at, codexbar_err) =
        match &codexbar_result {
            Ok(Some(res)) => (
                true,
                Some(res.snapshot_path.display().to_string()),
                res.generated_at,
                None,
            ),
            Ok(None) => (false, None, None, None),
            Err(err) => (false, None, None, Some(err.clone())),
        };

    let mut raw_windows: Vec<RawQuotaWindow> = Vec::new();
    let mut credits: Vec<CreditBalance> = Vec::new();
    let active_source: String;
    let mut warning = codexbar_err;

    match state.config.source_mode {
        SourceMode::Mock => {
            raw_windows = codexbar::generate_mock_windows(now);
            active_source = "mock".to_string();
        }
        SourceMode::Custom => match storage::load_custom_models() {
            Ok(Some(custom)) => {
                raw_windows = codexbar::parse_custom_models(&custom, now);
                active_source = "custom".to_string();
            }
            Ok(None) => {
                active_source = "custom".to_string();
                warning = Some("No models.json saved yet. Use the Sync tab to import or save.".to_string());
            }
            Err(e) => {
                active_source = "custom".to_string();
                warning = Some(format!("Failed to read models.json: {e}"));
            }
        },
        SourceMode::Codexbar => {
            if let Ok(Some(res)) = codexbar_result {
                raw_windows = res.windows;
                credits = res.credits;
                active_source = "codexbar".to_string();
            } else {
                active_source = "codexbar".to_string();
                if warning.is_none() {
                    warning = Some(
                        "CodexBar widget-snapshot.json not found. Switch to Custom JSON or Mock mode."
                            .to_string(),
                    );
                }
            }
        }
        SourceMode::Auto => {
            if let Ok(Some(res)) = codexbar_result {
                raw_windows = res.windows;
                credits = res.credits;
                active_source = "codexbar".to_string();
            } else if let Ok(Some(custom)) = storage::load_custom_models() {
                raw_windows = codexbar::parse_custom_models(&custom, now);
                active_source = "custom".to_string();
            } else {
                raw_windows = codexbar::generate_mock_windows(now);
                active_source = "mock".to_string();
                if warning.is_none() {
                    warning = Some(
                        "CodexBar local snapshot not detected — showing mock data until synced."
                            .to_string(),
                    );
                }
            }
        }
    }

    let mut windows: Vec<_> = raw_windows
        .iter()
        .map(|raw| scoring::evaluate_window(raw, now, &state.nudges))
        .collect();
    scoring::sort_by_waste_risk(&mut windows);

    // Track live reset rollovers into local history.json.
    let live_completed = storage::detect_live_rollovers(&mut state.last_seen, &windows, now);
    let _ = storage::save_last_seen(&state.last_seen);
    if !live_completed.is_empty() && storage::merge_history_entries(&mut state.history, live_completed) {
        let _ = storage::save_history(&state.history);
    }

    // Also sync any newly completed CodexBar history cycles if running in codexbar/auto mode.
    if active_source == "codexbar" {
        let cb_cycles = codexbar::read_codexbar_completed_cycles(now);
        if storage::sync_codexbar_history_entries(&mut state.history, cb_cycles) {
            let _ = storage::save_history(&state.history);
        }
    }

    // Collect smart reset nudges (no spam).
    let (due_nudges, nudges_dirty) =
        nudges::collect_due_nudges(&windows, &state.config.nudge_config, &mut state.nudges, now);
    if nudges_dirty {
        let _ = storage::save_nudges(&state.nudges);
    }

    let most_urgent = windows.first().cloned();
    let tray_title = scoring::format_tray_title(most_urgent.as_ref());

    // Calibrate personal burn velocity & 5H->7D coupling from local CodexBar history when available.
    let calibrations = if active_source == "codexbar" {
        let series = codexbar::read_codexbar_history_series();
        pacer::calibrate_from_history(&series)
    } else {
        HashMap::new()
    };
    let pacer_summary =
        pacer::build_pacer_summary(&windows, &state.config.pacer_config, &calibrations, now);

    let snapshot = QuotaSnapshot {
        windows,
        credits,
        most_urgent,
        tray_title,
        source_status: SourceStatus {
            active_source,
            source_mode: state.config.source_mode,
            codexbar_detected,
            codexbar_path,
            codexbar_generated_at,
            custom_models_path: custom_path.display().to_string(),
            custom_models_exists: custom_exists,
            warning,
        },
        pacer: pacer_summary,
        captured_at: now,
    };

    // Export machine-readable snapshot.json + status.md for any external agent or script.
    let agent_report = agent::build_agent_report(&snapshot, &state.config, &state.history, None);
    let agent_md = agent::render_markdown_brief(&agent_report);
    let _ = storage::save_agent_exports(&agent_report, &agent_md);

    state.latest_snapshot = Some(snapshot.clone());
    (snapshot, due_nudges)
}

fn update_tray_title(app: &AppHandle, title: &str) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_title(Some(title));
    }
}

fn sync_and_notify(app: &AppHandle) -> QuotaSnapshot {
    let state_handle = app.state::<Mutex<AppState>>();
    let (snapshot, due_nudges) = {
        let mut guard = state_handle
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        build_snapshot(&mut guard)
    };

    update_tray_title(app, &snapshot.tray_title);
    let _ = app.emit(SNAPSHOT_EVENT, &snapshot);

    for nudge in due_nudges {
        let _ = nudges::dispatch_local_notification(app, &nudge.title, &nudge.body);
    }

    snapshot
}

fn apply_window_float_behavior(
    window: &tauri::WebviewWindow,
    mode: HudMode,
    always_on_top: bool,
) -> Result<(), AppError> {
    // Compact mode (HudMode::Slim) behaves like a persistent floating desktop widget:
    // stays above other windows, follows across macOS Spaces, and floats over full-screen apps.
    let should_float = match mode {
        HudMode::Slim => true,
        HudMode::Expanded => always_on_top,
    };
    window
        .set_always_on_top(should_float)
        .map_err(|e| AppError::Window(e.to_string()))?;
    window
        .set_visible_on_all_workspaces(should_float)
        .map_err(|e| AppError::Window(e.to_string()))?;
    Ok(())
}

fn apply_hud_window_mode(
    app: &AppHandle,
    mode: HudMode,
    always_on_top: bool,
) -> Result<(), AppError> {
    let Some(window) = app.get_webview_window("main") else {
        return Err(AppError::Window("Main window not found".to_string()));
    };
    let (w, h) = match mode {
        HudMode::Slim => (SLIM_WIDTH, SLIM_HEIGHT),
        HudMode::Expanded => (EXPANDED_WIDTH, EXPANDED_HEIGHT),
    };
    window
        .set_size(Size::Logical(LogicalSize::new(w, h)))
        .map_err(|e| AppError::Window(e.to_string()))?;
    apply_window_float_behavior(&window, mode, always_on_top)?;
    Ok(())
}

fn toggle_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let is_visible = window.is_visible().unwrap_or(false);
        if is_visible {
            let _ = window.hide();
        } else {
            let _ = window.show();
            let _ = window.set_focus();
        }
    }
}

// ---------------------------------------------------------------------------
// Tauri v2 Commands
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_snapshot(app: AppHandle) -> Result<QuotaSnapshot, AppError> {
    Ok(sync_and_notify(&app))
}

#[tauri::command]
fn refresh_now(app: AppHandle) -> Result<QuotaSnapshot, AppError> {
    Ok(sync_and_notify(&app))
}

#[tauri::command]
fn get_config(state: State<'_, Mutex<AppState>>) -> Result<AppConfig, AppError> {
    let guard = state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Ok(guard.config.clone())
}

#[tauri::command]
fn save_config(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
    config: AppConfig,
) -> Result<AppConfig, AppError> {
    {
        let mut guard = state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.config = config.clone();
        storage::save_config(&guard.config)?;
    }

    if let Some(window) = app.get_webview_window("main") {
        let _ = apply_window_float_behavior(&window, config.hud_mode, config.always_on_top);
    }
    let _ = sync_and_notify(&app);
    Ok(config)
}

#[tauri::command]
fn get_history(state: State<'_, Mutex<AppState>>) -> Result<Vec<CycleHistoryEntry>, AppError> {
    let guard = state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Ok(guard.history.clone())
}

#[tauri::command]
fn clear_history(state: State<'_, Mutex<AppState>>) -> Result<Vec<CycleHistoryEntry>, AppError> {
    let mut guard = state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.history.clear();
    storage::save_history(&guard.history)?;
    Ok(guard.history.clone())
}

#[tauri::command]
fn snooze_window(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
    window_id: String,
    minutes: Option<i64>,
) -> Result<QuotaSnapshot, AppError> {
    let dur_mins = minutes.unwrap_or(60).clamp(5, 24 * 60);
    {
        let mut guard = state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard
            .nudges
            .snoozed_until
            .insert(window_id, Utc::now() + ChronoDuration::minutes(dur_mins));
        storage::save_nudges(&guard.nudges)?;
    }
    Ok(sync_and_notify(&app))
}

#[tauri::command]
fn dismiss_window_cycle(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
    window_id: String,
    resets_at_iso: String,
) -> Result<QuotaSnapshot, AppError> {
    {
        let mut guard = state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard
            .nudges
            .dismissed_cycles
            .insert(window_id, resets_at_iso);
        storage::save_nudges(&guard.nudges)?;
    }
    Ok(sync_and_notify(&app))
}

#[tauri::command]
fn reset_window_nudge(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
    window_id: String,
) -> Result<QuotaSnapshot, AppError> {
    {
        let mut guard = state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.nudges.snoozed_until.remove(&window_id);
        guard.nudges.dismissed_cycles.remove(&window_id);
        storage::save_nudges(&guard.nudges)?;
    }
    Ok(sync_and_notify(&app))
}

#[tauri::command]
fn get_custom_models_json() -> Result<String, AppError> {
    Ok(storage::load_custom_models_raw_or_template())
}

#[tauri::command]
fn save_custom_models_json(
    app: AppHandle,
    raw_json: String,
) -> Result<QuotaSnapshot, AppError> {
    storage::save_custom_models_raw(&raw_json)?;
    Ok(sync_and_notify(&app))
}

#[tauri::command]
fn set_hud_mode(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
    mode: HudMode,
) -> Result<HudMode, AppError> {
    let always_on_top = {
        let mut guard = state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.config.hud_mode = mode;
        storage::save_config(&guard.config)?;
        guard.config.always_on_top
    };
    apply_hud_window_mode(&app, mode, always_on_top)?;
    let _ = app.emit(HUD_MODE_EVENT, mode);
    Ok(mode)
}

#[tauri::command]
fn set_always_on_top(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
    always_on_top: bool,
) -> Result<bool, AppError> {
    let hud_mode = {
        let mut guard = state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.config.always_on_top = always_on_top;
        storage::save_config(&guard.config)?;
        guard.config.hud_mode
    };
    if let Some(window) = app.get_webview_window("main") {
        apply_window_float_behavior(&window, hud_mode, always_on_top)?;
    }
    Ok(always_on_top)
}

#[tauri::command]
fn send_test_nudge(app: AppHandle) -> Result<(), AppError> {
    nudges::dispatch_local_notification(
        &app,
        "Burnrate · Test Alert",
        "Local macOS reset nudges are active. Zero network calls.",
    )
    .map_err(AppError::Window)
}

fn find_installed_app_name(candidates: &[&str]) -> Option<String> {
    let home_apps = dirs::home_dir().map(|h| h.join("Applications"));
    for &name in candidates {
        let bundle = format!("{name}.app");
        if std::path::Path::new("/Applications").join(&bundle).exists() {
            return Some(name.to_string());
        }
        if let Some(ref user_apps) = home_apps {
            if user_apps.join(&bundle).exists() {
                return Some(name.to_string());
            }
        }
    }
    None
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentAccessInfo {
    snapshot_json_path: String,
    status_markdown_path: String,
    cli_path: String,
    mcp_config_json: String,
}

#[tauri::command]
fn get_agent_access_info() -> Result<AgentAccessInfo, AppError> {
    let home = dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("~"));
    let installed_cli = home.join(".local/bin/burnrate");
    let cli_path = if installed_cli.is_file() {
        installed_cli.display().to_string()
    } else {
        "burnrate".to_string()
    };

    let mcp_config = serde_json::json!({
        "mcpServers": {
            "burnrate": {
                "command": cli_path,
                "args": ["mcp"]
            }
        }
    });

    Ok(AgentAccessInfo {
        snapshot_json_path: storage::snapshot_file_path().display().to_string(),
        status_markdown_path: storage::status_markdown_file_path().display().to_string(),
        cli_path,
        mcp_config_json: serde_json::to_string_pretty(&mcp_config)?,
    })
}

#[tauri::command]
fn focus_provider_app(provider: String) -> Result<String, AppError> {
    let key = provider.trim().to_ascii_lowercase();
    let candidates: &[&str] = match key.as_str() {
        "codex" => &["Codex", "ChatGPT"],
        "antigravity" | "gemini" => &["Antigravity"],
        "claude" => &["Claude"],
        "cursor" => &["Cursor"],
        _ => return Err(AppError::InvalidInput(format!("No app mapped for provider '{provider}'"))),
    };

    let app_name = find_installed_app_name(candidates)
        .unwrap_or_else(|| candidates[candidates.len() - 1].to_string());

    let status = std::process::Command::new("open")
        .args(["-a", &app_name])
        .status()
        .map_err(AppError::Io)?;

    if !status.success() {
        return Err(AppError::Window(format!("Could not open {app_name}.app")));
    }
    Ok(app_name)
}

// ---------------------------------------------------------------------------
// Background Watcher + App Entry
// ---------------------------------------------------------------------------

fn spawn_background_watcher(app: AppHandle) {
    std::thread::spawn(move || {
        let dirty_flag = Arc::new(AtomicBool::new(false));
        let dirty_cb = Arc::clone(&dirty_flag);

        let config_dir = storage::config_dir();
        let watcher_res: notify::Result<RecommendedWatcher> =
            notify::recommended_watcher(move |res: notify::Result<Event>| {
                if let Ok(event) = res {
                    let is_relevant = event.paths.iter().any(|p| {
                        if p.starts_with(&config_dir) {
                            matches!(
                                p.file_name().and_then(|n| n.to_str()),
                                Some("config.json" | "models.json")
                            )
                        } else {
                            true
                        }
                    });
                    if is_relevant {
                        dirty_cb.store(true, Ordering::Relaxed);
                    }
                }
            });

        let mut _watcher = watcher_res.ok();
        if let Some(w) = _watcher.as_mut() {
            for dir in codexbar::codexbar_watch_dirs() {
                let _ = w.watch(&dir, RecursiveMode::NonRecursive);
            }
            if let Ok(cfg_dir) = storage::ensure_config_dir() {
                let _ = w.watch(&cfg_dir, RecursiveMode::NonRecursive);
            }
        }

        let mut ticks: u32 = 0;
        loop {
            std::thread::sleep(Duration::from_secs(1));
            ticks = ticks.wrapping_add(1);

            let fs_changed = dirty_flag.swap(false, Ordering::Relaxed);
            // Refresh immediately on local file change, or every 15s for live tray countdowns & nudges.
            if fs_changed || ticks % 15 == 0 {
                let _ = sync_and_notify(&app);
            }
        }
    });
}

fn setup_tray(app: &AppHandle, initial_title: &str) -> tauri::Result<()> {
    let toggle_item = MenuItem::with_id(app, "toggle_hud", "Show / Hide HUD", true, None::<&str>)?;
    let slim_item = MenuItem::with_id(app, "toggle_mode", "Toggle Compact / Expanded", true, None::<&str>)?;
    let refresh_item = MenuItem::with_id(app, "refresh", "Refresh Local Snapshot", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit Burnrate", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&toggle_item, &slim_item, &refresh_item, &sep, &quit_item])?;

    let icon = Image::from_bytes(include_bytes!("../icons/tray-template.png"))?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .icon_as_template(true)
        .title(initial_title)
        .tooltip("Burnrate — Local AI Quota Pacing HUD")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "toggle_hud" => toggle_main_window(app),
            "toggle_mode" => {
                let (next_mode, always_on_top) = {
                    let st = app.state::<Mutex<AppState>>();
                    let mut guard = st.lock().unwrap_or_else(|p| p.into_inner());
                    let next = match guard.config.hud_mode {
                        HudMode::Expanded => HudMode::Slim,
                        HudMode::Slim => HudMode::Expanded,
                    };
                    guard.config.hud_mode = next;
                    let _ = storage::save_config(&guard.config);
                    (next, guard.config.always_on_top)
                };
                let _ = apply_hud_window_mode(app, next_mode, always_on_top);
                let _ = app.emit(HUD_MODE_EVENT, next_mode);
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
            "refresh" => {
                let _ = sync_and_notify(app);
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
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
        .build(app)?;

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_state = AppState::load();

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .manage(Mutex::new(initial_state))
        .setup(|app| {
            let handle = app.handle().clone();

            let (initial_title, initial_mode, always_on_top) = {
                let st = app.state::<Mutex<AppState>>();
                let mut guard = st.lock().unwrap_or_else(|p| p.into_inner());
                let (snap, _) = build_snapshot(&mut guard);
                (
                    snap.tray_title,
                    guard.config.hud_mode,
                    guard.config.always_on_top,
                )
            };

            setup_tray(&handle, &initial_title)?;

            if app.get_webview_window("main").is_some() {
                let _ = apply_hud_window_mode(&handle, initial_mode, always_on_top);
            }

            spawn_background_watcher(handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the floating HUD hides it to the macOS menu bar instead of quitting.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            refresh_now,
            get_config,
            save_config,
            get_history,
            clear_history,
            snooze_window,
            dismiss_window_cycle,
            reset_window_nudge,
            get_custom_models_json,
            save_custom_models_json,
            set_hud_mode,
            set_always_on_top,
            send_test_nudge,
            focus_provider_app,
            get_agent_access_info,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Burnrate");
}
