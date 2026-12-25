#[cfg(target_os = "windows")]
mod alt_tab;
mod antigravity;
mod claude;
pub mod cli;
mod cli_tool;
mod codex;
mod history;
mod local_api;
mod placement;
mod policy;
mod snapshot;

use claude::Failure;
use serde::Serialize;
use snapshot::{Provider, Status};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use tauri_plugin_autostart::ManagerExt;

const KOFI_URL: &str = "https://ko-fi.com/edgetpu";
// Background refresh interval, chosen in Settings. Usage history compares two
// readings only when they are at most 8 minutes apart, so 5 minutes is the
// longest choice.
const POLL_CHOICES_SECS: [u64; 3] = [60, 120, 300];
static POLL_SECS: AtomicU64 = AtomicU64::new(POLL_CHOICES_SECS[0]);
static POLL_CHANGED: LazyLock<tokio::sync::Notify> = LazyLock::new(tokio::sync::Notify::new);

#[derive(Serialize, Clone)]
struct UsageEvent {
    ts: i64,
    data: serde_json::Value,
    account: Option<claude::Account>,
    windows: Vec<snapshot::Window>,
    extra_usage: Option<snapshot::ExtraUsage>,
}

/// Sent instead of `UsageEvent` when a read failed.
#[derive(Serialize, Clone)]
struct StatusEvent {
    state: Status, // `LoggedOut` or `Error`
    message: String,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn run() {
    tauri::Builder::default()
        // Registered first so a second launch exits before any other plugin
        // or window comes up; it just brings the running widget to the front.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            show_main(app);
        }))
        .plugin(placement::plugin())
        .on_window_event(placement::on_window_event)
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            app.manage(Mutex::new(claude::Session::default()));
            history::init(app.path().app_local_data_dir()?);
            let main = create_windows(app)?;
            create_tray(app)?;
            tauri::async_runtime::spawn(poll(app.handle().clone()));
            main.show()?;
            std::thread::spawn(cleanup_stale_updater_temp_dirs);
            Ok(())
        })
        .on_window_event(|window, event| match event {
            // Close-to-tray for both windows: hide instead of quit
            tauri::WindowEvent::CloseRequested { api, .. } => {
                if window.label() == "main" || window.label() == "claude" {
                    let _ = window.hide();
                    api.prevent_close();
                }
                // Closing the sign-in window usually means the user just
                // signed in — refresh right away instead of waiting out the
                // poll interval.
                if window.label() == "claude" {
                    let app = window.app_handle().clone();
                    claude::session(&app).window_closed();
                    trigger_fetch(app);
                }
            }
            tauri::WindowEvent::Resized(_)
                if window.label() == "main" && window.is_minimized().unwrap_or(false) =>
            {
                let _ = window.hide();
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            open_usage_history,
            history::read_usage_history,
            antigravity::read_antigravity_usage,
            codex::read_codex_usage,
            codex::read_codex_config,
            codex::write_codex_config,
            local_api::set_local_api,
            set_provider_tracking,
            set_refresh_interval,
            manual_refresh,
            open_login,
            sign_out_cmd,
            toggle_autostart_cmd,
            is_autostart_enabled,
            open_kofi
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|_, event| {
            if let tauri::RunEvent::Exit = event {
                local_api::stop();
            }
        });
}

/// Returns the widget, still hidden: its geometry is validated before the first
/// show.
fn create_windows(app: &App) -> tauri::Result<WebviewWindow> {
    let main = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Claude Usage")
        .inner_size(placement::MAIN_SIZE.0, placement::MAIN_SIZE.1)
        .min_inner_size(placement::MAIN_MIN.0, placement::MAIN_MIN.1)
        .resizable(true)
        .visible(false)
        // Frameless: the in-app topbar is the titlebar (drag region + ─/✕).
        // The hidden claude.ai window below keeps native decorations —
        // we can't inject controls into an external page.
        .decorations(false)
        .build()?;
    #[cfg(target_os = "windows")]
    if let Err(error) = alt_tab::install_with_display_listener(
        main.hwnd()?.0 as isize,
        placement::display_listener(app.handle()),
    ) {
        eprintln!("Alt+Tab integration unavailable: {error}");
    }

    // Hidden claude.ai webview (cookie host + login surface).
    WebviewWindowBuilder::new(
        app,
        "claude",
        WebviewUrl::External(claude::BASE.parse().unwrap()),
    )
    .title("Claude — sign in")
    .inner_size(960.0, 720.0)
    .visible(false)
    .build()?;
    Ok(main)
}

fn create_tray(app: &App) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "Show window", true, None::<&str>)?;
    let reset_item = MenuItem::with_id(app, "reset", "Reset Window Position", true, None::<&str>)?;
    let refresh_item = MenuItem::with_id(app, "refresh", "Refresh now", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let autostart_enabled = app.autolaunch().is_enabled().unwrap_or(false);
    // The Run entry stores an absolute exe path and survives an MSI
    // uninstall, so a pre-0.4.6 Program Files path would be left
    // silently broken; re-enabling rewrites it to the current exe.
    if autostart_enabled {
        let _ = app.autolaunch().enable();
    }
    let autostart_item = CheckMenuItem::with_id(
        app,
        "autostart",
        "Start with Windows",
        true,
        autostart_enabled,
        None::<&str>,
    )?;
    let signout_item =
        MenuItem::with_id(app, "signout", "Sign out of claude.ai…", true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &show_item,
            &reset_item,
            &refresh_item,
            &sep1,
            &autostart_item,
            &signout_item,
            &sep2,
            &quit_item,
        ],
    )?;

    TrayIconBuilder::with_id("main-tray")
        .icon(app.default_window_icon().unwrap().clone())
        .tooltip("Claude Usage")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main(app),
            "reset" => placement::show(app, true),
            "refresh" => trigger_fetch(app.clone()),
            "autostart" => {
                let _ = toggle_autostart(app);
            }
            "signout" => sign_out(app.clone()),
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
                let app = tray.app_handle();
                show_main(app);
            }
        })
        .build(app)?;
    Ok(())
}

async fn poll(app: AppHandle) {
    // Wait briefly so windows + webview are fully initialized before
    // first cookies_for_url call (some platforms need this).
    tokio::time::sleep(Duration::from_secs(2)).await;
    loop {
        let started = tokio::time::Instant::now();
        fetch_usage(&app, true).await;
        // A new interval from Settings also applies to the wait in
        // progress, counted from the start of the last refresh.
        loop {
            let wait = Duration::from_secs(POLL_SECS.load(Ordering::SeqCst));
            let changed = POLL_CHANGED.notified();
            if tokio::time::timeout_at(started + wait, changed)
                .await
                .is_err()
            {
                break;
            }
        }
    }
}

#[tauri::command]
fn set_refresh_interval(seconds: u64) -> Result<(), String> {
    if !POLL_CHOICES_SECS.contains(&seconds) {
        return Err("Unsupported refresh interval.".into());
    }
    if POLL_SECS.swap(seconds, Ordering::SeqCst) != seconds {
        POLL_CHANGED.notify_one();
    }
    Ok(())
}

#[tauri::command]
async fn manual_refresh(app: AppHandle) {
    fetch_usage(&app, false).await;
}

#[tauri::command]
async fn open_usage_history(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("history") {
        window.unminimize().map_err(|e| e.to_string())?;
        placement::repair_history(&window);
        window.show().map_err(|e| e.to_string())?;
        return window.set_focus().map_err(|e| e.to_string());
    }
    WebviewWindowBuilder::new(&app, "history", WebviewUrl::App("history.html".into()))
        .title("Usage history")
        .inner_size(placement::HISTORY_SIZE.0, placement::HISTORY_SIZE.1)
        .min_inner_size(placement::HISTORY_MIN.0, placement::HISTORY_MIN.1)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// The widget reports which optional providers are switched on, so the
/// local API can tell "not tracked" apart from "no answer yet".
#[tauri::command]
fn set_provider_tracking(provider: String, enabled: bool) -> Result<(), String> {
    match Provider::parse(&provider) {
        Some(p @ (Provider::Codex | Provider::Antigravity)) => {
            snapshot::set_tracked(p, enabled);
            Ok(())
        }
        _ => Err(format!("unknown optional provider '{provider}'")),
    }
}

#[tauri::command]
fn open_login(app: AppHandle) {
    show_claude_login(&app);
}

#[tauri::command]
fn sign_out_cmd(app: AppHandle) {
    sign_out(app);
}

#[tauri::command]
fn toggle_autostart_cmd(app: AppHandle) -> bool {
    toggle_autostart(&app)
}

#[tauri::command]
fn is_autostart_enabled(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
fn open_kofi() {
    let _ = open::that_detached(KOFI_URL);
}

fn show_main(app: &AppHandle) {
    placement::show(app, false);
}

fn show_claude_login(app: &AppHandle) {
    claude::session(app).window_shown();
    if let Some(w) = app.get_webview_window("claude") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn trigger_fetch(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        fetch_usage(&app, false).await;
    });
}

/// Toggle autostart and return the new state.
fn toggle_autostart(app: &AppHandle) -> bool {
    let manager = app.autolaunch();
    let currently = manager.is_enabled().unwrap_or(false);
    let _ = if currently {
        manager.disable()
    } else {
        manager.enable()
    };
    manager.is_enabled().unwrap_or(false)
}

/// Sign out of claude.ai by clearing accessible cookies and navigating
/// the embedded webview to the logout URL. The user can then sign in
/// again with a different account, or close the window.
fn sign_out(app: AppHandle) {
    let Some(window) = app.get_webview_window("claude") else {
        return;
    };
    claude::session(&app).signed_out();
    // Clear all non-HttpOnly cookies via JS, then navigate to /logout, where
    // the server ends the session and clears the HttpOnly sessionKey cookie.
    let _ = window.eval(
        r#"(function(){
            try {
                document.cookie.split(';').forEach(c => {
                    const name = c.split('=')[0].trim();
                    if (!name) return;
                    const expire = 'Expires=Thu, 01 Jan 1970 00:00:00 GMT';
                    document.cookie = `${name}=; Path=/; ${expire}`;
                    document.cookie = `${name}=; Path=/; Domain=.claude.ai; ${expire}`;
                    document.cookie = `${name}=; Path=/; Domain=claude.ai; ${expire}`;
                });
            } catch (e) {}
            location.href = 'https://claude.ai/logout';
        })();"#,
    );
    claude::forget_login(app.clone(), window);
    show_claude_login(&app);
    report_failure(
        &app,
        Status::LoggedOut,
        "Sign out requested. Use the claude.ai window to confirm.".into(),
    );
}

/// `from_poll` marks the background loop (vs. a user-initiated refresh).
async fn fetch_usage(app: &AppHandle, from_poll: bool) {
    let _ = app.emit_to("main", "codex-refresh", ());
    // The payload tells the Antigravity reader whether a person asked for this
    // refresh; background polls reuse its last reading for a few minutes.
    let _ = app.emit_to("main", "antigravity-refresh", !from_poll);
    match claude::read(app).await {
        Ok(Some(reading)) => publish(app, reading),
        Ok(None) => {}
        Err(Failure::Auth(message)) => {
            let (tell, surface) = claude::session(app).auth_failed(from_poll, now_ms());
            if surface {
                show_claude_login(app);
            }
            if tell {
                report_failure(app, Status::LoggedOut, message);
            }
        }
        Err(Failure::Other(message)) => report_failure(app, Status::Error, message),
    }
}

fn publish(app: &AppHandle, claude::Reading { usage, account }: claude::Reading) {
    let ts = now_ms();
    let windows = snapshot::claude_windows(&usage);
    let extra_usage = snapshot::claude_extra_usage(&usage);
    let identity = account.as_ref().and_then(|a| a.identity());
    history::record("claude", identity.as_deref(), &windows, ts);
    snapshot::record_ok(
        Provider::Claude,
        windows.clone(),
        account.as_ref().and_then(|a| a.plan()),
        extra_usage.clone(),
        ts,
    );
    let _ = app.emit(
        "usage-update",
        UsageEvent {
            ts,
            data: usage,
            account,
            windows,
            extra_usage,
        },
    );
}

fn report_failure(app: &AppHandle, state: Status, message: String) {
    snapshot::record_failure(Provider::Claude, state, message.clone(), now_ms());
    let _ = app.emit("status", StatusEvent { state, message });
}

// The updater extracts each downloaded installer into %TEMP% and never removes
// it afterward (tauri-apps/tauri#11862, unfixed upstream), so every update
// leaves a few MB behind. Every matching folder here is stale, or still locked
// by the installer that just relaunched us; a failed removal is swept on the
// next launch.
fn cleanup_stale_updater_temp_dirs() {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("Claude Usage-") && name.contains("-updater-") && entry.path().is_dir()
        {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}
