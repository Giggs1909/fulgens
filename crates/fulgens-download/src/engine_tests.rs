//! Deterministic engine tests backed by an in-process `TcpListener` HTTP server.

use super::*;
use std::io::{BufRead, BufReader, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// In-process HTTP test server
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct ServerConfig {
    data: Vec<u8>,
    etag: Option<String>,
    last_modified: Option<String>,
    support_ranges: bool,
    content_disposition: Option<String>,
    /// `(chunk bytes, delay after each chunk)` for body writes.
    throttle: Option<(usize, Duration)>,
    /// Send 200 bodies without `Content-Length` (body ends at connection close).
    omit_content_length: bool,
    /// `(1-based request index, status, retry-after)` for injected failures.
    failures: Vec<(usize, u16, Option<String>)>,
    /// Fail every request with this status.
    fail_all: Option<(u16, Option<String>)>,
}

struct ServerState {
    cfg: Mutex<ServerConfig>,
    requests: AtomicUsize,
    range_requests: AtomicUsize,
    partial_responses: AtomicUsize,
    plain_gets: AtomicUsize,
    failures_served: AtomicUsize,
    bytes_sent: AtomicUsize,
    range_starts: Mutex<Vec<u64>>,
}

struct TestServer {
    addr: SocketAddr,
    state: Arc<ServerState>,
    shutdown: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl TestServer {
    fn start(cfg: ServerConfig) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap();
        let state = Arc::new(ServerState {
            cfg: Mutex::new(cfg),
            requests: AtomicUsize::new(0),
            range_requests: AtomicUsize::new(0),
            partial_responses: AtomicUsize::new(0),
            plain_gets: AtomicUsize::new(0),
            failures_served: AtomicUsize::new(0),
            bytes_sent: AtomicUsize::new(0),
            range_starts: Mutex::new(Vec::new()),
        });
        let shutdown = Arc::new(AtomicBool::new(false));
        let thread_state = Arc::clone(&state);
        let thread_shutdown = Arc::clone(&shutdown);
        let handle = thread::spawn(move || {
            while !thread_shutdown.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let state = Arc::clone(&thread_state);
                        thread::spawn(move || {
                            let _ = handle_connection(stream, state);
                        });
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(1));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(2)),
                }
            }
        });
        Self {
            addr,
            state,
            shutdown,
            handle: Some(handle),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{}", self.addr, path)
    }

    fn configure(&self, f: impl FnOnce(&mut ServerConfig)) {
        f(&mut self.state.cfg.lock().unwrap());
    }

    fn range_starts(&self) -> Vec<u64> {
        self.state.range_starts.lock().unwrap().clone()
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn parse_test_range(value: &str) -> Option<(u64, Option<u64>)> {
    let spec = value.trim().strip_prefix("bytes=")?;
    let (start, end) = spec.split_once('-')?;
    let start = start.trim().parse::<u64>().ok()?;
    let end = end.trim();
    let end = if end.is_empty() {
        None
    } else {
        Some(end.parse::<u64>().ok()?)
    };
    Some((start, end))
}

fn handle_connection(mut stream: TcpStream, state: Arc<ServerState>) -> std::io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_owned();
    let _target = parts.next().unwrap_or("/");
    let mut range: Option<(u64, Option<u64>)> = None;
    let mut if_range: Option<String> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            match name.trim().to_ascii_lowercase().as_str() {
                "range" => range = parse_test_range(value),
                "if-range" => if_range = Some(value.trim().to_owned()),
                _ => {}
            }
        }
    }

    let index = state.requests.fetch_add(1, Ordering::SeqCst) + 1;
    let cfg = state.cfg.lock().unwrap().clone();
    if let Some((start, _)) = range {
        state.range_requests.fetch_add(1, Ordering::SeqCst);
        state.range_starts.lock().unwrap().push(start);
    }

    let failure = match &cfg.fail_all {
        Some((status, retry_after)) => Some((*status, retry_after.clone())),
        None => cfg
            .failures
            .iter()
            .find(|(at, _, _)| *at == index)
            .map(|(_, status, retry_after)| (*status, retry_after.clone())),
    };
    if let Some((status, retry_after)) = failure {
        state.failures_served.fetch_add(1, Ordering::SeqCst);
        let mut head = format!(
            "HTTP/1.1 {status} {}\r\nContent-Length: 0\r\nConnection: close\r\n",
            reason_phrase(status)
        );
        if let Some(retry_after) = retry_after {
            head.push_str(&format!("Retry-After: {retry_after}\r\n"));
        }
        head.push_str("\r\n");
        stream.write_all(head.as_bytes())?;
        stream.flush()?;
        return Ok(());
    }

    let total = cfg.data.len();
    let validator_ok = if_range.as_deref().is_none_or(|value| {
        cfg.etag.as_deref() == Some(value) || cfg.last_modified.as_deref() == Some(value)
    });
    let partial = match range {
        Some((start, end)) if cfg.support_ranges && validator_ok => {
            let end = end.unwrap_or(total.saturating_sub(1) as u64);
            if total == 0 || start >= total as u64 || end < start {
                let head = format!(
                    "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                stream.write_all(head.as_bytes())?;
                stream.flush()?;
                return Ok(());
            }
            let end = end.min(total as u64 - 1) as usize;
            let start = start as usize;
            Some((start, end - start + 1))
        }
        _ => None,
    };

    let (status_line, body_start, body_len, content_range) = match partial {
        Some((start, len)) => {
            state.partial_responses.fetch_add(1, Ordering::SeqCst);
            (
                "HTTP/1.1 206 Partial Content",
                start,
                len,
                Some(format!(
                    "Content-Range: bytes {start}-{}/{total}\r\n",
                    start + len - 1
                )),
            )
        }
        None => {
            if range.is_none() {
                state.plain_gets.fetch_add(1, Ordering::SeqCst);
            }
            ("HTTP/1.1 200 OK", 0, total, None)
        }
    };
    let mut head = format!("{status_line}\r\n");
    if cfg.support_ranges {
        head.push_str("Accept-Ranges: bytes\r\n");
    }
    if let Some(content_range) = content_range {
        head.push_str(&content_range);
    }
    if !cfg.omit_content_length || status_line.contains("206") {
        head.push_str(&format!("Content-Length: {body_len}\r\n"));
    }
    if let Some(etag) = &cfg.etag {
        head.push_str(&format!("ETag: {etag}\r\n"));
    }
    if let Some(last_modified) = &cfg.last_modified {
        head.push_str(&format!("Last-Modified: {last_modified}\r\n"));
    }
    if let Some(disposition) = &cfg.content_disposition {
        head.push_str(&format!("Content-Disposition: {disposition}\r\n"));
    }
    head.push_str("Connection: close\r\n\r\n");
    stream.write_all(head.as_bytes())?;
    stream.flush()?;
    if method == "HEAD" {
        return Ok(());
    }

    let body = &cfg.data[body_start..body_start + body_len];
    let (chunk, delay) = match cfg.throttle {
        Some((chunk, delay)) => (chunk.max(1), delay),
        None => (usize::MAX, Duration::ZERO),
    };
    let mut offset = 0;
    while offset < body.len() {
        let end = (offset + chunk).min(body.len());
        if stream.write_all(&body[offset..end]).is_err() {
            return Ok(());
        }
        let _ = stream.flush();
        state.bytes_sent.fetch_add(end - offset, Ordering::SeqCst);
        offset = end;
        if offset < body.len() && !delay.is_zero() {
            thread::sleep(delay);
        }
    }
    Ok(())
}

fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        206 => "Partial Content",
        416 => "Range Not Satisfiable",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Error",
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "fulgens-download-engine-{tag}-{}-{nanos}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_data(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|index| {
            let mixed = (index as u64).wrapping_mul(2_654_435_761) >> 13;
            (mixed as u8) ^ seed.wrapping_mul(29) ^ (index >> 8) as u8
        })
        .collect()
}

fn wait_for<T>(timeout: Duration, mut probe: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(value) = probe() {
            return value;
        }
        assert!(Instant::now() < deadline, "timed out waiting for condition");
        thread::sleep(Duration::from_millis(2));
    }
}

fn wait_state(engine: &DownloadEngine, id: &str, wanted: &[DownloadStatus]) -> DownloadSnapshot {
    wait_for(Duration::from_secs(10), || {
        let snapshot = engine.snapshot(id)?;
        if wanted.contains(&snapshot.state) {
            Some(snapshot)
        } else {
            None
        }
    })
}

fn fast_retry_config() -> EngineConfig {
    EngineConfig {
        retry: RetryPolicy {
            max_retries: 3,
            initial_backoff: Duration::from_millis(5),
            max_backoff: Duration::from_millis(20),
            max_retry_after: Duration::from_millis(150),
        },
        ..EngineConfig::default()
    }
}

fn wait_all_segments_partial(engine: &DownloadEngine, id: &str) -> DownloadSnapshot {
    wait_for(Duration::from_secs(10), || {
        let snapshot = engine.snapshot(id)?;
        let ready = snapshot.state == DownloadStatus::Downloading
            && !snapshot.segments.is_empty()
            && snapshot
                .segments
                .iter()
                .all(|segment| segment.downloaded > 0 && !segment.is_complete());
        ready.then_some(snapshot)
    })
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn multi_range_download_verifies_sha256_and_marks_zone() {
    let data = make_data(100_000, 1);
    let expected = sha256_hex(&data);
    let server = TestServer::start(ServerConfig {
        data: data.clone(),
        etag: Some("\"v1\"".to_owned()),
        support_ranges: true,
        ..ServerConfig::default()
    });
    let root = temp_dir("multi");
    let state_dir = root.join("state");
    let dest = root.join("dest");
    let engine = DownloadEngine::new(&state_dir);
    let id = engine
        .enqueue(
            DownloadRequest::new(server.url("/files/payload.bin"), &dest)
                .with_connections(4)
                .with_sha256(expected),
        )
        .unwrap();

    let snapshot = wait_state(
        &engine,
        &id,
        &[DownloadStatus::Completed, DownloadStatus::Failed],
    );
    assert_eq!(
        snapshot.state,
        DownloadStatus::Completed,
        "{:?}",
        snapshot.error
    );
    assert_eq!(snapshot.error, None);
    assert_eq!(snapshot.id, id);
    assert_eq!(snapshot.url, server.url("/files/payload.bin"));
    assert_eq!(
        snapshot.final_url.as_deref(),
        Some(server.url("/files/payload.bin").as_str())
    );
    assert_eq!(snapshot.file_name, "payload.bin");
    assert_eq!(snapshot.directory, dest.to_string_lossy());
    assert_eq!(snapshot.path, dest.join("payload.bin").to_string_lossy());
    assert_eq!(snapshot.downloaded, data.len() as u64);
    assert_eq!(snapshot.total, Some(data.len() as u64));
    assert_eq!(snapshot.progress, Some(1.0));
    assert_eq!(snapshot.bytes_per_sec, 0);
    assert_eq!(snapshot.connections, 4);
    assert_eq!(snapshot.segments.len(), 4);
    assert!(snapshot.segments.iter().all(Segment::is_complete));
    assert_eq!(fs::read(dest.join("payload.bin")).unwrap(), data);

    // One probe + one successful range response per segment.
    assert_eq!(server.state.partial_responses.load(Ordering::SeqCst), 5);
    assert_eq!(server.state.plain_gets.load(Ordering::SeqCst), 0);
    let leftovers: Vec<String> = fs::read_dir(&dest)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(leftovers, vec!["payload.bin".to_owned()]);
    assert!(state_dir.join(format!("{id}.json")).is_file());
    assert!(state_dir.join(format!("{id}.meta.json")).is_file());

    #[cfg(windows)]
    {
        let ads = format!("{}:Zone.Identifier", dest.join("payload.bin").display());
        let text = fs::read_to_string(&ads).expect("Zone.Identifier ADS must exist");
        assert!(text.contains("[ZoneTransfer]"), "{text}");
        assert!(text.contains("ZoneId=3"), "{text}");
    }

    // Completed downloads reject pause/resume/cancel and survive a restart.
    assert!(!engine.pause(&id));
    assert!(!engine.resume(&id));
    assert!(!engine.cancel(&id));
    drop(engine);
    let reloaded = DownloadEngine::new(&state_dir);
    let listed = reloaded.snapshots();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, id);
    assert_eq!(listed[0].state, DownloadStatus::Completed);
    assert_eq!(listed[0].downloaded, data.len() as u64);
    assert_eq!(listed[0].total, Some(data.len() as u64));
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn pauses_then_resumes_partial_segments_with_matching_etag() {
    let data = make_data(512 * 1024, 2);
    let server = TestServer::start(ServerConfig {
        data: data.clone(),
        etag: Some("\"stable\"".to_owned()),
        support_ranges: true,
        throttle: Some((16 * 1024, Duration::from_millis(20))),
        ..ServerConfig::default()
    });
    let root = temp_dir("pause-resume");
    let state_dir = root.join("state");
    let dest = root.join("dest");
    let engine = DownloadEngine::new(&state_dir);
    let id = engine
        .enqueue(DownloadRequest::new(server.url("/big.bin"), &dest).with_connections(2))
        .unwrap();

    let during = wait_all_segments_partial(&engine, &id);
    assert_eq!(during.state, DownloadStatus::Downloading);
    assert!(during.downloaded > 0);
    assert!(during.downloaded < data.len() as u64);

    assert!(engine.pause(&id));
    let paused = engine.snapshot(&id).unwrap();
    assert_eq!(paused.state, DownloadStatus::Paused);
    assert_eq!(paused.bytes_per_sec, 0);
    assert!(!engine.pause(&id), "pausing twice is a no-op");
    assert!(!engine.resume("dl-9999"), "unknown ids are rejected");
    assert!(!engine.pause("dl-9999"));
    assert!(!engine.cancel("dl-9999"));

    // Journal on disk holds the partial progress used for resume.
    let journal = load_journal(&state_dir.join(format!("{id}.json"))).unwrap();
    assert_eq!(journal.status, DownloadStatus::Paused);
    let paused_segments = journal.segments.clone();
    assert_eq!(paused_segments.len(), 2);
    assert!(
        paused_segments
            .iter()
            .all(|segment| segment.downloaded > 0 && segment.downloaded < segment.len())
    );
    assert_eq!(journal.etag.as_deref(), Some("\"stable\""));

    server.configure(|cfg| cfg.throttle = None);
    assert!(engine.resume(&id));
    let done = wait_state(
        &engine,
        &id,
        &[DownloadStatus::Completed, DownloadStatus::Failed],
    );
    assert_eq!(done.state, DownloadStatus::Completed, "{:?}", done.error);
    assert_eq!(fs::read(dest.join("big.bin")).unwrap(), data);
    assert!(!engine.resume(&id), "completed download cannot resume");

    // Every partial segment was requested from exactly start + downloaded.
    let starts = server.range_starts();
    for segment in &paused_segments {
        let resume_at = segment.start + segment.downloaded;
        assert!(
            starts.contains(&resume_at),
            "expected a range request resuming at {resume_at}, got {starts:?}"
        );
    }
    // Resuming did not re-transfer already downloaded bytes.
    let sent = server.state.bytes_sent.load(Ordering::SeqCst) as u64;
    assert!(
        sent < data.len() as u64 + 160 * 1024,
        "resume re-downloaded too much: sent {sent} for {} bytes",
        data.len()
    );
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn restarts_fresh_when_validator_changes_after_pause() {
    let first_data = make_data(512 * 1024, 3);
    let second_data = make_data(300_000, 4);
    let server = TestServer::start(ServerConfig {
        data: first_data,
        etag: Some("\"v1\"".to_owned()),
        support_ranges: true,
        throttle: Some((16 * 1024, Duration::from_millis(20))),
        ..ServerConfig::default()
    });
    let root = temp_dir("validator-change");
    let dest = root.join("dest");
    let engine = DownloadEngine::new(root.join("state"));
    let id = engine
        .enqueue(DownloadRequest::new(server.url("/changing.bin"), &dest).with_connections(2))
        .unwrap();
    wait_all_segments_partial(&engine, &id);
    assert!(engine.pause(&id));
    assert_eq!(engine.snapshot(&id).unwrap().state, DownloadStatus::Paused);

    // Remote file changed while paused: new ETag and new size.
    server.configure(|cfg| {
        cfg.data = second_data.clone();
        cfg.etag = Some("\"v2\"".to_owned());
        cfg.throttle = None;
    });
    assert!(engine.resume(&id));
    let done = wait_state(
        &engine,
        &id,
        &[DownloadStatus::Completed, DownloadStatus::Failed],
    );
    assert_eq!(done.state, DownloadStatus::Completed, "{:?}", done.error);
    assert_eq!(done.total, Some(second_data.len() as u64));
    assert_eq!(done.downloaded, second_data.len() as u64);
    assert_eq!(done.segments.len(), 2);
    let written = fs::read(dest.join("changing.bin")).unwrap();
    assert_eq!(written, second_data);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn falls_back_to_single_stream_without_range_support() {
    let data = make_data(96 * 1024, 5);
    let server = TestServer::start(ServerConfig {
        data: data.clone(),
        etag: Some("\"norange\"".to_owned()),
        support_ranges: false,
        ..ServerConfig::default()
    });
    let root = temp_dir("no-range");
    let dest = root.join("dest");
    let engine = DownloadEngine::new(root.join("state"));
    let id = engine
        .enqueue(DownloadRequest::new(server.url("/file.dat"), &dest).with_connections(4))
        .unwrap();
    let done = wait_state(
        &engine,
        &id,
        &[DownloadStatus::Completed, DownloadStatus::Failed],
    );
    assert_eq!(done.state, DownloadStatus::Completed, "{:?}", done.error);
    assert_eq!(done.total, Some(data.len() as u64));
    assert_eq!(done.downloaded, data.len() as u64);
    assert_eq!(done.segments.len(), 1);
    assert_eq!(done.file_name, "file.dat");
    assert_eq!(fs::read(dest.join("file.dat")).unwrap(), data);
    assert_eq!(server.state.partial_responses.load(Ordering::SeqCst), 0);
    assert_eq!(server.state.plain_gets.load(Ordering::SeqCst), 1);
    assert_eq!(server.state.requests.load(Ordering::SeqCst), 2);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn single_stream_handles_unknown_total_without_content_length() {
    let data = make_data(50_000, 6);
    let server = TestServer::start(ServerConfig {
        data: data.clone(),
        support_ranges: false,
        omit_content_length: true,
        ..ServerConfig::default()
    });
    let root = temp_dir("no-length");
    let dest = root.join("dest");
    let engine = DownloadEngine::new(root.join("state"));
    let id = engine
        .enqueue(DownloadRequest::new(server.url("/stream.bin"), &dest))
        .unwrap();
    let done = wait_state(
        &engine,
        &id,
        &[DownloadStatus::Completed, DownloadStatus::Failed],
    );
    assert_eq!(done.state, DownloadStatus::Completed, "{:?}", done.error);
    assert_eq!(done.total, None);
    assert_eq!(done.progress, None);
    assert_eq!(done.downloaded, data.len() as u64);
    assert_eq!(fs::read(dest.join("stream.bin")).unwrap(), data);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn retries_500_and_429_on_probe_and_worker_then_succeeds() {
    let data = make_data(64 * 1024, 7);
    let server = TestServer::start(ServerConfig {
        data: data.clone(),
        etag: Some("\"v1\"".to_owned()),
        support_ranges: true,
        // 1: probe 500, 2: probe retry 429 (Retry-After 0), 3: probe OK,
        // 4/5: workers, 4 fails with 500 and is retried.
        failures: vec![
            (1, 500, None),
            (2, 429, Some("0".to_owned())),
            (4, 500, None),
        ],
        ..ServerConfig::default()
    });
    let root = temp_dir("retry");
    let dest = root.join("dest");
    let engine = DownloadEngine::with_config(root.join("state"), fast_retry_config());
    let id = engine
        .enqueue(DownloadRequest::new(server.url("/retry.bin"), &dest).with_connections(2))
        .unwrap();
    let done = wait_state(
        &engine,
        &id,
        &[DownloadStatus::Completed, DownloadStatus::Failed],
    );
    assert_eq!(done.state, DownloadStatus::Completed, "{:?}", done.error);
    assert_eq!(fs::read(dest.join("retry.bin")).unwrap(), data);
    assert_eq!(server.state.failures_served.load(Ordering::SeqCst), 3);
    // 3 probe attempts + 2 worker requests + 1 worker retry.
    assert_eq!(server.state.requests.load(Ordering::SeqCst), 6);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn fails_after_exhausting_retries_and_resume_recovers() {
    let data = make_data(32 * 1024, 8);
    let server = TestServer::start(ServerConfig {
        data: data.clone(),
        support_ranges: true,
        fail_all: Some((500, None)),
        ..ServerConfig::default()
    });
    let root = temp_dir("exhausted");
    let dest = root.join("dest");
    let mut config = fast_retry_config();
    config.retry.max_retries = 2;
    let engine = DownloadEngine::with_config(root.join("state"), config);
    let id = engine
        .enqueue(DownloadRequest::new(server.url("/fail.bin"), &dest))
        .unwrap();
    let failed = wait_state(&engine, &id, &[DownloadStatus::Failed]);
    let error = failed
        .error
        .clone()
        .expect("failed snapshot carries an error");
    assert!(error.contains("HTTP 500"), "{error}");
    assert!(error.contains("after 3 attempts"), "{error}");
    assert_eq!(server.state.failures_served.load(Ordering::SeqCst), 3);
    assert!(!dest.join("fail.bin").exists());

    // Server recovers: resuming a failed download starts it again.
    server.configure(|cfg| cfg.fail_all = None);
    assert!(engine.resume(&id));
    let done = wait_state(
        &engine,
        &id,
        &[DownloadStatus::Completed, DownloadStatus::Failed],
    );
    assert_eq!(done.state, DownloadStatus::Completed, "{:?}", done.error);
    assert_eq!(done.error, None);
    assert_eq!(fs::read(dest.join("fail.bin")).unwrap(), data);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn honors_retry_after_on_429() {
    let data = make_data(16 * 1024, 9);
    let server = TestServer::start(ServerConfig {
        data: data.clone(),
        support_ranges: true,
        failures: vec![(1, 429, Some("5".to_owned()))],
        ..ServerConfig::default()
    });
    let root = temp_dir("retry-after");
    let dest = root.join("dest");
    let mut config = fast_retry_config();
    config.retry.max_retry_after = Duration::from_millis(150);
    let engine = DownloadEngine::with_config(root.join("state"), config);
    let started = Instant::now();
    let id = engine
        .enqueue(DownloadRequest::new(server.url("/limited.bin"), &dest))
        .unwrap();
    let done = wait_state(
        &engine,
        &id,
        &[DownloadStatus::Completed, DownloadStatus::Failed],
    );
    let elapsed = started.elapsed();
    assert_eq!(done.state, DownloadStatus::Completed, "{:?}", done.error);
    // Retry-After: 5 was clamped to max_retry_after (150 ms).
    assert!(elapsed >= Duration::from_millis(130), "elapsed {elapsed:?}");
    assert!(elapsed < Duration::from_secs(3), "elapsed {elapsed:?}");
    assert_eq!(server.state.failures_served.load(Ordering::SeqCst), 1);
    assert_eq!(fs::read(dest.join("limited.bin")).unwrap(), data);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn cancel_removes_task_and_cleans_up_partial_data() {
    let data = make_data(512 * 1024, 10);
    let server = TestServer::start(ServerConfig {
        data,
        support_ranges: true,
        throttle: Some((16 * 1024, Duration::from_millis(15))),
        ..ServerConfig::default()
    });
    let root = temp_dir("cancel");
    let state_dir = root.join("state");
    let dest = root.join("dest");
    let engine = DownloadEngine::new(&state_dir);
    let id = engine
        .enqueue(DownloadRequest::new(server.url("/cancel.bin"), &dest).with_connections(2))
        .unwrap();
    wait_all_segments_partial(&engine, &id);
    let part = dest.join(format!("cancel.bin.{id}.part"));
    assert!(part.is_file(), "part file exists while downloading");

    assert!(engine.cancel(&id));
    assert!(engine.snapshot(&id).is_none());
    assert!(engine.snapshots().is_empty());
    assert!(!engine.cancel(&id), "second cancel returns false");
    assert!(!engine.pause(&id));
    assert!(!engine.resume(&id));
    assert!(!state_dir.join(format!("{id}.json")).exists());
    assert!(!state_dir.join(format!("{id}.meta.json")).exists());
    wait_for(Duration::from_secs(5), || (!part.exists()).then_some(()));
    assert!(!dest.join("cancel.bin").exists());
    assert!(fs::read_dir(&dest).unwrap().next().is_none());

    // Engine remains usable after cancelling.
    let id2 = engine
        .enqueue(DownloadRequest::new(server.url("/after.bin"), &dest))
        .unwrap();
    assert!(id2.starts_with("dl-"), "{id2}");
    assert!(engine.cancel(&id2));
    let part2 = dest.join(format!("after.bin.{id2}.part"));
    wait_for(Duration::from_secs(5), || (!part2.exists()).then_some(()));
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn queues_beyond_max_active_and_pauses_queued_tasks() {
    let data = make_data(128 * 1024, 11);
    let server = TestServer::start(ServerConfig {
        data: data.clone(),
        support_ranges: true,
        throttle: Some((16 * 1024, Duration::from_millis(10))),
        ..ServerConfig::default()
    });
    let root = temp_dir("queue");
    let dest = root.join("dest");
    let mut config = fast_retry_config();
    config.max_active = 1;
    let engine = DownloadEngine::with_config(root.join("state"), config);
    let a = engine
        .enqueue(DownloadRequest::new(server.url("/a.bin"), &dest).with_connections(1))
        .unwrap();
    let b = engine
        .enqueue(DownloadRequest::new(server.url("/b.bin"), &dest).with_connections(1))
        .unwrap();
    let c = engine
        .enqueue(DownloadRequest::new(server.url("/c.bin"), &dest).with_connections(1))
        .unwrap();
    assert_eq!(
        engine.snapshot(&b).unwrap().state,
        DownloadStatus::Queued,
        "second task waits while the first occupies the only slot"
    );
    assert_eq!(engine.snapshot(&c).unwrap().state, DownloadStatus::Queued);
    assert!(engine.pause(&c), "queued tasks can be paused");
    assert_eq!(engine.snapshot(&c).unwrap().state, DownloadStatus::Paused);
    assert!(!engine.pause(&c));

    let done_a = wait_state(&engine, &a, &[DownloadStatus::Completed]);
    let done_b = wait_state(&engine, &b, &[DownloadStatus::Completed]);
    assert_eq!(done_a.state, DownloadStatus::Completed);
    assert_eq!(done_b.state, DownloadStatus::Completed);
    // C was paused before its turn and must not have started.
    let paused_c = engine.snapshot(&c).unwrap();
    assert_eq!(paused_c.state, DownloadStatus::Paused);
    assert_eq!(paused_c.downloaded, 0);

    assert!(engine.resume(&c));
    let done_c = wait_state(&engine, &c, &[DownloadStatus::Completed]);
    assert_eq!(done_c.state, DownloadStatus::Completed);
    for name in ["a.bin", "b.bin", "c.bin"] {
        assert_eq!(fs::read(dest.join(name)).unwrap(), data);
    }
    assert_eq!(
        engine
            .snapshots()
            .iter()
            .filter(|snapshot| snapshot.state == DownloadStatus::Completed)
            .count(),
        3
    );
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn names_are_sanitized_and_collisions_get_suffixes() {
    let data = make_data(40 * 1024, 12);
    let root = temp_dir("names");
    let dest = root.join("dest");
    fs::create_dir_all(&dest).unwrap();
    let engine = DownloadEngine::new(root.join("state"));

    // 1. Sanitized pinned name collides with an existing file.
    fs::write(dest.join("evil name.txt"), b"old contents").unwrap();
    let server1 = TestServer::start(ServerConfig {
        data: data.clone(),
        support_ranges: true,
        ..ServerConfig::default()
    });
    let id1 = engine
        .enqueue(
            DownloadRequest::new(server1.url("/whatever.bin"), &dest)
                .with_file_name("../../evil name?.txt"),
        )
        .unwrap();
    let done1 = wait_state(
        &engine,
        &id1,
        &[DownloadStatus::Completed, DownloadStatus::Failed],
    );
    assert_eq!(done1.state, DownloadStatus::Completed, "{:?}", done1.error);
    assert_eq!(done1.file_name, "evil name (1).txt");
    assert_eq!(fs::read(dest.join("evil name (1).txt")).unwrap(), data);
    assert_eq!(
        fs::read(dest.join("evil name.txt")).unwrap(),
        b"old contents"
    );

    // 2. Content-Disposition wins over the URL name (RFC 5987 filename*).
    let server2 = TestServer::start(ServerConfig {
        data: data.clone(),
        support_ranges: true,
        content_disposition: Some(
            "attachment; filename=\"fallback.bin\"; filename*=UTF-8''report%20final%C3%A9.bin"
                .to_owned(),
        ),
        ..ServerConfig::default()
    });
    let id2 = engine
        .enqueue(DownloadRequest::new(server2.url("/download?id=5"), &dest))
        .unwrap();
    let done2 = wait_state(&engine, &id2, &[DownloadStatus::Completed]);
    assert_eq!(done2.file_name, "report finalé.bin");
    assert_eq!(fs::read(dest.join("report finalé.bin")).unwrap(), data);

    // 3. No header: name is derived from the URL path.
    let server3 = TestServer::start(ServerConfig {
        data: data.clone(),
        support_ranges: true,
        ..ServerConfig::default()
    });
    let id3 = engine
        .enqueue(DownloadRequest::new(
            server3.url("/files/archive%20one.zip?token=abc"),
            &dest,
        ))
        .unwrap();
    let done3 = wait_state(&engine, &id3, &[DownloadStatus::Completed]);
    assert_eq!(done3.file_name, "archive one.zip");
    assert_eq!(fs::read(dest.join("archive one.zip")).unwrap(), data);

    // 4. Two identical automatic names get distinct suffixes.
    let server4 = TestServer::start(ServerConfig {
        data: data.clone(),
        support_ranges: true,
        throttle: Some((16 * 1024, Duration::from_millis(5))),
        ..ServerConfig::default()
    });
    let id4 = engine
        .enqueue(DownloadRequest::new(server4.url("/data.bin"), &dest).with_connections(1))
        .unwrap();
    let id5 = engine
        .enqueue(DownloadRequest::new(server4.url("/data.bin"), &dest).with_connections(1))
        .unwrap();
    let done4 = wait_state(&engine, &id4, &[DownloadStatus::Completed]);
    let done5 = wait_state(&engine, &id5, &[DownloadStatus::Completed]);
    let mut names = vec![done4.file_name, done5.file_name];
    names.sort();
    assert_eq!(
        names,
        vec!["data (1).bin".to_owned(), "data.bin".to_owned()]
    );
    for name in &names {
        assert_eq!(fs::read(dest.join(name)).unwrap(), data);
    }
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn snapshots_serialize_to_json_for_the_shell() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<DownloadEngine>();
    assert_send_sync::<DownloadSnapshot>();

    let data = make_data(20_000, 13);
    let expected = sha256_hex(&data);
    let server = TestServer::start(ServerConfig {
        data: data.clone(),
        etag: Some("\"json\"".to_owned()),
        support_ranges: true,
        ..ServerConfig::default()
    });
    let root = temp_dir("json");
    let dest = root.join("dest");
    let engine = DownloadEngine::new(root.join("state"));
    let clone = engine.clone();
    let id = engine
        .enqueue(
            DownloadRequest::new(server.url("/report.pdf"), &dest)
                .with_connections(2)
                .with_sha256(expected),
        )
        .unwrap();
    let done = wait_state(&clone, &id, &[DownloadStatus::Completed]);
    assert_eq!(done.state, DownloadStatus::Completed, "{:?}", done.error);

    let json = serde_json::to_value(&done).unwrap();
    assert_eq!(json["id"], id.as_str());
    assert_eq!(json["url"], server.url("/report.pdf").as_str());
    assert_eq!(json["file_name"], "report.pdf");
    assert_eq!(json["directory"], dest.to_string_lossy().as_ref());
    assert_eq!(
        json["path"],
        dest.join("report.pdf").to_string_lossy().as_ref()
    );
    assert_eq!(json["state"], "completed");
    assert_eq!(json["downloaded"], data.len() as u64);
    assert_eq!(json["total"], data.len() as u64);
    assert_eq!(json["progress"], 1.0);
    assert_eq!(json["bytes_per_sec"], 0);
    assert_eq!(json["connections"], 2);
    assert!(json["error"].is_null());
    assert_eq!(json["segments"].as_array().unwrap().len(), 2);
    assert!(json["created_at_unix"].as_u64().unwrap() > 0);
    assert!(json["updated_at_unix"].as_u64().unwrap() >= json["created_at_unix"].as_u64().unwrap());

    // Full list also serializes as a JSON array and round-trips through serde.
    let list_json = serde_json::to_string(&engine.snapshots()).unwrap();
    let parsed: Vec<DownloadSnapshot> = serde_json::from_str(&list_json).unwrap();
    assert_eq!(parsed, vec![done]);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn rejects_invalid_requests_and_clamps_connections() {
    let data = make_data(8 * 1024, 14);
    let server = TestServer::start(ServerConfig {
        data: data.clone(),
        support_ranges: true,
        ..ServerConfig::default()
    });
    let root = temp_dir("invalid");
    let dest = root.join("dest");
    let engine = DownloadEngine::new(root.join("state"));
    let bad_sha = "not-a-sha".to_owned();
    for request in [
        DownloadRequest::new("ftp://example.com/file.bin", &dest),
        DownloadRequest::new("not a url", &dest),
        DownloadRequest::new("file:///etc/passwd", &dest),
        DownloadRequest::new(server.url("/x.bin"), ""),
        DownloadRequest::new(server.url("/x.bin"), &dest).with_sha256(bad_sha),
    ] {
        let err = engine.enqueue(request).unwrap_err();
        assert!(matches!(err, DownloadError::InvalidRequest(_)), "{err:?}");
    }
    assert!(engine.snapshots().is_empty());

    // Connections clamp to 1..=16; 0 behaves like 1.
    let id_min = engine
        .enqueue(DownloadRequest::new(server.url("/min.bin"), &dest).with_connections(0))
        .unwrap();
    let id_max = engine
        .enqueue(DownloadRequest::new(server.url("/max.bin"), &dest).with_connections(99))
        .unwrap();
    assert_eq!(engine.snapshot(&id_min).unwrap().connections, 1);
    assert_eq!(engine.snapshot(&id_max).unwrap().connections, 16);
    wait_state(&engine, &id_min, &[DownloadStatus::Completed]);
    wait_state(&engine, &id_max, &[DownloadStatus::Completed]);
    assert_eq!(engine.snapshot(&id_min).unwrap().segments.len(), 1);
    assert_eq!(engine.snapshot(&id_max).unwrap().segments.len(), 16);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn global_speed_limit_throttles_then_unlimited_after_reset() {
    let data = make_data(32 * 1024, 15);
    let server = TestServer::start(ServerConfig {
        data: data.clone(),
        support_ranges: true,
        ..ServerConfig::default()
    });
    let root = temp_dir("speed");
    let dest = root.join("dest");
    let config = EngineConfig {
        speed_limit: 64 * 1024,
        chunk_size: 8 * 1024,
        ..fast_retry_config()
    };
    let engine = DownloadEngine::with_config(root.join("state"), config);
    assert_eq!(engine.speed_limit(), 64 * 1024);
    let started = Instant::now();
    let id = engine
        .enqueue(DownloadRequest::new(server.url("/slow.bin"), &dest).with_connections(1))
        .unwrap();
    let done = wait_state(&engine, &id, &[DownloadStatus::Completed]);
    let elapsed = started.elapsed();
    assert_eq!(done.state, DownloadStatus::Completed);
    // 32 KiB at 64 KiB/s with 8 KiB chunks needs ~0.5 s of token waits.
    assert!(elapsed >= Duration::from_millis(300), "elapsed {elapsed:?}");
    assert_eq!(fs::read(dest.join("slow.bin")).unwrap(), data);

    engine.set_speed_limit(0);
    assert_eq!(engine.speed_limit(), 0);
    let started = Instant::now();
    let id = engine
        .enqueue(
            DownloadRequest::new(server.url("/fast.bin"), &dest)
                .with_connections(1)
                .with_file_name("fast.bin"),
        )
        .unwrap();
    let done = wait_state(&engine, &id, &[DownloadStatus::Completed]);
    assert_eq!(done.state, DownloadStatus::Completed);
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(fs::read(dest.join("fast.bin")).unwrap(), data);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn restart_lists_paused_download_and_resumes_it() {
    let data = make_data(384 * 1024, 16);
    let server = TestServer::start(ServerConfig {
        data: data.clone(),
        etag: Some("\"restart\"".to_owned()),
        support_ranges: true,
        throttle: Some((16 * 1024, Duration::from_millis(15))),
        ..ServerConfig::default()
    });
    let root = temp_dir("restart");
    let state_dir = root.join("state");
    let dest = root.join("dest");
    let url = server.url("/movie.mkv");

    let id = {
        let engine = DownloadEngine::new(&state_dir);
        let id = engine
            .enqueue(
                DownloadRequest::new(&url, &dest)
                    .with_connections(2)
                    .with_file_name("movie.mkv"),
            )
            .unwrap();
        wait_all_segments_partial(&engine, &id);
        assert!(engine.pause(&id));
        assert_eq!(engine.snapshot(&id).unwrap().state, DownloadStatus::Paused);
        assert!(!engine.cancel("dl-0002"));
        id
    };

    // Simulated app restart: a fresh engine loads the persisted task list.
    server.configure(|cfg| cfg.throttle = None);
    let engine = DownloadEngine::new(&state_dir);
    let listed = engine.snapshots();
    assert_eq!(listed.len(), 1);
    let paused = &listed[0];
    assert_eq!(paused.id, id);
    assert_eq!(paused.url, url);
    assert_eq!(paused.state, DownloadStatus::Paused);
    assert_eq!(paused.file_name, "movie.mkv");
    assert_eq!(paused.directory, dest.to_string_lossy());
    assert_eq!(paused.total, Some(data.len() as u64));
    assert!(paused.downloaded > 0 && paused.downloaded < data.len() as u64);
    assert_eq!(paused.connections, 2);
    assert_eq!(paused.error, None);

    assert!(engine.resume(&id));
    let done = wait_state(
        &engine,
        &id,
        &[DownloadStatus::Completed, DownloadStatus::Failed],
    );
    assert_eq!(done.state, DownloadStatus::Completed, "{:?}", done.error);
    assert_eq!(fs::read(dest.join("movie.mkv")).unwrap(), data);

    // New ids continue after the highest persisted id.
    let extra = engine
        .enqueue(
            DownloadRequest::new(server.url("/extra.bin"), &dest)
                .with_connections(1)
                .with_file_name("extra.bin"),
        )
        .unwrap();
    assert_ne!(extra, id);
    let _ = wait_state(&engine, &extra, &[DownloadStatus::Completed]);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn empty_file_completes_after_416_probe() {
    let server = TestServer::start(ServerConfig {
        data: Vec::new(),
        etag: Some("\"empty\"".to_owned()),
        support_ranges: true,
        ..ServerConfig::default()
    });
    let root = temp_dir("empty");
    let dest = root.join("dest");
    let engine = DownloadEngine::new(root.join("state"));
    let id = engine
        .enqueue(DownloadRequest::new(server.url("/empty.txt"), &dest).with_sha256(sha256_hex(b"")))
        .unwrap();
    let done = wait_state(
        &engine,
        &id,
        &[DownloadStatus::Completed, DownloadStatus::Failed],
    );
    assert_eq!(done.state, DownloadStatus::Completed, "{:?}", done.error);
    assert_eq!(done.total, Some(0));
    assert_eq!(done.downloaded, 0);
    assert_eq!(done.progress, Some(1.0));
    assert_eq!(done.segments.len(), 0);
    assert_eq!(fs::read(dest.join("empty.txt")).unwrap(), Vec::<u8>::new());
    assert_eq!(server.state.requests.load(Ordering::SeqCst), 1);
    assert_eq!(server.state.partial_responses.load(Ordering::SeqCst), 0);
    assert_eq!(server.state.plain_gets.load(Ordering::SeqCst), 0);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn sha256_mismatch_fails_without_publishing_the_file() {
    let data = make_data(24 * 1024, 17);
    let server = TestServer::start(ServerConfig {
        data,
        support_ranges: true,
        ..ServerConfig::default()
    });
    let root = temp_dir("bad-sha");
    let state_dir = root.join("state");
    let dest = root.join("dest");
    let engine = DownloadEngine::new(&state_dir);
    let id = engine
        .enqueue(DownloadRequest::new(server.url("/bad.bin"), &dest).with_sha256("0".repeat(64)))
        .unwrap();
    let failed = wait_state(&engine, &id, &[DownloadStatus::Failed]);
    let error = failed.error.clone().unwrap_or_default();
    assert!(error.contains("SHA-256 mismatch"), "{error}");
    assert_eq!(failed.downloaded, 0, "progress resets after a mismatch");
    assert!(
        failed
            .segments
            .iter()
            .all(|segment| segment.downloaded == 0)
    );
    assert!(!dest.join("bad.bin").exists());
    assert!(!dest.join(format!("bad.bin.{id}.part")).exists());
    let journal = load_journal(&state_dir.join(format!("{id}.json"))).unwrap();
    assert_eq!(journal.status, DownloadStatus::Failed);
    assert!(engine.cancel(&id), "failed downloads can be cancelled");
    assert!(engine.snapshots().is_empty());
    fs::remove_dir_all(&root).unwrap();
}
