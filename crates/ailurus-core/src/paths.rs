//! Deterministic filesystem locations for Ailurus data.
//!
//! Every function here is pure path computation and creates nothing.

use std::env;
use std::path::PathBuf;

/// Environment variable overriding [`data_dir`] (portable mode, tests).
pub const DATA_DIR_ENV: &str = "AILURUS_DATA_DIR";

/// Root data directory.
///
/// Uses `AILURUS_DATA_DIR` when set and non-empty, otherwise the platform
/// convention (`%APPDATA%\Ailurus`, `~/Library/Application Support/Ailurus`,
/// `$XDG_CONFIG_HOME/ailurus` or `~/.config/ailurus`), falling back to
/// `<temp>/Ailurus` when the platform environment variables are missing.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = env_dir(DATA_DIR_ENV) {
        return dir;
    }
    platform_data_dir().unwrap_or_else(|| env::temp_dir().join("Ailurus"))
}

fn env_dir(key: &str) -> Option<PathBuf> {
    env::var_os(key)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

#[cfg(target_os = "windows")]
fn platform_data_dir() -> Option<PathBuf> {
    env_dir("APPDATA").map(|dir| dir.join("Ailurus"))
}

#[cfg(target_os = "macos")]
fn platform_data_dir() -> Option<PathBuf> {
    env_dir("HOME").map(|dir| {
        dir.join("Library")
            .join("Application Support")
            .join("Ailurus")
    })
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn platform_data_dir() -> Option<PathBuf> {
    env_dir("XDG_CONFIG_HOME")
        .map(|dir| dir.join("ailurus"))
        .or_else(|| env_dir("HOME").map(|dir| dir.join(".config").join("ailurus")))
}

/// Path to `config.json` inside [`data_dir`].
pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

/// Path to the SQLite store (`ailurus-data.db`) inside [`data_dir`].
pub fn data_db_path() -> PathBuf {
    data_dir().join("ailurus-data.db")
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
        assert_eq!(data_db_path(), data.join("ailurus-data.db"));
        assert_eq!(shields_lists_dir(), data.join("shields").join("lists"));
        assert_eq!(downloads_journal_dir(), data.join("downloads").join("dl"));
    }
}
