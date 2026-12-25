//! Local quota observations, sampled from successful polls without extra requests.
//! Identities stay in memory. Opaque segments prevent joining different logins
//! or app runs; a missing identity deliberately produces isolated observations.
use crate::snapshot::Window;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::{Mutex, OnceLock},
};

const INTERVAL_MS: i64 = 300_000;
const DAY_MS: i64 = 86_400_000;
const RETENTION_DAYS: i64 = 90;

#[derive(Clone, Deserialize, Serialize)]
pub struct Sample {
    pub ts: i64,
    pub provider: String,
    pub segment: String,
    pub windows: Vec<Window>,
}

struct Cursor {
    identity: Option<String>,
    segment: String,
    bucket: i64,
}

struct History {
    directory: PathBuf,
    cursors: HashMap<String, Cursor>,
    sequence: u64,
    last_pruned_day: Option<i64>,
    error: Option<String>,
}

impl History {
    fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            cursors: HashMap::new(),
            sequence: 0,
            last_pruned_day: None,
            error: None,
        }
    }

    fn record(
        &mut self,
        provider: &str,
        identity: Option<&str>,
        windows: &[Window],
        ts: i64,
    ) -> std::io::Result<bool> {
        if windows.is_empty() || ts <= 0 {
            return Ok(false);
        }
        let bucket = ts.div_euclid(INTERVAL_MS);
        let cursor = self.cursors.get(provider);
        let same_identity =
            identity.is_some() && cursor.is_some_and(|c| c.identity.as_deref() == identity);
        if cursor.is_some_and(|c| c.identity.as_deref() == identity && c.bucket >= bucket) {
            return Ok(false);
        }
        let segment = if same_identity {
            cursor.unwrap().segment.clone()
        } else {
            self.sequence += 1;
            format!("{ts}-{}", self.sequence)
        };
        let sample = Sample {
            ts,
            provider: provider.into(),
            segment: segment.clone(),
            windows: windows.to_vec(),
        };
        fs::create_dir_all(&self.directory)?;
        let day = ts.div_euclid(DAY_MS);
        // Old files are removed when possible; they must not stop new readings.
        let _ = self.prune(day);
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.directory.join(format!("{day}.jsonl")))?;
        // A leading newline isolates a partial final record after an interrupted write.
        let mut bytes = vec![b'\n'];
        serde_json::to_writer(&mut bytes, &sample)?;
        bytes.push(b'\n');
        file.write_all(&bytes)?;
        file.sync_data()?;
        self.cursors.insert(
            provider.into(),
            Cursor {
                identity: identity.map(str::to_string),
                segment,
                bucket,
            },
        );
        Ok(true)
    }

    fn prune(&mut self, day: i64) -> std::io::Result<()> {
        if self.last_pruned_day == Some(day) {
            return Ok(());
        }
        for entry in fs::read_dir(&self.directory)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("jsonl") {
                continue;
            }
            let file_day = path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.parse::<i64>().ok());
            if file_day.is_some_and(|d| d < day - RETENTION_DAYS) && entry.file_type()?.is_file() {
                fs::remove_file(path)?;
            }
        }
        self.last_pruned_day = Some(day);
        Ok(())
    }

    /// Reads one provider's samples from `start` to `end` (ms). A period spans
    /// at most the kept 90 days, so a read opens at most 91 daily files.
    fn read(&self, provider: &str, start: i64, end: i64) -> Result<HistoryView, String> {
        if !known_provider(provider)
            || start <= 0
            || end <= start
            || end - start > RETENTION_DAYS * DAY_MS
        {
            return Err("Unsupported history period or provider.".into());
        }
        let mut samples = Vec::new();
        let mut skipped = 0;
        for day in start.div_euclid(DAY_MS)..=end.div_euclid(DAY_MS) {
            let bytes = match fs::read(self.directory.join(format!("{day}.jsonl"))) {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(format!("Could not read usage history: {e}")),
            };
            // Bytes, not text: one damaged byte must only cost its own line.
            for line in bytes.split(|b| *b == b'\n') {
                if line.trim_ascii().is_empty() {
                    continue;
                }
                match serde_json::from_slice::<Sample>(line) {
                    Ok(s) if s.provider == provider && s.ts >= start && s.ts <= end => {
                        samples.push(s)
                    }
                    Ok(_) => {}
                    Err(_) => skipped += 1,
                }
            }
        }
        samples.sort_by_key(|s| s.ts);
        let warning = self.error.clone().or_else(|| {
            (skipped > 0).then(|| format!("Skipped {skipped} unreadable history records."))
        });
        Ok(HistoryView {
            samples,
            start,
            end,
            warning,
        })
    }
}

static STORE: OnceLock<Mutex<History>> = OnceLock::new();

/// The history provider of a Codex account other than Personal, from its id in
/// codex-accounts.json (1 to 16 lowercase letters or digits).
pub fn codex_account_provider(id: &str) -> Option<String> {
    let valid = (1..=16).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    valid.then(|| format!("codex_{id}"))
}

fn known_provider(provider: &str) -> bool {
    matches!(provider, "claude" | "codex" | "antigravity")
        || provider
            .strip_prefix("codex_")
            .and_then(codex_account_provider)
            .is_some()
}

pub fn init(directory: PathBuf) {
    let _ = STORE.set(Mutex::new(History::new(directory.join("usage-history-v1"))));
}

pub fn record(provider: &str, identity: Option<&str>, windows: &[Window], now: i64) {
    let Some(store) = STORE.get() else {
        return;
    };
    if let Ok(mut store) = store.lock() {
        match store.record(provider, identity, windows, now) {
            Ok(true) => store.error = None,
            Ok(false) => {}
            Err(e) => store.error = Some(format!("History recording failed: {e}")),
        }
    }
}

#[derive(Serialize)]
pub struct HistoryView {
    samples: Vec<Sample>,
    start: i64,
    end: i64,
    warning: Option<String>,
}

#[tauri::command]
pub async fn read_usage_history(
    provider: String,
    start: i64,
    end: i64,
) -> Result<HistoryView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        STORE
            .get()
            .ok_or("Usage history is not initialized.")?
            .lock()
            .map_err(|_| "Usage history is unavailable.")?
            .read(&provider, start, end)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn store() -> History {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        History::new(std::env::temp_dir().join(format!("claude-usage-history-test-{id}")))
    }
    fn rows(percent: f64) -> Vec<Window> {
        vec![Window {
            id: "weekly".into(),
            label: "Weekly".into(),
            used_percent: percent,
            window_minutes: Some(10080),
            resets_at: Some("2026-12-01T00:00:00Z".into()),
            model: None,
        }]
    }
    #[test]
    fn samples_once_in_each_bucket_and_survives_restart() {
        let mut s = store();
        let now = 20_000 * DAY_MS;
        s.record("codex", Some("private@example.com"), &rows(10.0), now)
            .unwrap();
        s.record(
            "codex",
            Some("private@example.com"),
            &rows(11.0),
            now + 60_000,
        )
        .unwrap();
        s.record(
            "codex",
            Some("private@example.com"),
            &rows(12.0),
            now + INTERVAL_MS,
        )
        .unwrap();
        let mut restarted = History::new(s.directory.clone());
        restarted
            .record(
                "codex",
                Some("private@example.com"),
                &rows(13.0),
                now + 2 * INTERVAL_MS,
            )
            .unwrap();
        let view = restarted
            .read("codex", now - DAY_MS, now + 2 * INTERVAL_MS)
            .unwrap();
        assert_eq!(view.samples.len(), 3);
        assert_eq!(view.samples[0].segment, view.samples[1].segment);
        assert_ne!(view.samples[1].segment, view.samples[2].segment);
        let disk = fs::read_to_string(s.directory.join("20000.jsonl")).unwrap();
        assert!(!disk.contains("private@example.com"));
        fs::remove_dir_all(s.directory).unwrap();
    }
    #[test]
    fn identity_changes_empty_results_and_missing_identity_do_not_join() {
        let mut s = store();
        let now = 20_000 * DAY_MS;
        s.record("codex", Some("a"), &rows(80.0), now).unwrap();
        s.record("codex", Some("b"), &rows(10.0), now + 1000)
            .unwrap();
        s.record("codex", None, &rows(11.0), now + INTERVAL_MS)
            .unwrap();
        s.record("codex", None, &rows(12.0), now + 2 * INTERVAL_MS)
            .unwrap();
        s.record("claude", Some("org"), &[], now).unwrap();
        let view = s
            .read("codex", now - DAY_MS, now + 2 * INTERVAL_MS)
            .unwrap();
        assert_eq!(view.samples.len(), 4);
        assert!(view
            .samples
            .windows(2)
            .all(|pair| pair[0].segment != pair[1].segment));
        assert!(s
            .read("claude", now - DAY_MS, now)
            .unwrap()
            .samples
            .is_empty());
        fs::remove_dir_all(s.directory).unwrap();
    }
    #[test]
    fn team_account_keeps_its_own_history() {
        let mut s = store();
        let now = 20_000 * DAY_MS;
        s.record("codex", Some("personal"), &rows(10.0), now)
            .unwrap();
        s.record("codex_team", Some("team"), &rows(50.0), now + 1000)
            .unwrap();
        s.record("codex", Some("personal"), &rows(11.0), now + INTERVAL_MS)
            .unwrap();
        let personal = s.read("codex", now - DAY_MS, now + INTERVAL_MS).unwrap();
        let team = s
            .read("codex_team", now - DAY_MS, now + INTERVAL_MS)
            .unwrap();
        assert_eq!(personal.samples.len(), 2);
        assert_eq!(personal.samples[0].segment, personal.samples[1].segment);
        assert_eq!(team.samples.len(), 1);
        assert_eq!(team.samples[0].windows[0].used_percent, 50.0);
        assert!(s
            .read("antigravity", now - DAY_MS, now)
            .unwrap()
            .samples
            .is_empty());
        fs::remove_dir_all(s.directory).unwrap();
    }
    #[test]
    fn each_codex_account_id_names_one_history() {
        assert_eq!(
            codex_account_provider("team").as_deref(),
            Some("codex_team")
        );
        assert_eq!(
            codex_account_provider("mio2k3x").as_deref(),
            Some("codex_mio2k3x")
        );
        for id in ["", "Team", "a_b", "../x", "abcdefghijklmnopq"] {
            assert_eq!(codex_account_provider(id), None, "{id}");
        }
        assert!(known_provider("codex_team") && known_provider("codex_f1x2"));
        assert!(
            !known_provider("codex_") && !known_provider("codex_Team") && !known_provider("gemini")
        );
    }
    #[test]
    fn retention_and_partial_records_preserve_valid_history() {
        let mut s = store();
        let now = 20_000 * DAY_MS;
        s.record("claude", Some("org"), &rows(1.0), now - 91 * DAY_MS)
            .unwrap();
        fs::write(s.directory.join("keep.txt"), "unrelated").unwrap();
        // A damaged byte and a record cut off by an interrupted write.
        fs::write(s.directory.join("20000.jsonl"), b"\xff\xfe\r\n{partial").unwrap();
        s.record("claude", Some("org"), &rows(2.0), now).unwrap();
        let view = s.read("claude", now - 90 * DAY_MS, now).unwrap();
        assert_eq!(view.samples.len(), 1);
        assert_eq!(
            view.warning.as_deref(),
            Some("Skipped 2 unreadable history records.")
        );
        assert!(!s.directory.join("19909.jsonl").exists());
        assert!(s.directory.join("keep.txt").exists());
        assert!(s.read("../other", now - DAY_MS, now).is_err());
        assert!(s.read("claude", now - 91 * DAY_MS, now).is_err());
        assert!(s.read("claude", now, now - 1).is_err());
        fs::remove_dir_all(s.directory).unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn an_old_file_in_use_does_not_stop_recording() {
        use std::os::windows::fs::OpenOptionsExt;
        let mut s = store();
        let now = 20_000 * DAY_MS;
        fs::create_dir_all(&s.directory).unwrap();
        let old = s.directory.join("19900.jsonl");
        fs::write(&old, "").unwrap();
        let in_use = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&old)
            .unwrap();
        assert!(s.record("claude", Some("org"), &rows(1.0), now).unwrap());
        drop(in_use);
        // Tried again with the next reading.
        let next = now + INTERVAL_MS;
        assert!(s.record("claude", Some("org"), &rows(2.0), next).unwrap());
        assert!(!old.exists());
        assert_eq!(s.read("claude", now - 1, next).unwrap().samples.len(), 2);
        fs::remove_dir_all(s.directory).unwrap();
    }
}
