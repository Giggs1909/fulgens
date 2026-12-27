//! Blocking TurboDL download engine: probe, segmented HTTP Range workers,
//! queueing, pause/resume/cancel, retries, global speed limiting and durable
//! state under `<state_dir>/<id>.json` + `<state_dir>/<id>.meta.json`.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ureq::ResponseExt;
use ureq::http::HeaderMap;
use url::Url;

use crate::{
    DEFAULT_CONNECTIONS, DownloadError, DownloadJournal, DownloadStatus, FALLBACK_FILE_NAME,
    MAX_CONNECTIONS, Segment, load_journal, plan_segments, sanitize_file_name, save_journal,
};

/// Maximum number of downloads that may actively transfer at the same time.
/// Additional tasks stay [`DownloadStatus::Queued`] until a slot frees up.
pub const MAX_ACTIVE_DOWNLOADS: usize = 3;

/// Default number of retries after the first failed attempt.
pub const DEFAULT_RETRIES: u32 = 4;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(30);
const PROGRESS_FLUSH_INTERVAL: Duration = Duration::from_millis(250);
const SPEED_SAMPLE_INTERVAL: Duration = Duration::from_millis(200);

/// A request to enqueue a download.
///
/// ```no_run
/// use fulgens_download::DownloadRequest;
/// let request = DownloadRequest::new("https://example.com/big.iso", "C:/Users/me/Downloads")
///     .with_file_name("big.iso")
///     .with_sha256("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
///     .with_connections(8);
/// # let _ = request;
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadRequest {
    pub url: String,
    /// Destination directory. Created at transfer start if missing.
    pub directory: PathBuf,
    /// Optional pinned filename. When `None`, the name is taken from
    /// `Content-Disposition`, then the final URL path, then `download.bin`.
    #[serde(default)]
    pub file_name: Option<String>,
    /// Optional expected SHA-256 hex digest of the complete file.
    #[serde(default)]
    pub expected_sha256: Option<String>,
    /// Parallel connections, clamped to `1..=16`. `0` is treated as `1`.
    #[serde(default = "default_connections")]
    pub connections: u8,
}

fn default_connections() -> u8 {
    DEFAULT_CONNECTIONS
}

impl DownloadRequest {
    /// Creates a request with the default connection count ([`DEFAULT_CONNECTIONS`]).
    pub fn new(url: impl Into<String>, directory: impl Into<PathBuf>) -> Self {
        Self {
            url: url.into(),
            directory: directory.into(),
            file_name: None,
            expected_sha256: None,
            connections: DEFAULT_CONNECTIONS,
        }
    }

    /// Pins the destination filename (sanitized before use).
    pub fn with_file_name(mut self, file_name: impl Into<String>) -> Self {
        self.file_name = Some(file_name.into());
        self
    }

    /// Requires the finished file to match this SHA-256 hex digest.
    pub fn with_sha256(mut self, expected_sha256: impl Into<String>) -> Self {
        self.expected_sha256 = Some(expected_sha256.into());
        self
    }

    /// Sets the parallel connection count (clamped to `1..=16` when enqueued).
    pub fn with_connections(mut self, connections: u8) -> Self {
        self.connections = normalize_connections(connections);
        self
    }
}

/// Retry/backoff settings for probes and segment requests.
///
/// Retries happen on HTTP 429, HTTP 5xx, transport/read/write errors and
/// truncated bodies. `Retry-After` (delta-seconds form) is honored and clamped
/// to `max_retry_after`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Retries after the first failed attempt. `0` disables retries.
    pub max_retries: u32,
    /// Delay before the first retry; doubles on every subsequent retry.
    pub initial_backoff: Duration,
    /// Upper bound for the exponential backoff.
    pub max_backoff: Duration,
    /// Upper bound for a server supplied `Retry-After` delay.
    pub max_retry_after: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_retries: DEFAULT_RETRIES,
            initial_backoff: Duration::from_millis(250),
            max_backoff: Duration::from_secs(5),
            max_retry_after: Duration::from_secs(30),
        }
    }
}

/// Engine-wide settings (applied when the engine is constructed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineConfig {
    /// Concurrent active downloads, clamped to at least 1. Default 3.
    pub max_active: usize,
    /// Global speed limit in bytes per second (`0` = unlimited). Best effort.
    pub speed_limit: u64,
    /// Read/write buffer size per worker in bytes. Default 64 KiB.
    pub chunk_size: usize,
    /// Retry policy for probes and segment requests.
    pub retry: RetryPolicy,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            max_active: MAX_ACTIVE_DOWNLOADS,
            speed_limit: 0,
            chunk_size: 64 * 1024,
            retry: RetryPolicy::default(),
        }
    }
}

/// Serializable view of a download task, returned by [`DownloadEngine::snapshots`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DownloadSnapshot {
    pub id: String,
    pub url: String,
    pub final_url: Option<String>,
    pub file_name: String,
    pub directory: String,
    /// Full destination path (`directory` + `file_name`).
    pub path: String,
    pub state: DownloadStatus,
    pub downloaded: u64,
    pub total: Option<u64>,
    /// Fraction in `0.0..=1.0`, or `None` when the total size is unknown.
    pub progress: Option<f64>,
    pub bytes_per_sec: u64,
    /// Effective connection count configured for this download.
    pub connections: u8,
    pub error: Option<String>,
    pub segments: Vec<Segment>,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
}

/// Extra per-download metadata persisted alongside the [`DownloadJournal`].
#[derive(Debug, Clone, Serialize, Deserialize)]
struct DownloadMeta {
    /// Sanitized user-pinned filename, or `None` for automatic naming.
    #[serde(default)]
    requested_name: Option<String>,
    #[serde(default = "default_connections")]
    connections: u8,
    #[serde(default)]
    expected_sha256: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

impl Default for DownloadMeta {
    fn default() -> Self {
        Self {
            requested_name: None,
            connections: DEFAULT_CONNECTIONS,
            expected_sha256: None,
            error: None,
        }
    }
}

/// Thread-safe, cheaply cloneable download engine handle.
///
/// Cloning shares the same queue and task table. All methods are non-blocking
/// (apart from short internal state locking); transfers run on background
/// threads.
#[derive(Clone)]
pub struct DownloadEngine {
    inner: Arc<EngineInner>,
}

struct EngineInner {
    state_dir: PathBuf,
    config: EngineConfig,
    agent: ureq::Agent,
    limiter: SpeedLimiter,
    state: Mutex<EngineState>,
}

struct EngineState {
    order: Vec<String>,
    by_id: HashMap<String, TaskEntry>,
    next_id: u64,
    active_runs: usize,
}

impl Default for EngineState {
    fn default() -> Self {
        Self {
            order: Vec::new(),
            by_id: HashMap::new(),
            next_id: 1,
            active_runs: 0,
        }
    }
}

struct TaskEntry {
    journal: DownloadJournal,
    meta: DownloadMeta,
    runtime: Runtime,
}

struct Runtime {
    /// True while a run thread owns this task (including while it is winding
    /// down after pause/cancel).
    running: bool,
    /// Generation counter; stale runs never write state for a newer run.
    run_token: u64,
    control: Option<Arc<TaskControl>>,
    bytes_per_sec: u64,
    /// `(instant, downloaded bytes)` of the last throughput sample.
    speed_sample: (Instant, u64),
    last_flush: Instant,
}

impl TaskEntry {
    fn new(journal: DownloadJournal, meta: DownloadMeta) -> Self {
        let now = Instant::now();
        let bytes = progress_bytes(&journal);
        Self {
            journal,
            meta,
            runtime: Runtime {
                running: false,
                run_token: 0,
                control: None,
                bytes_per_sec: 0,
                speed_sample: (now, bytes),
                last_flush: now,
            },
        }
    }
}

/// Why a run ended, as observed by the run thread.
#[derive(Debug)]
enum RunOutcome {
    Completed,
    Paused,
    Cancelled,
    Failed(String),
    /// The run was superseded or its task removed without a cancel signal.
    Deferred,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RunSignal {
    Running,
    Paused,
    Cancelled,
}

/// Per-run pause/cancel signal. A fresh control is created for every run.
struct TaskControl {
    signal: Mutex<RunSignal>,
    cv: Condvar,
}

impl TaskControl {
    fn new() -> Self {
        Self {
            signal: Mutex::new(RunSignal::Running),
            cv: Condvar::new(),
        }
    }

    fn signal(&self) -> RunSignal {
        *lock(&self.signal)
    }

    fn is_running(&self) -> bool {
        self.signal() == RunSignal::Running
    }

    /// Escalates the signal: `Running -> Paused/Cancelled`, `Paused -> Cancelled`.
    fn stop(&self, signal: RunSignal) {
        let mut guard = lock(&self.signal);
        match (*guard, signal) {
            (RunSignal::Running, next) if next != RunSignal::Running => *guard = next,
            (RunSignal::Paused, RunSignal::Cancelled) => *guard = RunSignal::Cancelled,
            _ => {}
        }
        self.cv.notify_all();
    }

    /// Sleeps up to `dur`, waking early if the signal leaves `Running`.
    fn wait_timeout(&self, dur: Duration) -> RunSignal {
        let guard = lock(&self.signal);
        if *guard != RunSignal::Running {
            return *guard;
        }
        let (guard, _) = self
            .cv
            .wait_timeout(guard, dur)
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard
    }
}

/// Global token bucket shared by every worker of every download.
struct SpeedLimiter {
    bytes_per_sec: AtomicU64,
    bucket: Mutex<Bucket>,
}

struct Bucket {
    tokens: f64,
    last: Instant,
}

impl SpeedLimiter {
    fn new(bytes_per_sec: u64) -> Self {
        Self {
            bytes_per_sec: AtomicU64::new(bytes_per_sec),
            bucket: Mutex::new(Bucket {
                tokens: 0.0,
                last: Instant::now(),
            }),
        }
    }

    fn limit(&self) -> u64 {
        self.bytes_per_sec.load(Ordering::Relaxed)
    }

    fn set_limit(&self, bytes_per_sec: u64) {
        self.bytes_per_sec.store(bytes_per_sec, Ordering::Relaxed);
    }

    /// Blocks until `bytes` tokens are available (or unlimited).
    /// Returns `false` if the download was paused, cancelled or aborted.
    fn consume(&self, bytes: u64, ctrl: &TaskControl, abort: &AtomicBool) -> bool {
        loop {
            let limit = self.limit();
            if limit == 0 {
                return ctrl.is_running() && !abort.load(Ordering::Relaxed);
            }
            if !ctrl.is_running() || abort.load(Ordering::Relaxed) {
                return false;
            }
            let wait = {
                let mut bucket = lock(&self.bucket);
                let now = Instant::now();
                let elapsed = now.saturating_duration_since(bucket.last).as_secs_f64();
                bucket.last = now;
                let capacity = (limit as f64).max(bytes as f64);
                bucket.tokens = (bucket.tokens + elapsed * limit as f64).min(capacity);
                if bucket.tokens >= bytes as f64 {
                    bucket.tokens -= bytes as f64;
                    return true;
                }
                let needed = bytes as f64 - bucket.tokens;
                Duration::from_secs_f64((needed / limit as f64).clamp(0.001, 0.05))
            };
            let signal = ctrl.wait_timeout(wait);
            if signal != RunSignal::Running || abort.load(Ordering::Relaxed) {
                return false;
            }
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn normalize_connections(value: u8) -> u8 {
    value.clamp(1, MAX_CONNECTIONS)
}

/// Downloaded bytes used for snapshots: clamped by total when known, raw sum
/// of segment counters when the total is unknown (single-stream mode).
fn progress_bytes(journal: &DownloadJournal) -> u64 {
    match journal.total_size {
        Some(total) => journal.downloaded_bytes().min(total),
        None => journal
            .segments
            .iter()
            .fold(0u64, |acc, segment| acc.saturating_add(segment.downloaded)),
    }
}

impl EngineInner {
    fn journal_path(&self, id: &str) -> PathBuf {
        self.state_dir.join(format!("{id}.json"))
    }

    fn meta_path(&self, id: &str) -> PathBuf {
        self.state_dir.join(format!("{id}.meta.json"))
    }

    /// Persists journal + meta for `entry`. Callers hold the state lock.
    fn persist_task(&self, entry: &TaskEntry) {
        let _ = save_journal(&self.journal_path(&entry.journal.id), &entry.journal);
        let _ = write_json_atomic(&self.meta_path(&entry.journal.id), &entry.meta);
    }

    /// Runs `f` on the task if it exists and is still owned by run `token`.
    fn with_run<R>(&self, id: &str, token: u64, f: impl FnOnce(&mut TaskEntry) -> R) -> Option<R> {
        let mut guard = lock(&self.state);
        let entry = guard.by_id.get_mut(id)?;
        if entry.runtime.run_token != token {
            return None;
        }
        Some(f(entry))
    }

    /// Atomically picks a collision-free final filename for the task, records
    /// it in the journal (reserving it against other tasks) and returns it.
    fn claim_file_name(&self, id: &str, token: u64, dir: &Path, desired: &str) -> Option<String> {
        let mut guard = lock(&self.state);
        let reserved: HashSet<String> = guard
            .by_id
            .iter()
            .filter(|(other, _)| other.as_str() != id)
            .map(|(_, entry)| entry.journal.file_name.to_lowercase())
            .collect();
        let entry = guard.by_id.get_mut(id)?;
        if entry.runtime.run_token != token {
            return None;
        }
        let resolved = resolve_collision(dir, desired, &reserved);
        entry.journal.file_name = resolved.clone();
        Some(resolved)
    }

    /// Moves `part` to its final path, picking a fresh suffix if the planned
    /// name was taken in the meantime. Updates `journal.file_name`.
    fn rename_into_place(
        &self,
        id: &str,
        token: u64,
        ctrl: &TaskControl,
        dir: &Path,
        part: &Path,
        file_name: &str,
    ) -> Result<PathBuf, RunOutcome> {
        let mut guard = lock(&self.state);
        let reserved: HashSet<String> = guard
            .by_id
            .iter()
            .filter(|(other, _)| other.as_str() != id)
            .map(|(_, entry)| entry.journal.file_name.to_lowercase())
            .collect();
        let Some(entry) = guard.by_id.get_mut(id) else {
            return Err(if ctrl.signal() == RunSignal::Cancelled {
                RunOutcome::Cancelled
            } else {
                RunOutcome::Deferred
            });
        };
        if entry.runtime.run_token != token {
            return Err(RunOutcome::Deferred);
        }
        let candidate = resolve_collision(dir, file_name, &reserved);
        let final_path = dir.join(&candidate);
        if let Err(err) = fs::rename(part, &final_path) {
            return Err(RunOutcome::Failed(format!(
                "cannot move download into place at {}: {err}",
                final_path.display()
            )));
        }
        entry.journal.file_name = candidate;
        entry.journal.updated_at_unix = now_unix();
        entry.meta.error = None;
        Ok(final_path)
    }
}

impl DownloadEngine {
    /// Creates an engine persisting state under `state_dir` (for example
    /// `<data>/downloads/dl/`) and reloads any downloads from a previous run.
    ///
    /// Persisted `queued`/`probing`/`downloading` tasks come back as `paused`
    /// so the caller can list and resume them.
    pub fn new(state_dir: impl Into<PathBuf>) -> Self {
        Self::with_config(state_dir, EngineConfig::default())
    }

    /// Like [`DownloadEngine::new`] with explicit engine settings.
    pub fn with_config(state_dir: impl Into<PathBuf>, config: EngineConfig) -> Self {
        let state_dir = state_dir.into();
        let config = EngineConfig {
            max_active: config.max_active.max(1),
            chunk_size: config.chunk_size.max(1024),
            ..config
        };
        let agent = build_agent();
        let mut state = EngineState::default();
        load_persisted(&state_dir, &mut state);
        Self {
            inner: Arc::new(EngineInner {
                state_dir,
                limiter: SpeedLimiter::new(config.speed_limit),
                config,
                agent,
                state: Mutex::new(state),
            }),
        }
    }

    /// Directory where journal/metadata files are stored.
    pub fn state_dir(&self) -> &Path {
        &self.inner.state_dir
    }

    /// Sets the global speed limit in bytes per second (`0` = unlimited).
    pub fn set_speed_limit(&self, bytes_per_sec: u64) {
        self.inner.limiter.set_limit(bytes_per_sec);
    }

    /// Current global speed limit in bytes per second (`0` = unlimited).
    pub fn speed_limit(&self) -> u64 {
        self.inner.limiter.limit()
    }

    /// Validates, persists and queues a download. Returns its task id.
    pub fn enqueue(&self, request: DownloadRequest) -> Result<String, DownloadError> {
        let url = request.url.trim();
        let parsed = Url::parse(url)
            .map_err(|err| DownloadError::InvalidRequest(format!("invalid url: {err}")))?;
        if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
            return Err(DownloadError::InvalidRequest(
                "url must be an absolute http:// or https:// url".to_owned(),
            ));
        }
        if request.directory.as_os_str().is_empty() {
            return Err(DownloadError::InvalidRequest(
                "destination directory is empty".to_owned(),
            ));
        }
        let requested_name = request
            .file_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(sanitize_file_name);
        let expected_sha256 = match request
            .expected_sha256
            .as_deref()
            .map(str::trim)
            .filter(|hash| !hash.is_empty())
        {
            Some(hash) => {
                let lower = hash.to_ascii_lowercase();
                if lower.len() != 64 || !lower.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    return Err(DownloadError::InvalidRequest(
                        "expected_sha256 must be 64 hex characters".to_owned(),
                    ));
                }
                Some(lower)
            }
            None => None,
        };
        let connections = normalize_connections(request.connections);
        let file_name = requested_name
            .clone()
            .unwrap_or_else(|| file_name_from_url(&parsed));
        let directory = request.directory;
        let now = now_unix();

        let mut guard = lock(&self.inner.state);
        let id = loop {
            let candidate = format!("dl-{:04}", guard.next_id);
            guard.next_id += 1;
            if !guard.by_id.contains_key(&candidate)
                && !self.inner.journal_path(&candidate).exists()
            {
                break candidate;
            }
        };
        let journal = DownloadJournal {
            id: id.clone(),
            url: url.to_owned(),
            final_url: None,
            file_name,
            directory: Some(directory.to_string_lossy().into_owned()),
            total_size: None,
            etag: None,
            last_modified: None,
            segments: Vec::new(),
            status: DownloadStatus::Queued,
            created_at_unix: now,
            updated_at_unix: now,
        };
        let meta = DownloadMeta {
            requested_name,
            connections,
            expected_sha256,
            error: None,
        };
        let entry = TaskEntry::new(journal, meta);
        save_journal(&self.inner.journal_path(&id), &entry.journal)?;
        if let Err(err) = write_json_atomic(&self.inner.meta_path(&id), &entry.meta) {
            let _ = fs::remove_file(self.inner.journal_path(&id));
            return Err(err);
        }
        guard.order.push(id.clone());
        guard.by_id.insert(id.clone(), entry);
        dispatch_locked(&self.inner, &mut guard);
        Ok(id)
    }

    /// Returns snapshots of every known download in enqueue order.
    pub fn snapshots(&self) -> Vec<DownloadSnapshot> {
        let guard = lock(&self.inner.state);
        guard
            .order
            .iter()
            .filter_map(|id| guard.by_id.get(id).map(snapshot_of))
            .collect()
    }

    /// Returns the snapshot of one download, if it still exists.
    pub fn snapshot(&self, id: &str) -> Option<DownloadSnapshot> {
        let guard = lock(&self.inner.state);
        guard.by_id.get(id).map(snapshot_of)
    }

    /// Requests a pause. Active workers stop at the next chunk boundary and
    /// keep their partially written data for a later resume.
    pub fn pause(&self, id: &str) -> bool {
        let mut guard = lock(&self.inner.state);
        let Some(entry) = guard.by_id.get_mut(id) else {
            return false;
        };
        if !matches!(
            entry.journal.status,
            DownloadStatus::Queued | DownloadStatus::Probing | DownloadStatus::Downloading
        ) {
            return false;
        }
        entry.journal.status = DownloadStatus::Paused;
        entry.journal.updated_at_unix = now_unix();
        entry.runtime.bytes_per_sec = 0;
        let control = entry.runtime.control.clone();
        if let Some(control) = control {
            control.stop(RunSignal::Paused);
        }
        self.inner.persist_task(entry);
        true
    }

    /// Re-queues a paused or failed download. If the previous run is still
    /// winding down, the new run starts as soon as it exits.
    pub fn resume(&self, id: &str) -> bool {
        let mut guard = lock(&self.inner.state);
        let Some(entry) = guard.by_id.get_mut(id) else {
            return false;
        };
        if !matches!(
            entry.journal.status,
            DownloadStatus::Paused | DownloadStatus::Failed
        ) {
            return false;
        }
        entry.journal.status = DownloadStatus::Queued;
        entry.journal.updated_at_unix = now_unix();
        entry.meta.error = None;
        entry.runtime.bytes_per_sec = 0;
        self.inner.persist_task(entry);
        dispatch_locked(&self.inner, &mut guard);
        true
    }

    /// Cancels a download and forgets it: removes the task from the list,
    /// deletes its journal, metadata and partial data. Completed downloads
    /// cannot be cancelled.
    pub fn cancel(&self, id: &str) -> bool {
        let mut guard = lock(&self.inner.state);
        let Some(entry) = guard.by_id.get(id) else {
            return false;
        };
        if entry.journal.status == DownloadStatus::Completed {
            return false;
        }
        let control = entry.runtime.control.clone();
        let was_running = entry.runtime.running;
        let part = part_path_for(entry);
        guard.by_id.remove(id);
        guard.order.retain(|item| item != id);
        let _ = fs::remove_file(self.inner.journal_path(id));
        let _ = fs::remove_file(self.inner.meta_path(id));
        if let Some(control) = control {
            control.stop(RunSignal::Cancelled);
        }
        if !was_running && let Some(part) = part {
            let _ = fs::remove_file(part);
        }
        true
    }
}

/// Starts queued tasks while active slots are available.
fn dispatch_locked(inner: &Arc<EngineInner>, guard: &mut EngineState) {
    while guard.active_runs < inner.config.max_active {
        let next = guard
            .order
            .iter()
            .find(|id| {
                guard.by_id.get(*id).is_some_and(|entry| {
                    entry.journal.status == DownloadStatus::Queued && !entry.runtime.running
                })
            })
            .cloned();
        let Some(id) = next else {
            break;
        };
        let Some(entry) = guard.by_id.get_mut(&id) else {
            break;
        };
        entry.runtime.run_token += 1;
        let token = entry.runtime.run_token;
        entry.runtime.running = true;
        let control = Arc::new(TaskControl::new());
        entry.runtime.control = Some(Arc::clone(&control));
        entry.runtime.bytes_per_sec = 0;
        entry.runtime.speed_sample = (Instant::now(), progress_bytes(&entry.journal));
        entry.runtime.last_flush = Instant::now();
        guard.active_runs += 1;

        let engine = Arc::clone(inner);
        let thread_id = id.clone();
        let spawned = thread::Builder::new()
            .name(format!("fulgens-dl-{id}"))
            .spawn(move || run_task(engine, thread_id, token, control));
        if let Err(err) = spawned {
            guard.active_runs = guard.active_runs.saturating_sub(1);
            if let Some(entry) = guard.by_id.get_mut(&id) {
                entry.runtime.running = false;
                entry.runtime.control = None;
                if entry.journal.status == DownloadStatus::Queued {
                    entry.journal.status = DownloadStatus::Failed;
                    entry.meta.error = Some(format!("cannot spawn download thread: {err}"));
                    entry.journal.updated_at_unix = now_unix();
                    inner.persist_task(entry);
                }
            }
        }
    }
}

fn snapshot_of(entry: &TaskEntry) -> DownloadSnapshot {
    let journal = &entry.journal;
    let directory = journal.directory.clone().unwrap_or_default();
    let downloaded = progress_bytes(journal);
    let total = journal.total_size;
    let progress = total.map(|total| {
        if total == 0 {
            1.0
        } else {
            (downloaded as f64 / total as f64).clamp(0.0, 1.0)
        }
    });
    let path = PathBuf::from(&directory)
        .join(&journal.file_name)
        .to_string_lossy()
        .into_owned();
    DownloadSnapshot {
        id: journal.id.clone(),
        url: journal.url.clone(),
        final_url: journal.final_url.clone(),
        file_name: journal.file_name.clone(),
        directory,
        path,
        state: journal.status,
        downloaded,
        total,
        progress,
        bytes_per_sec: entry.runtime.bytes_per_sec,
        connections: normalize_connections(entry.meta.connections),
        error: entry.meta.error.clone(),
        segments: journal.segments.clone(),
        created_at_unix: journal.created_at_unix,
        updated_at_unix: journal.updated_at_unix,
    }
}

/// Thread entry point for one run of a download task.
fn run_task(inner: Arc<EngineInner>, id: String, token: u64, ctrl: Arc<TaskControl>) {
    let mut part_out: Option<PathBuf> = None;
    let mut outcome = execute_run(&inner, &id, token, &ctrl, &mut part_out);
    if matches!(outcome, RunOutcome::Cancelled)
        && let Some(part) = &part_out
    {
        let _ = fs::remove_file(part);
    }
    if matches!(outcome, RunOutcome::Deferred) && ctrl.signal() == RunSignal::Cancelled {
        outcome = RunOutcome::Cancelled;
    }
    finish_run(&inner, &id, token, outcome);
}

/// Applies the run outcome to the shared state and frees the concurrency slot.
fn finish_run(inner: &Arc<EngineInner>, id: &str, token: u64, outcome: RunOutcome) {
    let mut guard = lock(&inner.state);
    guard.active_runs = guard.active_runs.saturating_sub(1);
    if let Some(entry) = guard.by_id.get_mut(id)
        && entry.runtime.run_token == token
    {
        entry.runtime.running = false;
        entry.runtime.control = None;
        entry.runtime.bytes_per_sec = 0;
        let now = now_unix();
        match outcome {
            RunOutcome::Completed => {
                entry.journal.status = DownloadStatus::Completed;
                entry.journal.updated_at_unix = now;
                entry.meta.error = None;
                inner.persist_task(entry);
            }
            RunOutcome::Failed(message) => {
                entry.journal.status = DownloadStatus::Failed;
                entry.journal.updated_at_unix = now;
                entry.meta.error = Some(message);
                inner.persist_task(entry);
            }
            RunOutcome::Paused => {
                // `pause()` persists `Paused` itself, and a `resume()` issued
                // while this run was winding down sets `Queued`. Only pause a
                // task that is still in a state this run owns.
                if matches!(
                    entry.journal.status,
                    DownloadStatus::Probing | DownloadStatus::Downloading
                ) {
                    entry.journal.status = DownloadStatus::Paused;
                    entry.journal.updated_at_unix = now;
                    inner.persist_task(entry);
                }
            }
            RunOutcome::Cancelled | RunOutcome::Deferred => {}
        }
    }
    dispatch_locked(inner, &mut guard);
}

fn stop_if_requested(ctrl: &TaskControl) -> Option<RunOutcome> {
    match ctrl.signal() {
        RunSignal::Running => None,
        RunSignal::Paused => Some(RunOutcome::Paused),
        RunSignal::Cancelled => Some(RunOutcome::Cancelled),
    }
}

fn stop_outcome(ctrl: &TaskControl) -> RunOutcome {
    match ctrl.signal() {
        RunSignal::Cancelled => RunOutcome::Cancelled,
        _ => RunOutcome::Paused,
    }
}

/// Reads the current task state, stopping if the task vanished (cancelled).
fn task_gone_outcome(ctrl: &TaskControl) -> RunOutcome {
    match ctrl.signal() {
        RunSignal::Cancelled => RunOutcome::Cancelled,
        RunSignal::Paused => RunOutcome::Paused,
        RunSignal::Running => RunOutcome::Deferred,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TransferMode {
    /// Parallel byte-range workers over preallocated slices.
    Ranged,
    /// One sequential GET for servers without Range support.
    Single,
}

/// Everything the HTTP workers need. Shared across the worker threads of one run.
struct RunContext {
    inner: Arc<EngineInner>,
    id: String,
    token: u64,
    ctrl: Arc<TaskControl>,
    url: String,
    part_path: PathBuf,
    if_range: Option<String>,
    retry: RetryPolicy,
    chunk_size: usize,
    abort: AtomicBool,
}

impl RunContext {
    fn stop_end(&self) -> Option<WorkerEnd> {
        match self.ctrl.signal() {
            RunSignal::Cancelled => Some(WorkerEnd::Cancelled),
            RunSignal::Paused => Some(WorkerEnd::Paused),
            RunSignal::Running => {
                if self.abort.load(Ordering::Relaxed) {
                    Some(WorkerEnd::Aborted)
                } else {
                    None
                }
            }
        }
    }

    fn abort_all(&self) {
        self.abort.store(true, Ordering::Relaxed);
    }

    /// Sleeps up to `dur`, waking early on pause/cancel/abort.
    fn sleep(&self, dur: Duration) -> bool {
        let deadline = Instant::now() + dur;
        loop {
            if self.stop_end().is_some() {
                return false;
            }
            let now = Instant::now();
            if now >= deadline {
                return true;
            }
            let slice = (deadline - now).min(Duration::from_millis(25));
            self.ctrl.wait_timeout(slice);
        }
    }

    /// Records progress for `segment` and refreshes throughput / journal flush.
    /// Returns `false` when the run must stop (paused, cancelled, stale).
    fn report_progress(&self, segment: usize, downloaded: u64) -> bool {
        let mut guard = lock(&self.inner.state);
        let Some(entry) = guard.by_id.get_mut(&self.id) else {
            return false;
        };
        if entry.runtime.run_token != self.token || !self.ctrl.is_running() {
            return false;
        }
        let Some(slot) = entry.journal.segments.get_mut(segment) else {
            return false;
        };
        slot.downloaded = downloaded;
        let now = Instant::now();
        let now_bytes = progress_bytes(&entry.journal);
        let elapsed = now.saturating_duration_since(entry.runtime.speed_sample.0);
        if elapsed >= SPEED_SAMPLE_INTERVAL {
            let delta = now_bytes.saturating_sub(entry.runtime.speed_sample.1);
            let instant = (delta as f64 / elapsed.as_secs_f64()) as u64;
            entry.runtime.bytes_per_sec = if entry.runtime.bytes_per_sec == 0 {
                instant
            } else {
                (entry.runtime.bytes_per_sec * 3 + instant) / 4
            };
            entry.runtime.speed_sample = (now, now_bytes);
        }
        entry.journal.updated_at_unix = now_unix();
        if now.saturating_duration_since(entry.runtime.last_flush) >= PROGRESS_FLUSH_INTERVAL {
            entry.runtime.last_flush = now;
            self.inner.persist_task(entry);
        }
        true
    }
}

/// How a single worker (or probe) ended.
#[derive(Debug, Clone)]
enum WorkerEnd {
    Done,
    Paused,
    Cancelled,
    Aborted,
    Failed(String),
}

/// One run of a download task: probe, plan/resume, spawn workers, verify, commit.
fn execute_run(
    inner: &Arc<EngineInner>,
    id: &str,
    token: u64,
    ctrl: &Arc<TaskControl>,
    part_out: &mut Option<PathBuf>,
) -> RunOutcome {
    if let Some(stop) = stop_if_requested(ctrl) {
        return stop;
    }
    let Some((journal, meta)) = inner.with_run(id, token, |entry| {
        (entry.journal.clone(), entry.meta.clone())
    }) else {
        return task_gone_outcome(ctrl);
    };
    let Some(dir) = journal.directory.as_deref().map(PathBuf::from) else {
        return RunOutcome::Failed("missing destination directory".to_owned());
    };
    if let Err(err) = fs::create_dir_all(&dir) {
        return RunOutcome::Failed(format!(
            "cannot create destination directory {}: {err}",
            dir.display()
        ));
    }

    // Mark probing.
    let marked = inner.with_run(id, token, |entry| {
        entry.journal.status = DownloadStatus::Probing;
        entry.journal.updated_at_unix = now_unix();
        entry.meta.error = None;
        inner.persist_task(entry);
    });
    if marked.is_none() {
        return task_gone_outcome(ctrl);
    }

    // Probe the remote file (retrying on 429/5xx/transport errors).
    let probe = match probe_with_retries(inner, ctrl, &journal.url) {
        Ok(info) => info,
        Err(ProbeEnd::Stopped) => return stop_outcome(ctrl),
        Err(ProbeEnd::Failed(message)) => return RunOutcome::Failed(message),
    };
    if let Some(stop) = stop_if_requested(ctrl) {
        return stop;
    }

    // Decide between resuming an existing part file and starting fresh.
    let old_part = part_path(&dir, &journal.file_name, id);
    let had_partial = old_part.is_file()
        && journal.total_size.is_some()
        && !journal.segments.is_empty()
        && journal.downloaded_bytes() > 0;
    let resume = had_partial
        && probe.accept_ranges
        && probe.total == journal.total_size
        && validators_match(&journal, &probe);
    let connections = normalize_connections(meta.connections);

    let (file_name, total, segments, mode, etag, last_modified) = if resume {
        (
            journal.file_name.clone(),
            journal.total_size,
            journal.segments.clone(),
            TransferMode::Ranged,
            probe.etag.clone().or_else(|| journal.etag.clone()),
            probe
                .last_modified
                .clone()
                .or_else(|| journal.last_modified.clone()),
        )
    } else {
        let desired = match &meta.requested_name {
            Some(name) => name.clone(),
            None => probe
                .suggested_name
                .clone()
                .unwrap_or_else(|| file_name_from_url_str(&probe.final_url))
                .to_owned(),
        };
        let desired = sanitize_file_name(&desired);
        let Some(claimed) = inner.claim_file_name(id, token, &dir, &desired) else {
            return task_gone_outcome(ctrl);
        };
        if probe.accept_ranges && probe.total.is_some() {
            let segments = plan_segments(probe.total.unwrap_or(0), connections);
            (
                claimed,
                probe.total,
                segments,
                TransferMode::Ranged,
                probe.etag.clone(),
                probe.last_modified.clone(),
            )
        } else {
            let segments = vec![Segment {
                start: 0,
                end: probe.total.unwrap_or(0),
                downloaded: 0,
            }];
            (
                claimed,
                probe.total,
                segments,
                TransferMode::Single,
                probe.etag.clone(),
                probe.last_modified.clone(),
            )
        }
    };

    let part = part_path(&dir, &file_name, id);
    *part_out = Some(part.clone());

    // Commit the transfer plan before touching the part file.
    let committed = inner.with_run(id, token, |entry| {
        if !ctrl.is_running() {
            return false;
        }
        entry.journal.file_name = file_name.clone();
        entry.journal.final_url = Some(probe.final_url.clone());
        entry.journal.total_size = total;
        entry.journal.etag = etag.clone();
        entry.journal.last_modified = last_modified.clone();
        entry.journal.segments = segments.clone();
        entry.journal.status = DownloadStatus::Downloading;
        entry.journal.updated_at_unix = now_unix();
        entry.meta.connections = connections;
        entry.meta.error = None;
        entry.runtime.speed_sample = (Instant::now(), progress_bytes(&entry.journal));
        entry.runtime.bytes_per_sec = 0;
        entry.runtime.last_flush = Instant::now();
        inner.persist_task(entry);
        true
    });
    match committed {
        None => return task_gone_outcome(ctrl),
        Some(false) => return stop_outcome(ctrl),
        Some(true) => {}
    }

    // Prepare the part file: truncate for fresh starts, extend for ranged runs.
    let part_file = match prepare_part_file(&part, total, resume) {
        Ok(file) => file,
        Err(err) => {
            return RunOutcome::Failed(format!(
                "cannot prepare part file {}: {err}",
                part.display()
            ));
        }
    };
    if !resume && old_part != part {
        let _ = fs::remove_file(&old_part);
    }

    let ctx = Arc::new(RunContext {
        inner: Arc::clone(inner),
        id: id.to_owned(),
        token,
        ctrl: Arc::clone(ctrl),
        url: journal.url.clone(),
        part_path: part.clone(),
        if_range: if_range_header(etag.as_deref(), last_modified.as_deref()),
        retry: inner.config.retry.clone(),
        chunk_size: inner.config.chunk_size,
        abort: AtomicBool::new(false),
    });

    // Spawn workers (none for empty files or fully downloaded segments).
    let mut handles: Vec<thread::JoinHandle<WorkerEnd>> = Vec::new();
    let mut spawn_error: Option<String> = None;
    if total != Some(0) {
        match mode {
            TransferMode::Ranged => {
                for (index, segment) in segments.iter().enumerate() {
                    if segment.is_complete() {
                        continue;
                    }
                    let file = match part_file.try_clone() {
                        Ok(file) => file,
                        Err(err) => {
                            spawn_error = Some(format!("cannot open part file for worker: {err}"));
                            ctx.abort_all();
                            break;
                        }
                    };
                    let worker_ctx = Arc::clone(&ctx);
                    let segment = *segment;
                    match thread::Builder::new()
                        .name(format!("fulgens-dl-{id}-{index}"))
                        .spawn(move || range_worker(worker_ctx, index, segment, file))
                    {
                        Ok(handle) => handles.push(handle),
                        Err(err) => {
                            spawn_error = Some(format!("cannot spawn download worker: {err}"));
                            ctx.abort_all();
                            break;
                        }
                    }
                }
            }
            TransferMode::Single => match part_file.try_clone() {
                Ok(file) => {
                    let worker_ctx = Arc::clone(&ctx);
                    match thread::Builder::new()
                        .name(format!("fulgens-dl-{id}-0"))
                        .spawn(move || single_worker(worker_ctx, 0, file, total))
                    {
                        Ok(handle) => handles.push(handle),
                        Err(err) => {
                            spawn_error = Some(format!("cannot spawn download worker: {err}"));
                            ctx.abort_all();
                        }
                    }
                }
                Err(err) => {
                    spawn_error = Some(format!("cannot open part file for worker: {err}"));
                    ctx.abort_all();
                }
            },
        }
    }

    let mut ends = Vec::with_capacity(handles.len() + 1);
    for handle in handles {
        match handle.join() {
            Ok(end) => ends.push(end),
            Err(_) => ends.push(WorkerEnd::Failed("download worker panicked".to_owned())),
        }
    }
    drop(part_file);
    if let Some(message) = spawn_error {
        ends.push(WorkerEnd::Failed(message));
    }

    // Aggregate worker outcomes; cancel > pause > real failure > abort noise.
    if ctrl.signal() == RunSignal::Cancelled
        || ends.iter().any(|end| matches!(end, WorkerEnd::Cancelled))
    {
        return RunOutcome::Cancelled;
    }
    if ctrl.signal() == RunSignal::Paused || ends.iter().any(|end| matches!(end, WorkerEnd::Paused))
    {
        return RunOutcome::Paused;
    }
    let real_failure = ends.iter().find_map(|end| match end {
        WorkerEnd::Failed(message) if message != "aborted" => Some(message.clone()),
        _ => None,
    });
    if let Some(message) = real_failure {
        return RunOutcome::Failed(message);
    }
    if ends.iter().any(|end| matches!(end, WorkerEnd::Aborted)) {
        return RunOutcome::Failed("download worker aborted".to_owned());
    }
    if let Some(stop) = stop_if_requested(ctrl) {
        return stop;
    }

    // Optional SHA-256 verification before the file becomes visible.
    if let Some(expected) = meta.expected_sha256.as_deref() {
        match hash_file(&part) {
            Ok(actual) if actual.eq_ignore_ascii_case(expected) => {}
            Ok(actual) => {
                let _ = fs::remove_file(&part);
                let message = format!("SHA-256 mismatch: expected {expected}, got {actual}");
                let alive = inner
                    .with_run(id, token, |entry| {
                        for segment in &mut entry.journal.segments {
                            segment.downloaded = 0;
                        }
                        entry.journal.updated_at_unix = now_unix();
                    })
                    .is_some();
                if !alive {
                    return task_gone_outcome(ctrl);
                }
                return RunOutcome::Failed(message);
            }
            Err(err) => {
                return RunOutcome::Failed(format!("cannot hash downloaded file: {err}"));
            }
        }
    }

    if ctrl.signal() == RunSignal::Cancelled {
        return RunOutcome::Cancelled;
    }
    let final_path = match inner.rename_into_place(id, token, ctrl, &dir, &part, &file_name) {
        Ok(path) => path,
        Err(outcome) => return outcome,
    };
    mark_zone_identifier(&final_path);
    RunOutcome::Completed
}

/// Creates/truncates/extends the part file. `resume` keeps existing bytes.
fn prepare_part_file(part: &Path, total: Option<u64>, resume: bool) -> io::Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(part)?;
    let target = total.unwrap_or(0);
    if !resume || file.metadata()?.len() != target {
        file.set_len(target)?;
    }
    Ok(file)
}

fn part_path(dir: &Path, file_name: &str, id: &str) -> PathBuf {
    dir.join(format!("{file_name}.{id}.part"))
}

fn part_path_for(entry: &TaskEntry) -> Option<PathBuf> {
    let dir = entry.journal.directory.as_deref()?;
    Some(part_path(
        Path::new(dir),
        &entry.journal.file_name,
        &entry.journal.id,
    ))
}

// ---------------------------------------------------------------------------
// HTTP probing
// ---------------------------------------------------------------------------

struct ProbeInfo {
    total: Option<u64>,
    accept_ranges: bool,
    etag: Option<String>,
    last_modified: Option<String>,
    suggested_name: Option<String>,
    final_url: String,
}

#[derive(Debug)]
struct Retryable {
    message: String,
    retry_after: Option<Duration>,
}

#[derive(Debug)]
enum AttemptError {
    Retryable(Retryable),
    Fatal(String),
}

enum ProbeEnd {
    Stopped,
    Failed(String),
}

fn build_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_recv_response(Some(RESPONSE_TIMEOUT))
        // ureq 3.3 has no per-read timeout; body reads are guarded by worker cancellation.
        .user_agent(concat!("FulgensTurboDL/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent()
}

fn probe_with_retries(
    inner: &Arc<EngineInner>,
    ctrl: &TaskControl,
    url: &str,
) -> Result<ProbeInfo, ProbeEnd> {
    let policy = &inner.config.retry;
    let mut retries_done = 0u32;
    loop {
        if !ctrl.is_running() {
            return Err(ProbeEnd::Stopped);
        }
        match probe_once(&inner.agent, url) {
            Ok(info) => return Ok(info),
            Err(AttemptError::Fatal(message)) => return Err(ProbeEnd::Failed(message)),
            Err(AttemptError::Retryable(err)) => {
                if retries_done >= policy.max_retries {
                    return Err(ProbeEnd::Failed(format!(
                        "{} (after {} attempts)",
                        err.message,
                        retries_done + 1
                    )));
                }
                let delay = retry_delay(policy, retries_done, err.retry_after);
                retries_done += 1;
                if !sleep_interruptible(ctrl, None, delay) {
                    return Err(ProbeEnd::Stopped);
                }
            }
        }
    }
}

fn probe_once(agent: &ureq::Agent, url: &str) -> Result<ProbeInfo, AttemptError> {
    let response = agent
        .get(url)
        .header("Range", "bytes=0-0")
        .header("Accept-Encoding", "identity")
        .call()
        .map_err(|err| {
            AttemptError::Retryable(Retryable {
                message: format!("request failed: {err}"),
                retry_after: None,
            })
        })?;
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let final_url = response.get_uri().to_string();
    let etag = header_string(&headers, "etag");
    let last_modified = header_string(&headers, "last-modified");
    let suggested_name = headers
        .get("content-disposition")
        .and_then(|value| value.to_str().ok())
        .and_then(parse_content_disposition_filename);
    match status {
        206 => {
            let total = headers
                .get("content-range")
                .and_then(|value| value.to_str().ok())
                .and_then(parse_content_range_total);
            Ok(ProbeInfo {
                accept_ranges: total.is_some(),
                total,
                etag,
                last_modified,
                suggested_name,
                final_url,
            })
        }
        200 => {
            let total = headers
                .get("content-length")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.trim().parse::<u64>().ok());
            Ok(ProbeInfo {
                accept_ranges: false,
                total,
                etag,
                last_modified,
                suggested_name,
                final_url,
            })
        }
        416 => {
            // `bytes=0-0` on an empty file: `Content-Range: bytes */0`.
            let total = headers
                .get("content-range")
                .and_then(|value| value.to_str().ok())
                .and_then(parse_content_range_total);
            Ok(ProbeInfo {
                accept_ranges: total == Some(0),
                total,
                etag,
                last_modified,
                suggested_name,
                final_url,
            })
        }
        429 | 500..=599 => Err(AttemptError::Retryable(Retryable {
            message: format!("HTTP {status}"),
            retry_after: parse_retry_after(&headers),
        })),
        _ => Err(AttemptError::Fatal(format!("HTTP {status}"))),
    }
}

fn header_string(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// Parses `Content-Range: bytes 0-0/12345` (or `bytes */0`) into the total size.
fn parse_content_range_total(value: &str) -> Option<u64> {
    let (_, total) = value.rsplit_once('/')?;
    let total = total.trim();
    if total == "*" {
        return None;
    }
    total.parse::<u64>().ok()
}

/// Parses the delta-seconds form of `Retry-After`.
fn parse_retry_after(headers: &HeaderMap) -> Option<Duration> {
    let value = headers.get("retry-after")?.to_str().ok()?.trim();
    value.parse::<u64>().ok().map(Duration::from_secs)
}

fn retry_delay(policy: &RetryPolicy, retries_done: u32, retry_after: Option<Duration>) -> Duration {
    if let Some(retry_after) = retry_after {
        return retry_after.min(policy.max_retry_after);
    }
    let factor = 1u32 << retries_done.min(16);
    policy
        .initial_backoff
        .saturating_mul(factor)
        .min(policy.max_backoff)
}

/// Sleeps up to `dur`; returns `false` if the control (or optional abort flag)
/// stopped the wait early.
fn sleep_interruptible(ctrl: &TaskControl, abort: Option<&AtomicBool>, dur: Duration) -> bool {
    let deadline = Instant::now() + dur;
    loop {
        if !ctrl.is_running() || abort.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return false;
        }
        let now = Instant::now();
        if now >= deadline {
            return true;
        }
        let slice = (deadline - now).min(Duration::from_millis(25));
        ctrl.wait_timeout(slice);
    }
}

/// `true` when the probe's validators prove the remote file is unchanged.
/// Requires a matching ETag, or (when ETags are not comparable) a matching
/// Last-Modified. A server offering neither forces a fresh download.
fn validators_match(journal: &DownloadJournal, probe: &ProbeInfo) -> bool {
    if let (Some(stored), Some(current)) = (journal.etag.as_deref(), probe.etag.as_deref())
        && stored == current
    {
        return true;
    }
    match (
        journal.last_modified.as_deref(),
        probe.last_modified.as_deref(),
    ) {
        (Some(stored), Some(current)) => stored == current,
        _ => false,
    }
}

/// `If-Range` accepts a strong ETag or an HTTP-date, never a weak ETag.
fn if_range_header(etag: Option<&str>, last_modified: Option<&str>) -> Option<String> {
    if let Some(etag) = etag.map(str::trim)
        && !etag.is_empty()
        && !etag.starts_with("W/")
    {
        return Some(etag.to_owned());
    }
    last_modified
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

// ---------------------------------------------------------------------------
// Workers
// ---------------------------------------------------------------------------

fn range_worker(ctx: Arc<RunContext>, index: usize, segment: Segment, file: File) -> WorkerEnd {
    let mut downloaded = segment.downloaded.min(segment.len());
    if downloaded >= segment.len() {
        return WorkerEnd::Done;
    }
    let mut retries_done = 0u32;
    let mut buf = vec![0u8; ctx.chunk_size.max(1024)];
    loop {
        if let Some(end) = ctx.stop_end() {
            return end;
        }
        let start = segment.start + downloaded;
        let mut request = ctx
            .inner
            .agent
            .get(&ctx.url)
            .header("Range", format!("bytes={start}-{}", segment.end - 1))
            .header("Accept-Encoding", "identity");
        if let Some(validator) = &ctx.if_range {
            request = request.header("If-Range", validator);
        }
        let attempt: Result<(), Retryable> = match request.call() {
            Err(err) => Err(Retryable {
                message: format!("request failed: {err}"),
                retry_after: None,
            }),
            Ok(mut response) => {
                let status = response.status().as_u16();
                match status {
                    206 => {
                        let mut reader = response.body_mut().as_reader();
                        let mut read_error: Option<Retryable> = None;
                        loop {
                            if let Some(end) = ctx.stop_end() {
                                return end;
                            }
                            match reader.read(&mut buf) {
                                Ok(0) => break,
                                Ok(read) => {
                                    let remaining = segment.len() - downloaded;
                                    let take = (read as u64).min(remaining) as usize;
                                    if take == 0 {
                                        break;
                                    }
                                    if !ctx.inner.limiter.consume(
                                        take as u64,
                                        &ctx.ctrl,
                                        &ctx.abort,
                                    ) {
                                        return ctx.stop_end().unwrap_or(WorkerEnd::Aborted);
                                    }
                                    if let Err(err) = write_all_at(
                                        &file,
                                        &buf[..take],
                                        segment.start + downloaded,
                                    ) {
                                        return WorkerEnd::Failed(format!(
                                            "cannot write part file {}: {err}",
                                            ctx.part_path.display()
                                        ));
                                    }
                                    downloaded += take as u64;
                                    if !ctx.report_progress(index, downloaded) {
                                        return ctx.stop_end().unwrap_or(WorkerEnd::Aborted);
                                    }
                                    if downloaded >= segment.len() {
                                        break;
                                    }
                                }
                                Err(err) => {
                                    read_error = Some(Retryable {
                                        message: format!("read failed: {err}"),
                                        retry_after: None,
                                    });
                                    break;
                                }
                            }
                        }
                        if downloaded >= segment.len() {
                            return WorkerEnd::Done;
                        }
                        Err(read_error.unwrap_or_else(|| Retryable {
                            message: format!(
                                "connection closed at byte {downloaded} of {}",
                                segment.len()
                            ),
                            retry_after: None,
                        }))
                    }
                    200 => {
                        return WorkerEnd::Failed(
                            "remote file changed or server ignored Range request (HTTP 200)"
                                .to_owned(),
                        );
                    }
                    416 => {
                        return WorkerEnd::Failed(
                            "range not satisfiable (HTTP 416); remote file changed".to_owned(),
                        );
                    }
                    429 | 500..=599 => Err(Retryable {
                        message: format!("HTTP {status}"),
                        retry_after: parse_retry_after(response.headers()),
                    }),
                    _ => return WorkerEnd::Failed(format!("HTTP {status}")),
                }
            }
        };
        if let Err(err) = attempt {
            if retries_done >= ctx.retry.max_retries {
                return WorkerEnd::Failed(format!(
                    "{} (after {} attempts)",
                    err.message,
                    retries_done + 1
                ));
            }
            let delay = retry_delay(&ctx.retry, retries_done, err.retry_after);
            retries_done += 1;
            if !ctx.sleep(delay) {
                return ctx.stop_end().unwrap_or(WorkerEnd::Aborted);
            }
        }
    }
}

/// Single sequential GET, restarting from byte 0 on every retry. Used when the
/// server does not support Range requests.
fn single_worker(ctx: Arc<RunContext>, index: usize, file: File, total: Option<u64>) -> WorkerEnd {
    let mut retries_done = 0u32;
    let mut buf = vec![0u8; ctx.chunk_size.max(1024)];
    loop {
        if let Some(end) = ctx.stop_end() {
            return end;
        }
        let mut downloaded = 0u64;
        if let Err(err) = file.set_len(total.unwrap_or(0)) {
            return WorkerEnd::Failed(format!("cannot reset part file: {err}"));
        }
        if !ctx.report_progress(index, 0) {
            return ctx.stop_end().unwrap_or(WorkerEnd::Aborted);
        }
        let attempt: Result<(), Retryable> = match ctx
            .inner
            .agent
            .get(&ctx.url)
            .header("Accept-Encoding", "identity")
            .call()
        {
            Err(err) => Err(Retryable {
                message: format!("request failed: {err}"),
                retry_after: None,
            }),
            Ok(mut response) => {
                let status = response.status().as_u16();
                match status {
                    200 | 206 => {
                        let limit = total.unwrap_or(u64::MAX);
                        let mut reader = response.body_mut().as_reader();
                        let mut read_error: Option<Retryable> = None;
                        loop {
                            if let Some(end) = ctx.stop_end() {
                                return end;
                            }
                            match reader.read(&mut buf) {
                                Ok(0) => break,
                                Ok(read) => {
                                    let remaining = limit.saturating_sub(downloaded);
                                    let take = (read as u64).min(remaining) as usize;
                                    if take == 0 {
                                        break;
                                    }
                                    if !ctx.inner.limiter.consume(
                                        take as u64,
                                        &ctx.ctrl,
                                        &ctx.abort,
                                    ) {
                                        return ctx.stop_end().unwrap_or(WorkerEnd::Aborted);
                                    }
                                    if let Err(err) = write_all_at(&file, &buf[..take], downloaded)
                                    {
                                        return WorkerEnd::Failed(format!(
                                            "cannot write part file {}: {err}",
                                            ctx.part_path.display()
                                        ));
                                    }
                                    downloaded += take as u64;
                                    if !ctx.report_progress(index, downloaded) {
                                        return ctx.stop_end().unwrap_or(WorkerEnd::Aborted);
                                    }
                                    if downloaded >= limit {
                                        break;
                                    }
                                }
                                Err(err) => {
                                    read_error = Some(Retryable {
                                        message: format!("read failed: {err}"),
                                        retry_after: None,
                                    });
                                    break;
                                }
                            }
                        }
                        if let Some(err) = read_error {
                            Err(err)
                        } else if let Some(total) = total
                            && downloaded < total
                        {
                            Err(Retryable {
                                message: format!(
                                    "connection closed at byte {downloaded} of {total}"
                                ),
                                retry_after: None,
                            })
                        } else {
                            return WorkerEnd::Done;
                        }
                    }
                    429 | 500..=599 => Err(Retryable {
                        message: format!("HTTP {status}"),
                        retry_after: parse_retry_after(response.headers()),
                    }),
                    _ => return WorkerEnd::Failed(format!("HTTP {status}")),
                }
            }
        };
        if let Err(err) = attempt {
            if retries_done >= ctx.retry.max_retries {
                return WorkerEnd::Failed(format!(
                    "{} (after {} attempts)",
                    err.message,
                    retries_done + 1
                ));
            }
            let delay = retry_delay(&ctx.retry, retries_done, err.retry_after);
            retries_done += 1;
            if !ctx.sleep(delay) {
                return ctx.stop_end().unwrap_or(WorkerEnd::Aborted);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Local file helpers
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn write_at(file: &File, buf: &[u8], offset: u64) -> io::Result<usize> {
    use std::os::windows::fs::FileExt;
    file.seek_write(buf, offset)
}

#[cfg(unix)]
fn write_at(file: &File, buf: &[u8], offset: u64) -> io::Result<usize> {
    use std::os::unix::fs::FileExt;
    file.write_at(buf, offset)
}

fn write_all_at(file: &File, mut buf: &[u8], mut offset: u64) -> io::Result<()> {
    while !buf.is_empty() {
        let written = write_at(file, buf, offset)?;
        if written == 0 {
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "failed to write to part file",
            ));
        }
        offset += written as u64;
        buf = &buf[written..];
    }
    Ok(())
}

/// Streaming SHA-256 of a file, lowercase hex.
fn hash_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buf)?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(hex)
}

/// Best-effort Mark-of-the-Web (`Zone.Identifier` ADS) on Windows.
#[cfg(windows)]
fn mark_zone_identifier(path: &Path) {
    use std::io::Write as _;
    let ads = format!("{}:Zone.Identifier", path.display());
    if let Ok(mut file) = File::create(ads) {
        let _ = file.write_all(b"[ZoneTransfer]\r\nZoneId=3\r\n");
    }
}

#[cfg(not(windows))]
fn mark_zone_identifier(_path: &Path) {}

/// Writes `value` as pretty JSON to `path` via a temp file + rename.
fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), DownloadError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|source| DownloadError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let json = serde_json::to_vec_pretty(value).map_err(|source| DownloadError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    let temp = path.with_extension("tmp");
    fs::write(&temp, &json).map_err(|source| DownloadError::Io {
        path: temp.clone(),
        source,
    })?;
    if let Err(first_error) = fs::rename(&temp, path) {
        if path.exists() && fs::remove_file(path).is_ok() && fs::rename(&temp, path).is_ok() {
            return Ok(());
        }
        let _ = fs::remove_file(&temp);
        return Err(DownloadError::Io {
            path: path.to_path_buf(),
            source: first_error,
        });
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Persistence + naming helpers
// ---------------------------------------------------------------------------

/// Loads persisted downloads from `state_dir`. Interrupted tasks come back as
/// paused; corrupt or unreadable files are skipped.
fn load_persisted(state_dir: &Path, state: &mut EngineState) {
    let Ok(entries) = fs::read_dir(state_dir) else {
        return;
    };
    let mut journals: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                return false;
            };
            name.ends_with(".json") && !name.ends_with(".meta.json")
        })
        .collect();
    journals.sort();
    for path in journals {
        let Ok(mut journal) = load_journal(&path) else {
            continue;
        };
        if journal.id.is_empty() || state.by_id.contains_key(&journal.id) {
            continue;
        }
        let meta_path = state_dir.join(format!("{}.meta.json", journal.id));
        let mut meta = fs::read_to_string(&meta_path)
            .ok()
            .and_then(|text| serde_json::from_str::<DownloadMeta>(&text).ok())
            .unwrap_or_default();
        meta.connections = normalize_connections(meta.connections);
        let was_active = matches!(
            journal.status,
            DownloadStatus::Queued | DownloadStatus::Probing | DownloadStatus::Downloading
        );
        if was_active {
            journal.status = DownloadStatus::Paused;
            let _ = save_journal(&path, &journal);
            let _ = write_json_atomic(&meta_path, &meta);
        }
        if let Some(number) = journal
            .id
            .strip_prefix("dl-")
            .and_then(|suffix| suffix.parse::<u64>().ok())
        {
            state.next_id = state.next_id.max(number + 1);
        }
        state.order.push(journal.id.clone());
        state
            .by_id
            .insert(journal.id.clone(), TaskEntry::new(journal, meta));
    }
    while state_dir
        .join(format!("dl-{:04}.json", state.next_id))
        .exists()
    {
        state.next_id += 1;
    }
}

/// Sanitizes a candidate name and appends ` (n)` before the extension until it
/// neither exists on disk nor collides with `reserved` (lowercased names).
fn resolve_collision(dir: &Path, desired: &str, reserved: &HashSet<String>) -> String {
    let taken = |candidate: &str| {
        reserved.contains(&candidate.to_lowercase()) || dir.join(candidate).exists()
    };
    if !taken(desired) {
        return desired.to_owned();
    }
    let (stem, extension) = match desired.rfind('.') {
        Some(dot) if dot > 0 => (&desired[..dot], &desired[dot..]),
        _ => (desired, ""),
    };
    for index in 1..=9999u32 {
        let candidate = format!("{stem} ({index}){extension}");
        if !taken(&candidate) {
            return candidate;
        }
    }
    format!("{stem} ({}){extension}", now_unix())
}

/// Suggested filename from the URL path, sanitized; falls back to
/// [`FALLBACK_FILE_NAME`].
fn file_name_from_url(url: &Url) -> String {
    let candidate = url
        .path_segments()
        .and_then(|mut segments| segments.next_back())
        .filter(|segment| !segment.is_empty())
        .map(percent_decode)
        .unwrap_or_default();
    let clean = sanitize_file_name(&candidate);
    if clean == FALLBACK_FILE_NAME && candidate.trim().is_empty() {
        return FALLBACK_FILE_NAME.to_owned();
    }
    clean
}

fn file_name_from_url_str(url: &str) -> String {
    match Url::parse(url) {
        Ok(parsed) => file_name_from_url(&parsed),
        Err(_) => FALLBACK_FILE_NAME.to_owned(),
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) =
                (hex_value(bytes[index + 1]), hex_value(bytes[index + 2]))
        {
            out.push(high * 16 + low);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Extracts the suggested filename from a `Content-Disposition` value,
/// preferring RFC 5987 `filename*=` over `filename=`.
fn parse_content_disposition_filename(value: &str) -> Option<String> {
    let mut plain: Option<String> = None;
    for part in value.split(';') {
        let part = part.trim();
        let Some((key, raw)) = part.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let raw = raw.trim();
        if key.eq_ignore_ascii_case("filename*") {
            let decoded = decode_ext_value(raw);
            if let Some(name) = decoded.filter(|name| !name.trim().is_empty()) {
                return Some(name);
            }
        } else if key.eq_ignore_ascii_case("filename") && plain.is_none() {
            let unquoted = raw
                .strip_prefix('"')
                .and_then(|rest| rest.strip_suffix('"'))
                .map(|inner| inner.replace("\\\"", "\"").replace("\\\\", "\\"))
                .unwrap_or_else(|| raw.to_owned());
            if !unquoted.trim().is_empty() {
                plain = Some(unquoted);
            }
        }
    }
    plain
}

/// Decodes `charset'language'percent-encoded` from `filename*=`.
fn decode_ext_value(raw: &str) -> Option<String> {
    let raw = raw
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(raw);
    let mut pieces = raw.splitn(3, '\'');
    let _charset = pieces.next()?;
    let _language = pieces.next()?;
    let encoded = pieces.next()?;
    Some(percent_decode(encoded))
}
