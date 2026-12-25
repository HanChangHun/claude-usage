//! Reads the claude.ai quota with the login of the hidden claude.ai window.
//! `lib.rs` owns that window and shows what comes back.

use crate::now_ms;
use reqwest::{header::CONTENT_TYPE, Response, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    sync::{Mutex, MutexGuard, OnceLock},
    time::Duration,
};
use tauri::{webview::Cookie, AppHandle, Manager, WebviewWindow};
use url::Url;

pub const BASE: &str = "https://claude.ai/";

// Surface the claude.ai sign-in window only after this many consecutive
// auth-looking failures. Avoids spurious pop-ups when WebView2 is still
// loading on startup, or during transient network/401 blips.
const LOGIN_FAIL_THRESHOLD: u32 = 3;

// Never auto-open the sign-in window more often than this — whether from
// repeated failure streaks (a false logged-out detection resets the streak
// on the next success) or from one long streak while the user stays
// signed out. Bounds how often the app can steal focus.
const LOGIN_POPUP_COOLDOWN_MS: i64 = 6 * 60 * 60 * 1000;

// The email and plan hardly ever change, so one answer serves for an hour.
const ACCOUNT_MAX_AGE_MS: i64 = 60 * 60 * 1000;

/// Why a read failed. Only `Auth` counts towards showing the sign-in window.
#[derive(Debug, PartialEq)]
pub enum Failure {
    Auth(String),
    Other(String),
}

pub struct Reading {
    pub usage: Value,
    pub account: Option<Account>,
}

#[derive(Serialize, Clone)]
pub struct Account {
    email: Option<String>,
    plan: Option<String>,
    #[serde(skip)]
    org: String,
    #[serde(skip)]
    asked_ms: i64,
}

impl Account {
    /// The plan only; the email never leaves the widget's memory.
    pub fn plan(&self) -> Option<String> {
        self.plan.clone()
    }

    /// Tells logins apart in the usage history, which does not store it.
    pub fn identity(&self) -> Option<String> {
        Some(format!("{}:{}", self.org, self.email.as_ref()?))
    }
}

/// What one read has to know about the ones before it.
#[derive(Default)]
pub struct Session {
    /// Goes up when the login may have changed. An answer to an older read is
    /// dropped.
    generation: u64,
    /// Background reads in a row that looked like a sign-out.
    failures: u32,
    /// When the sign-in window was last surfaced, by any path (unix ms, 0 = never).
    last_popup_ms: i64,
    /// The last org that worked, so a missing/expired `lastActiveOrg` cookie
    /// doesn't read as a sign-out while the session is still valid.
    org: Option<String>,
    /// An org the API refused, so a stale cookie can't keep steering polls
    /// back to it.
    rejected: Option<String>,
    /// The last account answer. It stands in for a failed request, which would
    /// otherwise look like another login in the usage history.
    account: Option<Account>,
}

impl Session {
    /// Every path that surfaces the sign-in window arms the auto-popup
    /// cooldown, so the poll loop won't steal focus again right after the user
    /// saw (and possibly dismissed) it.
    pub fn window_shown(&mut self) {
        self.last_popup_ms = now_ms();
    }

    /// The user has probably just signed in, perhaps as another member of the
    /// same org: give the new session a fresh streak and ask who it is.
    pub fn window_closed(&mut self) {
        self.generation += 1;
        self.failures = 0;
        self.account = None;
    }

    /// Forget the org state and pre-arm the failure streak past the threshold
    /// so the very next poll reports logged_out honestly instead of staying
    /// quiet below the threshold.
    pub fn signed_out(&mut self) {
        *self = Session {
            generation: self.generation + 1,
            failures: LOGIN_FAIL_THRESHOLD + 1,
            last_popup_ms: self.last_popup_ms,
            ..Session::default()
        };
    }

    /// Counts a read that looks like a sign-out. Could be a real one, but also
    /// fires on startup before WebView2 has loaded claude.ai, or on a challenge
    /// page misread. Returns whether to tell the user, and whether to surface
    /// the sign-in window.
    pub fn auth_failed(&mut self, from_poll: bool, now: i64) -> (bool, bool) {
        // Only poll failures count toward the threshold — user-initiated
        // refreshes can arrive in a burst and would collapse the "consecutive
        // failures over time" window to zero.
        if from_poll {
            self.failures += 1;
        }
        let signed_out = self.failures >= LOGIN_FAIL_THRESHOLD;
        let cooled_down = now - self.last_popup_ms >= LOGIN_POPUP_COOLDOWN_MS;
        // Background polls stay quiet below the threshold (transient blip),
        // but a deliberate user refresh always gets an honest answer.
        (
            !from_poll || signed_out,
            from_poll && signed_out && cooled_down,
        )
    }

    /// lastActiveOrg cookie (unless the API already refused that value) →
    /// last known-good value.
    fn known_org(&self, cookie: Option<&str>) -> Option<String> {
        cookie
            .filter(|v| is_valid_org_id(v) && self.rejected.as_deref() != Some(*v))
            .map(str::to_owned)
            .or_else(|| self.org.clone())
    }

    fn accept(&mut self, org: &str, account: Option<Account>) {
        self.failures = 0;
        self.org = Some(org.to_owned());
        self.account = account;
        // The org works (again) — e.g. re-added to a team.
        if self.rejected.as_deref() == Some(org) {
            self.rejected = None;
        }
    }

    /// Pinned so the stale `lastActiveOrg` cookie can't steer the next poll
    /// back — discovery will find the right org instead, or confirm the
    /// sign-out.
    fn reject(&mut self, org: &str) {
        self.org = None;
        self.rejected = Some(org.to_owned());
    }
}

fn lock(session: &Mutex<Session>) -> MutexGuard<'_, Session> {
    session.lock().unwrap_or_else(|e| e.into_inner())
}

/// `lib.rs` manages the session as app state before the first read.
pub fn session(app: &AppHandle) -> MutexGuard<'_, Session> {
    lock(app.state::<Mutex<Session>>().inner())
}

/// Deadlocks the WebView2 thread on Windows when called on the main thread.
fn cookies(window: &WebviewWindow) -> tauri::Result<Vec<Cookie<'static>>> {
    window.cookies_for_url(Url::parse(BASE).expect("valid address"))
}

/// The logout page ends the session on the server. If it does not load, the
/// session cookie would stay, so this removes it here a little later.
pub fn forget_login(app: AppHandle, window: WebviewWindow) {
    std::thread::spawn(move || {
        let old = cookies(&window).unwrap_or_default();
        std::thread::sleep(Duration::from_secs(5));
        for cookie in leftovers(&old, cookies(&window).unwrap_or_default()) {
            let _ = window.delete_cookie(cookie);
        }
        // A refresh in the meantime may have used the old login once more, for
        // example because the window was closed: ask again without it.
        session(&app).signed_out();
        crate::trigger_fetch(app);
    });
}

/// The cookies of the old login that are still there. New ones may belong to
/// the next sign-in, and Cloudflare's (`cf_clearance`, `__cf_bm`) to the
/// browser; the sign-in page needs both.
fn leftovers(old: &[Cookie<'_>], now: Vec<Cookie<'static>>) -> Vec<Cookie<'static>> {
    now.into_iter()
        .filter(|c| old.iter().any(|o| o.name_value() == c.name_value()))
        .filter(|c| !c.name().trim_start_matches('_').starts_with("cf"))
        .flat_map(|c| {
            // WebView2 deletes only on an exact match, and a cookie for the
            // whole domain has a leading dot there. wry drops one, so add two.
            let mut whole_domain = c.clone();
            whole_domain.set_domain(format!("..{}", c.domain().unwrap_or_default()));
            [c, whole_domain]
        })
        .collect()
}

/// `None` when the login changed while the answer was under way: it says
/// nothing about the next one.
pub async fn read(app: &AppHandle) -> Result<Option<Reading>, Failure> {
    let Some(window) = app.get_webview_window("claude") else {
        return Ok(None);
    };
    let generation = session(app).generation;
    let (cookies, visible) =
        tokio::task::spawn_blocking(move || (cookies(&window), window.is_visible()))
            .await
            .map_err(|e| Failure::Other(format!("spawn_blocking join error: {e}")))?;
    let cookies = cookies.map_err(|e| Failure::Other(format!("cookies_for_url failed: {e}")))?;
    if visible.unwrap_or(false) {
        // The login can change at any time while the window is open.
        session(app).account = None;
    }
    let session = app.state::<Mutex<Session>>();
    fetch(BASE, &cookies, session.inner(), generation).await
}

async fn fetch(
    base: &str,
    cookies: &[Cookie<'_>],
    session: &Mutex<Session>,
    generation: u64,
) -> Result<Option<Reading>, Failure> {
    if cookies.is_empty() {
        // No session at all (or webview not ready yet).
        return Err(Failure::Auth(
            "Sign in to claude.ai to start tracking usage.".into(),
        ));
    }
    let header = cookies
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect::<Vec<_>>()
        .join("; ");
    let cookie_org = cookies.iter().find(|c| c.name() == "lastActiveOrg");
    let known = lock(session).known_org(cookie_org.map(|c| c.value()));
    let org = match known {
        Some(org) => org,
        // Keeps working when the cookie is missing/expired but the session
        // is still valid, and doubles as a real auth check.
        None => pick_org(&json(send(base, "api/organizations", &header).await?).await?)?,
    };

    let stored = lock(session).account.clone().filter(|a| a.org == org);
    let account = async {
        match stored {
            Some(a) if now_ms() - a.asked_ms < ACCOUNT_MAX_AGE_MS => Some(a),
            _ => read_account(base, &org, &header).await.or(stored),
        }
    };
    let path = format!("api/organizations/{org}/usage");
    let (response, account) = tokio::join!(send(base, &path, &header), account);
    let response = response?;
    let missing = response.status() == StatusCode::NOT_FOUND;
    let usage = json(response).await;

    let mut session = lock(session);
    if session.generation != generation {
        return Ok(None);
    }
    if missing || matches!(usage, Err(Failure::Auth(_))) {
        // Might be a stale org (seat revoked, account switched) rather than a
        // dead session — the next poll rediscovers and either recovers or
        // confirms the sign-out.
        session.reject(&org);
    }
    let usage = usage?;
    session.accept(&org, account.clone());
    Ok(Some(Reading { usage, account }))
}

// ---------- requests ----------

/// Mirror the embedded WebView2's UA so the API sees the same client as the
/// sign-in webview; obviously non-browser agents get challenged more often.
/// WebView2 updates itself and names only its major version.
fn user_agent() -> String {
    let version = tauri::webview_version().unwrap_or_default();
    let major = version.split('.').next().filter(|v| !v.is_empty());
    let major = major.unwrap_or("159");
    format!(
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
         (KHTML, like Gecko) Chrome/{major}.0.0.0 Safari/537.36 Edg/{major}.0.0.0"
    )
}

fn http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        // reqwest leaves the choice of the crypto library to the app and panics
        // when there is none. An error only means that the updater was first.
        let _ = rustls::crypto::ring::default_provider().install_default();
        reqwest::Client::builder()
            .user_agent(user_agent())
            .connect_timeout(Duration::from_secs(10))
            // Without a timeout, one request left half-open by e.g. a
            // sleep/resume cycle would wedge the poll loop forever.
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

async fn send(base: &str, path: &str, cookies: &str) -> Result<Response, Failure> {
    http_client()
        .get(format!("{base}{path}"))
        .header("Cookie", cookies)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| failed("network", e))
}

async fn json(response: Response) -> Result<Value, Failure> {
    let json = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains("json"));
    check(response.status(), json)?;
    response.json().await.map_err(|e| failed("json parse", e))
}

/// The address holds the organization ID, and the local API returns this text
/// to scripts and agents.
fn failed(what: &str, e: reqwest::Error) -> Failure {
    Failure::Other(format!("{what}: {}", e.without_url()))
}

/// A 401/403 is a real sign-out only when it comes from the claude.ai API
/// itself (JSON body). An HTML body is an intermediary challenge page —
/// a transient error, not a reason to pop the sign-in window.
fn check(status: StatusCode, json: bool) -> Result<(), Failure> {
    let refused = status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN;
    if status.is_success() {
        Ok(())
    } else if refused && json {
        Err(Failure::Auth(format!("HTTP {status} — sign in again")))
    } else if refused {
        Err(Failure::Other(format!("HTTP {status} (challenge)")))
    } else {
        Err(Failure::Other(format!("HTTP {status}")))
    }
}

/// Org IDs are UUIDs. Anything else is a corrupt (or planted) value —
/// don't let it steer the authenticated request to an arbitrary path.
fn is_valid_org_id(v: &str) -> bool {
    !v.is_empty() && v.len() <= 40 && v.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// The org this account chats under, or else the first one.
fn pick_org(answer: &Value) -> Result<String, Failure> {
    let Some(orgs) = answer.as_array() else {
        return Err(Failure::Other("unexpected organizations response".into()));
    };
    let chats = |org: &&Value| {
        org["capabilities"]
            .as_array()
            .is_some_and(|all| all.iter().any(|v| v == "chat"))
    };
    orgs.iter()
        .find(chats)
        .or(orgs.first())
        .and_then(|org| org["uuid"].as_str())
        .filter(|id| is_valid_org_id(id))
        .map(str::to_owned)
        .ok_or_else(|| Failure::Auth("No organization on this session — sign in again.".into()))
}

#[derive(Deserialize)]
struct Profile {
    email_address: Option<String>,
    #[serde(default)]
    memberships: Vec<Membership>,
}

#[derive(Deserialize)]
struct Membership {
    organization: Organization,
}

#[derive(Deserialize)]
struct Organization {
    uuid: String,
    plan_display_name: Option<String>,
    analytics_subscription_plan: Option<String>,
}

/// Email and plan. The quota is worth showing without them, so it does not
/// wait long and does not report why there is no answer.
async fn read_account(base: &str, org: &str, cookies: &str) -> Option<Account> {
    let answer = async { json(send(base, "api/account", cookies).await?).await };
    let answer = tokio::time::timeout(Duration::from_secs(10), answer).await;
    let profile: Profile = serde_json::from_value(answer.ok()?.ok()?).ok()?;
    let plan = profile
        .memberships
        .into_iter()
        .find(|membership| membership.organization.uuid == org)
        .and_then(|membership| {
            let org = membership.organization;
            org.plan_display_name.or(org.analytics_subscription_plan)
        });
    Some(Account {
        email: profile.email_address,
        plan,
        org: org.to_owned(),
        asked_ms: now_ms(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::Arc,
    };

    const OK: &str = "200 OK";
    const ACCOUNT: &str = r#"{"email_address": "me@example.com", "memberships": [
        {"organization": {"uuid": "0b", "plan_display_name": "Max"}}]}"#;

    /// Stands in for claude.ai. Returns its address and the paths asked for.
    fn serve(
        answer: fn(&str) -> (&'static str, &'static str),
    ) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = asked.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut head = [0; 4096];
                let n = stream.read(&mut head).unwrap_or(0);
                let head = String::from_utf8_lossy(&head[..n]).into_owned();
                let path = head.split(' ').nth(1).unwrap_or_default().to_owned();
                let (status, body) = answer(&path);
                log.lock().unwrap().push(path);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n\
                     Connection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (base, asked)
    }

    fn read(
        base: &str,
        session: &Mutex<Session>,
        generation: u64,
    ) -> Result<Option<Reading>, Failure> {
        let cookies = [
            Cookie::new("sessionKey", "secret"),
            Cookie::new("lastActiveOrg", "0a"),
        ];
        tauri::async_runtime::block_on(fetch(base, &cookies, session, generation))
    }

    #[test]
    fn only_a_refusal_by_the_api_is_a_sign_out() {
        let fail = |status, json| check(StatusCode::from_u16(status).unwrap(), json).unwrap_err();
        assert_eq!(check(StatusCode::OK, false), Ok(()));
        assert_eq!(
            fail(401, true),
            Failure::Auth("HTTP 401 Unauthorized — sign in again".into())
        );
        assert_eq!(
            fail(403, false),
            Failure::Other("HTTP 403 Forbidden (challenge)".into())
        );
        assert_eq!(fail(404, true), Failure::Other("HTTP 404 Not Found".into()));
    }

    #[test]
    fn picks_the_org_of_the_chat() {
        let team = json!({"uuid": "0a", "capabilities": ["api"]});
        let chat = json!({"uuid": "0b", "capabilities": ["api", "chat"]});
        assert_eq!(pick_org(&json!([team, chat])), Ok("0b".into()));
        assert_eq!(pick_org(&json!([team])), Ok("0a".into()));
        // An ID goes into the address of the next request.
        for none in [json!([]), json!([{"uuid": "../../logout"}])] {
            assert!(matches!(pick_org(&none), Err(Failure::Auth(_))));
        }
        assert!(matches!(pick_org(&json!({})), Err(Failure::Other(_))));
    }

    #[test]
    fn a_refused_org_is_looked_up_again() {
        let (base, asked) = serve(|path| match path {
            "/api/organizations" => (OK, r#"[{"uuid": "0b"}]"#),
            "/api/organizations/0b/usage" => (OK, r#"{"limits": []}"#),
            "/api/account" => (OK, ACCOUNT),
            _ => ("403 Forbidden", "{}"),
        });
        let session = Mutex::new(Session::default());
        // It worked a moment ago. Its plan is not the plan of the next one.
        let account = Account {
            email: Some("me@example.com".into()),
            plan: Some("Pro".into()),
            org: "0a".into(),
            asked_ms: now_ms(),
        };
        lock(&session).accept("0a", Some(account));
        assert!(matches!(read(&base, &session, 0), Err(Failure::Auth(_))));
        for _ in 0..2 {
            let reading = read(&base, &session, 0).unwrap().unwrap();
            let account = reading.account.unwrap();
            assert_eq!(account.identity().as_deref(), Some("0b:me@example.com"));
            assert_eq!(account.plan().as_deref(), Some("Max"));
        }
        let asked = asked.lock().unwrap();
        let count = |path: &str| asked.iter().filter(|p| *p == path).count();
        assert_eq!(count("/api/organizations/0a/usage"), 1);
        assert_eq!(count("/api/organizations"), 1);
        assert_eq!(count("/api/organizations/0b/usage"), 2);
    }

    #[test]
    fn a_failed_account_request_does_not_look_like_another_login() {
        let session = Mutex::new(Session::default());
        let identity = |base: &str, generation| {
            let reading = read(base, &session, generation).unwrap().unwrap();
            reading.account.and_then(|a| a.identity())
        };
        let (good, asked) = serve(|path| match path {
            "/api/account" => (OK, ACCOUNT),
            _ => (OK, "{}"),
        });
        let me = identity(&good, 0);
        assert_eq!(me.as_deref(), Some("0a:me@example.com"));
        assert_eq!(identity(&good, 0), me);
        let count = |path: &str| asked.lock().unwrap().iter().filter(|p| *p == path).count();
        assert_eq!(count("/api/organizations/0a/usage"), 2);
        assert_eq!(count("/api/account"), 1);

        // An hour later it is asked for again, this time without an answer.
        let (broken, asked) = serve(|path| match path {
            "/api/account" => ("503 Service Unavailable", "{}"),
            _ => (OK, "{}"),
        });
        lock(&session).account.as_mut().unwrap().asked_ms -= ACCOUNT_MAX_AGE_MS;
        assert_eq!(identity(&broken, 0), me);
        assert!(asked.lock().unwrap().iter().any(|p| p == "/api/account"));

        // Somebody else may have signed in.
        lock(&session).window_closed();
        assert_eq!(identity(&broken, 1), None);
    }

    #[test]
    fn an_answer_from_before_the_sign_out_changes_nothing() {
        for answer in [|_: &str| (OK, "{}"), |_: &str| ("403 Forbidden", "{}")] {
            let (base, _) = serve(answer);
            let mut session = Session::default();
            session.signed_out();
            let session = Mutex::new(session);
            assert!(matches!(read(&base, &session, 0), Ok(None)));
            let session = lock(&session);
            assert!(session.org.is_none() && session.rejected.is_none());
            assert_eq!(session.failures, LOGIN_FAIL_THRESHOLD + 1);
        }
    }

    #[test]
    fn sign_out_removes_what_is_left_of_the_old_login() {
        let cookie = |name: &'static str, value: &'static str| {
            Cookie::build((name, value)).domain(".claude.ai").build()
        };
        let old = [
            cookie("sessionKey", "old"),
            cookie("step", "1"),
            cookie("__cf_bm", "1"),
        ];
        let mut session = cookie("sessionKey", "old");
        session.set_secure(true);
        let now = vec![
            session,
            cookie("step", "2"),
            cookie("__cf_bm", "1"),
            cookie("new", "1"),
        ];
        let left = leftovers(&old, now);
        let left: Vec<_> = left.iter().map(|c| (c.name(), c.domain())).collect();
        assert_eq!(
            left,
            [
                ("sessionKey", Some("claude.ai")),
                ("sessionKey", Some(".claude.ai"))
            ]
        );
    }

    #[test]
    fn the_sign_in_window_comes_up_on_the_third_failed_poll() {
        let now = 1_800_000_000_000;
        let mut session = Session::default();
        assert_eq!(session.auth_failed(true, now), (false, false));
        // A refresh by hand is answered, but does not count.
        assert_eq!(session.auth_failed(false, now), (true, false));
        assert_eq!(session.auth_failed(true, now), (false, false));
        assert_eq!(session.auth_failed(true, now), (true, true));
        session.last_popup_ms = now;
        let later = now + LOGIN_POPUP_COOLDOWN_MS;
        assert_eq!(session.auth_failed(true, later - 1), (true, false));
        assert_eq!(session.auth_failed(true, later), (true, true));
        session.accept("0a", None);
        assert_eq!(session.auth_failed(true, later), (false, false));
        session.signed_out();
        assert_eq!(session.auth_failed(true, now + 1), (true, false));
    }

    #[test]
    fn certificates_are_checked_by_windows() {
        // A list compiled into the program would keep trusting an authority
        // that Windows has dropped.
        assert!(!include_str!("../Cargo.lock").contains("\"webpki-roots\""));
        http_client();
    }

    #[test]
    fn errors_do_not_name_the_org() {
        let (not_json, _) = serve(|_| (OK, "<html>"));
        let silent = TcpListener::bind("127.0.0.1:0").unwrap();
        let silent_base = format!("http://{}/", silent.local_addr().unwrap());
        std::thread::spawn(move || silent.incoming().for_each(drop));
        for (base, start) in [(silent_base, "network: "), (not_json, "json parse: ")] {
            let session = Mutex::new(Session::default());
            let Err(Failure::Other(message)) = read(&base, &session, 0) else {
                panic!("expected an error");
            };
            assert!(message.starts_with(start), "{message}");
            assert!(!message.contains("organizations"), "{message}");
        }
    }
}
