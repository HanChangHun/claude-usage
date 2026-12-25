//! In-memory, machine-readable copy of the quota the widget shows, shared by
//! the opt-in local API and the CLI. The page gets the same rows, so an agent
//! sees what the widget shows. Account emails are deliberately never stored
//! here.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicI64, Ordering},
        Mutex, OnceLock,
    },
};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Claude,
    Codex,
    Antigravity,
}

impl Provider {
    pub const ALL: [Provider; 3] = [Provider::Claude, Provider::Codex, Provider::Antigravity];

    pub fn key(self) -> &'static str {
        match self {
            Provider::Claude => "claude",
            Provider::Codex => "codex",
            Provider::Antigravity => "antigravity",
        }
    }

    pub fn parse(value: &str) -> Option<Provider> {
        Provider::ALL
            .into_iter()
            .find(|p| p.key().eq_ignore_ascii_case(value.trim()))
    }

    /// The place in arrays with one entry per provider, as in `ALL`.
    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Tracked, but no answer yet.
    Pending,
    Ok,
    /// The last attempt failed; `windows` keeps the last good rows.
    Error,
    LoggedOut,
    /// Not enabled in the widget's Settings.
    Disabled,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Window {
    pub id: String,
    pub label: String,
    pub used_percent: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_minutes: Option<u64>,
    pub resets_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ExtraUsage {
    pub enabled: bool,
    pub used_usd: f64,
    /// `None` when claude.ai reports no monthly limit.
    pub monthly_limit_usd: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProviderState {
    pub status: Status,
    pub message: Option<String>,
    pub plan: Option<String>,
    pub windows: Vec<Window>,
    pub extra_usage: Option<ExtraUsage>,
    /// Last successful read (unix ms).
    pub updated_at_ms: Option<i64>,
    /// Last attempt, successful or not (unix ms).
    pub checked_at_ms: Option<i64>,
}

impl ProviderState {
    fn new(status: Status) -> Self {
        ProviderState {
            status,
            message: None,
            plan: None,
            windows: Vec::new(),
            extra_usage: None,
            updated_at_ms: None,
            checked_at_ms: None,
        }
    }

    fn apply_ok(
        &mut self,
        windows: Vec<Window>,
        plan: Option<String>,
        extra_usage: Option<ExtraUsage>,
        now_ms: i64,
    ) {
        if self.status == Status::Disabled {
            return;
        }
        self.status = Status::Ok;
        self.message = None;
        self.plan = plan;
        self.windows = windows;
        self.extra_usage = extra_usage;
        self.updated_at_ms = Some(now_ms);
        self.checked_at_ms = Some(now_ms);
    }

    /// A sign-out drops the old rows (the next account may be a different
    /// one); a transient error keeps them, flagged by status and age.
    fn apply_failure(&mut self, status: Status, message: String, now_ms: i64) {
        if self.status == Status::Disabled {
            return;
        }
        self.status = status;
        self.message = Some(message);
        self.checked_at_ms = Some(now_ms);
        if status == Status::LoggedOut {
            self.plan = None;
            self.windows.clear();
            self.extra_usage = None;
            self.updated_at_ms = None;
        }
    }

    fn apply_tracked(&mut self, tracked: bool) {
        if !tracked {
            *self = ProviderState::new(Status::Disabled);
        } else if self.status == Status::Disabled {
            *self = ProviderState::new(Status::Pending);
        }
    }
}

fn store() -> &'static Mutex<[ProviderState; 3]> {
    static STORE: OnceLock<Mutex<[ProviderState; 3]>> = OnceLock::new();
    // Claude is always tracked; the optional providers report in once the
    // frontend has read their Settings toggles.
    STORE.get_or_init(|| {
        Mutex::new([
            ProviderState::new(Status::Pending),
            ProviderState::new(Status::Disabled),
            ProviderState::new(Status::Disabled),
        ])
    })
}

fn update(provider: Provider, f: impl FnOnce(&mut ProviderState)) {
    if let Ok(mut all) = store().lock() {
        f(&mut all[provider.index()]);
    }
}

pub fn current() -> [ProviderState; 3] {
    store().lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn state(provider: Provider) -> ProviderState {
    let all = store().lock().unwrap_or_else(|e| e.into_inner());
    all[provider.index()].clone()
}

/// When each provider last answered a refresh: with new rows, a reading used
/// again, or an error. `checked_at_ms` cannot tell, because a reading that is
/// used again keeps its own time.
static ANSWERED_MS: [AtomicI64; 3] = [const { AtomicI64::new(0) }; 3];

pub fn mark_answered(provider: Provider, now_ms: i64) {
    ANSWERED_MS[provider.index()].store(now_ms, Ordering::SeqCst);
}

pub fn answered_since(provider: Provider, ms: i64) -> bool {
    ANSWERED_MS[provider.index()].load(Ordering::SeqCst) >= ms
}

pub fn record_ok(
    provider: Provider,
    windows: Vec<Window>,
    plan: Option<String>,
    extra_usage: Option<ExtraUsage>,
    now_ms: i64,
) {
    update(provider, |s| s.apply_ok(windows, plan, extra_usage, now_ms));
}

pub fn record_failure(provider: Provider, status: Status, message: String, now_ms: i64) {
    update(provider, |s| s.apply_failure(status, message, now_ms));
}

/// Mirrors the widget's Settings toggle for an optional provider.
pub fn set_tracked(provider: Provider, tracked: bool) {
    if provider == Provider::Codex && !tracked {
        codex_accounts()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .sync(Vec::new());
    }
    update(provider, |s| s.apply_tracked(tracked));
}

// Account bindings never serialize. Home/auth-file metadata is an invalidation
// key only; the public map contains stable configured IDs and safe quota views.
#[derive(Clone, PartialEq)]
pub struct CodexBinding {
    pub id: String,
    pub home: String,
    pub identity: String,
    pub initial: Status,
}

struct CodexAccount {
    binding: CodexBinding,
    /// New for every binding, so an answer for an earlier one is not accepted.
    serial: u64,
    state: ProviderState,
}

#[derive(Default)]
struct CodexAccounts {
    serial: u64,
    entries: BTreeMap<String, CodexAccount>,
}

impl CodexAccounts {
    fn sync(&mut self, bindings: Vec<CodexBinding>) {
        let mut old = std::mem::take(&mut self.entries);
        for binding in bindings {
            let id = binding.id.clone();
            let prior = old.remove(&id).filter(|a| a.binding == binding);
            let account = prior.unwrap_or_else(|| {
                self.serial += 1;
                CodexAccount {
                    state: ProviderState::new(binding.initial),
                    serial: self.serial,
                    binding,
                }
            });
            self.entries.insert(id, account);
        }
    }

    fn ticket(&self, id: &str, home: &str) -> Option<u64> {
        let account = self.entries.get(id)?;
        (account.binding.home == home.trim() && account.binding.initial == Status::Pending)
            .then_some(account.serial)
    }

    fn finish(&mut self, id: &str, serial: u64, state: ProviderState) -> bool {
        match self.entries.get_mut(id) {
            Some(account) if account.serial == serial => {
                account.state = state;
                true
            }
            _ => false,
        }
    }

    fn personal(&self) -> ProviderState {
        self.entries
            .get("personal")
            .map(|a| a.state.clone())
            .unwrap_or_else(|| ProviderState::new(Status::Pending))
    }
}

fn codex_accounts() -> &'static Mutex<CodexAccounts> {
    static ACCOUNTS: OnceLock<Mutex<CodexAccounts>> = OnceLock::new();
    ACCOUNTS.get_or_init(|| Mutex::new(CodexAccounts::default()))
}

pub fn sync_codex_accounts(bindings: Vec<CodexBinding>) {
    let mut accounts = codex_accounts().lock().unwrap_or_else(|e| e.into_inner());
    accounts.sync(bindings);
    update(Provider::Codex, |s| *s = accounts.personal());
}

pub fn codex_ticket(id: &str, home: &str) -> Option<u64> {
    codex_accounts()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .ticket(id, home)
}

pub fn finish_codex(
    id: &str,
    serial: u64,
    windows: Vec<Window>,
    plan: Option<String>,
    status: Status,
    now: i64,
) -> bool {
    let mut accounts = codex_accounts().lock().unwrap_or_else(|e| e.into_inner());
    let mut state = ProviderState::new(Status::Pending);
    if status == Status::Ok {
        state.apply_ok(windows, plan, None, now);
    } else {
        state.apply_failure(
            status,
            "Codex usage unavailable; check the widget login and refresh.".into(),
            now,
        );
    }
    let accepted = accounts.finish(id, serial, state);
    if accepted {
        update(Provider::Codex, |s| *s = accounts.personal());
    }
    accepted
}

pub fn usage_view(now_ms: i64) -> SnapshotView {
    let accounts = codex_accounts().lock().unwrap_or_else(|e| e.into_inner());
    let mut states = current();
    states[Provider::Codex.index()] = accounts.personal();
    let mut result = view(&states, now_ms);
    result.codex_accounts = accounts
        .entries
        .iter()
        .map(|(id, a)| (id.clone(), provider_view(&a.state, now_ms)))
        .collect();
    result
}

// ---------- time helpers ----------

pub fn rfc3339_from_ms(ms: i64) -> Option<String> {
    OffsetDateTime::from_unix_timestamp(ms.div_euclid(1000))
        .ok()?
        .format(&Rfc3339)
        .ok()
}

pub fn parse_rfc3339_ms(value: &str) -> Option<i64> {
    let t = OffsetDateTime::parse(value.trim(), &Rfc3339).ok()?;
    i64::try_from(t.unix_timestamp_nanos() / 1_000_000).ok()
}

// ---------- normalization ----------

fn slug(value: &str) -> String {
    let mut out = String::new();
    for c in value.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    out.trim_end_matches('_').to_string()
}

fn non_empty(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// One entry of the `limits` array. A scoped entry carries the model name
/// (e.g. "Fable", "Opus"), so new models show up without a code change.
fn claude_limit(limit: &Value) -> Option<Window> {
    let used = limit.get("percent")?.as_f64().filter(|v| v.is_finite())?;
    let kind = non_empty(limit.get("kind"));
    let group = non_empty(limit.get("group"));
    let model = non_empty(limit.pointer("/scope/model/display_name"));
    let surface = non_empty(limit.pointer("/scope/surface/display_name"));
    let scope_name = model.clone().or(surface);

    let label = match (kind.as_deref(), &scope_name) {
        (Some("session"), _) => "Session (5h)".to_string(),
        (Some("weekly_all"), _) => "Weekly (all models)".to_string(),
        (_, Some(name)) => format!("{name} weekly"),
        _ if group.as_deref() == Some("weekly") => "Weekly".to_string(),
        (Some(k), None) => k.to_string(),
        (None, None) => "Limit".to_string(),
    };
    let base = kind.clone().unwrap_or_else(|| "limit".into());
    let id = match (kind.as_deref(), &scope_name) {
        (Some("session") | Some("weekly_all"), _) | (_, None) => base,
        (_, Some(name)) => format!("{base}:{}", slug(name)),
    };
    let window_minutes = match kind.as_deref() {
        Some("session") => Some(300),
        Some(k) if k.contains("weekly") => Some(10_080),
        _ if group.as_deref() == Some("weekly") => Some(10_080),
        _ => None,
    };
    let model = match kind.as_deref() {
        Some("session") | Some("weekly_all") => None,
        _ => model,
    };
    Some(Window {
        id,
        label,
        used_percent: used,
        window_minutes,
        resets_at: non_empty(limit.get("resets_at")),
        model,
    })
}

const CLAUDE_LEGACY: [(&str, &str, &str, Option<&str>); 4] = [
    ("five_hour", "session", "Session (5h)", None),
    ("seven_day", "weekly_all", "Weekly", None),
    ("seven_day_opus", "weekly:opus", "Opus weekly", Some("Opus")),
    (
        "seven_day_sonnet",
        "weekly:sonnet",
        "Sonnet weekly",
        Some("Sonnet"),
    ),
];

/// Rows from a claude.ai `/usage` response: the dynamic `limits` array, or
/// the legacy top-level `five_hour` / `seven_day*` objects.
pub fn claude_windows(data: &Value) -> Vec<Window> {
    if let Some(limits) = data
        .get("limits")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
    {
        return limits.iter().filter_map(claude_limit).collect();
    }
    CLAUDE_LEGACY
        .iter()
        .filter_map(|(key, id, label, model)| {
            let v = data.get(*key)?;
            let used = v.get("utilization")?.as_f64().filter(|u| u.is_finite())?;
            Some(Window {
                id: id.to_string(),
                label: label.to_string(),
                used_percent: used,
                window_minutes: Some(if *key == "five_hour" { 300 } else { 10_080 }),
                resets_at: non_empty(v.get("resets_at")),
                model: model.map(str::to_string),
            })
        })
        .collect()
}

pub fn claude_extra_usage(data: &Value) -> Option<ExtraUsage> {
    let extra = data.get("extra_usage")?;
    if extra.get("is_enabled").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let usd = |key: &str| Some(extra.get(key)?.as_f64()? / 100.0);
    Some(ExtraUsage {
        enabled: true,
        used_usd: usd("used_credits").unwrap_or(0.0),
        monthly_limit_usd: usd("monthly_limit"),
    })
}

// ---------- serialized view ----------

#[derive(Serialize)]
pub struct WindowView {
    #[serde(flatten)]
    pub window: Window,
    pub resets_in_seconds: Option<i64>,
}

#[derive(Serialize)]
pub struct ProviderView {
    pub tracked: bool,
    pub status: Status,
    pub message: Option<String>,
    pub plan: Option<String>,
    pub updated_at: Option<String>,
    pub age_seconds: Option<i64>,
    pub windows: Vec<WindowView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra_usage: Option<ExtraUsage>,
}

#[derive(Serialize)]
pub struct Providers {
    pub claude: ProviderView,
    pub codex: ProviderView,
    pub antigravity: ProviderView,
}

#[derive(Serialize)]
pub struct SnapshotView {
    pub schema_version: u32,
    pub app_version: &'static str,
    pub generated_at: Option<String>,
    pub providers: Providers,
    pub codex_accounts: BTreeMap<String, ProviderView>,
}

pub fn provider_view(state: &ProviderState, now_ms: i64) -> ProviderView {
    ProviderView {
        tracked: state.status != Status::Disabled,
        status: state.status,
        message: state.message.clone(),
        plan: state.plan.clone(),
        updated_at: state.updated_at_ms.and_then(rfc3339_from_ms),
        age_seconds: state.updated_at_ms.map(|t| (now_ms - t).max(0) / 1000),
        windows: state
            .windows
            .iter()
            .map(|w| WindowView {
                resets_in_seconds: w
                    .resets_at
                    .as_deref()
                    .and_then(parse_rfc3339_ms)
                    .map(|t| ((t - now_ms) / 1000).max(0)),
                window: w.clone(),
            })
            .collect(),
        extra_usage: state.extra_usage.clone(),
    }
}

pub fn view(states: &[ProviderState; 3], now_ms: i64) -> SnapshotView {
    let one = |p: Provider| provider_view(&states[p.index()], now_ms);
    SnapshotView {
        schema_version: SCHEMA_VERSION,
        app_version: env!("CARGO_PKG_VERSION"),
        generated_at: rfc3339_from_ms(now_ms),
        codex_accounts: BTreeMap::from([("personal".into(), one(Provider::Codex))]),
        providers: Providers {
            claude: one(Provider::Claude),
            codex: one(Provider::Codex),
            antigravity: one(Provider::Antigravity),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_provider_has_its_place() {
        assert_eq!(Provider::ALL.map(Provider::index), [0, 1, 2]);
    }

    #[test]
    fn claude_limits_array_matches_widget_labels() {
        let data = json!({
            "limits": [
                {"kind": "session", "group": "session", "percent": 41.0, "resets_at": "2026-11-27T05:00:00.651205+00:00"},
                {"kind": "weekly_all", "group": "weekly", "percent": 63, "resets_at": "2026-12-01T00:00:00+00:00"},
                {"kind": "weekly_model", "group": "weekly", "percent": 12.5,
                 "scope": {"model": {"display_name": "Fable"}}, "resets_at": null},
                {"kind": "weekly_model", "group": "weekly", "percent": "n/a"}
            ],
            "extra_usage": {"is_enabled": true, "used_credits": 123, "monthly_limit": 5000}
        });
        let rows = claude_windows(&data);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].id, "session");
        assert_eq!(rows[0].label, "Session (5h)");
        assert_eq!(rows[0].window_minutes, Some(300));
        assert_eq!(rows[1].id, "weekly_all");
        assert_eq!(rows[1].label, "Weekly (all models)");
        assert_eq!(rows[1].model, None);
        assert_eq!(rows[2].id, "weekly_model:fable");
        assert_eq!(rows[2].label, "Fable weekly");
        assert_eq!(rows[2].model.as_deref(), Some("Fable"));
        assert_eq!(rows[2].resets_at, None);
        let extra = claude_extra_usage(&data).unwrap();
        assert!((extra.used_usd - 1.23).abs() < 1e-9);
        assert_eq!(extra.monthly_limit_usd, Some(50.0));
        let unlimited = json!({"extra_usage": {"is_enabled": true, "used_credits": 1250, "monthly_limit": null}});
        let extra = claude_extra_usage(&unlimited).unwrap();
        assert_eq!((extra.used_usd, extra.monthly_limit_usd), (12.5, None));
    }

    #[test]
    fn claude_legacy_shape_is_still_read() {
        let data = json!({
            "five_hour": {"utilization": 10.0, "resets_at": "2026-11-27T05:00:00Z"},
            "seven_day": {"utilization": 20.0},
            "seven_day_opus": {"utilization": 95.0},
            "seven_day_sonnet": null
        });
        let rows = claude_windows(&data);
        let ids: Vec<_> = rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["session", "weekly_all", "weekly:opus"]);
        assert_eq!(rows[2].model.as_deref(), Some("Opus"));
        assert!(claude_extra_usage(&data).is_none());
    }

    #[test]
    fn rfc3339_round_trip_and_offsets() {
        let ms = parse_rfc3339_ms("2026-11-27T05:00:00.651205+00:00").unwrap();
        assert_eq!(rfc3339_from_ms(ms).as_deref(), Some("2026-11-27T05:00:00Z"));
        assert_eq!(
            parse_rfc3339_ms("2026-11-27T14:00:00+09:00"),
            parse_rfc3339_ms("2026-11-27T05:00:00Z")
        );
        assert_eq!(parse_rfc3339_ms("not a date"), None);
    }

    #[test]
    fn view_reports_age_and_countdown() {
        let now = parse_rfc3339_ms("2026-11-27T04:00:00Z").unwrap();
        let mut state = ProviderState::new(Status::Ok);
        state.updated_at_ms = Some(now - 30_000);
        state.windows.push(Window {
            id: "session".into(),
            label: "Session (5h)".into(),
            used_percent: 40.0,
            window_minutes: Some(300),
            resets_at: Some("2026-11-27T05:00:00Z".into()),
            model: None,
        });
        let v = provider_view(&state, now);
        assert_eq!(v.age_seconds, Some(30));
        assert_eq!(v.windows[0].resets_in_seconds, Some(3600));
        let json = serde_json::to_value(&v).unwrap();
        assert_eq!(json["status"], "ok");
        assert_eq!(json["windows"][0]["used_percent"], 40.0);
        assert!(json.get("extra_usage").is_none());
    }

    #[test]
    fn state_transitions() {
        let row = Window {
            id: "x".into(),
            label: "x".into(),
            used_percent: 1.0,
            window_minutes: None,
            resets_at: None,
            model: None,
        };
        // Optional providers ignore results until the widget tracks them.
        let mut s = ProviderState::new(Status::Disabled);
        s.apply_ok(vec![row.clone()], None, None, 1);
        assert_eq!(s.status, Status::Disabled);
        s.apply_tracked(true);
        assert_eq!(s.status, Status::Pending);
        s.apply_ok(vec![row.clone()], Some("plus".into()), None, 1_000);
        assert_eq!(s.status, Status::Ok);
        assert_eq!(s.updated_at_ms, Some(1_000));
        // A transient error keeps the last rows and their timestamp.
        s.apply_failure(Status::Error, "network".into(), 2_000);
        assert_eq!(s.windows.len(), 1);
        assert_eq!(s.updated_at_ms, Some(1_000));
        assert_eq!(s.checked_at_ms, Some(2_000));
        // Re-enabling an already tracked provider keeps its data.
        s.apply_tracked(true);
        assert_eq!(s.windows.len(), 1);
        // A sign-out drops them.
        s.apply_failure(Status::LoggedOut, "sign in".into(), 3_000);
        assert!(s.windows.is_empty());
        assert_eq!(s.plan, None);
        assert_eq!(s.updated_at_ms, None);
        s.apply_tracked(false);
        assert_eq!(s, ProviderState::new(Status::Disabled));
    }
    fn account(id: &str, identity: &str, initial: Status) -> CodexBinding {
        CodexBinding {
            id: id.into(),
            home: identity.into(),
            identity: identity.into(),
            initial,
        }
    }

    fn quota(percent: f64) -> ProviderState {
        let mut state = ProviderState::new(Status::Pending);
        state.apply_ok(
            vec![Window {
                id: "weekly".into(),
                label: "Codex weekly".into(),
                used_percent: percent,
                window_minutes: Some(10080),
                resets_at: None,
                model: None,
            }],
            Some("team".into()),
            None,
            1000,
        );
        state
    }

    #[test]
    fn accounts_are_independent_and_legacy_is_personal() {
        let mut accounts = CodexAccounts::default();
        accounts.sync(vec![
            account("personal", "private-personal", Status::Pending),
            account("team", "private-team1", Status::Pending),
            account("mx72dtgv", "private-team2", Status::Pending),
        ]);
        for (id, home, used) in [
            ("personal", "private-personal", 91.0),
            ("team", "private-team1", 42.0),
            ("mx72dtgv", "private-team2", 7.0),
        ] {
            let ticket = accounts.ticket(id, home).unwrap();
            assert!(accounts.finish(id, ticket, quota(used)));
        }
        let states = [
            ProviderState::new(Status::Pending),
            accounts.personal(),
            ProviderState::new(Status::Disabled),
        ];
        let mut view = view(&states, 21_000);
        view.codex_accounts = accounts
            .entries
            .iter()
            .map(|(id, a)| (id.clone(), provider_view(&a.state, 21_000)))
            .collect();
        let value = serde_json::to_value(view).unwrap();
        assert_eq!(
            value["providers"]["codex"],
            value["codex_accounts"]["personal"]
        );
        assert_eq!(
            value["codex_accounts"]["mx72dtgv"]["windows"][0]["used_percent"],
            7.0
        );
        assert_eq!(value["codex_accounts"]["team"]["age_seconds"], 20);
        assert!(!value.to_string().contains("private-"));
        assert_eq!(value["schema_version"], 1);
    }

    #[test]
    fn account_replacement_disable_remove_and_signout_invalidate_inflight() {
        let mut accounts = CodexAccounts::default();
        let first = account("mx72dtgv", "home-a", Status::Pending);
        accounts.sync(vec![first.clone()]);
        let old = accounts.ticket("mx72dtgv", "home-a").unwrap();
        accounts.finish("mx72dtgv", old, quota(60.0));
        accounts.sync(vec![account("mx72dtgv", "home-b", Status::Pending)]);
        assert!(accounts.entries["mx72dtgv"].state.windows.is_empty());
        assert!(!accounts.finish("mx72dtgv", old, quota(99.0)));
        // A -> B -> A must not resurrect the first request.
        accounts.sync(vec![first.clone()]);
        assert!(!accounts.finish("mx72dtgv", old, quota(99.0)));
        let new = accounts.ticket("mx72dtgv", "home-a").unwrap();
        accounts.sync(vec![account("mx72dtgv", "home-a", Status::Disabled)]);
        assert!(accounts.ticket("mx72dtgv", "home-a").is_none());
        assert!(!accounts.finish("mx72dtgv", new, quota(99.0)));
        accounts.sync(vec![account("mx72dtgv", "auth-removed", Status::LoggedOut)]);
        assert!(accounts.entries["mx72dtgv"].state.windows.is_empty());
        accounts.sync(Vec::new());
        assert!(!accounts.entries.contains_key("mx72dtgv"));
        accounts.sync(vec![first]);
        assert!(!accounts.finish("mx72dtgv", new, quota(99.0)));
    }

    #[test]
    fn config_identity_change_clears_old_age_and_error_has_no_quota() {
        let mut accounts = CodexAccounts::default();
        let initial = account("personal", "auth-v1", Status::Pending);
        accounts.sync(vec![initial.clone()]);
        let ticket = accounts.ticket("personal", "auth-v1").unwrap();
        accounts.finish("personal", ticket, quota(90.0));
        accounts.sync(vec![initial.clone()]);
        assert_eq!(accounts.personal().windows.len(), 1);
        let mut changed = initial;
        changed.identity = "auth-v2".into();
        accounts.sync(vec![changed]);
        assert_eq!(accounts.personal().status, Status::Pending);
        assert_eq!(accounts.personal().updated_at_ms, None);
        let ticket = accounts.ticket("personal", "auth-v1").unwrap();
        accounts.finish("personal", ticket, ProviderState::new(Status::Error));
        let json = serde_json::to_value(provider_view(&accounts.personal(), 10000)).unwrap();
        assert_eq!(json["status"], "error");
        assert_eq!(json["windows"], json!([]));
        assert_eq!(json["age_seconds"], Value::Null);
    }
}
