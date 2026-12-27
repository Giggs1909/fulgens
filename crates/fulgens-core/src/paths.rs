//! Deterministic filesystem locations for Fulgens data.
//!
//! Every function here is pure path computation and creates nothing.

use std::env;
use std::path::PathBuf;

/// Environment variable overriding [`data_dir`] (portable mode, tests).
pub const DATA_DIR_ENV: &str = "FULGENS_DATA_DIR";

/// Root data directory.
///
/// Uses `FULGENS_DATA_DIR` when set and non-empty, otherwise the platform
/// convention (`%APPDATA%\Fulgens`, `~/Library/Application Support/Fulgens`,
/// `$XDG_CONFIG_HOME/fulgens` or `~/.config/fulgens`), falling back to
/// `<temp>/Fulgens` when the platform environment variables are missing.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = env_dir(DATA_DIR_ENV) {
        return dir;
    }
    platform_data_dir().unwrap_or_else(|| env::temp_dir().join("Fulgens"))
}

fn env_dir(key: &str) -> Option<PathBuf> {
    env::var_os(key)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

#[cfg(target_os = "windows")]
fn platform_data_dir() -> Option<PathBuf> {
    env_dir("APPDATA").map(|dir| dir.join("Fulgens"))
}

#[cfg(target_os = "macos")]
fn platform_data_dir() -> Option<PathBuf> {
    env_dir("HOME").map(|dir| {
        dir.join("Library")
            .join("Application Support")
            .join("Fulgens")
    })
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn platform_data_dir() -> Option<PathBuf> {
    env_dir("XDG_CONFIG_HOME")
        .map(|dir| dir.join("fulgens"))
        .or_else(|| env_dir("HOME").map(|dir| dir.join(".config").join("fulgens")))
}

/// Path to `config.json` inside [`data_dir`].
pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

/// Path to the SQLite store (`fulgens-data.db`) inside [`data_dir`].
pub fn data_db_path() -> PathBuf {
    data_dir().join("fulgens-data.db")
}

/// Directory holding Shields filter lists (`<data>/shields/lists`).
pub fn shields_lists_dir() -> PathBuf {
    data_dir().join("shields").join("lists")
}

/// Directory holding TurboDL download journals (`<data>/downloads/dl`).
pub fn downloads_journal_dir() -> PathBuf {
    data_dir().join("downloads").join("dl")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_is_non_empty_and_helpers_live_under_it() {
        let data = data_dir();
        assert!(!data.as_os_str().is_empty());

        assert_eq!(config_path(), data.join("config.json"));
        assert_eq!(data_db_path(), data.join("fulgens-data.db"));
        assert_eq!(shields_lists_dir(), data.join("shields").join("lists"));
        assert_eq!(downloads_journal_dir(), data.join("downloads").join("dl"));
    }
}
