use crate::snapshot::{self, Provider, Status};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{ChildStdin, ChildStdout, Command},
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
    std::fs::rename(&partial, &path).map_err(fail)
}

#[derive(Deserialize, Serialize)]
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

// Same rows as `codexLimits()` in `app/src/codex.js`: the 5-hour session
// window when the plan reports one, then the weekly window. Spark is omitted.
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
        self.account.as_ref()?.plan_type.clone()
    }
}

#[derive(Deserialize)]
struct AccountReply {
    account: Option<Account>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Bucket {
    limit_id: Option<String>,
    limit_name: Option<String>,
    primary: Option<Window>,
    secondary: Option<Window>,
}

#[derive(Deserialize, Serialize)]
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
    let mut roots: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        roots.push(PathBuf::from(appdata).join("npm"));
    }
    for root in roots {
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
fn codex_home(home: Option<String>) -> Result<Option<PathBuf>, String> {
    let Some(home) = home.map(|home| home.trim().to_string()).filter(|home| !home.is_empty())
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
    if !path.join("auth.json").is_file() {
        return Err(format!(
            "No Codex login in {home}. Sign in with CODEX_HOME set to this folder, then retry."
        ));
    }
    Ok(Some(path))
}

/// `primary` marks the widget's Personal account, wherever its home is. Every
/// other account passes the `id` from codex-accounts.json.
#[tauri::command]
pub async fn read_codex_usage(
    home: Option<String>,
    primary: bool,
    id: Option<String>,
) -> Result<Usage, String> {
    let home = codex_home(home)?;
    // Accounts refresh one after another, each in its own app-server.
    let _guard = QUERY.lock().await;
    let result = query(home).await;
    let now = crate::now_ms();
    // The local API follows the Personal account only. Usage history keeps
    // every other account under its own provider key (`codex_<id>`), so the
    // logins never share history segments.
    if !primary {
        let provider = id.as_deref().and_then(crate::history::codex_account_provider);
        if let (Ok(usage), Some(provider)) = (&result, provider) {
            if snapshot::current()[1].status != Status::Disabled {
                crate::history::record(
                    &provider,
                    usage.account.as_ref().and_then(|a| a.email.as_deref()),
                    &usage.windows(),
                    now,
                );
            }
        }
        return result;
    }
    match &result {
        Ok(usage) => {
            let windows = usage.windows();
            if snapshot::current()[1].status != Status::Disabled {
                crate::history::record(
                    "codex",
                    usage.account.as_ref().and_then(|a| a.email.as_deref()),
                    &windows,
                    now,
                );
            }
            snapshot::record_ok(Provider::Codex, windows, usage.plan(), None, now);
        }
        Err(message) => {
            snapshot::record_failure(Provider::Codex, Status::Error, message.clone(), now)
        }
    }
    result
}

async fn query(home: Option<PathBuf>) -> Result<Usage, String> {
    let mut command = Command::new(executable()?);
    if let Some(home) = home {
        command.env("CODEX_HOME", home);
    }
    command
        .arg("app-server")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW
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
        let account = receive::<AccountReply>(&mut output, 2)
            .await
            .ok()
            .and_then(|reply| reply.account);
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

    fn usage(json: &str) -> Usage {
        serde_json::from_str(json).expect("sample should parse")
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
}
