use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{BufRead, BufReader, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::{ConversationTokenUsage, TokenUsageSummary};

const TOKEN_USAGE_CACHE_SCHEMA_VERSION: u8 = 1;

#[derive(Clone, Default, Deserialize, Serialize)]
struct SessionUsage {
    session_id: String,
    has_session_meta: bool,
    input_tokens: u64,
    cached_input_tokens: u64,
    output_tokens: u64,
    reasoning_output_tokens: u64,
    total_tokens: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
struct SavedTimestamp {
    secs: u64,
    nanos: u32,
}

impl SavedTimestamp {
    fn from_system_time(time: SystemTime) -> Option<Self> {
        let duration = time.duration_since(UNIX_EPOCH).ok()?;
        Some(Self {
            secs: duration.as_secs(),
            nanos: duration.subsec_nanos(),
        })
    }
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
struct FileFingerprint {
    len: u64,
    modified: Option<SavedTimestamp>,
}

#[derive(Clone, Deserialize, Serialize)]
struct CachedSessionFile {
    fingerprint: FileFingerprint,
    parsed_len: u64,
    usage: SessionUsage,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
struct DbFingerprint {
    main: FileFingerprint,
    wal: Option<FileFingerprint>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct PersistedTokenUsageCache {
    schema_version: u8,
    files: HashMap<PathBuf, CachedSessionFile>,
    state_dbs: HashMap<PathBuf, DbFingerprint>,
    sessions: HashMap<String, SessionUsage>,
}

#[derive(Default)]
pub struct TokenUsageCache {
    cache_path: Option<PathBuf>,
    files: HashMap<PathBuf, CachedSessionFile>,
    state_dbs: HashMap<PathBuf, DbFingerprint>,
    sessions: HashMap<String, SessionUsage>,
}

fn parse_persisted_cache(raw: &[u8]) -> Option<PersistedTokenUsageCache> {
    let parsed = serde_json::from_slice::<PersistedTokenUsageCache>(raw).ok()?;
    (parsed.schema_version == TOKEN_USAGE_CACHE_SCHEMA_VERSION).then_some(parsed)
}

fn persist_cache(path: &Path, snapshot: &PersistedTokenUsageCache) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|_| "failed to create token usage cache directory".to_string())?;
    }
    let serialized = serde_json::to_vec(snapshot)
        .map_err(|_| "failed to serialize token usage cache".to_string())?;
    let temporary = path.with_extension("json.tmp");
    let backup = path.with_extension("json.bak");
    let mut file = fs::File::create(&temporary)
        .map_err(|_| "failed to create temporary token usage cache".to_string())?;
    file.write_all(&serialized)
        .and_then(|_| file.sync_all())
        .map_err(|_| "failed to write token usage cache".to_string())?;
    if path.exists() {
        let _ = fs::remove_file(&backup);
        fs::rename(path, &backup)
            .map_err(|_| "failed to back up token usage cache".to_string())?;
    }
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::rename(&backup, path);
        return Err(format!("failed to commit token usage cache: {error}"));
    }
    Ok(())
}

impl TokenUsageCache {
    pub fn load(path: PathBuf) -> Self {
        let backup = path.with_extension("json.bak");
        let loaded = fs::read(&path)
            .ok()
            .and_then(|raw| parse_persisted_cache(&raw))
            .or_else(|| fs::read(&backup).ok().and_then(|raw| parse_persisted_cache(&raw)));
        if let Some(parsed) = loaded {
            Self {
                cache_path: Some(path),
                files: parsed.files,
                state_dbs: parsed.state_dbs,
                sessions: parsed.sessions,
            }
        } else {
            Self {
                cache_path: Some(path),
                ..Self::default()
            }
        }
    }

    fn snapshot_for_persist(&self) -> Option<(PathBuf, PersistedTokenUsageCache)> {
        let path = self.cache_path.clone()?;
        Some((
            path,
            PersistedTokenUsageCache {
                schema_version: TOKEN_USAGE_CACHE_SCHEMA_VERSION,
                files: self.files.clone(),
                state_dbs: self.state_dbs.clone(),
                sessions: self.sessions.clone(),
            },
        ))
    }
}

fn file_fingerprint(path: &Path) -> Option<FileFingerprint> {
    let metadata = fs::metadata(path).ok()?;
    Some(FileFingerprint {
        len: metadata.len(),
        modified: metadata.modified().ok().and_then(SavedTimestamp::from_system_time),
    })
}

fn db_fingerprint(path: &Path) -> Option<DbFingerprint> {
    let main = file_fingerprint(path)?;
    let mut wal_os = path.as_os_str().to_os_string();
    wal_os.push("-wal");
    let wal = file_fingerprint(Path::new(&wal_os));
    Some(DbFingerprint { main, wal })
}

fn state_sqlite_version(file_name: &str) -> Option<u64> {
    let stem = file_name.strip_prefix("state_")?.strip_suffix(".sqlite")?;
    if stem.is_empty() || !stem.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    stem.parse::<u64>().ok()
}

fn state_sqlite_paths(home: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(home) else {
        return Vec::new();
    };
    let mut matches: Vec<(u64, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let version = state_sqlite_version(&name)?;
            Some((version, path))
        })
        .collect();
    matches.sort_by_key(|(version, path)| (*version, path.clone()));
    matches.into_iter().map(|(_, path)| path).collect()
}

#[cfg(windows)]
mod state_db {
    use std::{
        ffi::{c_char, c_int, c_void, CString},
        path::Path,
        ptr, slice,
        sync::OnceLock,
    };

    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    const SQLITE_OK: c_int = 0;
    const SQLITE_ROW: c_int = 100;
    const SQLITE_OPEN_READONLY: c_int = 0x0000_0001;
    const BUSY_TIMEOUT_MS: c_int = 1000;

    type OpenV2Fn =
        unsafe extern "system" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
    type CloseFn = unsafe extern "system" fn(*mut c_void) -> c_int;
    type BusyTimeoutFn = unsafe extern "system" fn(*mut c_void, c_int) -> c_int;
    type PrepareV2Fn = unsafe extern "system" fn(
        *mut c_void,
        *const c_char,
        c_int,
        *mut *mut c_void,
        *mut *const c_char,
    ) -> c_int;
    type StepFn = unsafe extern "system" fn(*mut c_void) -> c_int;
    type ColumnTextFn = unsafe extern "system" fn(*mut c_void, c_int) -> *const u8;
    type ColumnBytesFn = unsafe extern "system" fn(*mut c_void, c_int) -> c_int;
    type ColumnInt64Fn = unsafe extern "system" fn(*mut c_void, c_int) -> i64;
    type FinalizeFn = unsafe extern "system" fn(*mut c_void) -> c_int;
    #[cfg(test)]
    type ExecFn = unsafe extern "system" fn(
        *mut c_void,
        *const c_char,
        Option<unsafe extern "system" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int>,
        *mut c_void,
        *mut *mut c_char,
    ) -> c_int;

    pub(crate) struct WinSqlite3 {
        open_v2: OpenV2Fn,
        close: CloseFn,
        busy_timeout: BusyTimeoutFn,
        prepare_v2: PrepareV2Fn,
        step: StepFn,
        column_text: ColumnTextFn,
        column_bytes: ColumnBytesFn,
        column_int64: ColumnInt64Fn,
        finalize: FinalizeFn,
        #[cfg(test)]
        exec: Option<ExecFn>,
    }

    unsafe impl Send for WinSqlite3 {}
    unsafe impl Sync for WinSqlite3 {}

    unsafe fn load_symbol<T: Copy>(
        module: *mut c_void,
        name: &[u8],
    ) -> Option<T> {
        let proc = GetProcAddress(module, name.as_ptr())?;
        Some(std::mem::transmute_copy(&proc))
    }

    pub(crate) fn load() -> Option<&'static WinSqlite3> {
        static SQLITE: OnceLock<Option<WinSqlite3>> = OnceLock::new();
        SQLITE
            .get_or_init(|| unsafe {
                let wide_name: Vec<u16> = "winsqlite3.dll\0".encode_utf16().collect();
                let module = LoadLibraryW(wide_name.as_ptr());
                if module.is_null() {
                    return None;
                }
                Some(WinSqlite3 {
                    open_v2: load_symbol(module, b"sqlite3_open_v2\0")?,
                    close: load_symbol(module, b"sqlite3_close\0")?,
                    busy_timeout: load_symbol(module, b"sqlite3_busy_timeout\0")?,
                    prepare_v2: load_symbol(module, b"sqlite3_prepare_v2\0")?,
                    step: load_symbol(module, b"sqlite3_step\0")?,
                    column_text: load_symbol(module, b"sqlite3_column_text\0")?,
                    column_bytes: load_symbol(module, b"sqlite3_column_bytes\0")?,
                    column_int64: load_symbol(module, b"sqlite3_column_int64\0")?,
                    finalize: load_symbol(module, b"sqlite3_finalize\0")?,
                    #[cfg(test)]
                    exec: load_symbol(module, b"sqlite3_exec\0"),
                })
            })
            .as_ref()
    }

    struct DbGuard<'a> {
        api: &'a WinSqlite3,
        handle: *mut c_void,
    }

    impl Drop for DbGuard<'_> {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    (self.api.close)(self.handle);
                }
            }
        }
    }

    struct StmtGuard<'a> {
        api: &'a WinSqlite3,
        handle: *mut c_void,
    }

    impl Drop for StmtGuard<'_> {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    (self.api.finalize)(self.handle);
                }
            }
        }
    }

    pub(crate) fn read_thread_tokens(path: &Path) -> Option<Vec<(String, u64)>> {
        let api = load()?;
        let path_c = CString::new(path.to_str()?).ok()?;
        let mut raw_db: *mut c_void = ptr::null_mut();
        let open_rc = unsafe {
            (api.open_v2)(path_c.as_ptr(), &mut raw_db, SQLITE_OPEN_READONLY, ptr::null())
        };
        let db = DbGuard { api, handle: raw_db };
        if open_rc != SQLITE_OK || db.handle.is_null() {
            return None;
        }
        unsafe {
            (api.busy_timeout)(db.handle, BUSY_TIMEOUT_MS);
        }
        let sql = c"SELECT id, tokens_used FROM threads WHERE tokens_used > 0";
        let mut raw_stmt: *mut c_void = ptr::null_mut();
        let prep_rc = unsafe {
            (api.prepare_v2)(
                db.handle,
                sql.as_ptr(),
                -1,
                &mut raw_stmt,
                ptr::null_mut(),
            )
        };
        let stmt = StmtGuard { api, handle: raw_stmt };
        if prep_rc != SQLITE_OK || stmt.handle.is_null() {
            return None;
        }

        let mut rows = Vec::new();
        loop {
            let step_rc = unsafe { (api.step)(stmt.handle) };
            if step_rc != SQLITE_ROW {
                break;
            }
            let text_ptr = unsafe { (api.column_text)(stmt.handle, 0) };
            let text_len = unsafe { (api.column_bytes)(stmt.handle, 0) };
            let tokens = unsafe { (api.column_int64)(stmt.handle, 1) };
            if text_ptr.is_null() || text_len <= 0 || tokens <= 0 {
                continue;
            }
            let bytes = unsafe { slice::from_raw_parts(text_ptr, text_len as usize) };
            if let Ok(id) = std::str::from_utf8(bytes) {
                if !id.is_empty() {
                    rows.push((id.to_owned(), tokens as u64));
                }
            }
        }
        Some(rows)
    }

    #[cfg(test)]
    pub(crate) fn exec_sql_for_test(path: &Path, sql: &str) -> Result<(), String> {
        const SQLITE_OPEN_READWRITE: c_int = 0x0000_0002;
        const SQLITE_OPEN_CREATE: c_int = 0x0000_0004;
        let api = load().ok_or_else(|| "winsqlite3.dll unavailable".to_string())?;
        let exec = api.exec.ok_or_else(|| "sqlite3_exec unavailable".to_string())?;
        let path_c = CString::new(path.to_str().ok_or("non-utf8 path")?).map_err(|e| e.to_string())?;
        let sql_c = CString::new(sql).map_err(|e| e.to_string())?;
        let mut raw_db: *mut c_void = ptr::null_mut();
        let open_rc = unsafe {
            (api.open_v2)(
                path_c.as_ptr(),
                &mut raw_db,
                SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE,
                ptr::null(),
            )
        };
        let db = DbGuard { api, handle: raw_db };
        if open_rc != SQLITE_OK || db.handle.is_null() {
            return Err(format!("open_v2 failed with code {open_rc}"));
        }
        let exec_rc = unsafe {
            exec(db.handle, sql_c.as_ptr(), None, ptr::null_mut(), ptr::null_mut())
        };
        if exec_rc != SQLITE_OK {
            return Err(format!("sqlite3_exec failed with code {exec_rc}"));
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod state_db {
    use std::path::Path;

    pub(crate) fn read_thread_tokens(_path: &Path) -> Option<Vec<(String, u64)>> {
        None
    }
}

fn usage_roots(home: &Path) -> [PathBuf; 3] {
    [
        home.join("sessions"),
        home.join("archived_sessions"),
        home.join("session-archive"),
    ]
}

fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|home| home.join(".codex")))
}

fn collect_jsonl_files(directory: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_jsonl_files(&path, files);
        } else if path.extension().and_then(|value| value.to_str()) == Some("jsonl") {
            files.push(path);
        }
    }
}

fn read_tokens(value: &Value) -> SessionUsage {
    SessionUsage {
        input_tokens: value
            .get("input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        cached_input_tokens: value
            .get("cached_input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        output_tokens: value
            .get("output_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        reasoning_output_tokens: value
            .get("reasoning_output_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        total_tokens: value
            .get("total_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        ..SessionUsage::default()
    }
}

fn apply_session_line(line: &str, usage: &mut SessionUsage) -> bool {
    if line.ends_with('\n')
        && !line.contains("total_token_usage")
        && (usage.has_session_meta || !line.contains("session_meta"))
    {
        return true;
    }
    let Ok(value) = serde_json::from_str::<Value>(line) else {
        return false;
    };
    if !usage.has_session_meta
        && value.get("type").and_then(Value::as_str) == Some("session_meta")
    {
        if let Some(session_id) = value.pointer("/payload/id").and_then(Value::as_str) {
            usage.session_id = session_id.to_owned();
            usage.has_session_meta = true;
        }
    }
    if let Some(total) = value.pointer("/payload/info/total_token_usage") {
        let mut candidate = read_tokens(total);
        if candidate.total_tokens >= usage.total_tokens {
            candidate.session_id = usage.session_id.clone();
            candidate.has_session_meta = usage.has_session_meta;
            *usage = candidate;
        }
    }
    true
}

#[cfg(test)]
fn parse_session<R: BufRead>(reader: R, fallback_id: String) -> SessionUsage {
    let mut usage = SessionUsage {
        session_id: fallback_id,
        ..SessionUsage::default()
    };

    for line in reader.lines().map_while(Result::ok) {
        apply_session_line(&line, &mut usage);
    }
    usage
}

fn parse_session_file_from(
    path: &Path,
    start: u64,
    previous: Option<SessionUsage>,
) -> (SessionUsage, u64) {
    let fallback_id = path.to_string_lossy().into_owned();
    let mut usage = previous.unwrap_or_else(|| SessionUsage {
        session_id: fallback_id.clone(),
        ..SessionUsage::default()
    });
    let Ok(mut file) = File::open(path) else {
        return (usage, start);
    };
    if file.seek(SeekFrom::Start(start)).is_err() {
        return (
            SessionUsage {
                session_id: fallback_id,
                ..SessionUsage::default()
            },
            0,
        );
    }
    let mut reader = BufReader::new(file);
    let mut parsed_len = start;
    let mut line = String::new();
    loop {
        let line_start = reader.stream_position().unwrap_or(parsed_len);
        line.clear();
        let Ok(read) = reader.read_line(&mut line) else {
            break;
        };
        if read == 0 {
            break;
        }
        let valid = apply_session_line(&line, &mut usage);
        if !valid && !line.ends_with('\n') {
            parsed_len = line_start;
            break;
        }
        parsed_len = reader.stream_position().unwrap_or(line_start + read as u64);
    }
    (usage, parsed_len)
}

fn refresh_cached_file(
    path: &Path,
    previous: Option<&CachedSessionFile>,
) -> Option<CachedSessionFile> {
    let fingerprint = file_fingerprint(path)?;
    if previous.is_some_and(|cached| cached.fingerprint == fingerprint) {
        return previous.cloned();
    }
    let append_only = previous.is_some_and(|cached| fingerprint.len > cached.fingerprint.len);
    let start = if append_only {
        previous.map(|cached| cached.parsed_len).unwrap_or(0)
    } else {
        0
    };
    let previous_usage = if append_only {
        previous.map(|cached| cached.usage.clone())
    } else {
        None
    };
    let (usage, parsed_len) = parse_session_file_from(path, start, previous_usage);
    Some(CachedSessionFile {
        fingerprint,
        parsed_len,
        usage,
    })
}

fn add_usage(total: &mut TokenUsageSummary, usage: &SessionUsage) {
    total.input_tokens = total.input_tokens.saturating_add(usage.input_tokens);
    total.cached_input_tokens = total
        .cached_input_tokens
        .saturating_add(usage.cached_input_tokens);
    total.output_tokens = total.output_tokens.saturating_add(usage.output_tokens);
    total.reasoning_output_tokens = total
        .reasoning_output_tokens
        .saturating_add(usage.reasoning_output_tokens);
    total.total_tokens = total.total_tokens.saturating_add(usage.total_tokens);
}

fn retain_greatest_session_usage(
    sessions: &mut HashMap<String, SessionUsage>,
    usage: &SessionUsage,
) {
    if usage.total_tokens == 0 {
        return;
    }
    sessions
        .entry(usage.session_id.clone())
        .and_modify(|current| {
            let better = usage.total_tokens > current.total_tokens
                || (usage.total_tokens == current.total_tokens
                    && usage.input_tokens > current.input_tokens);
            if better {
                *current = usage.clone();
            }
        })
        .or_insert_with(|| usage.clone());
}

fn scan_home(cache: &Mutex<TokenUsageCache>, home: &Path) -> Result<TokenUsageSummary, String> {
    let roots = usage_roots(home);
    let state_dbs = state_sqlite_paths(home);
    if roots.iter().all(|root| !root.exists()) && state_dbs.is_empty() {
        return Err("Codex session history was not found.".into());
    }

    let mut paths = Vec::new();
    for root in roots.iter().filter(|root| root.exists()) {
        collect_jsonl_files(root, &mut paths);
    }
    let active_paths: HashSet<PathBuf> = paths.iter().cloned().collect();
    let active_dbs: HashSet<PathBuf> = state_dbs.iter().cloned().collect();
    let (summary, persist_target) = {
        let mut cache = cache
            .lock()
            .map_err(|_| "Token usage cache is unavailable.".to_string())?;
        let mut dirty = false;
        let files_before = cache.files.len();
        cache.files.retain(|path, _| active_paths.contains(path));
        if cache.files.len() != files_before {
            dirty = true;
        }
        let dbs_before = cache.state_dbs.len();
        cache.state_dbs.retain(|path, _| active_dbs.contains(path));
        if cache.state_dbs.len() != dbs_before {
            dirty = true;
        }

        for db_path in state_dbs {
            let Some(fingerprint) = db_fingerprint(&db_path) else {
                continue;
            };
            if cache.state_dbs.get(&db_path) == Some(&fingerprint) {
                continue;
            }
            if let Some(rows) = state_db::read_thread_tokens(&db_path) {
                for (session_id, total_tokens) in rows {
                    let usage = SessionUsage {
                        session_id,
                        has_session_meta: true,
                        total_tokens,
                        ..SessionUsage::default()
                    };
                    retain_greatest_session_usage(&mut cache.sessions, &usage);
                }
                cache.state_dbs.insert(db_path, fingerprint);
                dirty = true;
            }
        }

        for path in paths {
            let previous = cache.files.get(&path);
            let previous_fp = previous.map(|cached| cached.fingerprint.clone());
            if let Some(refreshed) = refresh_cached_file(&path, previous) {
                if previous_fp.as_ref() != Some(&refreshed.fingerprint) {
                    dirty = true;
                }
                cache.files.insert(path, refreshed);
            }
        }

        let refreshed_sessions: Vec<SessionUsage> = cache
            .files
            .values()
            .map(|cached| cached.usage.clone())
            .collect();
        for usage in &refreshed_sessions {
            retain_greatest_session_usage(&mut cache.sessions, usage);
        }

        let mut summary = TokenUsageSummary {
            session_count: cache.sessions.len() as u64,
            updated_at: chrono::Utc::now().to_rfc3339(),
            ..TokenUsageSummary::default()
        };
        for usage in cache.sessions.values() {
            add_usage(&mut summary, usage);
        }
        let persist_target = if dirty {
            cache.snapshot_for_persist()
        } else {
            None
        };
        (summary, persist_target)
    };
    if let Some((path, snapshot)) = persist_target {
        if let Err(error) = persist_cache(&path, &snapshot) {
            eprintln!("{error}");
        }
    }
    Ok(summary)
}

pub fn scan(cache: &Mutex<TokenUsageCache>) -> Result<TokenUsageSummary, String> {
    let home = codex_home().ok_or_else(|| "Codex home directory was not found.".to_string())?;
    scan_home(cache, &home)
}

pub fn scan_conversation(
    cache: &Mutex<TokenUsageCache>,
    conversation_id: Option<&str>,
    discover: bool,
) -> ConversationTokenUsage {
    let Some(conversation_id) = conversation_id else {
        return ConversationTokenUsage {
            conversation_id: None,
            total_tokens: None,
        };
    };

    let (refreshed_cached_files, cached_session_hit) = if discover {
        (false, false)
    } else {
        cache
            .lock()
            .ok()
            .map(|mut cache| {
                let paths: Vec<PathBuf> = cache
                    .files
                    .iter()
                    .filter(|(_, cached)| cached.usage.session_id == conversation_id)
                    .map(|(path, _)| path.clone())
                    .collect();
                for path in &paths {
                    if let Some(refreshed) = refresh_cached_file(path, cache.files.get(path)) {
                        retain_greatest_session_usage(&mut cache.sessions, &refreshed.usage);
                        cache.files.insert(path.clone(), refreshed);
                    }
                }
                let hit = cache.sessions.contains_key(conversation_id);
                (!paths.is_empty(), hit)
            })
            .unwrap_or((false, false))
    };
    if discover || (!refreshed_cached_files && !cached_session_hit) {
        let _ = scan(cache);
    }
    let total_tokens = cache.lock().ok().and_then(|cache| {
        cache
            .sessions
            .get(conversation_id)
            .map(|usage| usage.total_tokens)
            .filter(|total| *total > 0)
    });
    ConversationTokenUsage {
        conversation_id: Some(conversation_id.to_string()),
        total_tokens,
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        io::{Cursor, Write},
        sync::Mutex,
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::{parse_session, scan_home, TokenUsageCache};

    const SESSION_LOG: &str = r#"{"type":"session_meta","payload":{"id":"session-1"}}
{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":250,"cached_input_tokens":80,"output_tokens":20,"reasoning_output_tokens":5,"total_tokens":270}}}}"#;

    #[test]
    fn takes_latest_cumulative_usage_without_double_counting_events() {
        let input = r#"{"type":"session_meta","payload":{"id":"session-1"}}
{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":100,"cached_input_tokens":40,"output_tokens":10,"reasoning_output_tokens":2,"total_tokens":110},"last_token_usage":{"total_tokens":110}}}}
{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":250,"cached_input_tokens":80,"output_tokens":20,"reasoning_output_tokens":5,"total_tokens":270},"last_token_usage":{"total_tokens":160}}}}"#;
        let usage = parse_session(Cursor::new(input), "fallback".into());

        assert_eq!(usage.session_id, "session-1");
        assert_eq!(usage.input_tokens, 250);
        assert_eq!(usage.cached_input_tokens, 80);
        assert_eq!(usage.output_tokens, 20);
        assert_eq!(usage.reasoning_output_tokens, 5);
        assert_eq!(usage.total_tokens, 270);
    }

    #[test]
    fn ignores_malformed_lines_and_uses_fallback_id() {
        let input = r#"not-json
{"type":"event_msg","payload":{"info":{"total_token_usage":{"total_tokens":42}}}}"#;
        let usage = parse_session(Cursor::new(input), "fallback".into());

        assert_eq!(usage.session_id, "fallback");
        assert_eq!(usage.total_tokens, 42);
    }

    #[test]
    fn keeps_fork_identity_when_parent_history_contains_session_metadata() {
        let input = r#"{"type":"session_meta","payload":{"id":"subagent-session"}}
{"type":"event_msg","payload":{"info":{"total_token_usage":{"total_tokens":210}}}}
{"type":"session_meta","payload":{"id":"parent-session"}}
{"type":"event_msg","payload":{"info":{"total_token_usage":{"total_tokens":420}}}}"#;
        let usage = parse_session(Cursor::new(input), "fallback".into());

        assert_eq!(usage.session_id, "subagent-session");
        assert_eq!(usage.total_tokens, 420);
    }

    #[test]
    fn keeps_all_time_usage_through_an_archive_migration_gap() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let home = std::env::temp_dir().join(format!(
            "quota-beacon-token-usage-{}-{unique}",
            std::process::id()
        ));
        let sessions = home.join("sessions");
        let archived = home.join("session-archive/stage2/2026/07/26");
        fs::create_dir_all(&sessions).expect("sessions directory should be created");
        let original = sessions.join("session.jsonl");
        fs::write(&original, SESSION_LOG).expect("session log should be written");

        let cache = Mutex::new(TokenUsageCache::default());
        let before = scan_home(&cache, &home).expect("initial history scan should succeed");

        let archived_contents = fs::read(&original).expect("session log should be readable");
        fs::remove_file(&original).expect("session log should leave the active directory");
        let during = scan_home(&cache, &home).expect("migration gap should retain history");

        fs::create_dir_all(&archived).expect("session archive should be created");
        fs::write(archived.join("session.jsonl"), archived_contents)
            .expect("session log should enter the archive");
        let after = scan_home(&cache, &home).expect("archived history scan should succeed");

        assert_eq!(before.total_tokens, 270);
        assert_eq!(during.total_tokens, before.total_tokens);
        assert_eq!(during.session_count, before.session_count);
        assert_eq!(after.total_tokens, before.total_tokens);
        assert_eq!(after.session_count, before.session_count);

        fs::remove_dir_all(&home).expect("temporary history should be removed");
    }

    #[test]
    fn incrementally_refreshes_a_growing_session_file() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let home = std::env::temp_dir().join(format!(
            "quota-beacon-token-growth-{}-{unique}",
            std::process::id()
        ));
        let sessions = home.join("sessions");
        fs::create_dir_all(&sessions).expect("sessions directory should be created");
        let session = sessions.join("session.jsonl");
        fs::write(
            &session,
            r#"{"type":"session_meta","payload":{"id":"session-1"}}
{"type":"event_msg","payload":{"info":{"total_token_usage":{"total_tokens":110}}}}
"#,
        )
        .expect("initial session log should be written");

        let cache = Mutex::new(TokenUsageCache::default());
        let before = scan_home(&cache, &home).expect("initial history scan should succeed");
        let mut file = fs::OpenOptions::new()
            .append(true)
            .open(&session)
            .expect("session log should reopen for append");
        writeln!(
            file,
            r#"{{"type":"event_msg","payload":{{"info":{{"total_token_usage":{{"total_tokens":270}}}}}}}}"#
        )
        .expect("new cumulative usage should append");
        file.sync_all().expect("appended session log should flush");

        let live = super::scan_conversation(&cache, Some("session-1"), false);
        assert_eq!(live.total_tokens, Some(270));
        let after = scan_home(&cache, &home).expect("growing history scan should succeed");

        assert_eq!(before.total_tokens, 110);
        assert_eq!(after.total_tokens, 270);
        assert_eq!(after.session_count, 1);

        fs::remove_dir_all(&home).expect("temporary history should be removed");
    }

    #[test]
    fn selects_and_sorts_only_numeric_state_sqlite_files() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let home = std::env::temp_dir().join(format!(
            "quota-beacon-state-paths-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&home).unwrap();
        for name in [
            "state_10.sqlite",
            "state_5.sqlite",
            "state_x.sqlite",
            "state_.sqlite",
            "thread_history_1.sqlite",
            "turn_metadata_1.sqlite",
        ] {
            fs::write(home.join(name), b"").unwrap();
        }
        let found: Vec<String> = super::state_sqlite_paths(&home)
            .into_iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(found, vec!["state_5.sqlite", "state_10.sqlite"]);
        fs::remove_dir_all(&home).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn merges_state_sqlite_history_with_live_jsonl_without_double_counting() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let home = std::env::temp_dir().join(format!(
            "quota-beacon-state-merge-{}-{unique}",
            std::process::id()
        ));
        let sessions = home.join("sessions");
        fs::create_dir_all(&sessions).unwrap();
        fs::write(sessions.join("session-1.jsonl"), SESSION_LOG).unwrap();

        let db_path = home.join("state_5.sqlite");
        super::state_db::exec_sql_for_test(
            &db_path,
            "CREATE TABLE threads (id TEXT PRIMARY KEY, tokens_used INTEGER NOT NULL);
             INSERT INTO threads (id, tokens_used) VALUES ('session-1', 270);
             INSERT INTO threads (id, tokens_used) VALUES ('compressed-1', 1000);
             INSERT INTO threads (id, tokens_used) VALUES ('empty-1', 0);",
        )
        .expect("temporary state_5.sqlite should be created");

        let cache = Mutex::new(TokenUsageCache::default());
        let first = scan_home(&cache, &home).expect("scan with state_5.sqlite should succeed");
        assert_eq!(first.session_count, 2);
        assert_eq!(first.total_tokens, 1270);
        // Equal total_tokens keeps JSONL breakdown fields.
        assert_eq!(first.input_tokens, 250);

        let compressed = super::scan_conversation(&cache, Some("compressed-1"), false);
        assert_eq!(compressed.total_tokens, Some(1000));

        // Simulate WAL/DB update for an existing compressed thread.
        super::state_db::exec_sql_for_test(
            &db_path,
            "UPDATE threads SET tokens_used = 1500 WHERE id = 'compressed-1';
             INSERT INTO threads (id, tokens_used) VALUES ('compressed-2', 500);",
        )
        .expect("state_5.sqlite update should succeed");
        let second = scan_home(&cache, &home).expect("rescan after sqlite update should succeed");
        assert_eq!(second.session_count, 3);
        assert_eq!(second.total_tokens, 2270);
        assert_eq!(second.input_tokens, 250);

        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn prefilter_skips_unrelated_complete_lines_and_keeps_partial_lines_retryable() {
        let mut usage = super::SessionUsage {
            session_id: "fallback".into(),
            ..super::SessionUsage::default()
        };
        // Complete unrelated line (even malformed JSON) should be skipped without parsing.
        assert!(super::apply_session_line("not-json unrelated payload\n", &mut usage));
        assert!(!usage.has_session_meta);
        // Partial unrelated line without newline must still fail JSON parse so reader retries.
        assert!(!super::apply_session_line("{\"type\":\"session_me", &mut usage));
        assert!(super::apply_session_line(
            "{\"type\":\"session_meta\",\"payload\":{\"id\":\"real-id\"}}\n",
            &mut usage
        ));
        assert_eq!(usage.session_id, "real-id");
        assert!(usage.has_session_meta);
        assert!(super::apply_session_line(
            "{\"type\":\"event_msg\",\"payload\":{\"info\":{\"total_token_usage\":{\"input_tokens\":50,\"total_tokens\":60}}}}\n",
            &mut usage
        ));
        assert_eq!(usage.input_tokens, 50);
        assert_eq!(usage.total_tokens, 60);
    }

    #[test]
    fn persists_and_recovers_token_usage_cache_across_restarts() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "quota-beacon-token-persist-{}-{unique}",
            std::process::id()
        ));
        let home = root.join("home");
        let sessions = home.join("sessions");
        fs::create_dir_all(&sessions).unwrap();
        let session_path = sessions.join("session-1.jsonl");
        fs::write(&session_path, SESSION_LOG).unwrap();

        let cache_path = root.join("token-usage-cache.json");
        let first_cache = Mutex::new(TokenUsageCache::load(cache_path.clone()));
        let first = scan_home(&first_cache, &home).expect("initial persisted scan should succeed");
        assert_eq!(first.total_tokens, 270);
        assert!(cache_path.exists());

        // Fresh process reload hits cached file fingerprint and returns identical summary.
        let reloaded_cache = Mutex::new(TokenUsageCache::load(cache_path.clone()));
        {
            let guard = reloaded_cache.lock().unwrap();
            assert_eq!(guard.files.len(), 1);
            assert_eq!(guard.sessions.get("session-1").map(|u| u.total_tokens), Some(270));
        }
        let reloaded = scan_home(&reloaded_cache, &home).expect("reloaded scan should succeed");
        assert_eq!(reloaded.total_tokens, 270);
        assert_eq!(reloaded.input_tokens, 250);

        // Trigger a second persist so .json.bak holds a valid copy, then corrupt main file.
        let mut file = fs::OpenOptions::new().append(true).open(&session_path).unwrap();
        writeln!(
            file,
            r#"{{"type":"event_msg","payload":{{"info":{{"total_token_usage":{{"input_tokens":300,"total_tokens":340}}}}}}}}"#
        )
        .unwrap();
        file.sync_all().unwrap();
        let updated = scan_home(&reloaded_cache, &home).expect("updated scan should persist backup");
        assert_eq!(updated.total_tokens, 340);
        assert!(cache_path.with_extension("json.bak").exists());

        fs::write(&cache_path, b"{broken").unwrap();
        let recovered_cache = Mutex::new(TokenUsageCache::load(cache_path));
        let recovered = scan_home(&recovered_cache, &home).expect("backup recovery scan should succeed");
        assert_eq!(recovered.total_tokens, 340);
        assert_eq!(recovered.input_tokens, 300);

        fs::remove_dir_all(&root).unwrap();
    }
}
