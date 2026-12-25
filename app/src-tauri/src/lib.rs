#[cfg(target_os = "windows")]
mod alt_tab;
mod antigravity;
mod claude_account;
pub mod cli;
mod codex;
mod history;
mod local_api;
mod placement;
mod policy;
mod snapshot;

use serde::Serialize;
use std::sync::atomic::{AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder,
};
use tauri_plugin_autostart::ManagerExt;
use url::Url;

const CLAUDE_BASE: &str = "https://claude.ai/";
const ORGANIZATIONS_URL: &str = "https://claude.ai/api/organizations";
const KOFI_URL: &str = "https://ko-fi.com/edgetpu";
// Background refresh interval, chosen in Settings. Usage history compares two
// readings only when they are at most 8 minutes apart, so 5 minutes is the
// longest choice.
const POLL_CHOICES_SECS: [u64; 3] = [60, 120, 300];
static POLL_SECS: AtomicU64 = AtomicU64::new(POLL_CHOICES_SECS[0]);
static POLL_CHANGED: LazyLock<tokio::sync::Notify> = LazyLock::new(tokio::sync::Notify::new);

// Surface the claude.ai sign-in window only after this many consecutive
// auth-looking failures. Avoids spurious pop-ups when WebView2 is still
// loading on startup, or during transient network/401 blips.
const LOGIN_FAIL_THRESHOLD: u32 = 3;

// Never auto-open the sign-in window more often than this — whether from
// repeated failure streaks (a false logged-out detection resets the streak
// on the next success) or from one long streak while the user stays
// signed out. Bounds how often the app can steal focus.
const LOGIN_POPUP_COOLDOWN_SECS: i64 = 6 * 60 * 60;

// Mirror the embedded WebView2's UA so the API sees the same client as the
// sign-in webview; obviously non-browser agents get challenged more often.
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
    (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36 Edg/126.0.0.0";

struct LoginFailures(AtomicU32);
struct SessionGeneration(AtomicU64);

/// Unix seconds when the sign-in window was last surfaced, by any path
/// (0 = never). Read by the auto-popup cooldown check.
struct LastLoginPopup(AtomicI64);

/// Org-ID resolution state. `cached` is the last org that worked (so a
/// missing/expired `lastActiveOrg` cookie doesn't read as a sign-out while
/// the session is still valid); `rejected` is a value the API refused (so
/// a stale cookie can't keep steering polls back to a revoked org).
#[derive(Default)]
struct OrgIds {
    cached: Option<String>,
    rejected: Option<String>,
}
struct OrgState(Mutex<OrgIds>);

fn http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        // reqwest leaves the choice of the crypto library to the app and panics
        // when there is none. An error only means that the updater was first.
        let _ = rustls::crypto::ring::default_provider().install_default();
        reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(10))
            // Without a timeout, one request left half-open by e.g. a
            // sleep/resume cycle would wedge the poll loop forever.
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

#[derive(Serialize, Clone)]
struct UsageEvent {
    ts: i64,
    data: serde_json::Value,
    account: Option<claude_account::Account>,
}

#[derive(Serialize, Clone)]
struct StatusEvent {
    state: String, // "loading" | "logged_in" | "logged_out" | "error"
    message: Option<String>,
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
            app.manage(LoginFailures(AtomicU32::new(0)));
            app.manage(SessionGeneration(AtomicU64::new(0)));
            app.manage(LastLoginPopup(AtomicI64::new(0)));
            app.manage(OrgState(Mutex::new(OrgIds::default())));
            history::init(app.path().app_local_data_dir()?);

            // ---- Main widget window ----
            // Validate geometry before the first show.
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

            // ---- Hidden claude.ai webview (cookie host + login surface) ----
            let _claude = WebviewWindowBuilder::new(
                app,
                "claude",
                WebviewUrl::External(CLAUDE_BASE.parse().unwrap()),
            )
            .title("Claude — sign in")
            .inner_size(960.0, 720.0)
            .visible(false)
            .build()?;

            // ---- System tray ----
            let show_item = MenuItem::with_id(app, "show", "Show window", true, None::<&str>)?;
            let reset_item =
                MenuItem::with_id(app, "reset", "Reset Window Position", true, None::<&str>)?;
            let refresh_item =
                MenuItem::with_id(app, "refresh", "Refresh now", true, None::<&str>)?;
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

            let _tray = TrayIconBuilder::with_id("main-tray")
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

            // ---- Polling loop ----
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                // Wait briefly so windows + webview are fully initialized before
                // first cookies_for_url call (some platforms need this).
                tokio::time::sleep(Duration::from_secs(2)).await;
                loop {
                    let started = tokio::time::Instant::now();
                    fetch_usage(&app_handle, true).await;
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
            });

            if let Some(main) = app.get_webview_window("main") {
                main.show()?;
            }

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
                // poll interval, and give the new session a fresh streak.
                if window.label() == "claude" {
                    let app = window.app_handle().clone();
                    app.state::<LoginFailures>().0.store(0, Ordering::SeqCst);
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
    match snapshot::Provider::parse(&provider) {
        Some(p @ (snapshot::Provider::Codex | snapshot::Provider::Antigravity)) => {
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
    // Every path that surfaces the window arms the auto-popup cooldown,
    // so the poll loop won't steal focus again right after the user saw
    // (and possibly dismissed) this window.
    app.state::<LastLoginPopup>()
        .0
        .store(now_ms() / 1000, Ordering::SeqCst);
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
    app.state::<SessionGeneration>()
        .0
        .fetch_add(1, Ordering::SeqCst);
    let Some(claude) = app.get_webview_window("claude") else {
        return;
    };
    // Forget the org state and pre-arm the failure streak past the
    // threshold so the very next poll reports logged_out honestly instead
    // of staying quiet below the threshold. show_claude_login() below arms
    // the popup cooldown, so the poll loop won't re-steal focus either.
    if let Ok(mut org) = app.state::<OrgState>().0.lock() {
        *org = OrgIds::default();
    }
    app.state::<LoginFailures>()
        .0
        .store(LOGIN_FAIL_THRESHOLD + 1, Ordering::SeqCst);
    // Try to clear all non-HttpOnly cookies via JS, then navigate to /logout.
    // The HttpOnly sessionKey cookie can only be cleared by the server via
    // its logout response — that's why we hit /logout afterwards.
    let _ = claude.eval(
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
    show_claude_login(&app);
    emit_status(
        &app,
        "logged_out",
        Some("Sign out requested. Use the claude.ai window to confirm.".into()),
    );
}

fn emit_status(app: &AppHandle, state: &str, message: Option<String>) {
    let failure = match state {
        "logged_out" => Some(snapshot::Status::LoggedOut),
        "error" => Some(snapshot::Status::Error),
        _ => None,
    };
    if let Some(status) = failure {
        snapshot::record_failure(
            snapshot::Provider::Claude,
            status,
            message.clone().unwrap_or_else(|| state.replace('_', " ")),
            now_ms(),
        );
    }
    let _ = app.emit(
        "status",
        StatusEvent {
            state: state.into(),
            message,
        },
    );
}

/// Count an auth-looking failure and decide whether to surface the sign-in
/// window. Could be a real sign-out, but also fires on startup before
/// WebView2 has loaded claude.ai, or on a challenge page misread — so the
/// window pops only past the threshold, and never more often than
/// LOGIN_POPUP_COOLDOWN_SECS (show_claude_login arms the cooldown).
fn handle_auth_failure(app: &AppHandle, from_poll: bool, message: String) {
    let fails = app.state::<LoginFailures>();
    // Only poll failures count toward the threshold — user-initiated
    // refreshes can arrive in a burst and would collapse the "consecutive
    // failures over time" window to zero.
    let count = if from_poll {
        fails.0.fetch_add(1, Ordering::SeqCst) + 1
    } else {
        fails.0.load(Ordering::SeqCst)
    };
    if from_poll && count >= LOGIN_FAIL_THRESHOLD {
        let last = app.state::<LastLoginPopup>();
        let now_secs = now_ms() / 1000;
        if now_secs - last.0.load(Ordering::SeqCst) >= LOGIN_POPUP_COOLDOWN_SECS {
            show_claude_login(app);
        }
    }
    // Background polls stay quiet below the threshold (transient blip),
    // but a deliberate user refresh always gets an honest answer.
    if !from_poll || count >= LOGIN_FAIL_THRESHOLD {
        emit_status(app, "logged_out", Some(message));
    }
}

/// A 401/403 is a real sign-out only when it comes from the claude.ai API
/// itself (JSON body). An HTML body is an intermediary challenge page —
/// a transient error, not a reason to pop the sign-in window.
fn is_api_auth_response(r: &reqwest::Response) -> bool {
    r.headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.contains("json"))
        .unwrap_or(false)
}

/// Org IDs are UUIDs. Anything else is a corrupt (or planted) value —
/// don't let it steer the authenticated request to an arbitrary path.
fn is_valid_org_id(v: &str) -> bool {
    !v.is_empty() && v.len() <= 40 && v.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// The address holds the organization ID, and the local API returns this text
/// to scripts and agents.
fn network_error(e: reqwest::Error) -> String {
    format!("network: {}", e.without_url())
}

enum OrgLookup {
    Found(String),
    AuthFailure(String),
    Error(String),
}

/// Ask the API which orgs this session belongs to. Lets us keep working
/// when the `lastActiveOrg` cookie is missing/expired but the session
/// cookie is still valid, and doubles as a real auth check.
async fn discover_org_id(cookie_header: &str) -> OrgLookup {
    let resp = http_client()
        .get(ORGANIZATIONS_URL)
        .header("Cookie", cookie_header)
        .header("Accept", "application/json")
        .send()
        .await;
    let r = match resp {
        Ok(r) => r,
        Err(e) => return OrgLookup::Error(network_error(e)),
    };
    let status = r.status();
    if status == 401 || status == 403 {
        return if is_api_auth_response(&r) {
            OrgLookup::AuthFailure(format!("HTTP {} — sign in again", status))
        } else {
            OrgLookup::Error(format!("HTTP {} (challenge)", status))
        };
    }
    if !status.is_success() {
        return OrgLookup::Error(format!("HTTP {}", status));
    }
    let json: serde_json::Value = match r.json().await {
        Ok(j) => j,
        Err(e) => return OrgLookup::Error(format!("json parse: {}", e)),
    };
    let orgs = match json.as_array() {
        Some(a) => a,
        None => return OrgLookup::Error("unexpected organizations response".into()),
    };
    // Prefer the org this account chats under; fall back to the first.
    let picked = orgs
        .iter()
        .find(|o| {
            o.get("capabilities")
                .and_then(|c| c.as_array())
                .map(|caps| caps.iter().any(|v| v.as_str() == Some("chat")))
                .unwrap_or(false)
        })
        .or_else(|| orgs.first());
    match picked
        .and_then(|o| o.get("uuid"))
        .and_then(|u| u.as_str())
        .filter(|u| is_valid_org_id(u))
    {
        Some(id) => OrgLookup::Found(id.to_string()),
        None => OrgLookup::AuthFailure("No organization on this session — sign in again.".into()),
    }
}

/// The usage endpoint refused this org (401/403/404 from the API): forget
/// it and pin it as rejected so the stale `lastActiveOrg` cookie can't
/// steer the next poll back — discovery will find the right org instead,
/// or confirm the sign-out.
fn reject_org_id(app: &AppHandle, org_id: &str) {
    if let Ok(mut org) = app.state::<OrgState>().0.lock() {
        org.cached = None;
        org.rejected = Some(org_id.to_string());
    }
}

/// `from_poll` marks the background loop (vs. a user-initiated refresh).
async fn fetch_usage(app: &AppHandle, from_poll: bool) {
    let generation = app.state::<SessionGeneration>().0.load(Ordering::SeqCst);
    let _ = app.emit_to("main", "codex-refresh", ());
    // The payload tells the Antigravity reader whether a person asked for this
    // refresh; background polls reuse its last reading for a few minutes.
    let _ = app.emit_to("main", "antigravity-refresh", !from_poll);
    let claude = match app.get_webview_window("claude") {
        Some(w) => w,
        None => return,
    };

    let url = match Url::parse(CLAUDE_BASE) {
        Ok(u) => u,
        Err(_) => return,
    };

    // cookies_for_url is synchronous and deadlocks the WebView2 thread on Windows
    // when called from a sync context — wrap in spawn_blocking to be safe.
    let cookies_result = tokio::task::spawn_blocking(move || claude.cookies_for_url(url)).await;
    let cookies = match cookies_result {
        Ok(Ok(c)) => c,
        Ok(Err(e)) => {
            emit_status(app, "error", Some(format!("cookies_for_url failed: {}", e)));
            return;
        }
        Err(join_err) => {
            emit_status(
                app,
                "error",
                Some(format!("spawn_blocking join error: {}", join_err)),
            );
            return;
        }
    };

    if cookies.is_empty() {
        // No session at all (or webview not ready yet).
        handle_auth_failure(
            app,
            from_poll,
            "Sign in to claude.ai to start tracking usage.".into(),
        );
        return;
    }

    let cookie_header = cookies
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect::<Vec<_>>()
        .join("; ");

    // Org ID: lastActiveOrg cookie (unless the API already refused that
    // value) → last known-good value → API discovery.
    let known_org = {
        let cookie_org = cookies
            .iter()
            .find(|c| c.name() == "lastActiveOrg")
            .map(|c| c.value().to_string())
            .filter(|v| is_valid_org_id(v));
        match app.state::<OrgState>().0.lock() {
            Ok(org) => cookie_org
                .filter(|v| org.rejected.as_deref() != Some(v.as_str()))
                .or_else(|| org.cached.clone()),
            Err(_) => cookie_org,
        }
    };
    let org_id = match known_org {
        Some(id) => id,
        None => match discover_org_id(&cookie_header).await {
            OrgLookup::Found(id) => id,
            OrgLookup::AuthFailure(msg) => {
                handle_auth_failure(app, from_poll, msg);
                return;
            }
            OrgLookup::Error(msg) => {
                emit_status(app, "error", Some(msg));
                return;
            }
        },
    };

    let api_url = format!("https://claude.ai/api/organizations/{}/usage", org_id);

    let usage_request = http_client()
        .get(&api_url)
        .header("Cookie", &cookie_header)
        .header("Accept", "application/json")
        .send();
    let (result, account) = tokio::join!(
        usage_request,
        claude_account::read(http_client(), &cookie_header, &org_id)
    );

    match result {
        Ok(r) => {
            let status = r.status();
            if status.is_success() {
                match r.json::<serde_json::Value>().await {
                    Ok(json) => {
                        if app.state::<SessionGeneration>().0.load(Ordering::SeqCst) != generation {
                            return;
                        }
                        app.state::<LoginFailures>().0.store(0, Ordering::SeqCst);
                        if let Ok(mut org) = app.state::<OrgState>().0.lock() {
                            org.cached = Some(org_id.clone());
                            // The org works (again) — e.g. re-added to a team.
                            if org.rejected.as_deref() == Some(org_id.as_str()) {
                                org.rejected = None;
                            }
                        }
                        let windows = snapshot::claude_windows(&json);
                        let identity = account
                            .as_ref()
                            .and_then(|a| a.email())
                            .map(|email| format!("{org_id}:{email}"));
                        history::record("claude", identity.as_deref(), &windows, now_ms());
                        snapshot::record_ok(
                            snapshot::Provider::Claude,
                            windows,
                            account.as_ref().and_then(|a| a.plan()),
                            snapshot::claude_extra_usage(&json),
                            now_ms(),
                        );
                        let _ = app.emit(
                            "usage-update",
                            UsageEvent {
                                ts: now_ms(),
                                data: json,
                                account,
                            },
                        );
                        emit_status(app, "logged_in", None);
                    }
                    Err(e) => {
                        emit_status(app, "error", Some(format!("json parse: {}", e)));
                    }
                }
            } else if status == 401 || status == 403 {
                if is_api_auth_response(&r) {
                    // Might be a stale org (seat revoked, account switched)
                    // rather than a dead session — the next poll rediscovers
                    // and either recovers or confirms the sign-out.
                    reject_org_id(app, &org_id);
                    handle_auth_failure(app, from_poll, format!("HTTP {} — sign in again", status));
                } else {
                    emit_status(app, "error", Some(format!("HTTP {} (challenge)", status)));
                }
            } else {
                if status == 404 {
                    reject_org_id(app, &org_id);
                }
                emit_status(app, "error", Some(format!("HTTP {}", status)));
            }
        }
        Err(e) => {
            emit_status(app, "error", Some(network_error(e)));
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn certificates_are_checked_by_windows() {
        // A list compiled into the program would keep trusting an authority
        // that Windows has dropped.
        assert!(!include_str!("../Cargo.lock").contains("\"webpki-roots\""));
        http_client();
    }

    #[test]
    fn network_errors_do_not_name_the_organization() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let url = format!("http://{address}/api/organizations/0a1b-2c3d/usage");
        std::thread::spawn(move || drop(server.accept()));
        let request = async { http_client().get(url).send().await };
        let error = tauri::async_runtime::block_on(request).unwrap_err();
        assert!(error.to_string().contains("0a1b-2c3d"));
        let message = network_error(error);
        assert!(message.starts_with("network: ") && !message.contains("0a1b-2c3d"));
    }
}
