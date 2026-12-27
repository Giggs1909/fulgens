//! TurboDL core for Fulgens: segmented download planning, crash-safe journal,
//! filename sanitization, SHA-256 verification, and the blocking HTTP(S)
//! download engine ([`DownloadEngine`]).
//!
//! # Engine quick start
//!
//! [`DownloadEngine`] is `Send + Sync + Clone` (cheap `Arc` handle) and runs
//! blocking [ureq] workers on background threads. The caller provides a state
//! directory (for example `<data>/downloads/dl/`); every task persists a
//! journal + metadata there so an interrupted app can list downloads on
//! restart (interrupted tasks come back as `paused`).
//!
//! ```no_run
//! use std::time::Duration;
//! use fulgens_download::{DownloadEngine, DownloadRequest, DownloadStatus};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let engine = DownloadEngine::new("C:/data/downloads/dl");
//!
//! // Enqueue: url + destination dir + optional filename + optional sha256.
//! let id = engine.enqueue(
//!     DownloadRequest::new("https://example.com/big.iso", "C:/Users/me/Downloads")
//!         .with_file_name("big.iso")
//!         .with_sha256("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
//!         .with_connections(8),
//! )?;
//!
//! // Poll snapshots from the UI (serializable to JSON for the shell).
//! loop {
//!     let snapshot = engine.snapshot(&id).expect("task exists");
//!     println!("{} / {:?} bytes", snapshot.downloaded, snapshot.total);
//!     match snapshot.state {
//!         DownloadStatus::Completed => break,
//!         DownloadStatus::Failed => break,
//!         _ => std::thread::sleep(Duration::from_millis(250)),
//!     }
//! }
//!
//! // Pause / resume / cancel are id-keyed and safe to call at any time.
//! engine.pause(&id);
//! engine.resume(&id);
//! engine.cancel(&id);
//! engine.set_speed_limit(2 * 1024 * 1024); // global, bytes/sec, 0 = unlimited
//! # Ok(())
//! # }
//! ```
//!
//! Queueing: at most [`MAX_ACTIVE_DOWNLOADS`] (3) tasks transfer at once; the
//! rest stay `queued`. Retries use exponential backoff on HTTP 429, 5xx and
//! transport errors, honoring `Retry-After` (delta-seconds) up to
//! [`RetryPolicy::max_retry_after`].
//!
//! Storage layout:
//! - `<state_dir>/<id>.json` — [`DownloadJournal`] (segments, validators, status)
//! - `<state_dir>/<id>.meta.json` — pinned filename, connections, expected hash, error
//! - `<dest_dir>/<file_name>.<id>.part` — preallocated data file while active
//!
//! The finished file is renamed atomically from the `.part` file, gets a
//! ` (n)` suffix when a file with the same name already exists, is verified
//! against the expected SHA-256 when one was supplied, and receives a Windows
//! `Zone.Identifier` (ZoneId=3) alternate data stream on a best-effort basis.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// Maximum number of parallel segments TurboDL will plan.
pub const MAX_CONNECTIONS: u8 = 16;

/// Default number of parallel connections (matches the UI default).
pub const DEFAULT_CONNECTIONS: u8 = 8;

/// Maximum filename length in UTF-8 bytes kept by [`sanitize_file_name`]
/// (so also at most 180 characters), preserving a short extension when
/// possible. Stays well under the 255-byte limit common to NTFS/ext4/APFS.
pub const MAX_FILE_NAME_LEN: usize = 180;

/// Fallback name used when nothing usable remains after sanitization.
pub const FALLBACK_FILE_NAME: &str = "download.bin";

/// Lifecycle state of a download task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadStatus {
    Queued,
    Probing,
    Downloading,
    Paused,
    Completed,
    Failed,
}

/// Errors returned by journal and checksum helpers.
#[derive(Debug, Error)]
pub enum DownloadError {
    /// Filesystem failure while creating directories, reading, writing, or
    /// renaming a journal file.
    #[error("i/o error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    /// Journal JSON could not be serialized or parsed.
    #[error("invalid journal JSON at {path}: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    /// The download request was rejected before queueing (bad URL, empty
    /// destination directory, malformed SHA-256, ...).
    #[error("invalid download request: {0}")]
    InvalidRequest(String),
}

/// One byte range of a download.
///
/// `start` is inclusive, `end` is exclusive: the segment covers the byte
/// offsets `start..end` and therefore has length `end - start`. HTTP `Range`
/// requests use `bytes={start}-{end - 1}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment {
    pub start: u64,
    /// Exclusive end offset.
    pub end: u64,
    /// Bytes already written for this segment, counted from `start`.
    #[serde(default)]
    pub downloaded: u64,
}

impl Segment {
    /// Segment length in bytes (`end - start`, saturating at 0 if malformed).
    pub fn len(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    /// Whether the segment covers zero bytes.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether every byte of the segment has been downloaded.
    pub fn is_complete(&self) -> bool {
        self.downloaded >= self.len()
    }
}

/// Splits `total` bytes into evenly sized segments for up to
/// `max_connections` parallel connections.
///
/// - `total == 0` returns an empty list.
/// - `max_connections` is clamped to `1..=16`; `0` is clamped to `1`.
/// - Never produces zero-length segments: the segment count is also capped at
///   `total`, so small files use fewer connections.
/// - Segments are contiguous and cover `0..total` exactly; the first
///   `total % count` segments are one byte longer.
pub fn plan_segments(total: u64, max_connections: u8) -> Vec<Segment> {
    if total == 0 {
        return Vec::new();
    }
    let connections = match max_connections {
        0 => 1,
        n => u64::from(n.min(MAX_CONNECTIONS)),
    };
    let count = connections.min(total);
    let base = total / count;
    let remainder = total % count;
    let mut segments = Vec::with_capacity(usize::try_from(count).unwrap_or(usize::MAX));
    let mut start = 0u64;
    for index in 0..count {
        let len = base + u64::from(index < remainder);
        // start + len <= total, so this cannot overflow.
        let end = start + len;
        segments.push(Segment {
            start,
            end,
            downloaded: 0,
        });
        start = end;
    }
    segments
}

/// Turns an arbitrary (possibly hostile) suggested filename into a single safe
/// file name component for the current directory.
///
/// - Trims whitespace, strips path separators, control characters, and
///   characters invalid on Windows (`< > : " / \ | ? *`).
/// - Strips leading dots/spaces (no hidden files, no traversal names) and
///   trailing dots/spaces (invalid on Windows).
/// - Prefixes `_` to Windows reserved device names (`CON`, `PRN`, `AUX`,
///   `NUL`, `COM1`-`COM9`, `LPT1`-`LPT9`), with or without an extension,
///   consistently on every OS.
/// - Falls back to [`FALLBACK_FILE_NAME`] when nothing usable remains.
/// - Caps the length at [`MAX_FILE_NAME_LEN`] UTF-8 bytes, keeping a short
///   extension when possible.
pub fn sanitize_file_name(name: &str) -> String {
    // windows: false keeps reserved device names so the underscore prefix
    // below is applied identically on every platform. truncate: false leaves
    // the length cap to truncate_preserving_extension below, which keeps the
    // extension instead of cutting it off at the crate's 255-byte limit.
    let options = sanitize_filename::Options {
        windows: false,
        truncate: false,
        replacement: "",
    };
    let cleaned = sanitize_filename::sanitize_with_options(name.trim(), options);
    let cleaned = cleaned.trim().trim_start_matches(['.', ' ']);
    let mut result = cleaned.trim_end_matches([' ', '.']).to_owned();
    if result.is_empty() {
        return FALLBACK_FILE_NAME.to_owned();
    }

    let stem = result.split('.').next().unwrap_or_default();
    if is_reserved_device_name(stem) {
        result.insert(0, '_');
    }

    if result.len() > MAX_FILE_NAME_LEN {
        result = truncate_preserving_extension(&result, MAX_FILE_NAME_LEN);
    }
    if result.is_empty() {
        return FALLBACK_FILE_NAME.to_owned();
    }
    result
}

fn is_reserved_device_name(stem: &str) -> bool {
    let upper = stem.trim_end_matches(' ').to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn truncate_preserving_extension(name: &str, max_bytes: usize) -> String {
    if name.len() <= max_bytes {
        return name.to_owned();
    }
    if let Some(dot) = name.rfind('.') {
        let ext = &name[dot..];
        // Keep only short, plausible extensions (".pdf"; ".tar.gz" keeps ".gz").
        if dot > 0 && ext.len() <= 17 && ext.len() < max_bytes {
            let stem = truncate_prefix(&name[..dot], max_bytes - ext.len());
            let stem = stem.trim_end_matches([' ', '.']);
            if !stem.is_empty() {
                return format!("{stem}{ext}");
            }
        }
    }
    truncate_prefix(name, max_bytes)
        .trim_end_matches([' ', '.'])
        .to_owned()
}

/// Longest prefix of `text` that is at most `max_bytes` long and ends on a
/// character boundary.
fn truncate_prefix(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = max_bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Crash-safe download journal persisted to `<data>/downloads/dl/<id>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadJournal {
    pub id: String,
    pub url: String,
    #[serde(default)]
    pub final_url: Option<String>,
    pub file_name: String,
    #[serde(default)]
    pub directory: Option<String>,
    #[serde(default)]
    pub total_size: Option<u64>,
    #[serde(default)]
    pub etag: Option<String>,
    #[serde(default)]
    pub last_modified: Option<String>,
    #[serde(default)]
    pub segments: Vec<Segment>,
    pub status: DownloadStatus,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
}

impl DownloadJournal {
    /// Bytes downloaded so far across all segments (clamped to each segment's
    /// length so malformed journals cannot report more than 100%).
    pub fn downloaded_bytes(&self) -> u64 {
        self.segments.iter().fold(0u64, |acc, segment| {
            acc.saturating_add(segment.downloaded.min(segment.len()))
        })
    }
}

/// Writes `journal` as JSON to `path`, creating parent directories as needed.
///
/// The JSON is written to `path.with_extension("json.tmp")` (for example
/// `dl-0001.json.tmp`) and then renamed over `path`, so a crash leaves either
/// the old or the new journal, never a truncated one.
pub fn save_journal(path: &Path, journal: &DownloadJournal) -> Result<(), DownloadError> {
    let io_error = |at: &Path| {
        let at = at.to_path_buf();
        move |source| DownloadError::Io { path: at, source }
    };

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(io_error(parent))?;
    }

    let json = serde_json::to_vec_pretty(journal).map_err(|source| DownloadError::Json {
        path: path.to_path_buf(),
        source,
    })?;

    let temp = path.with_extension("json.tmp");
    fs::write(&temp, &json).map_err(io_error(&temp))?;

    if let Err(first_error) = fs::rename(&temp, path) {
        // Windows can refuse to replace an existing destination (e.g. briefly
        // locked or read-only); retry once after removing the destination.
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

/// Reads and parses a journal previously written by [`save_journal`].
pub fn load_journal(path: &Path) -> Result<DownloadJournal, DownloadError> {
    let text = fs::read_to_string(path).map_err(|source| DownloadError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|source| DownloadError::Json {
        path: path.to_path_buf(),
        source,
    })
}

/// Lowercase hex SHA-256 digest of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        // Writing to a String cannot fail.
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// Checks `bytes` against an expected SHA-256 hex digest (case-insensitive,
/// surrounding whitespace ignored).
pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> bool {
    expected_hex.trim().eq_ignore_ascii_case(&sha256_hex(bytes))
}

mod engine;
pub use engine::{
    DEFAULT_RETRIES, DownloadEngine, DownloadRequest, DownloadSnapshot, EngineConfig,
    MAX_ACTIVE_DOWNLOADS, RetryPolicy,
};

#[cfg(test)]
mod engine_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "fulgens-download-test-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_journal() -> DownloadJournal {
        DownloadJournal {
            id: "dl-0001".to_owned(),
            url: "https://cdn.example/big.iso".to_owned(),
            final_url: Some("https://cdn2.example/big.iso".to_owned()),
            file_name: "big.iso".to_owned(),
            directory: Some("C:\\Users\\demo\\Downloads".to_owned()),
            total_size: Some(1000),
            etag: Some("\"abc123\"".to_owned()),
            last_modified: Some("Wed, 21 Oct 2026 07:28:00 GMT".to_owned()),
            segments: plan_segments(1000, 8),
            status: DownloadStatus::Downloading,
            created_at_unix: 1_700_000_000,
            updated_at_unix: 1_700_000_010,
        }
    }

    #[test]
    fn plan_segments_splits_1000_bytes_evenly_across_8_connections() {
        let segments = plan_segments(1000, 8);
        assert_eq!(segments.len(), 8);
        let expected: Vec<Segment> = (0..8)
            .map(|i| Segment {
                start: i * 125,
                end: (i + 1) * 125,
                downloaded: 0,
            })
            .collect();
        assert_eq!(segments, expected);
        assert_eq!(segments.iter().map(Segment::len).sum::<u64>(), 1000);
        assert_eq!(segments.first().unwrap().start, 0);
        assert_eq!(segments.last().unwrap().end, 1000);
    }

    #[test]
    fn plan_segments_never_creates_zero_length_segments() {
        let segments = plan_segments(5, 8);
        assert_eq!(segments.len(), 5);
        assert_eq!(
            segments,
            (0..5)
                .map(|i| Segment {
                    start: i,
                    end: i + 1,
                    downloaded: 0
                })
                .collect::<Vec<_>>()
        );
        assert!(plan_segments(0, 8).is_empty());
    }

    #[test]
    fn plan_segments_clamps_connection_counts() {
        // 0 connections clamps to 1.
        let single = plan_segments(1000, 0);
        assert_eq!(
            single,
            vec![Segment {
                start: 0,
                end: 1000,
                downloaded: 0
            }]
        );

        // 1 connection stays 1.
        assert_eq!(plan_segments(1000, 1).len(), 1);

        // 99 connections clamps to 16.
        let capped = plan_segments(1000, 99);
        assert_eq!(capped.len(), 16);
        assert_eq!(capped.iter().map(Segment::len).sum::<u64>(), 1000);
    }

    #[test]
    fn plan_segments_is_contiguous_and_exact_for_many_sizes() {
        for total in 0u64..=65 {
            for connections in 0u8..=20 {
                let segments = plan_segments(total, connections);
                if total == 0 {
                    assert!(segments.is_empty());
                    continue;
                }
                let expected_count = usize::from(connections.clamp(1, MAX_CONNECTIONS))
                    .min(usize::try_from(total).unwrap());
                assert_eq!(
                    segments.len(),
                    expected_count,
                    "total={total} conns={connections}"
                );

                let mut cursor = 0u64;
                for segment in &segments {
                    assert_eq!(
                        segment.start, cursor,
                        "gap or overlap at total={total} conns={connections}"
                    );
                    assert!(
                        !segment.is_empty(),
                        "zero-length segment at total={total} conns={connections}"
                    );
                    assert_eq!(segment.downloaded, 0);
                    assert!(!segment.is_complete());
                    cursor = segment.end;
                }
                assert_eq!(cursor, total, "segments must cover 0..total");
                let longest = segments.iter().map(Segment::len).max().unwrap();
                let shortest = segments.iter().map(Segment::len).min().unwrap();
                assert!(longest - shortest <= 1, "segments must be evenly sized");
            }
        }
    }

    #[test]
    fn segment_progress_helpers() {
        let mut segment = Segment {
            start: 100,
            end: 200,
            downloaded: 0,
        };
        assert_eq!(segment.len(), 100);
        assert!(!segment.is_empty());
        assert!(!segment.is_complete());

        segment.downloaded = 99;
        assert!(!segment.is_complete());
        segment.downloaded = 100;
        assert!(segment.is_complete());
        segment.downloaded = 150;
        assert!(segment.is_complete());

        assert!(
            Segment {
                start: 5,
                end: 5,
                downloaded: 0
            }
            .is_empty()
        );
        // Malformed segment (end < start) saturates instead of underflowing.
        let malformed = Segment {
            start: 10,
            end: 4,
            downloaded: 0,
        };
        assert_eq!(malformed.len(), 0);
        assert!(malformed.is_complete());
    }

    #[test]
    fn sanitize_strips_traversal_and_path_separators() {
        for hostile in [
            "../../evil.exe",
            "..\\..\\evil.exe",
            "/etc/passwd",
            "C:\\Windows\\System32\\cmd.exe",
            "sub/dir/file.txt",
        ] {
            let clean = sanitize_file_name(hostile);
            assert!(!clean.is_empty(), "{hostile}");
            assert!(!clean.contains('/'), "{hostile} -> {clean}");
            assert!(!clean.contains('\\'), "{hostile} -> {clean}");
            assert!(!clean.contains(".."), "{hostile} -> {clean}");
            assert!(!clean.starts_with('.'), "{hostile} -> {clean}");
        }
        assert_eq!(sanitize_file_name("../../evil.exe"), "evil.exe");
        assert_eq!(sanitize_file_name("..\\..\\evil.exe"), "evil.exe");
        assert_eq!(sanitize_file_name("/etc/passwd"), "etcpasswd");
    }

    #[test]
    fn sanitize_guards_windows_reserved_names() {
        assert_eq!(sanitize_file_name("CON"), "_CON");
        assert_eq!(sanitize_file_name("con"), "_con");
        assert_eq!(sanitize_file_name("con.txt"), "_con.txt");
        assert_eq!(sanitize_file_name("PRN.tar.gz"), "_PRN.tar.gz");
        assert_eq!(sanitize_file_name("aux"), "_aux");
        assert_eq!(sanitize_file_name("NUL"), "_NUL");
        for device in ["COM1", "COM9", "LPT1", "LPT9"] {
            assert_eq!(
                sanitize_file_name(&format!("{device}.log")),
                format!("_{device}.log")
            );
            assert_eq!(sanitize_file_name(device), format!("_{device}"));
        }
        // Only 1-9 are reserved device suffixes.
        assert_eq!(sanitize_file_name("COM0.txt"), "COM0.txt");
        assert_eq!(sanitize_file_name("COM10.txt"), "COM10.txt");
        // Not reserved when the device name is only a prefix of a longer stem.
        assert_eq!(sanitize_file_name("console.txt"), "console.txt");
        assert_eq!(sanitize_file_name("COM1.txt"), "_COM1.txt");
    }

    #[test]
    fn sanitize_keeps_normal_names() {
        assert_eq!(sanitize_file_name("normal file.pdf"), "normal file.pdf");
        assert_eq!(sanitize_file_name("  spaced name.zip  "), "spaced name.zip");
        assert_eq!(sanitize_file_name("résumé.txt"), "résumé.txt");
        assert_eq!(sanitize_file_name("archive.tar.gz"), "archive.tar.gz");
        assert_eq!(
            sanitize_file_name("report-2026_final (1).docx"),
            "report-2026_final (1).docx"
        );
    }

    #[test]
    fn sanitize_falls_back_on_empty_input() {
        for empty in ["", "   ", "...", ".", "..", " . . ", "/", "\\", "???"] {
            assert_eq!(sanitize_file_name(empty), FALLBACK_FILE_NAME, "{empty:?}");
        }
    }

    #[test]
    fn sanitize_strips_invalid_and_control_characters() {
        assert_eq!(sanitize_file_name("a<b>c:d\"e|f?g*h.txt"), "abcdefgh.txt");
        assert_eq!(
            sanitize_file_name("hello\u{0000}world.txt"),
            "helloworld.txt"
        );
        assert_eq!(sanitize_file_name("line\nbreak.txt"), "linebreak.txt");
        assert_eq!(sanitize_file_name(".hidden"), "hidden");
        assert_eq!(sanitize_file_name("trailing..."), "trailing");
    }

    #[test]
    fn sanitize_caps_length_and_preserves_extension() {
        let long_pdf = format!("{}.pdf", "a".repeat(300));
        let clean = sanitize_file_name(&long_pdf);
        assert_eq!(clean.len(), MAX_FILE_NAME_LEN);
        assert!(clean.ends_with(".pdf"));
        assert_eq!(clean, format!("{}.pdf", "a".repeat(MAX_FILE_NAME_LEN - 4)));

        let long_uppercase = format!("{}.PDF", "b".repeat(500));
        let clean = sanitize_file_name(&long_uppercase);
        assert_eq!(clean.len(), MAX_FILE_NAME_LEN);
        assert!(clean.ends_with(".PDF"));

        // Multi-byte names are cut on character boundaries and stay within the byte cap.
        let long_unicode = format!("{}.txt", "é".repeat(300));
        let clean = sanitize_file_name(&long_unicode);
        assert!(clean.len() <= MAX_FILE_NAME_LEN);
        assert!(
            clean.len() > MAX_FILE_NAME_LEN - 4,
            "only a partial character may be dropped"
        );
        assert!(clean.ends_with(".txt"));
        assert!(clean.starts_with('é'));

        // No extension: plain truncation.
        let long_plain = "c".repeat(400);
        let clean = sanitize_file_name(&long_plain);
        assert_eq!(clean.len(), MAX_FILE_NAME_LEN);
        assert_eq!(clean, "c".repeat(MAX_FILE_NAME_LEN));

        // A long "extension" is not treated as an extension: plain truncation.
        let long_ext = format!("name.{}", "z".repeat(300));
        let clean = sanitize_file_name(&long_ext);
        assert_eq!(clean.len(), MAX_FILE_NAME_LEN);
        assert!(clean.starts_with("name.zzz"));
    }

    #[test]
    fn journal_roundtrip_and_progress_are_preserved() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("dl").join("dl-0001.json");

        let mut journal = sample_journal();
        journal.segments[0].downloaded = 125;
        journal.segments[1].downloaded = 40;
        journal.segments[2].downloaded = 7;
        journal.updated_at_unix = 1_700_000_123;
        save_journal(&path, &journal).unwrap();

        assert!(path.exists(), "journal must be written to the target path");
        assert!(
            !path.with_extension("json.tmp").exists(),
            "temp file must be gone"
        );

        let loaded = load_journal(&path).unwrap();
        assert_eq!(loaded, journal);
        assert_eq!(loaded.downloaded_bytes(), 125 + 40 + 7);
        assert_eq!(loaded.segments.len(), 8);
        assert_eq!(loaded.status, DownloadStatus::Downloading);

        // Second save replaces the existing file and keeps resume progress.
        let mut resumed = loaded;
        resumed.segments[0].downloaded = 125;
        resumed.segments[1].downloaded = 125;
        resumed.segments[2].downloaded = 0;
        resumed.updated_at_unix = 1_700_000_200;
        save_journal(&path, &resumed).unwrap();
        let reloaded = load_journal(&path).unwrap();
        assert_eq!(reloaded, resumed);
        assert_eq!(reloaded.downloaded_bytes(), 250);
        assert_eq!(reloaded.etag.as_deref(), Some("\"abc123\""));
        assert_eq!(reloaded.total_size, Some(1000));

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn journal_serializes_status_as_lowercase_and_defaults_optionals() {
        let journal = sample_journal();
        let json = serde_json::to_string(&journal).unwrap();
        assert!(json.contains("\"status\":\"downloading\""), "{json}");

        // Minimal journal with only required fields: optional fields default.
        let minimal = r#"{
            "id": "dl-2",
            "url": "https://cdn.example/file.bin",
            "file_name": "file.bin",
            "status": "paused",
            "created_at_unix": 10,
            "updated_at_unix": 20
        }"#;
        let parsed: DownloadJournal = serde_json::from_str(minimal).unwrap();
        assert_eq!(parsed.id, "dl-2");
        assert_eq!(parsed.status, DownloadStatus::Paused);
        assert_eq!(parsed.final_url, None);
        assert_eq!(parsed.directory, None);
        assert_eq!(parsed.total_size, None);
        assert_eq!(parsed.etag, None);
        assert_eq!(parsed.last_modified, None);
        assert!(parsed.segments.is_empty());
        assert_eq!(parsed.downloaded_bytes(), 0);

        for (status, expected) in [
            (DownloadStatus::Queued, "queued"),
            (DownloadStatus::Probing, "probing"),
            (DownloadStatus::Downloading, "downloading"),
            (DownloadStatus::Paused, "paused"),
            (DownloadStatus::Completed, "completed"),
            (DownloadStatus::Failed, "failed"),
        ] {
            assert_eq!(
                serde_json::to_string(&status).unwrap(),
                format!("\"{expected}\"")
            );
            let back: DownloadStatus = serde_json::from_str(&format!("\"{expected}\"")).unwrap();
            assert_eq!(back, status);
        }
    }

    #[test]
    fn journal_errors_are_reported() {
        let dir = temp_dir("errors");
        let missing = dir.join("does-not-exist.json");
        assert!(matches!(
            load_journal(&missing),
            Err(DownloadError::Io { .. })
        ));

        let corrupt = dir.join("corrupt.json");
        fs::write(&corrupt, "{ not json").unwrap();
        assert!(matches!(
            load_journal(&corrupt),
            Err(DownloadError::Json { path, .. }) if path == corrupt
        ));

        // Saving into an existing file whose name collides with a directory fails cleanly.
        let blocking_dir = dir.join("blocked.json");
        fs::create_dir_all(&blocking_dir).unwrap();
        let err = save_journal(&blocking_dir, &sample_journal());
        assert!(matches!(err, Err(DownloadError::Io { .. })));
        assert!(!blocking_dir.with_extension("json.tmp").exists());

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sha256_matches_known_vectors() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );

        assert!(verify_sha256(
            b"abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        ));
        // Case-insensitive and tolerant of surrounding whitespace.
        assert!(verify_sha256(
            b"abc",
            "  BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD\n"
        ));
        assert!(!verify_sha256(b"abc", "deadbeef"));
        assert!(!verify_sha256(
            b"abd",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        ));
        assert!(!verify_sha256(b"abc", ""));
    }
}
