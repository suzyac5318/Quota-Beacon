use std::{
    io::{self, BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use serde_json::Value;

use crate::models::{ModelPoolQuota, ProviderSnapshot, UsageWindow};

const PROVIDER_ID: &str = "antigravity";
const DISPLAY_NAME: &str = "ANTIGRAVITY";
const CLI_TIMEOUT: Duration = Duration::from_secs(25);
const CHILD_REAP_TIMEOUT: Duration = Duration::from_secs(8);
const COMMAND_CWD_DIR: &str = "quota-beacon-agy-cwd";
const SHORT_WINDOW_SECONDS: u64 = 18_000;
const WEEKLY_WINDOW_SECONDS: u64 = 604_800;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AntigravityLoginRevision {
    pub unified_session: Option<(SystemTime, u64)>,
    pub oauth_token: Option<(SystemTime, u64)>,
}

fn format_file_revision(revision: Option<(SystemTime, u64)>) -> String {
    match revision {
        Some((modified, len)) => {
            let nanos = modified
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0);
            format!("{nanos}:{len}")
        }
        None => "none".into(),
    }
}

impl AntigravityLoginRevision {
    pub(crate) fn fingerprint(&self) -> String {
        format!(
            "u:{}|o:{}",
            format_file_revision(self.unified_session),
            format_file_revision(self.oauth_token)
        )
    }
}

fn file_revision(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

pub(crate) fn login_revision() -> AntigravityLoginRevision {
    let Some(home) = dirs::home_dir() else {
        return AntigravityLoginRevision::default();
    };
    AntigravityLoginRevision {
        unified_session: file_revision(&home.join(".gemini").join("antigravity-unified-session")),
        oauth_token: file_revision(
            &home
                .join(".gemini")
                .join("antigravity-cli")
                .join("antigravity-oauth-token"),
        ),
    }
}

pub(crate) fn resolve_cli_path() -> Option<PathBuf> {
    if let Some(override_path) = std::env::var_os("AGY_CLI_PATH") {
        let candidate = PathBuf::from(override_path);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        let official = PathBuf::from(local_app_data)
            .join("agy")
            .join("bin")
            .join("agy.exe");
        if official.is_file() {
            return Some(official);
        }
    }

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in ["agy.exe", "agy"] {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    None
}

fn looks_like_auth_error(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("not logged in")
        || lower.contains("sign in")
        || lower.contains("login")
        || lower.contains("unauthenticated")
        || lower.contains("unauthorized")
        || lower.contains("authenticate")
}

fn clamp_percent(fraction: f64) -> f64 {
    (fraction * 100.0).clamp(0.0, 100.0)
}

fn slugify_pool_id(name: &str, fallback_index: usize) -> String {
    let mut slug = String::new();
    let mut last_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        format!("pool-{}", fallback_index + 1)
    } else {
        trimmed.to_string()
    }
}

fn parse_window_kind(bucket: &Value) -> Option<&'static str> {
    let window = bucket
        .get("window")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let id = bucket
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let name = bucket
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase();

    if window == "5h" || window.contains("five") || id.contains("5h") || name.contains("five hour") || name.contains("5-hour") {
        return Some("short");
    }
    if window == "weekly" || window.contains("week") || id.contains("weekly") || name.contains("weekly") {
        return Some("weekly");
    }
    None
}

fn parse_bucket_window(bucket: &Value, window_seconds: u64) -> Option<UsageWindow> {
    let fraction = bucket.get("remaining_fraction").and_then(Value::as_f64)?;
    if !fraction.is_finite() {
        return None;
    }
    let resets_at = bucket
        .get("reset_time")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    Some(UsageWindow {
        remaining_percent: clamp_percent(fraction),
        resets_at,
        window_seconds,
    })
}

pub(crate) fn parse_usage_output(stdout: &str, stderr: &str, success: bool) -> ProviderSnapshot {
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        let combined = stderr.trim();
        if looks_like_auth_error(combined) {
            return ProviderSnapshot::failure_for(
                PROVIDER_ID,
                DISPLAY_NAME,
                "signed_out",
                "Please sign in to Antigravity CLI (run `agy login`).",
            );
        }
        return ProviderSnapshot::failure_for(
            PROVIDER_ID,
            DISPLAY_NAME,
            "unavailable",
            "Antigravity CLI returned no usage data.",
        );
    }

    let parsed: Value = match serde_json::from_str(trimmed) {
        Ok(value) => value,
        Err(_) => {
            if looks_like_auth_error(trimmed) || looks_like_auth_error(stderr) {
                return ProviderSnapshot::failure_for(
                    PROVIDER_ID,
                    DISPLAY_NAME,
                    "signed_out",
                    "Please sign in to Antigravity CLI (run `agy login`).",
                );
            }
            return ProviderSnapshot::failure_for(
                PROVIDER_ID,
                DISPLAY_NAME,
                "unavailable",
                "Antigravity usage response format has changed.",
            );
        }
    };

    let status_str = parsed
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !success || (!status_str.is_empty() && !status_str.eq_ignore_ascii_case("SUCCESS")) {
        let err_text = parsed
            .get("error")
            .and_then(Value::as_str)
            .or_else(|| parsed.get("response").and_then(Value::as_str))
            .unwrap_or(stderr);
        if looks_like_auth_error(err_text) {
            return ProviderSnapshot::failure_for(
                PROVIDER_ID,
                DISPLAY_NAME,
                "signed_out",
                "Please sign in to Antigravity CLI (run `agy login`).",
            );
        }
        return ProviderSnapshot::failure_for(
            PROVIDER_ID,
            DISPLAY_NAME,
            "unavailable",
            "Antigravity quota is temporarily unavailable. It will retry automatically.",
        );
    }

    let groups = parsed
        .pointer("/command/data/groups")
        .and_then(Value::as_array)
        .or_else(|| parsed.get("groups").and_then(Value::as_array));

    let Some(groups) = groups else {
        return ProviderSnapshot::failure_for(
            PROVIDER_ID,
            DISPLAY_NAME,
            "unavailable",
            "Antigravity usage response is missing quota groups.",
        );
    };

    let mut pools = Vec::new();
    for (index, group) in groups.iter().enumerate() {
        let name = group
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("Models")
            .to_owned();
        let mut short_window = None;
        let mut weekly_window = None;
        if let Some(buckets) = group.get("buckets").and_then(Value::as_array) {
            for bucket in buckets {
                match parse_window_kind(bucket) {
                    Some("short") => {
                        if let Some(window) = parse_bucket_window(bucket, SHORT_WINDOW_SECONDS) {
                            short_window = Some(window);
                        }
                    }
                    Some("weekly") => {
                        if let Some(window) = parse_bucket_window(bucket, WEEKLY_WINDOW_SECONDS) {
                            weekly_window = Some(window);
                        }
                    }
                    _ => {}
                }
            }
        }
        if short_window.is_some() || weekly_window.is_some() {
            pools.push(ModelPoolQuota {
                id: slugify_pool_id(&name, index),
                name,
                short_window,
                weekly_window,
            });
        }
    }

    if pools.is_empty() {
        return ProviderSnapshot::failure_for(
            PROVIDER_ID,
            DISPLAY_NAME,
            "unavailable",
            "Antigravity usage response has no quota windows.",
        );
    }

    let gemini_pool = pools
        .iter()
        .find(|pool| pool.name.to_ascii_lowercase().contains("gemini"));

    let short_window = gemini_pool
        .and_then(|pool| pool.short_window.clone())
        .or_else(|| pools.iter().find_map(|pool| pool.short_window.clone()));

    let weekly_window = gemini_pool
        .and_then(|pool| pool.weekly_window.clone())
        .or_else(|| pools.iter().find_map(|pool| pool.weekly_window.clone()));

    ProviderSnapshot {
        provider: PROVIDER_ID.into(),
        display_name: DISPLAY_NAME.into(),
        plan: Some("AI".into()),
        short_window,
        weekly_window,
        reset_credits: None,
        reset_credit_expires_at: Vec::new(),
        model_pools: pools,
        updated_at: chrono::Utc::now().to_rfc3339(),
        status: "ok".into(),
        message: None,
    }
}

enum StdoutEvent {
    CompleteJson(String),
    Eof(String),
}

fn resolve_command_cwd() -> Option<PathBuf> {
    let dir = std::env::temp_dir().join(COMMAND_CWD_DIR);
    if std::fs::create_dir_all(&dir).is_ok() && dir.is_dir() {
        Some(dir)
    } else {
        None
    }
}

fn try_parse_complete_json(text: &str) -> Option<&str> {
    let trimmed = text.trim();
    if trimmed.is_empty() || !trimmed.starts_with('{') || !trimmed.ends_with('}') {
        return None;
    }
    if serde_json::from_str::<Value>(trimmed).is_ok() {
        Some(trimmed)
    } else {
        None
    }
}

fn drain_stdout_events(
    rx: &mpsc::Receiver<StdoutEvent>,
    early_stdout: &mut Option<String>,
    eof_stdout: &mut Option<String>,
) {
    for event in rx.try_iter() {
        match event {
            StdoutEvent::CompleteJson(json_text) => {
                *early_stdout = Some(json_text);
            }
            StdoutEvent::Eof(text) => {
                if !text.trim().is_empty() || eof_stdout.is_none() {
                    *eof_stdout = Some(text);
                }
            }
        }
    }
}

fn read_stdout_stream<R: Read>(reader: R, tx: &mpsc::Sender<StdoutEvent>) {
    let mut buf_reader = BufReader::new(reader);
    let mut accumulated = String::new();
    let mut line = String::new();
    loop {
        line.clear();
        match buf_reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                accumulated.push_str(&line);
                if let Some(json) = try_parse_complete_json(&accumulated) {
                    let _ = tx.send(StdoutEvent::CompleteJson(json.to_owned()));
                    let _ = io::copy(&mut buf_reader, &mut io::sink());
                    return;
                }
            }
            Err(_) => break,
        }
    }
    let _ = tx.send(StdoutEvent::Eof(accumulated));
}

fn reap_child_in_background(
    mut child: Child,
    stdout_handle: Option<thread::JoinHandle<()>>,
    stderr_handle: Option<thread::JoinHandle<String>>,
) {
    let _ = thread::Builder::new()
        .name("agy-reaper".into())
        .spawn(move || {
            let started = Instant::now();
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) => {
                        if started.elapsed() >= CHILD_REAP_TIMEOUT {
                            let _ = child.kill();
                            let _ = child.wait();
                            break;
                        }
                        thread::sleep(Duration::from_millis(100));
                    }
                    Err(_) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                }
            }
            if let Some(handle) = stdout_handle {
                let _ = handle.join();
            }
            if let Some(handle) = stderr_handle {
                let _ = handle.join();
            }
        });
}

pub(crate) fn fetch_snapshot_blocking() -> ProviderSnapshot {
    fetch_snapshot_blocking_with_cancel(None).unwrap_or_else(|| {
        ProviderSnapshot::failure_for(
            PROVIDER_ID,
            DISPLAY_NAME,
            "unavailable",
            "Antigravity quota is temporarily unavailable. It will retry automatically.",
        )
    })
}

pub(crate) fn fetch_snapshot_blocking_with_cancel(
    generation: Option<(&AtomicU64, u64)>,
) -> Option<ProviderSnapshot> {
    fetch_snapshot_once(generation)
}

fn fetch_snapshot_once(generation: Option<(&AtomicU64, u64)>) -> Option<ProviderSnapshot> {
    let is_cancelled =
        || generation.is_some_and(|(atom, expected)| atom.load(Ordering::SeqCst) != expected);

    if is_cancelled() {
        return None;
    }

    let Some(binary) = resolve_cli_path() else {
        return Some(ProviderSnapshot::failure_for(
            PROVIDER_ID,
            DISPLAY_NAME,
            "unavailable",
            "Antigravity CLI (agy) is not installed.",
        ));
    };

    let mut command = Command::new(&binary);
    command
        .args(["usage", "--json"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(cwd) = resolve_command_cwd() {
        command.current_dir(cwd);
    }

    #[cfg(windows)]
    {
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(_) => {
            return Some(ProviderSnapshot::failure_for(
                PROVIDER_ID,
                DISPLAY_NAME,
                "unavailable",
                "Failed to launch Antigravity CLI (agy).",
            ));
        }
    };

    let (tx, rx) = mpsc::channel::<StdoutEvent>();
    let stdout_handle = child.stdout.take().map(|pipe| {
        thread::spawn(move || {
            read_stdout_stream(pipe, &tx);
        })
    });
    let stderr_handle = child.stderr.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut buf = String::new();
            let _ = pipe.read_to_string(&mut buf);
            buf
        })
    });

    let started = Instant::now();
    let mut early_stdout = None;
    let mut eof_stdout = None;
    let mut exited = None;
    let mut timed_out = false;

    loop {
        if is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        match rx.recv_timeout(Duration::from_millis(15)) {
            Ok(StdoutEvent::CompleteJson(json_text)) => {
                if is_cancelled() {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                let candidate = parse_usage_output(&json_text, "", true);
                if candidate.status == "ok" || candidate.status == "signed_out" {
                    reap_child_in_background(child, stdout_handle, stderr_handle);
                    return Some(candidate);
                }
                early_stdout = Some(json_text);
            }
            Ok(StdoutEvent::Eof(text)) => {
                eof_stdout = Some(text);
                break;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if started.elapsed() >= CLI_TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    timed_out = true;
                    break;
                }
                match child.try_wait() {
                    Ok(Some(status)) => {
                        exited = Some(status);
                        break;
                    }
                    Ok(None) => {}
                    Err(_) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        timed_out = true;
                        break;
                    }
                }
            }
        }
    }

    let exit_status = if timed_out {
        None
    } else if let Some(status) = exited {
        Some(status)
    } else {
        loop {
            if is_cancelled() {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) => {
                    if started.elapsed() >= CLI_TIMEOUT {
                        let _ = child.kill();
                        let _ = child.wait();
                        break None;
                    }
                    thread::sleep(Duration::from_millis(15));
                }
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
            }
        }
    };

    if is_cancelled() {
        return None;
    }

    if let Some(handle) = stdout_handle {
        let _ = handle.join();
    }
    drain_stdout_events(&rx, &mut early_stdout, &mut eof_stdout);
    let stderr = stderr_handle
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();

    if is_cancelled() {
        return None;
    }

    let Some(status) = exit_status else {
        return Some(ProviderSnapshot::failure_for(
            PROVIDER_ID,
            DISPLAY_NAME,
            "unavailable",
            "Antigravity CLI timed out while reading quota.",
        ));
    };

    let stdout = early_stdout.or(eof_stdout).unwrap_or_default();
    Some(parse_usage_output(&stdout, &stderr, status.success()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_JSON: &str = r#"{
      "conversation_id": "",
      "status": "SUCCESS",
      "response": "Gemini Models\tWeekly Limit Remaining\t97%\t2026-12-27T01:23:00Z\n",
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
                  "remaining_fraction": 0.9713314,
                  "reset_time": "2026-12-27T01:23:00Z"
                },
                {
                  "id": "gemini-5h",
                  "name": "Five Hour Limit Remaining",
                  "window": "5h",
                  "remaining_fraction": 0.8953256,
                  "reset_time": "2026-12-25T09:05:17Z"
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
                  "remaining_fraction": 0.8746341,
                  "reset_time": "2027-01-01T04:24:29Z"
                },
                {
                  "id": "3p-5h",
                  "name": "Five Hour Limit Remaining",
                  "window": "5h",
                  "remaining_fraction": 0.7492682,
                  "reset_time": "2026-12-25T09:24:29Z"
                }
              ]
            }
          ]
        }
      }
    }"#;

    #[test]
    fn parses_dual_pool_usage_and_prefers_gemini_as_primary_windows() {
        let snapshot = parse_usage_output(SAMPLE_JSON, "", true);
        assert_eq!(snapshot.provider, "antigravity");
        assert_eq!(snapshot.display_name, "ANTIGRAVITY");
        assert_eq!(snapshot.status, "ok");
        assert_eq!(snapshot.model_pools.len(), 2);

        let short = snapshot.short_window.as_ref().unwrap();
        assert!((short.remaining_percent - 89.53256).abs() < 0.01);
        assert_eq!(short.resets_at.as_deref(), Some("2026-12-25T09:05:17Z"));
        assert_eq!(short.window_seconds, 18_000);

        let weekly = snapshot.weekly_window.as_ref().unwrap();
        assert!((weekly.remaining_percent - 97.13314).abs() < 0.01);
        assert_eq!(weekly.resets_at.as_deref(), Some("2026-12-27T01:23:00Z"));
        assert_eq!(weekly.window_seconds, 604_800);

        assert_eq!(snapshot.model_pools[0].id, "gemini-models");
        assert_eq!(snapshot.model_pools[1].id, "claude-and-gpt-models");
    }

    #[test]
    fn keeps_gemini_hundred_percent_primary_even_when_claude_is_lower() {
        let json = r#"{
          "status": "SUCCESS",
          "command": {
            "name": "usage",
            "data": {
              "groups": [
                {
                  "name": "Claude and GPT models",
                  "buckets": [
                    { "id": "3p-5h", "name": "Five Hour Limit Remaining", "window": "5h", "remaining_fraction": 0.75, "reset_time": "2026-12-25T09:24:29Z" },
                    { "id": "3p-weekly", "name": "Weekly Limit Remaining", "window": "weekly", "remaining_fraction": 0.87, "reset_time": "2027-01-01T04:24:29Z" }
                  ]
                },
                {
                  "name": "Gemini Models",
                  "buckets": [
                    { "id": "gemini-5h", "name": "Five Hour Limit Remaining", "window": "5h", "remaining_fraction": 1.0, "reset_time": "2026-12-25T14:00:00Z" },
                    { "id": "gemini-weekly", "name": "Weekly Limit Remaining", "window": "weekly", "remaining_fraction": 0.74, "reset_time": "2026-12-27T01:23:00Z" }
                  ]
                }
              ]
            }
          }
        }"#;
        let snapshot = parse_usage_output(json, "", true);
        assert_eq!(snapshot.status, "ok");
        assert!((snapshot.short_window.as_ref().unwrap().remaining_percent - 100.0).abs() < 0.01);
        assert_eq!(snapshot.short_window.as_ref().unwrap().resets_at.as_deref(), Some("2026-12-25T14:00:00Z"));
        assert!((snapshot.weekly_window.as_ref().unwrap().remaining_percent - 74.0).abs() < 0.01);
    }

    #[test]
    fn falls_back_to_first_pool_when_gemini_pool_is_absent() {
        let json = r#"{
          "status": "SUCCESS",
          "command": {
            "name": "usage",
            "data": {
              "groups": [
                {
                  "name": "Claude and GPT models",
                  "buckets": [
                    { "id": "3p-5h", "name": "Five Hour Limit Remaining", "window": "5h", "remaining_fraction": 0.62, "reset_time": "2026-12-25T09:24:29Z" },
                    { "id": "3p-weekly", "name": "Weekly Limit Remaining", "window": "weekly", "remaining_fraction": 0.80, "reset_time": "2027-01-01T04:24:29Z" }
                  ]
                }
              ]
            }
          }
        }"#;
        let snapshot = parse_usage_output(json, "", true);
        assert_eq!(snapshot.status, "ok");
        assert!((snapshot.short_window.as_ref().unwrap().remaining_percent - 62.0).abs() < 0.01);
        assert!((snapshot.weekly_window.as_ref().unwrap().remaining_percent - 80.0).abs() < 0.01);
    }

    #[test]
    fn maps_auth_errors_to_signed_out() {
        let snapshot = parse_usage_output("", "Error: user is not logged in. Please sign in.", false);
        assert_eq!(snapshot.provider, "antigravity");
        assert_eq!(snapshot.status, "signed_out");
    }

    #[test]
    fn maps_malformed_or_empty_groups_to_unavailable() {
        let bad = parse_usage_output("not-json", "", true);
        assert_eq!(bad.status, "unavailable");

        let empty = parse_usage_output(r#"{"status":"SUCCESS","command":{"name":"usage","data":{"groups":[]}}}"#, "", true);
        assert_eq!(empty.status, "unavailable");
    }

    #[test]
    fn detects_complete_json_across_single_and_multiline_outputs() {
        assert_eq!(try_parse_complete_json("{\"ok\":true}\n"), Some("{\"ok\":true}"));
        assert_eq!(try_parse_complete_json("{\n  \"ok\": true\n}\n"), Some("{\n  \"ok\": true\n}"));
        assert_eq!(try_parse_complete_json("{\n  \"ok\":"), None);
        assert_eq!(try_parse_complete_json("plain log line\n"), None);
    }

    struct BlockingAfterFirstLineReader {
        first_chunk: Option<Vec<u8>>,
        release_rx: mpsc::Receiver<()>,
    }

    impl Read for BlockingAfterFirstLineReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if let Some(chunk) = self.first_chunk.take() {
                let len = chunk.len().min(buf.len());
                buf[..len].copy_from_slice(&chunk[..len]);
                return Ok(len);
            }
            let _ = self.release_rx.recv();
            Ok(0)
        }
    }

    #[test]
    fn read_stdout_stream_emits_complete_json_before_eof() {
        let (release_tx, release_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let reader = BlockingAfterFirstLineReader {
            first_chunk: Some(b"{\"status\":\"SUCCESS\",\"command\":{\"data\":{\"groups\":[]}}}\n".to_vec()),
            release_rx,
        };

        let worker = thread::spawn(move || {
            read_stdout_stream(reader, &event_tx);
        });

        match event_rx.recv_timeout(Duration::from_millis(200)) {
            Ok(StdoutEvent::CompleteJson(json)) => {
                assert_eq!(json, "{\"status\":\"SUCCESS\",\"command\":{\"data\":{\"groups\":[]}}}");
            }
            _ => panic!("expected CompleteJson before EOF"),
        }

        let _ = release_tx.send(());
        worker.join().unwrap();
    }

    #[test]
    fn drain_stdout_events_recovers_complete_json_queued_after_loop_break() {
        let (tx, rx) = mpsc::channel();
        let json = "{\"status\":\"SUCCESS\",\"command\":{\"data\":{\"groups\":[]}}}".to_string();
        tx.send(StdoutEvent::CompleteJson(json.clone())).unwrap();
        tx.send(StdoutEvent::Eof(String::new())).unwrap();

        let mut early_stdout = None;
        let mut eof_stdout = None;
        drain_stdout_events(&rx, &mut early_stdout, &mut eof_stdout);

        assert_eq!(early_stdout.as_deref(), Some(json.as_str()));
        assert_eq!(eof_stdout.as_deref(), Some(""));
        assert_eq!(early_stdout.or(eof_stdout).as_deref(), Some(json.as_str()));
    }

    #[test]
    fn login_revision_fingerprint_changes_when_metadata_changes() {
        let empty = AntigravityLoginRevision::default();
        let t1 = UNIX_EPOCH + Duration::from_secs(100);
        let t2 = UNIX_EPOCH + Duration::from_secs(101);
        let rev_a = AntigravityLoginRevision {
            unified_session: Some((t1, 0)),
            oauth_token: Some((t1, 643)),
        };
        let rev_b = AntigravityLoginRevision {
            unified_session: Some((t2, 0)),
            oauth_token: Some((t1, 643)),
        };
        let rev_c = AntigravityLoginRevision {
            unified_session: Some((t1, 0)),
            oauth_token: Some((t1, 644)),
        };

        assert_ne!(empty.fingerprint(), rev_a.fingerprint());
        assert_ne!(rev_a.fingerprint(), rev_b.fingerprint());
        assert_ne!(rev_a.fingerprint(), rev_c.fingerprint());
        assert_eq!(rev_a.fingerprint(), rev_a.clone().fingerprint());
    }

    #[test]
    fn fetch_snapshot_cancels_immediately_when_generation_changes() {
        let generation = AtomicU64::new(2);
        assert!(fetch_snapshot_blocking_with_cancel(Some((&generation, 1))).is_none());
    }
}
