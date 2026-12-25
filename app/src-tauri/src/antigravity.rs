//! Antigravity quota, read only through the official, unmodified `agy` CLI in
//! headless mode (`agy --print /usage`). Google's Antigravity Additional Terms
//! (section 6, rewritten on 2026-12-01) permit running the unmodified harness
//! headless from other tools; they still forbid using its OAuth tokens outside
//! the runtime and calling its internal APIs. So this module never reads agy's
//! credentials or calls Google itself, and it keeps the agy runs infrequent.
use crate::{
    cli_tool,
    snapshot::{self, Provider, Status},
};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    path::PathBuf,
    process::Stdio,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    sync::Mutex,
};

static QUERY: Mutex<Option<Reading>> = Mutex::const_new(None);
/// Set when agy answered `/usage` with a model turn; agy is not run again
/// until the widget restarts.
static STOPPED: AtomicBool = AtomicBool::new(false);
/// agy reports no account, so usage history cannot tell logins apart. Every
/// sign-in error starts a new history segment instead.
static LOGIN_EPOCH: AtomicU64 = AtomicU64::new(0);

const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_STDOUT_BYTES: usize = 1024 * 1024;
const MAX_STDERR_BYTES: usize = 16 * 1024;
/// Background polls reuse a reading younger than this instead of running agy.
const BACKGROUND_INTERVAL_MS: i64 = 5 * 60_000;
/// A refresh someone asked for still waits this long after the last agy run.
const MANUAL_INTERVAL_MS: i64 = 30_000;

/// Why there is no reading. The first two also decide whether agy runs again.
#[derive(Clone, Debug, PartialEq)]
enum AgyError {
    SignIn,
    ModelTurn,
    Other(String),
}

impl std::fmt::Display for AgyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            AgyError::SignIn => "Sign in to Antigravity CLI (agy) with your Google account, then use the top refresh button.",
            AgyError::ModelTurn => "agy answered /usage with a model turn, so the widget stopped running it. Update agy, then restart the widget.",
            AgyError::Other(message) => message,
        })
    }
}

impl<T: Into<String>> From<T> for AgyError {
    fn from(message: T) -> Self {
        AgyError::Other(message.into())
    }
}

struct Reading {
    at_ms: i64,
    result: Result<Usage, AgyError>,
}

#[derive(Serialize, Debug, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub groups: Vec<Group>,
}

#[derive(Serialize, Debug, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub name: String,
    pub buckets: Vec<Bucket>,
}

#[derive(Serialize, Debug, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Bucket {
    pub id: Option<String>,
    pub name: Option<String>,
    pub window: Option<String>,
    pub remaining_fraction: f64,
    pub reset_time: Option<String>,
}

// Same rows as `antigravityLimits()` in `app/src/antigravity.js`: only the
// Gemini group's 5-hour and weekly buckets; the third-party pool is omitted.
const WINDOWS: [(&str, &str, &str, u64); 2] = [
    ("5h", "session", "Gemini session (5h)", 300),
    ("weekly", "weekly", "Gemini weekly", 10_080),
];

impl Usage {
    pub fn windows(&self) -> Vec<snapshot::Window> {
        let is_gemini = |g: &&Group| {
            g.name.to_ascii_lowercase().contains("gemini")
                || g.buckets.iter().any(|b| {
                    b.id.as_deref()
                        .is_some_and(|id| id.to_ascii_lowercase().starts_with("gemini-"))
                })
        };
        let Some(group) = self.groups.iter().find(is_gemini) else {
            return Vec::new();
        };
        WINDOWS
            .iter()
            .filter_map(|(key, id, label, minutes)| {
                let bucket = group.buckets.iter().find(|b| {
                    b.window
                        .as_deref()
                        .is_some_and(|w| w.trim().eq_ignore_ascii_case(key))
                })?;
                let remaining = bucket.remaining_fraction.clamp(0.0, 1.0);
                Some(snapshot::Window {
                    id: id.to_string(),
                    label: label.to_string(),
                    used_percent: (1.0 - remaining) * 100.0,
                    window_minutes: Some(*minutes),
                    // agy reports the Unix epoch for a window that hasn't started.
                    resets_at: bucket
                        .reset_time
                        .as_deref()
                        .and_then(snapshot::parse_rfc3339_ms)
                        .filter(|ms| *ms > 86_400_000)
                        .and_then(snapshot::rfc3339_from_ms),
                    model: None,
                })
            })
            .collect()
    }
}

#[derive(Deserialize)]
struct CliOutput {
    status: Option<String>,
    command: Option<CliCommand>,
    num_turns: Option<u64>,
    conversation_id: Option<String>,
}

#[derive(Deserialize)]
struct CliCommand {
    name: Option<String>,
    data: Option<CliData>,
}

#[derive(Deserialize)]
struct CliData {
    #[serde(default)]
    groups: Vec<CliGroup>,
}

#[derive(Deserialize)]
struct CliGroup {
    #[serde(default)]
    name: String,
    #[serde(default)]
    buckets: Vec<CliBucket>,
}

#[derive(Deserialize)]
struct CliBucket {
    id: Option<String>,
    name: Option<String>,
    window: Option<String>,
    remaining_fraction: Option<f64>,
    reset_time: Option<String>,
}

fn find_executable(
    override_path: Option<OsString>,
    path_var: Option<OsString>,
    extra_roots: Vec<PathBuf>,
) -> Result<PathBuf, String> {
    if let Some(path) = override_path {
        let path = PathBuf::from(path);
        return path.is_file().then_some(path).ok_or_else(|| {
            "ANTIGRAVITY_USAGE_CLI must point to the Antigravity CLI executable.".into()
        });
    }
    let binary = if cfg!(windows) { "agy.exe" } else { "agy" };
    cli_tool::folders(path_var, extra_roots)
        .into_iter()
        .map(|folder| folder.join(binary))
        .find(|file| file.is_file())
        .ok_or_else(|| "Install Antigravity CLI (agy), sign in with your Google account, then retry. A custom executable can be set with ANTIGRAVITY_USAGE_CLI.".into())
}

fn executable() -> Result<PathBuf, String> {
    let mut extra_roots = Vec::new();
    if let Some(local_appdata) = std::env::var_os("LOCALAPPDATA") {
        let local = PathBuf::from(local_appdata);
        extra_roots.push(local.join("agy").join("bin"));
        extra_roots.push(local.join("Programs").join("antigravity").join("bin"));
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        extra_roots.push(PathBuf::from(profile).join(".local").join("bin"));
    }
    find_executable(
        std::env::var_os("ANTIGRAVITY_USAGE_CLI"),
        std::env::var_os("PATH"),
        extra_roots,
    )
}

fn needs_sign_in(output: &str) -> bool {
    let lower = output.to_ascii_lowercase();
    [
        "sign in",
        "please log in",
        "not signed in",
        "not logged in",
        "authentication required",
        "unauthenticated",
        "unauthorized",
        // OAuth's code for a login that expired or was revoked.
        "invalid_grant",
    ]
    .iter()
    .any(|text| lower.contains(text))
        // As a whole word only: request IDs and times contain the digits too.
        || lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| matches!(word, "401" | "403"))
}

fn classify_failure(stderr: &str) -> AgyError {
    let lower = stderr.to_ascii_lowercase();
    if needs_sign_in(stderr) {
        return AgyError::SignIn;
    }
    if lower.contains("flag provided but not defined") || lower.contains("unknown flag") {
        return "Antigravity CLI returned an unsupported response. Update agy and retry.".into();
    }
    "Antigravity could not read subscription limits. Check your connection and Google login in agy, then retry.".into()
}

fn parse_usage(stdout: &str) -> Result<Usage, AgyError> {
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return Err("Antigravity returned no usage data.".into());
    }
    let parsed: CliOutput = serde_json::from_str(trimmed)
        .or_else(|_| {
            trimmed
                .lines()
                .rev()
                .find_map(|line| {
                    let line = line.trim();
                    line.starts_with('{')
                        .then(|| serde_json::from_str::<CliOutput>(line).ok())
                        .flatten()
                })
                .ok_or(())
        })
        .map_err(|_| {
            "Antigravity returned an unsupported response. Update agy and retry.".to_string()
        })?;

    // agy 1.1.11+ answers /usage locally. If it ever starts a conversation or
    // a model turn instead, stop: that would spend the user's quota.
    if parsed.num_turns.unwrap_or(0) > 0
        || parsed
            .conversation_id
            .as_deref()
            .is_some_and(|id| !id.is_empty())
    {
        return Err(AgyError::ModelTurn);
    }
    if parsed.status.as_deref() != Some("SUCCESS") {
        return Err("Antigravity could not read subscription limits. Check your connection and Google login in agy, then retry.".into());
    }
    let command = parsed.command.ok_or_else(|| {
        "Antigravity returned an unsupported response. Update agy and retry.".to_string()
    })?;
    if command.name.as_deref() != Some("usage") {
        return Err("Antigravity returned an unsupported response. Update agy and retry.".into());
    }
    let data = command
        .data
        .ok_or_else(|| "Antigravity returned no usage data.".to_string())?;

    let groups = data
        .groups
        .into_iter()
        .map(|group| {
            let buckets = group
                .buckets
                .into_iter()
                .filter_map(|bucket| {
                    let remaining_fraction = bucket.remaining_fraction?;
                    if !remaining_fraction.is_finite() {
                        return None;
                    }
                    Some(Bucket {
                        id: bucket.id,
                        name: bucket.name,
                        window: bucket.window,
                        remaining_fraction,
                        reset_time: bucket.reset_time,
                    })
                })
                .collect();
            Group {
                name: group.name,
                buckets,
            }
        })
        .collect();

    Ok(Usage { groups })
}

async fn read_stdout<R: AsyncRead + Unpin>(reader: R) -> Result<String, String> {
    let mut limited = reader.take((MAX_STDOUT_BYTES + 1) as u64);
    let mut buf = Vec::new();
    limited
        .read_to_end(&mut buf)
        .await
        .map_err(|_| "Could not read the Antigravity response.".to_string())?;
    if buf.len() > MAX_STDOUT_BYTES {
        return Err("Antigravity returned an unexpectedly large response.".into());
    }
    String::from_utf8(buf)
        .map_err(|_| "Antigravity returned an unsupported response. Update agy and retry.".into())
}

async fn read_stderr<R: AsyncRead + Unpin>(reader: R) -> String {
    let mut limited = reader.take(MAX_STDERR_BYTES as u64);
    let mut buf = Vec::new();
    let _ = limited.read_to_end(&mut buf).await;
    String::from_utf8_lossy(&buf).into_owned()
}

/// Whether a new agy run is due. Background polls run agy at most every five
/// minutes and stop after a sign-in failure until someone refreshes; a
/// refresh someone asked for runs it at most every 30 seconds.
fn is_due(last: Option<&Reading>, manual: bool, now_ms: i64) -> bool {
    let Some(last) = last else { return true };
    let elapsed = now_ms - last.at_ms;
    if manual {
        return elapsed >= MANUAL_INTERVAL_MS;
    }
    if last.result == Err(AgyError::SignIn) {
        return false;
    }
    elapsed >= BACKGROUND_INTERVAL_MS
}

/// What the page gets: agy's answer and the rows made from it.
#[derive(Serialize)]
pub struct Answer {
    windows: Vec<snapshot::Window>,
    #[serde(flatten)]
    usage: Usage,
}

impl From<Usage> for Answer {
    fn from(usage: Usage) -> Self {
        Answer {
            windows: usage.windows(),
            usage,
        }
    }
}

#[tauri::command]
pub async fn read_antigravity_usage(manual: bool) -> Result<Answer, String> {
    // The refresh that is already running also answers for this one.
    let mut last = QUERY
        .try_lock()
        .map_err(|_| "An Antigravity refresh is already running.".to_string())?;
    let result = read_usage(&mut last, manual).await;
    snapshot::mark_answered(Provider::Antigravity, crate::now_ms());
    result.map(Answer::from).map_err(|e| e.to_string())
}

async fn read_usage(last: &mut Option<Reading>, manual: bool) -> Result<Usage, AgyError> {
    if STOPPED.load(Ordering::SeqCst) {
        return Err(AgyError::ModelTurn);
    }
    if let Some(reading) = last.as_ref() {
        if !is_due(Some(reading), manual, crate::now_ms()) {
            // Re-record with the original time, so a toggle switched back on
            // shows the last reading and its real age.
            record(reading);
            return reading.result.clone();
        }
    }
    let result = query().await;
    if result == Err(AgyError::ModelTurn) {
        STOPPED.store(true, Ordering::SeqCst);
    }
    let reading = Reading {
        at_ms: crate::now_ms(),
        result,
    };
    record(&reading);
    record_history(&reading);
    let result = reading.result.clone();
    *last = Some(reading);
    result
}

/// Usage history keeps only fresh agy readings, never the cached one.
fn record_history(reading: &Reading) {
    match &reading.result {
        Ok(usage) if snapshot::state(Provider::Antigravity).status != Status::Disabled => {
            let identity = format!("agy-{}", LOGIN_EPOCH.load(Ordering::SeqCst));
            crate::history::record(
                "antigravity",
                Some(&identity),
                &usage.windows(),
                reading.at_ms,
            );
        }
        Err(AgyError::SignIn) => {
            LOGIN_EPOCH.fetch_add(1, Ordering::SeqCst);
        }
        _ => {}
    }
}

fn record(reading: &Reading) {
    match &reading.result {
        Ok(usage) => snapshot::record_ok(
            Provider::Antigravity,
            usage.windows(),
            None,
            None,
            reading.at_ms,
        ),
        Err(error) => {
            let status = match error {
                AgyError::SignIn => Status::LoggedOut,
                _ => Status::Error,
            };
            snapshot::record_failure(
                Provider::Antigravity,
                status,
                error.to_string(),
                reading.at_ms,
            )
        }
    }
}

async fn query() -> Result<Usage, AgyError> {
    let mut command = cli_tool::hidden(executable()?);
    command
        .args(["--print", "/usage", "--output-format", "json"])
        .current_dir(std::env::temp_dir())
        // Prevent passive quota checks from spawning agy's self-updater.
        .env("AGY_CLI_DISABLE_AUTO_UPDATE", "true")
        .stdin(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|_| {
        "Could not start Antigravity CLI (agy). Check the installation and retry.".to_string()
    })?;
    let result = tokio::time::timeout(COMMAND_TIMEOUT, async {
        let stdout = child
            .stdout
            .take()
            .ok_or("Antigravity output is unavailable.")?;
        let stderr = child
            .stderr
            .take()
            .ok_or("Antigravity error output is unavailable.")?;
        let (stdout_res, stderr_text, status_res) =
            tokio::join!(read_stdout(stdout), read_stderr(stderr), child.wait());
        let status = status_res
            .map_err(|_| "Antigravity exited unexpectedly. Check agy and retry.".to_string())?;
        let stdout_text = stdout_res?;
        // agy may report a missing login on stdout as well as stderr.
        let signed_out = stdout_text
            .to_ascii_lowercase()
            .contains("authentication required");
        if !status.success() {
            return Err(if signed_out {
                AgyError::SignIn
            } else {
                classify_failure(&stderr_text)
            });
        }
        parse_usage(&stdout_text).map_err(|e| if signed_out { AgyError::SignIn } else { e })
    })
    .await;
    let _ = child.kill().await;
    result.map_err(|_| {
        "Antigravity refresh timed out. Check your connection and retry.".to_string()
    })?
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_JSON: &str = r#"{
      "conversation_id": "",
      "status": "SUCCESS",
      "num_turns": 0,
      "command": {
        "name": "usage",
        "data": {
          "groups": [
            {
              "name": "Gemini Models",
              "buckets": [
                {
                  "id": "gemini-weekly",
                  "name": "Weekly Limit Remaining",
                  "window": "weekly",
                  "remaining_fraction": 0.9524,
                  "reset_time": "2026-12-03T01:14:34Z"
                },
                {
                  "id": "gemini-5h",
                  "name": "Five Hour Limit Remaining",
                  "window": "5h",
                  "remaining_fraction": 0.8291,
                  "reset_time": "2026-11-26T06:14:34Z"
                }
              ]
            },
            {
              "name": "Claude and GPT models",
              "buckets": [
                {
                  "id": "3p-weekly",
                  "name": "Weekly Limit Remaining",
                  "window": "weekly",
                  "remaining_fraction": 1,
                  "reset_time": "1970-01-01T00:00:00Z"
                }
              ]
            }
          ]
        }
      }
    }"#;

    #[test]
    fn parses_real_usage_payload() {
        let usage = parse_usage(SAMPLE_JSON).expect("sample payload should parse");
        assert_eq!(usage.groups.len(), 2);
        assert_eq!(usage.groups[0].name, "Gemini Models");
        assert_eq!(usage.groups[0].buckets.len(), 2);
        assert_eq!(
            usage.groups[0].buckets[0].id.as_deref(),
            Some("gemini-weekly")
        );
        assert_eq!(usage.groups[0].buckets[0].window.as_deref(), Some("weekly"));
        assert!((usage.groups[0].buckets[0].remaining_fraction - 0.9524).abs() < 1e-9);
        assert_eq!(
            usage.groups[0].buckets[1].reset_time.as_deref(),
            Some("2026-11-26T06:14:34Z")
        );
    }

    #[test]
    fn gemini_rows_like_the_widget() {
        let usage = parse_usage(SAMPLE_JSON).unwrap();
        let rows = usage.windows();
        let answer = serde_json::to_value(Answer::from(usage)).unwrap();
        assert_eq!(answer["windows"], serde_json::to_value(&rows).unwrap());
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "session");
        assert_eq!(rows[0].label, "Gemini session (5h)");
        assert!((rows[0].used_percent - 17.09).abs() < 1e-6);
        assert_eq!(rows[0].resets_at.as_deref(), Some("2026-11-26T06:14:34Z"));
        assert_eq!(rows[1].id, "weekly");
        let epoch =
            parse_usage(&SAMPLE_JSON.replace("2026-12-03T01:14:34Z", "1970-01-01T00:00:00Z"))
                .unwrap()
                .windows();
        assert_eq!(epoch[1].resets_at, None);
    }

    #[test]
    fn parses_json_after_preamble_lines() {
        let output = format!("Fetching usage...\n{}", SAMPLE_JSON.replace('\n', ""));
        let usage = parse_usage(&output).expect("trailing JSON line should parse");
        assert_eq!(usage.groups.len(), 2);
    }

    #[test]
    fn parses_agy_1_5_output_with_extra_fields() {
        // Shape of `agy --print /usage --output-format json` from agy 1.5.18.
        let output = r#"{"conversation_id":"","status":"SUCCESS","response":"Gemini Models\tFive Hour Limit Remaining\t54%\t2026-12-02T08:22:28Z\n","duration_seconds":0,"num_turns":0,"usage":{"input_tokens":0,"output_tokens":0,"total_tokens":0},"command":{"name":"usage","data":{"description":"Within each group, models share a weekly limit and a 5-hour limit.","groups":[{"name":"Gemini Models","description":"Models within this group: Gemini 4 Neon","buckets":[{"id":"gemini-weekly","name":"Weekly Limit Remaining","description":"You have used some of your weekly limit.","window":"weekly","remaining_fraction":0.25976330041885376,"reset_time":"2026-12-08T06:48:12Z"},{"id":"gemini-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":0.5441849231719971,"reset_time":"2026-12-02T08:22:28Z"}]}]}}}"#;
        let rows = parse_usage(output).unwrap().windows();
        assert_eq!(rows.len(), 2);
        assert!((rows[0].used_percent - 45.58150768280029).abs() < 1e-9);
        assert!((rows[1].used_percent - 74.02366995811462).abs() < 1e-9);
    }

    #[test]
    fn stops_when_usage_runs_a_model_turn() {
        let turn = SAMPLE_JSON.replace("\"num_turns\": 0", "\"num_turns\": 1");
        assert_eq!(parse_usage(&turn), Err(AgyError::ModelTurn));
        let conversation =
            SAMPLE_JSON.replace("\"conversation_id\": \"\"", "\"conversation_id\": \"abc\"");
        assert_eq!(parse_usage(&conversation), Err(AgyError::ModelTurn));
    }

    #[test]
    fn runs_agy_rarely() {
        let ok = |at_ms| Reading {
            at_ms,
            result: Ok(Usage { groups: Vec::new() }),
        };
        assert!(is_due(None, false, 0));
        assert!(!is_due(Some(&ok(0)), false, BACKGROUND_INTERVAL_MS - 1));
        assert!(is_due(Some(&ok(0)), false, BACKGROUND_INTERVAL_MS));
        assert!(!is_due(Some(&ok(0)), true, MANUAL_INTERVAL_MS - 1));
        assert!(is_due(Some(&ok(0)), true, MANUAL_INTERVAL_MS));
        let signed_out = Reading {
            at_ms: 0,
            result: Err(AgyError::SignIn),
        };
        assert!(!is_due(Some(&signed_out), false, 24 * 3_600_000));
        assert!(is_due(Some(&signed_out), true, MANUAL_INTERVAL_MS));
    }

    #[test]
    fn rejects_non_success_status() {
        let payload = r#"{"status":"ERROR","command":{"name":"usage","data":{"groups":[]}}}"#;
        assert!(parse_usage(payload).is_err());
    }

    #[test]
    fn rejects_non_usage_command() {
        let payload = r#"{"status":"SUCCESS","command":{"name":"credits","data":{"groups":[]}}}"#;
        assert!(parse_usage(payload).is_err());
    }

    #[test]
    fn classifies_auth_and_flag_errors() {
        assert!(
            classify_failure("flag provided but not defined: -output-format")
                .to_string()
                .contains("Update agy")
        );
        for text in [
            "401 Unauthorized: please sign in",
            "Authentication required. Please visit the URL",
            "You are not logged in",
            "Please log in to continue",
            "HTTP 403: Forbidden",
            "oauth2: \"invalid_grant\" \"Token has been expired or revoked.\"",
        ] {
            assert_eq!(classify_failure(text), AgyError::SignIn, "{text}");
        }
        // A number inside another word and general help are no missing login.
        for text in [
            "connection reset by peer",
            "request 8c401f failed",
            "timeout after 4030 ms",
            "agy crashed, see the log in C:\\Temp",
            "usage: agy [login|logout], see the help on credentials and OAuth",
        ] {
            assert!(
                classify_failure(text)
                    .to_string()
                    .contains("could not read subscription limits"),
                "{text}"
            );
        }
    }

    #[test]
    fn override_must_point_to_existing_file() {
        let err = find_executable(
            Some(OsString::from("C:\\nonexistent\\path\\to\\agy.exe")),
            None,
            Vec::new(),
        )
        .unwrap_err();
        assert!(err.contains("ANTIGRAVITY_USAGE_CLI"));
    }
}
