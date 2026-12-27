//! Versioned configuration schema (v1) for Fulgens.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::theme::ThemeName;

/// Current configuration schema version.
pub const CONFIG_SCHEMA_VERSION: u32 = 1;
/// Lower bound for `downloads.max_connections`.
pub const MIN_DOWNLOAD_CONNECTIONS: u8 = 1;
/// Upper bound for `downloads.max_connections`.
pub const MAX_DOWNLOAD_CONNECTIONS: u8 = 16;

/// Root configuration document persisted as `config.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub schema_version: u32,
    pub appearance: Appearance,
    pub locale: Locale,
    pub privacy: Privacy,
    pub downloads: Downloads,
    pub tabs: Tabs,
    pub shields: Shields,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            appearance: Appearance::default(),
            locale: Locale::default(),
            privacy: Privacy::default(),
            downloads: Downloads::default(),
            tabs: Tabs::default(),
            shields: Shields::default(),
        }
    }
}

/// Visual preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    pub theme: ThemeName,
    /// Optional custom accent color (CSS color string); `None` uses the theme accent.
    pub accent: Option<String>,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: ThemeName::Dark,
            accent: None,
        }
    }
}

/// Interface language preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Locale {
    /// BCP 47 language tag, e.g. `"en"` or `"id"`.
    pub language: String,
}

impl Default for Locale {
    fn default() -> Self {
        Self {
            language: "en".to_owned(),
        }
    }
}

/// Privacy defaults.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Privacy {
    pub https_only: bool,
    pub block_third_party_cookies: bool,
    pub clear_on_exit: bool,
}

impl Default for Privacy {
    fn default() -> Self {
        Self {
            https_only: true,
            block_third_party_cookies: true,
            clear_on_exit: false,
        }
    }
}

/// TurboDL download settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Downloads {
    /// Parallel connections per download; validated to `1..=16`.
    pub max_connections: u8,
    /// Custom download directory; `None` uses the platform Downloads folder.
    pub directory: Option<PathBuf>,
    /// Global speed limit in KiB/s; `0` means unlimited.
    #[serde(default)]
    pub speed_limit_kbps: u32,
}

impl Default for Downloads {
    fn default() -> Self {
        Self {
            max_connections: 8,
            directory: None,
            speed_limit_kbps: 0,
        }
    }
}

/// Tab layout and sleeping tabs settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tabs {
    pub sleeping_enabled: bool,
    pub sleeping_minutes: u32,
    /// Render the chrome as a left sidebar instead of a top bar.
    pub vertical_tabs: bool,
    /// Show the active tab alongside its next tab in the content area.
    pub split_view: bool,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            sleeping_enabled: true,
            sleeping_minutes: 30,
            vertical_tabs: false,
            split_view: false,
        }
    }
}

/// Content blocker defaults.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shields {
    pub enabled_by_default: bool,
}

impl Default for Shields {
    fn default() -> Self {
        Self {
            enabled_by_default: true,
        }
    }
}

/// Errors produced while loading, validating, or saving [`Config`].
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to read config file {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("failed to write config file {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("failed to parse config JSON: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("failed to serialize config JSON: {0}")]
    Serialize(#[source] serde_json::Error),
    #[error("unsupported config schema version {found}; expected {expected}")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("downloads.max_connections must be between {min} and {max}, got {found}")]
    MaxConnectionsOutOfRange { found: u8, min: u8, max: u8 },
    #[error("locale.language must not be empty")]
    EmptyLanguage,
}

impl Config {
    /// Load config from `path`; a missing file yields [`Config::default`].
    ///
    /// Non-v1 schema versions are rejected before field parsing so that future
    /// config files report [`ConfigError::UnsupportedSchemaVersion`] rather than
    /// an unknown-field parse error.
    pub fn load(path: &Path) -> Result<Config, ConfigError> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Config::default()),
            Err(source) => {
                return Err(ConfigError::Read {
                    path: path.to_path_buf(),
                    source,
                });
            }
        };

        let value: serde_json::Value = serde_json::from_slice(&bytes)?;
        if let Some(raw_version) = value.get("schema_version")
            && let Ok(version) = serde_json::from_value::<u32>(raw_version.clone())
            && version != CONFIG_SCHEMA_VERSION
        {
            return Err(ConfigError::UnsupportedSchemaVersion {
                found: version,
                expected: CONFIG_SCHEMA_VERSION,
            });
        }

        let config: Config = serde_json::from_value(value)?;
        config.validate()?;
        Ok(config)
    }

    /// Validate the config, then write it as pretty JSON via a temp file in the
    /// same directory and a rename. Parent directories are created as needed.
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        self.validate()?;

        let mut bytes = serde_json::to_vec_pretty(self).map_err(ConfigError::Serialize)?;
        bytes.push(b'\n');

        if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
            fs::create_dir_all(dir).map_err(|source| ConfigError::Write {
                path: path.to_path_buf(),
                source,
            })?;
        }

        let tmp_path = temp_sibling_path(path);
        let write_result = (|| -> io::Result<()> {
            fs::write(&tmp_path, &bytes)?;
            replace_file(&tmp_path, path)
        })();
        if let Err(source) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(ConfigError::Write {
                path: path.to_path_buf(),
                source,
            });
        }
        Ok(())
    }

    /// Check schema version, connection bounds, and non-empty language.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.schema_version != CONFIG_SCHEMA_VERSION {
            return Err(ConfigError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: CONFIG_SCHEMA_VERSION,
            });
        }
        if !(MIN_DOWNLOAD_CONNECTIONS..=MAX_DOWNLOAD_CONNECTIONS)
            .contains(&self.downloads.max_connections)
        {
            return Err(ConfigError::MaxConnectionsOutOfRange {
                found: self.downloads.max_connections,
                min: MIN_DOWNLOAD_CONNECTIONS,
                max: MAX_DOWNLOAD_CONNECTIONS,
            });
        }
        if self.locale.language.trim().is_empty() {
            return Err(ConfigError::EmptyLanguage);
        }
        Ok(())
    }
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_sibling_path(path: &Path) -> PathBuf {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("config.json");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(".{file_name}.{}.{nanos}.{seq}.tmp", std::process::id());
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(tmp_name),
        _ => PathBuf::from(tmp_name),
    }
}

fn replace_file(tmp: &Path, dest: &Path) -> io::Result<()> {
    match fs::rename(tmp, dest) {
        Ok(()) => Ok(()),
        // Windows can refuse to rename over an existing target in some setups.
        #[cfg(windows)]
        Err(first_err) => {
            match fs::remove_file(dest) {
                Ok(()) => {}
                Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                Err(_) => return Err(first_err),
            }
            fs::rename(tmp, dest)
        }
        #[cfg(not(windows))]
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0);
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "fulgens-core-{label}-{}-{nanos}-{seq}",
            std::process::id()
        ))
    }

    #[test]
    fn default_config_is_valid_with_expected_values() {
        let config = Config::default();
        assert_eq!(config.schema_version, CONFIG_SCHEMA_VERSION);
        assert_eq!(config.schema_version, 1);
        assert_eq!(config.appearance.theme, ThemeName::Dark);
        assert!(config.appearance.accent.is_none());
        assert_eq!(config.locale.language, "en");
        assert!(config.privacy.https_only);
        assert!(config.privacy.block_third_party_cookies);
        assert!(!config.privacy.clear_on_exit);
        assert_eq!(config.downloads.max_connections, 8);
        assert!(config.downloads.directory.is_none());
        assert_eq!(config.downloads.speed_limit_kbps, 0);
        assert!(config.tabs.sleeping_enabled);
        assert_eq!(config.tabs.sleeping_minutes, 30);
        assert!(!config.tabs.vertical_tabs);
        assert!(!config.tabs.split_view);
        assert!(config.shields.enabled_by_default);
        assert!(config.validate().is_ok());
    }

    #[test]
    fn save_creates_parents_and_roundtrips() {
        let dir = unique_temp_dir("roundtrip");
        let path = dir.join("nested").join("config.json");

        let mut config = Config::default();
        config.appearance.theme = ThemeName::Amoled;
        config.appearance.accent = Some("#F26B2E".to_owned());
        config.locale.language = "id".to_owned();
        config.privacy.clear_on_exit = true;
        config.downloads.max_connections = 16;
        config.downloads.directory = Some(dir.join("downloads"));
        config.downloads.speed_limit_kbps = 512;
        config.tabs.sleeping_minutes = 45;
        config.tabs.vertical_tabs = true;
        config.tabs.split_view = true;
        config.shields.enabled_by_default = false;

        config.save(&path).expect("save config");
        assert!(path.is_file());
        assert_eq!(Config::load(&path).expect("load config"), config);

        let siblings: Vec<_> = fs::read_dir(path.parent().expect("parent"))
            .expect("read config dir")
            .map(|entry| entry.expect("dir entry").file_name())
            .collect();
        assert_eq!(siblings, vec![std::ffi::OsString::from("config.json")]);

        // A second save must replace the existing file cleanly.
        config.tabs.sleeping_minutes = 5;
        config.save(&path).expect("overwrite config");
        assert_eq!(Config::load(&path).expect("reload config"), config);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_loads_default_without_creating_anything() {
        let dir = unique_temp_dir("missing");
        let path = dir.join("config.json");

        let loaded = Config::load(&path).expect("missing file is not an error");
        assert_eq!(loaded, Config::default());
        assert!(!dir.exists());
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let top_level = r#"{"schema_version":1,"mystery":true}"#;
        assert!(serde_json::from_str::<Config>(top_level).is_err());

        let nested = r#"{"schema_version":1,"privacy":{"https_only":false,"telemetry":true}}"#;
        assert!(serde_json::from_str::<Config>(nested).is_err());
    }

    #[test]
    fn partial_json_uses_defaults() {
        let json = r#"{"schema_version":1,"downloads":{"max_connections":4}}"#;
        let config: Config = serde_json::from_str(json).expect("parse partial config");
        assert_eq!(config.downloads.max_connections, 4);
        assert!(config.downloads.directory.is_none());
        assert_eq!(config.downloads.speed_limit_kbps, 0);
        assert_eq!(config.locale.language, "en");
        assert_eq!(config.tabs.sleeping_minutes, 30);
        assert!(!config.tabs.vertical_tabs);
        assert!(!config.tabs.split_view);
        assert!(config.validate().is_ok());
    }

    #[test]
    fn layout_flags_default_off_for_older_configs() {
        let json =
            r#"{"schema_version":1,"tabs":{"sleeping_enabled":false,"sleeping_minutes":10}}"#;
        let config: Config = serde_json::from_str(json).expect("parse older tabs config");
        assert!(!config.tabs.sleeping_enabled);
        assert_eq!(config.tabs.sleeping_minutes, 10);
        assert!(!config.tabs.vertical_tabs);
        assert!(!config.tabs.split_view);

        let mut config = config;
        config.tabs.vertical_tabs = true;
        config.tabs.split_view = true;
        let encoded = serde_json::to_string(&config).expect("serialize config");
        assert!(encoded.contains(r#""vertical_tabs":true"#));
        assert!(encoded.contains(r#""split_view":true"#));
        assert_eq!(
            serde_json::from_str::<Config>(&encoded).expect("reparse config"),
            config
        );
    }

    #[test]
    fn schema_version_other_than_one_is_rejected() {
        let config = Config {
            schema_version: 2,
            ..Config::default()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::UnsupportedSchemaVersion {
                found: 2,
                expected: 1
            })
        ));

        let dir = unique_temp_dir("schema");
        fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join("config.json");
        // Unknown v2 fields must still surface as a version error, not a parse error.
        fs::write(&path, r#"{"schema_version":2,"future_field":true}"#).expect("write fixture");
        assert!(matches!(
            Config::load(&path),
            Err(ConfigError::UnsupportedSchemaVersion {
                found: 2,
                expected: 1
            })
        ));

        // Saving an invalid config is refused and writes nothing.
        let target = dir.join("out.json");
        assert!(matches!(
            config.save(&target),
            Err(ConfigError::UnsupportedSchemaVersion { .. })
        ));
        assert!(!target.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn max_connections_is_validated_across_full_range() {
        for found in [0u8, 17, u8::MAX] {
            let mut config = Config::default();
            config.downloads.max_connections = found;
            assert!(matches!(
                config.validate(),
                Err(ConfigError::MaxConnectionsOutOfRange {
                    found: f,
                    min: 1,
                    max: 16
                }) if f == found
            ));
        }
        for valid in [1u8, 8, 16] {
            let mut config = Config::default();
            config.downloads.max_connections = valid;
            assert!(config.validate().is_ok());
        }

        let dir = unique_temp_dir("connections");
        fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join("config.json");
        fs::write(
            &path,
            r#"{"schema_version":1,"downloads":{"max_connections":17}}"#,
        )
        .expect("write fixture");
        assert!(matches!(
            Config::load(&path),
            Err(ConfigError::MaxConnectionsOutOfRange { found: 17, .. })
        ));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn speed_limit_kbps_defaults_to_zero_for_old_config_json() {
        let json = r#"{"schema_version":1,"downloads":{"max_connections":4,"directory":null}}"#;
        let config: Config = serde_json::from_str(json).expect("parse old downloads config");
        assert_eq!(config.downloads.max_connections, 4);
        assert_eq!(config.downloads.speed_limit_kbps, 0);
        assert!(config.validate().is_ok());
    }

    #[test]
    fn speed_limit_kbps_roundtrips_through_json() {
        let mut config = Config::default();
        config.downloads.speed_limit_kbps = 512;
        let encoded = serde_json::to_string(&config).expect("serialize config");
        assert!(encoded.contains(r#""speed_limit_kbps":512"#));
        let decoded: Config = serde_json::from_str(&encoded).expect("parse config");
        assert_eq!(decoded.downloads.speed_limit_kbps, 512);
        assert_eq!(decoded, config);
        assert!(decoded.validate().is_ok());
    }

    #[test]
    fn empty_language_is_rejected() {
        for language in ["", "   "] {
            let mut config = Config::default();
            config.locale.language = language.to_owned();
            assert!(matches!(config.validate(), Err(ConfigError::EmptyLanguage)));
        }
    }
}
