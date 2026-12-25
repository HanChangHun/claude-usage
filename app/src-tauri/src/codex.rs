use crate::{
    cli_tool,
    snapshot::{self, Provider, Status},
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{ChildStdin, ChildStdout},
    sync::Mutex,
};

static QUERY: Mutex<()> = Mutex::const_new(());

/// Codex settings that people or scripts can edit by hand:
/// `%APPDATA%\io.github.hanchanghun.claude-usage\codex-accounts.json`.
/// The widget validates the JSON; the backend only reads and writes it.
const CONFIG_FILE: &str = "codex-accounts.json";

#[derive(Serialize)]
pub struct ConfigFile {
    path: String,
    text: Option<String>,
}

fn config_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    use tauri::Manager;
    app.path()
        .app_config_dir()
        .map(|dir| dir.join(CONFIG_FILE))
        .map_err(|e| format!("Could not find the settings folder: {e}"))
}

#[tauri::command]
pub async fn read_codex_config(app: tauri::AppHandle) -> Result<ConfigFile, String> {
    let path = config_path(&app)?;
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("Could not read {CONFIG_FILE}: {e}")),
    };
    sync_snapshot(&app);
    Ok(ConfigFile {
        path: path.display().to_string(),
        text,
    })
}

#[tauri::command]
pub async fn write_codex_config(app: tauri::AppHandle, text: String) -> Result<(), String> {
    let path = config_path(&app)?;
    let fail = |e: std::io::Error| format!("Could not save {CONFIG_FILE}: {e}");
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(fail)?;
    }
    // Replace the file in one step so a reader never sees half of it.
    let partial = path.with_extension("json.partial");
    std::fs::write(&partial, text).map_err(fail)?;
    std::fs::rename(&partial, &path).map_err(fail)?;
    sync_snapshot(&app);
    Ok(())
}

// Normalize stable IDs exactly like the widget. No label/order based account
// mapping; `personal` is reserved even when an extra config entry uses that ID.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 16
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

fn folder_id(home: &str) -> String {
    let hash = home.to_lowercase().chars().fold(0x811c9dc5u32, |h, c| {
        (h ^ c as u32).wrapping_mul(0x01000193)
    });
    let mut n = hash;
    let mut digits = String::new();
    loop {
        digits.push(char::from_digit(n % 36, 36).unwrap());
        n /= 36;
        if n == 0 {
            break;
        }
    }
    format!("f{}", digits.chars().rev().collect::<String>())
}

fn configured_accounts(text: &str, tracked: bool) -> Result<(bool, Vec<(String, String)>), ()> {
    let value: serde_json::Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| ())?;
    if !value.is_object() {
        return Err(());
    }
    let enabled = value
        .get("enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(tracked);
    let home = |v: &serde_json::Value| {
        v.get("home")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let personal = value.get("personal").map(home).unwrap_or_default();
    let mut rows = vec![("personal".into(), personal)];
    let legacy_team = value
        .get("team")
        .filter(|v| !home(v).is_empty())
        .map(|v| vec![serde_json::json!({"id":"team", "home":home(v)})])
        .unwrap_or_default();
    let others = value
        .get("others")
        .and_then(|v| v.as_array())
        .unwrap_or(&legacy_team);
    if others.len() > 128 {
        return Err(());
    }
    let mut used = std::collections::BTreeSet::from(["personal".to_string()]);
    for entry in others.iter().filter(|v| v.is_object()) {
        let home = home(entry);
        let base = entry
            .get("id")
            .and_then(|v| v.as_str())
            .filter(|id| valid_id(id))
            .map(str::to_string)
            .unwrap_or_else(|| folder_id(&home));
        let mut id = base.clone();
        let mut n = 2;
        while used.contains(&id) {
            id = format!("{}{n}", &base[..base.len().min(12)]);
            n += 1;
        }
        used.insert(id.clone());
        rows.push((id, home));
    }
    Ok((enabled, rows))
}

fn binding(id: String, home: String, enabled: bool) -> snapshot::CodexBinding {
    let tracked = enabled && (id == "personal" || !home.is_empty());
    let path = resolve_home(Some(home.clone())).ok().flatten().or_else(|| {
        std::env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".codex")))
    });
    // Codex can keep a login in the Windows credential store instead of
    // auth.json, so without that file Codex itself has to answer. Only a
    // missing home folder is certain to have no login.
    let folder = path.as_ref().filter(|p| p.is_dir());
    let metadata = folder.and_then(|p| std::fs::metadata(p.join("auth.json")).ok());
    let initial = if !tracked {
        Status::Disabled
    } else if folder.is_none() {
        Status::LoggedOut
    } else {
        Status::Pending
    };
    let identity = format!(
        "{:?}:{:?}",
        path,
        metadata.map(|m| (m.len(), m.modified().ok(), m.created().ok()))
    );
    snapshot::CodexBinding {
        id,
        home,
        identity,
        initial,
    }
}

/// Local config/auth metadata only, never provider calls or credential contents.
pub fn sync_snapshot(app: &tauri::AppHandle) {
    use std::io::Read;
    let text = config_path(app).ok().and_then(|p| {
        let mut file = std::fs::File::open(p).ok()?.take(65537);
        let mut text = String::new();
        file.read_to_string(&mut text).ok()?;
        (text.len() <= 65536).then_some(text)
    });
    let tracked = snapshot::state(Provider::Codex).status != Status::Disabled;
    let bindings = text
        .as_deref()
        .and_then(|t| configured_accounts(t, tracked).ok())
        .map(|(enabled, rows)| {
            rows.into_iter()
                .map(|(id, home)| binding(id, home, enabled))
                .collect()
        })
        .unwrap_or_else(|| {
            vec![snapshot::CodexBinding {
                id: "personal".into(),
                home: String::new(),
                identity: "configuration_unavailable".into(),
                initial: Status::Error,
            }]
        });
    snapshot::sync_codex_accounts(bindings);
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    #[serde(default)]
    account: Option<Account>,
    rate_limits: Option<Bucket>,
    rate_limits_by_limit_id: Option<BTreeMap<String, Bucket>>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    #[serde(rename = "type")]
    kind: String,
    email: Option<String>,
    plan_type: Option<String>,
}

// The 5-hour session window when the plan reports one, then the weekly window.
// Spark is omitted.
const WINDOWS: [(u64, &str, &str); 2] = [
    (300, "session", "Codex session (5h)"),
    (10_080, "weekly", "Codex weekly"),
];

impl Usage {
    pub fn windows(&self) -> Vec<snapshot::Window> {
        let bucket = match &self.rate_limits_by_limit_id {
            None => self.rate_limits.as_ref(),
            Some(by_id) => by_id.get("codex"),
        };
        let Some(bucket) = bucket else {
            return Vec::new();
        };
        if bucket
            .limit_id
            .as_deref()
            .is_some_and(|id| !id.is_empty() && id != "codex")
        {
            return Vec::new();
        }
        let reported: Vec<&Window> = [&bucket.primary, &bucket.secondary]
            .into_iter()
            .flatten()
            .filter(|w| w.used_percent.is_finite())
            .collect();
        WINDOWS
            .iter()
            .filter_map(|(minutes, id, label)| {
                let w = reported
                    .iter()
                    .find(|w| w.window_duration_mins == Some(*minutes))?;
                Some(snapshot::Window {
                    id: id.to_string(),
                    label: label.to_string(),
                    used_percent: w.used_percent.clamp(0.0, 100.0),
                    window_minutes: Some(*minutes),
                    resets_at: w
                        .resets_at
                        .and_then(|secs| snapshot::rfc3339_from_ms(secs.saturating_mul(1000))),
                    model: None,
                })
            })
            .collect()
    }

    fn plan(&self) -> Option<String> {
        self.account.as_ref()?.plan_type.clone().filter(|p| {
            matches!(
                p.as_str(),
                "free" | "go" | "plus" | "pro" | "team" | "business" | "enterprise" | "edu"
            )
        })
    }
}

#[derive(Deserialize)]
struct AccountReply {
    account: Option<Account>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bucket {
    limit_id: Option<String>,
    primary: Option<Window>,
    secondary: Option<Window>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Window {
    used_percent: f64,
    window_duration_mins: Option<u64>,
    resets_at: Option<i64>,
}

#[derive(Deserialize)]
struct Reply<T> {
    id: Option<u64>,
    result: Option<T>,
    error: Option<RpcError>,
}

#[derive(Deserialize)]
struct RpcError {
    code: i64,
}

fn executable() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("CODEX_USAGE_CLI") {
        let path = PathBuf::from(path);
        return path
            .is_file()
            .then_some(path)
            .ok_or_else(|| "CODEX_USAGE_CLI must point to the native Codex executable.".into());
    }
    let npm = std::env::var_os("APPDATA").map(|appdata| PathBuf::from(appdata).join("npm"));
    for root in cli_tool::folders(std::env::var_os("PATH"), npm) {
        let native = root.join(if cfg!(windows) { "codex.exe" } else { "codex" });
        if native.is_file() {
            return Ok(native);
        }
        // npm installs a shell shim; launch its native binary without a shell.
        for platform in ["x64", "arm64"] {
            let triple = if platform == "x64" {
                "x86_64-pc-windows-msvc"
            } else {
                "aarch64-pc-windows-msvc"
            };
            for folder in ["bin", "codex"] {
                let native = root.join(format!(
                    "node_modules/@openai/codex/node_modules/@openai/codex-win32-{platform}/vendor/{triple}/{folder}/codex.exe"
                ));
                if native.is_file() {
                    return Ok(native);
                }
            }
        }
    }
    Err("Install Codex CLI, sign in with ChatGPT using codex login, then retry. A custom native executable can be set with CODEX_USAGE_CLI.".into())
}

async fn send(input: &mut ChildStdin, message: &str) -> Result<(), String> {
    input
        .write_all(message.as_bytes())
        .await
        .map_err(|_| "Could not send a request to Codex.".to_string())
}

async fn receive<T: DeserializeOwned>(
    output: &mut Lines<BufReader<ChildStdout>>,
    id: u64,
) -> Result<T, String> {
    while let Some(line) = output
        .next_line()
        .await
        .map_err(|_| "Could not read the Codex response.".to_string())?
    {
        let reply: Reply<T> = serde_json::from_str(&line).map_err(|_| {
            "Codex returned an unsupported response. Update Codex CLI and retry.".to_string()
        })?;
        if reply.id != Some(id) {
            continue;
        }
        if let Some(error) = reply.error {
            return Err(format!("Codex could not read subscription limits ({}). Check your connection and ChatGPT login in Codex CLI, then retry.", error.code));
        }
        return reply
            .result
            .ok_or_else(|| "Codex returned no usage data.".into());
    }
    Err("Codex exited before returning usage. Check Codex CLI and retry.".into())
}

/// Resolves an optional Codex home folder (CODEX_HOME) for a ChatGPT login;
/// `None` means the default Codex login. A leading `~` means the user profile
/// folder.
fn resolve_home(home: Option<String>) -> Result<Option<PathBuf>, String> {
    let Some(home) = home
        .map(|home| home.trim().to_string())
        .filter(|home| !home.is_empty())
    else {
        return Ok(None);
    };
    let path = match home.strip_prefix('~') {
        Some(rest) => std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .ok_or("Could not find your user folder for ~.")?
            .join(rest.trim_start_matches(['/', '\\'])),
        None => PathBuf::from(&home),
    };
    Ok(Some(path))
}

/// What the page gets.
#[derive(Serialize)]
pub struct Answer {
    windows: Vec<snapshot::Window>,
    account: Option<Account>,
}

/// The page asks for all accounts at once and they are read one after the
/// other. After the last one nobody holds the lock or waits for it.
fn all_read() -> bool {
    QUERY.try_lock().is_ok()
}

/// `primary` marks the widget's Personal account, wherever its home is. Every
/// other account passes the `id` from codex-accounts.json.
#[tauri::command]
pub async fn read_codex_usage(
    app: tauri::AppHandle,
    home: Option<String>,
    primary: bool,
    id: Option<String>,
) -> Result<Answer, String> {
    let result = read_usage(&app, home, primary, id).await;
    if all_read() {
        snapshot::mark_answered(Provider::Codex, crate::now_ms());
    }
    result.map(|usage| Answer {
        windows: usage.windows(),
        account: usage.account,
    })
}

async fn read_usage(
    app: &tauri::AppHandle,
    home: Option<String>,
    primary: bool,
    id: Option<String>,
) -> Result<Usage, String> {
    let raw_home = home.as_deref().unwrap_or("").trim().to_string();
    let account_id = if primary {
        "personal".to_string()
    } else {
        id.clone()
            .filter(|s| valid_id(s) && s != "personal")
            .ok_or("Invalid Codex account ID.")?
    };
    sync_snapshot(app);
    let ticket = snapshot::codex_ticket(&account_id, &raw_home);
    let _guard = QUERY.lock().await;
    sync_snapshot(app);
    if ticket.is_none() || snapshot::codex_ticket(&account_id, &raw_home) != ticket {
        return Err(
            "Codex account is disabled or changed, or its home folder does not exist. Check the Codex settings.".into(),
        );
    }
    let result = match resolve_home(home) {
        Ok(home) => query(home).await,
        Err(error) => Err(error),
    };
    let now = crate::now_ms();
    sync_snapshot(app);
    let status = match &result {
        Ok(usage) if usage.account.is_none() => Status::LoggedOut,
        Ok(_) => Status::Ok,
        Err(_) => Status::Error,
    };
    let (windows, plan) = match &result {
        Ok(usage) if status == Status::Ok => (usage.windows(), usage.plan()),
        _ => (Vec::new(), None),
    };
    let accepted = snapshot::finish_codex(&account_id, ticket.unwrap(), windows, plan, status, now);
    if accepted && status == Status::Ok {
        if let Ok(usage) = &result {
            let provider = if primary {
                Some("codex".to_string())
            } else {
                crate::history::codex_account_provider(&account_id)
            };
            if let Some(provider) = provider {
                crate::history::record(
                    &provider,
                    usage.account.as_ref().and_then(|a| a.email.as_deref()),
                    &usage.windows(),
                    now,
                );
            }
        }
    }
    result
}

async fn query(home: Option<PathBuf>) -> Result<Usage, String> {
    let mut command = cli_tool::hidden(executable()?);
    if let Some(home) = home {
        command.env("CODEX_HOME", home);
    }
    command
        .arg("app-server")
        .stdin(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|_| "Could not start Codex CLI. Check the installation and retry.".to_string())?;
    let result = tokio::time::timeout(Duration::from_secs(25), async {
        let mut input = child.stdin.take().ok_or("Codex input is unavailable.")?;
        let mut output =
            BufReader::new(child.stdout.take().ok_or("Codex output is unavailable.")?).lines();
        send(
            &mut input,
            concat!(
                "{\"id\":1,\"method\":\"initialize\",\"params\":{\"clientInfo\":{",
                "\"name\":\"claude_usage\",\"version\":\"",
                env!("CARGO_PKG_VERSION"),
                "\"}}}\n"
            ),
        )
        .await?;
        receive::<serde::de::IgnoredAny>(&mut output, 1).await?;
        send(
            &mut input,
            "{\"method\":\"initialized\"}\n{\"id\":2,\"method\":\"account/read\",\"params\":{\"refreshToken\":false}}\n",
        )
        .await?;
        let account = match receive::<AccountReply>(&mut output, 2).await {
            // Signed out: asking for the limits would only return an error code.
            Ok(AccountReply { account: None }) => {
                return Ok(Usage {
                    account: None,
                    rate_limits: None,
                    rate_limits_by_limit_id: None,
                });
            }
            Ok(reply) => reply.account,
            Err(_) => None,
        };
        send(
            &mut input,
            "{\"id\":3,\"method\":\"account/rateLimits/read\"}\n",
        )
        .await?;
        let mut usage = receive::<Usage>(&mut output, 3).await?;
        usage.account = account;
        Ok(usage)
    })
    .await;
    let _ = child.kill().await;
    result.map_err(|_| "Codex refresh timed out. Check your connection and retry.".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        future::Future,
        task::{Context, Waker},
    };

    fn usage(json: &str) -> Usage {
        serde_json::from_str(json).expect("sample should parse")
    }

    #[test]
    fn codex_has_answered_after_its_last_account() {
        let personal = QUERY.try_lock().unwrap();
        assert!(!all_read());
        let mut other = std::pin::pin!(QUERY.lock());
        let mut cx = Context::from_waker(Waker::noop());
        assert!(other.as_mut().poll(&mut cx).is_pending());
        drop(personal);
        assert!(!all_read(), "the other account is next");
        assert!(other.as_mut().poll(&mut cx).map(drop).is_ready());
        assert!(all_read());
    }

    #[test]
    fn session_and_weekly_rows_like_the_widget() {
        let u = usage(
            r#"{"rateLimits":null,"rateLimitsByLimitId":{
                "codex":{"limitId":"codex","primary":{"usedPercent":12.5,"windowDurationMins":300,"resetsAt":1795755600},
                         "secondary":{"usedPercent":40,"windowDurationMins":10080,"resetsAt":null}},
                "codex_spark":{"limitId":"codex_spark","primary":{"usedPercent":99,"windowDurationMins":300}}}}"#,
        );
        let rows = u.windows();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "session");
        assert_eq!(rows[0].label, "Codex session (5h)");
        assert_eq!(rows[0].resets_at.as_deref(), Some("2026-11-27T05:00:00Z"));
        assert_eq!(rows[1].id, "weekly");
        assert_eq!(rows[1].used_percent, 40.0);
        assert_eq!(rows[1].resets_at, None);
    }

    #[test]
    fn weekly_only_plans_and_foreign_buckets() {
        let weekly_only = usage(
            r#"{"rateLimits":{"limitId":"codex","primary":{"usedPercent":5,"windowDurationMins":10080}}}"#,
        );
        let ids: Vec<_> = weekly_only.windows().into_iter().map(|w| w.id).collect();
        assert_eq!(ids, ["weekly"]);
        let other = usage(
            r#"{"rateLimits":{"limitId":"codex_spark","primary":{"usedPercent":5,"windowDurationMins":10080}}}"#,
        );
        assert!(other.windows().is_empty());
    }
    #[test]
    fn configured_ids_not_labels_or_list_order_define_accounts() {
        let (enabled, rows) = configured_accounts(r#"{"enabled":true,"personal":{"home":"P"},"others":[{"id":"mx72dtgv","label":"NOT TEAM2","home":"B"},{"id":"team","label":"TEAM2","home":"A"}]}"#, false).unwrap();
        assert!(enabled);
        assert_eq!(
            rows,
            vec![
                ("personal".into(), "P".into()),
                ("mx72dtgv".into(), "B".into()),
                ("team".into(), "A".into())
            ]
        );
        let (_, reserved) = configured_accounts(r#"{"others":[{"id":"personal","home":"other"},{"id":"team","home":"A"},{"id":"team","home":"B"}]}"#, true).unwrap();
        assert_eq!(
            reserved
                .iter()
                .map(|(id, _)| id.as_str())
                .collect::<Vec<_>>(),
            ["personal", "personal2", "team", "team2"]
        );
        assert!(configured_accounts("[]", true).is_err());
        assert!(configured_accounts("broken", true).is_err());
    }

    #[test]
    fn disabled_empty_slot_and_missing_login_are_explicit() {
        assert_eq!(
            binding("team".into(), String::new(), true).initial,
            Status::Disabled
        );
        assert_eq!(
            binding("team".into(), "fixture-nonexistent-home".into(), true).initial,
            Status::LoggedOut
        );
        assert_eq!(
            binding("personal".into(), String::new(), false).initial,
            Status::Disabled
        );
    }

    #[test]
    fn home_folder_without_auth_file_is_asked() {
        let folder = env!("CARGO_MANIFEST_DIR");
        let first = binding("team".into(), folder.into(), true);
        assert_eq!(first.initial, Status::Pending);
        assert!(first == binding("team".into(), folder.into(), true));
    }

    #[test]
    fn quota_view_never_exposes_account_email_or_unknown_plan() {
        let u = usage(
            r#"{"account":{"type":"chatgpt","email":"private@example.invalid","planType":"private-plan"},"rateLimits":null}"#,
        );
        assert_eq!(u.plan(), None);
        let encoded = serde_json::to_string(&u.windows()).unwrap();
        assert!(!encoded.contains("private"));
    }
}
