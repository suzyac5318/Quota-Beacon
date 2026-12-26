#[cfg(windows)]
mod windows_impl {
    use std::{
        collections::{HashMap, HashSet},
        fs::{self, File},
        io::{BufRead, BufReader, Read, Seek, SeekFrom},
        path::{Path, PathBuf},
        sync::{Arc, Mutex},
        thread,
        time::{Duration, Instant},
    };

    use tauri::{AppHandle, Emitter};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HWND, LPARAM},
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible,
        },
    };

    use crate::token_usage;

    const ACTIVE_POLL_INTERVAL: Duration = Duration::from_millis(500);
    const BACKGROUND_POLL_INTERVAL: Duration = Duration::from_secs(1);
    const DORMANT_POLL_INTERVAL: Duration = Duration::from_secs(2);
    const ACTIVE_TOKEN_REFRESH_INTERVAL: Duration = Duration::from_secs(2);
    const BACKGROUND_TOKEN_REFRESH_INTERVAL: Duration = Duration::from_secs(10);
    const FULL_SESSION_DISCOVERY_INTERVAL: Duration = Duration::from_secs(10);
    const LOG_DISCOVERY_INTERVAL: Duration = Duration::from_secs(5);

    #[derive(Default)]
    struct LogTail {
        path: Option<PathBuf>,
        offset: u64,
        last_discovery: Option<Instant>,
    }

    #[derive(Clone, Debug)]
    struct ActivityEvent {
        renderer_window_id: String,
        conversation_id: String,
        route_only: bool,
    }

    unsafe extern "system" fn enum_window(hwnd: HWND, lparam: LPARAM) -> i32 {
        if IsWindowVisible(hwnd) != 0 && is_codex_window(hwnd) {
            let windows = &mut *(lparam as *mut Vec<isize>);
            windows.push(hwnd as isize);
        }
        1
    }

    unsafe fn is_codex_window(hwnd: HWND) -> bool {
        let mut process_id = 0;
        GetWindowThreadProcessId(hwnd, &mut process_id);
        if process_id == 0 {
            return false;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
        if process.is_null() {
            return false;
        }
        let mut buffer = vec![0u16; 1024];
        let mut length = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length) != 0;
        CloseHandle(process);
        if !ok {
            return false;
        }
        let path = String::from_utf16_lossy(&buffer[..length as usize]).to_ascii_lowercase();
        path.ends_with("\\chatgpt.exe") && path.contains("\\openai.codex_")
    }

    fn enumerate_codex_windows() -> Vec<isize> {
        let mut windows = Vec::new();
        unsafe {
            EnumWindows(Some(enum_window), &mut windows as *mut Vec<isize> as LPARAM);
        }
        windows
    }

    fn logs_roots() -> Vec<PathBuf> {
        let Some(local_dir) = dirs::data_local_dir() else {
            return Vec::new();
        };
        let mut roots = Vec::new();
        for candidate in [
            local_dir.join("Codex/Logs"),
            local_dir.join("OpenAI/Codex/Logs"),
        ] {
            if candidate.is_dir() {
                roots.push(candidate);
            }
        }
        let packages = local_dir.join("Packages");
        if let Ok(entries) = fs::read_dir(packages) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !name.starts_with("OpenAI.Codex_") {
                    continue;
                }
                let path = entry.path().join("LocalCache/Local/Codex/Logs");
                if path.is_dir() {
                    roots.push(path);
                }
            }
        }
        roots
    }

    fn newest_log_in_roots(roots: &[PathBuf], pid: u32) -> Option<PathBuf> {
        fn visit(
            directory: &Path,
            marker: &str,
            newest: &mut Option<(std::time::SystemTime, PathBuf)>,
        ) {
            let Ok(entries) = fs::read_dir(directory) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    visit(&path, marker, newest);
                } else if path.extension().and_then(|value| value.to_str()) == Some("log")
                    && entry.file_name().to_string_lossy().contains(marker)
                {
                    let modified = entry.metadata().and_then(|value| value.modified()).ok();
                    if let Some(modified) = modified {
                        let is_newer = newest.as_ref().is_none_or(|current| {
                            modified > current.0 || (modified == current.0 && path > current.1)
                        });
                        if is_newer {
                            *newest = Some((modified, path));
                        }
                    }
                }
            }
        }
        let marker = format!("-{pid}-t0-");
        let mut newest = None;
        for root in roots {
            visit(root, &marker, &mut newest);
        }
        newest.map(|(_, path)| path)
    }

    fn field(line: &str, name: &str) -> Option<String> {
        let start = line.find(name)? + name.len();
        let value = &line[start..];
        let end = value.find(char::is_whitespace).unwrap_or(value.len());
        Some(value[..end].trim_matches('"').to_string())
    }

    fn activity_event(line: &str) -> Option<ActivityEvent> {
        // Desktop logs the visible route separately from background thread activity.
        if line.contains("IAB_LIFECYCLE received browser sidebar owner sync") {
            let route = field(line, "ownerRoutePath=")?;
            let id = route.strip_prefix("/local/")
                .filter(|id| uuid::Uuid::parse_str(id).is_ok())
                .unwrap_or_default();
            return Some(ActivityEvent {
                renderer_window_id: field(line, "windowId=")?,
                conversation_id: id.to_owned(),
                route_only: true,
            });
        }
        if !line.contains("rendererWindowFocused=true") {
            return None;
        }
        let explicitly_active = line.contains("thread_stream_view_activity_changed active=true");
        let conversation_created = line.contains("Conversation created");
        let thread_activity = line.contains("threadId=");
        if !explicitly_active && !conversation_created && !thread_activity {
            return None;
        }
        Some(ActivityEvent {
            route_only: false,
            renderer_window_id: field(line, "rendererWindowId=")?,
            conversation_id: field(line, "conversationId=").or_else(|| field(line, "threadId="))?,
        })
    }

    impl LogTail {
        fn read_events(&mut self, pid: u32) -> Vec<ActivityEvent> {
            let should_discover = self.path.is_none()
                || self
                    .last_discovery
                    .is_none_or(|last| last.elapsed() >= LOG_DISCOVERY_INTERVAL);
            let path = if should_discover {
                self.last_discovery = Some(Instant::now());
                newest_log_in_roots(&logs_roots(), pid).or_else(|| self.path.clone())
            } else {
                self.path.clone()
            };
            let Some(path) = path else { return Vec::new() };
            self.read_events_from_path(path)
        }

        fn read_events_from_path(&mut self, path: PathBuf) -> Vec<ActivityEvent> {
            let initial_read = self.path.as_ref() != Some(&path);
            if initial_read {
                self.path = Some(path.clone());
                self.offset = fs::metadata(&path)
                    .map(|metadata| metadata.len().saturating_sub(8 * 1024 * 1024))
                    .unwrap_or(0);
            }
            let Ok(mut file) = File::open(path) else {
                return Vec::new();
            };
            if file.metadata().is_ok_and(|metadata| metadata.len() < self.offset) {
                self.offset = 0;
            }
            let skip_partial = if initial_read && self.offset > 0 {
                let mut previous = [0];
                file.seek(SeekFrom::Start(self.offset - 1)).is_ok()
                    && file.read_exact(&mut previous).is_ok()
                    && previous[0] != b'\n'
            } else {
                false
            };
            if file.seek(SeekFrom::Start(self.offset)).is_err() {
                return Vec::new();
            }
            let mut reader = BufReader::new(file);
            if skip_partial {
                let mut partial = String::new();
                let _ = reader.read_line(&mut partial);
            }
            let mut events = Vec::new();
            let mut line = String::new();
            loop {
                let line_start = reader.stream_position().unwrap_or(self.offset);
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                if !line.ends_with('\n') {
                    // Keep an unfinished appended line for the next poll.
                    let _ = reader.seek(SeekFrom::Start(line_start));
                    break;
                }
                if let Some(event) = activity_event(&line) {
                    events.push(event);
                }
                line.clear();
            }
            if let Ok(offset) = reader.stream_position() {
                self.offset = offset;
            }
            if initial_read {
                events.pop().into_iter().collect()
            } else {
                events
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::io::Write;

        #[test]
        fn visible_route_overrides_background_conversation_and_clears_on_navigation() {
            let id = "11111111-2222-4333-8444-555555555555";
            let prefix = "IAB_LIFECYCLE received browser sidebar owner sync conversationId=other windowId=2";
            let event = activity_event(&format!("{prefix} ownerRoutePath=/local/{id}")).unwrap();
            assert_eq!(event.conversation_id, id);
            assert_eq!(event.renderer_window_id, "2");
            assert!(activity_event(&format!("{prefix} ownerRoutePath=/settings")).unwrap().conversation_id.is_empty());
            assert!(activity_event("thread_stream_view_activity_changed active=true conversationId=other").is_none());
        }

        fn event(id: &str) -> String {
            format!("threadId={id} rendererWindowId=1 rendererWindowFocused=true\n")
        }

        #[test]
        fn reads_the_first_appended_event_and_retries_partial_lines() {
            let path = std::env::temp_dir().join(format!("quota-log-test-{}.log", uuid::Uuid::new_v4()));
            fs::write(&path, event("first")).unwrap();
            let mut tail = LogTail::default();
            assert_eq!(tail.read_events_from_path(path.clone())[0].conversation_id, "first");
            let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
            file.write_all(event("second").as_bytes()).unwrap();
            assert_eq!(tail.read_events_from_path(path.clone())[0].conversation_id, "second");
            file.write_all(event("third").trim_end().as_bytes()).unwrap();
            assert!(tail.read_events_from_path(path.clone()).is_empty());
            file.write_all(b"\n").unwrap();
            assert_eq!(tail.read_events_from_path(path.clone())[0].conversation_id, "third");
            drop(file);
            fs::write(&path, event("new")).unwrap();
            assert_eq!(tail.read_events_from_path(path.clone())[0].conversation_id, "new");
            fs::remove_file(path).unwrap();
        }

        #[test]
        fn finds_newest_matching_log_across_legacy_and_new_roots() {
            let base = std::env::temp_dir().join(format!("quota-log-roots-{}", uuid::Uuid::new_v4()));
            let legacy_root = base.join("packages/Logs/2026/12/25");
            let new_root = base.join("local/Logs/2026/12/26");
            fs::create_dir_all(&legacy_root).unwrap();
            fs::create_dir_all(&new_root).unwrap();

            let other_pid_log = legacy_root.join("codex-desktop-old-99999-t0-i1-000000-0.log");
            let target_new_log = new_root.join("codex-desktop-new-45316-t0-i1-040332-0.log");
            fs::write(&other_pid_log, "old").unwrap();
            fs::write(&target_new_log, "new").unwrap();

            let roots = vec![legacy_root.clone(), new_root.clone()];
            assert_eq!(newest_log_in_roots(&roots, 45316), Some(target_new_log.clone()));

            // When both roots contain matching PID logs, pick the newer modified time.
            let target_legacy_log = legacy_root.join("codex-desktop-old-45316-t0-i1-010000-0.log");
            fs::write(&target_legacy_log, "legacy-match").unwrap();
            thread::sleep(Duration::from_millis(25));
            let target_newer_log = new_root.join("codex-desktop-new-45316-t0-i1-040332-1.log");
            fs::write(&target_newer_log, "newer-match").unwrap();
            assert_eq!(newest_log_in_roots(&roots, 45316), Some(target_newer_log));

            fs::remove_dir_all(base).unwrap();
        }
    }

    pub fn start(
        app: AppHandle,
        cache: Arc<Mutex<token_usage::TokenUsageCache>>,
        latest_usage: Arc<Mutex<crate::models::ConversationTokenUsage>>,
    ) {
        thread::spawn(move || {
            let mut log_tail = LogTail::default();
            let mut log_pid = 0;
            let mut renderer_to_hwnd: HashMap<String, isize> = HashMap::new();
            let mut conversations: HashMap<isize, String> = HashMap::new();
            let mut latest_activity: Option<ActivityEvent> = None;
            let mut last_active_hwnd = None;
            let mut last_conversation_refresh: Option<Instant> = None;
            let mut last_full_session_discovery: Option<Instant> = None;

            loop {
                let window_handles: HashSet<isize> =
                    enumerate_codex_windows().into_iter().collect();
                let foreground = unsafe { GetForegroundWindow() } as isize;
                let codex_app_active = window_handles.contains(&foreground);
                if codex_app_active {
                    last_active_hwnd = Some(foreground);
                }

                let mut conversation_changed = false;
                let single = (window_handles.len() == 1)
                    .then(|| *window_handles.iter().next().unwrap());
                let mut pid = 0;
                if let Some(hwnd) = last_active_hwnd.filter(|h| window_handles.contains(h)).or(single) {
                    unsafe { GetWindowThreadProcessId(hwnd as HWND, &mut pid); }
                }
                if log_pid != pid {
                    log_pid = pid;
                    log_tail = LogTail::default();
                    latest_activity = None;
                    renderer_to_hwnd.clear();
                    conversations.clear();
                    conversation_changed = true;
                }
                let events = if pid == 0 { Vec::new() } else { log_tail.read_events(pid) };
                for event in events {
                    if event.route_only {
                        if let Some(hwnd) = single.or_else(|| renderer_to_hwnd.get(&event.renderer_window_id).copied()) {
                            renderer_to_hwnd.insert(event.renderer_window_id, hwnd);
                            conversation_changed |= conversations.get(&hwnd) != Some(&event.conversation_id);
                            conversations.insert(hwnd, event.conversation_id);
                            if single.is_some() { last_active_hwnd = Some(hwnd); }
                        }
                        continue;
                    }
                    latest_activity = Some(event.clone());
                    if codex_app_active {
                        renderer_to_hwnd.insert(event.renderer_window_id.clone(), foreground);
                    }
                    if let Some(hwnd) = renderer_to_hwnd.get(&event.renderer_window_id).copied() {
                        conversation_changed |=
                            conversations.get(&hwnd) != Some(&event.conversation_id);
                        conversations.insert(hwnd, event.conversation_id);
                    }
                }
                if codex_app_active && !conversations.contains_key(&foreground) {
                    if let Some(event) = latest_activity.as_ref().filter(|_| single.is_some()) {
                        renderer_to_hwnd.insert(event.renderer_window_id.clone(), foreground);
                        conversations.insert(foreground, event.conversation_id.clone());
                        conversation_changed = true;
                    }
                }

                renderer_to_hwnd.retain(|_, hwnd| window_handles.contains(hwnd));
                conversations.retain(|hwnd, _| window_handles.contains(hwnd));
                if last_active_hwnd.is_some_and(|hwnd| !window_handles.contains(&hwnd)) {
                    last_active_hwnd = None;
                }

                let token_refresh_interval = if codex_app_active {
                    ACTIVE_TOKEN_REFRESH_INTERVAL
                } else {
                    BACKGROUND_TOKEN_REFRESH_INTERVAL
                };
                let token_refresh_due = conversation_changed
                    || last_conversation_refresh
                        .is_none_or(|last| last.elapsed() >= token_refresh_interval);
                if token_refresh_due {
                    let conversation_id = last_active_hwnd
                        .and_then(|hwnd| conversations.get(&hwnd))
                        .map(String::as_str)
                        .filter(|id| !id.is_empty());
                    let discover = conversation_changed
                        || last_full_session_discovery
                            .is_none_or(|last| last.elapsed() >= FULL_SESSION_DISCOVERY_INTERVAL);
                    let payload = token_usage::scan_conversation(&cache, conversation_id, discover);
                    if let Ok(mut latest) = latest_usage.lock() {
                        *latest = payload.clone();
                    }
                    let _ = app.emit_to("widget", "conversation-token-usage", payload);
                    last_conversation_refresh = Some(Instant::now());
                    if discover && conversation_id.is_some() {
                        last_full_session_discovery = Some(Instant::now());
                    }
                }
                let poll_interval = if codex_app_active {
                    ACTIVE_POLL_INTERVAL
                } else if window_handles.is_empty() {
                    DORMANT_POLL_INTERVAL
                } else {
                    BACKGROUND_POLL_INTERVAL
                };
                thread::sleep(poll_interval);
            }
        });
    }
}

#[cfg(windows)]
pub use windows_impl::start;

#[cfg(not(windows))]
pub fn start(
    _app: tauri::AppHandle,
    _cache: std::sync::Arc<std::sync::Mutex<crate::token_usage::TokenUsageCache>>,
    _latest_usage: std::sync::Arc<std::sync::Mutex<crate::models::ConversationTokenUsage>>,
) {
}
