//! Versioned configuration schema (v2) for Fulgens.
//!
//! v2 extends `appearance` with customization fields (`density`, `ui_scale`,
//! `tab_style`, `monochrome_icons`, `reduce_motion`). v1 documents are migrated
//! automatically on [`Config::load`] and written back as v2 on the next save.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::theme::ThemeName;

/// Current configuration schema version.
pub const CONFIG_SCHEMA_VERSION: u32 = 2;
/// Lower bound for `appearance.ui_scale` (percent).
pub const MIN_UI_SCALE_PERCENT: u16 = 90;
/// Upper bound for `appearance.ui_scale` (percent).
pub const MAX_UI_SCALE_PERCENT: u16 = 150;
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

/// Interface spacing density; serialized lowercase (`"compact"`, `"comfortable"`, `"spacious"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    Compact,
    #[default]
    Comfortable,
    Spacious,
}

impl Density {
    /// Stable lowercase identifier, also used in config and CSS selectors.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Density::Compact => "compact",
            Density::Comfortable => "comfortable",
            Density::Spacious => "spacious",
        }
    }
}

/// Tab corner shape; serialized lowercase (`"rounded"`, `"square"`, `"pill"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TabStyle {
    #[default]
    Rounded,
    Square,
    Pill,
}

impl TabStyle {
    /// Stable lowercase identifier, also used in config and CSS selectors.
    pub const fn as_str(&self) -> &'static str {
        match self {
            TabStyle::Rounded => "rounded",
            TabStyle::Square => "square",
            TabStyle::Pill => "pill",
        }
    }
}

/// Visual preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    pub theme: ThemeName,
    /// Optional custom accent color; must be `#RRGGBB` when set. `None` uses the theme accent.
    pub accent: Option<String>,
    /// Interface spacing density.
    pub density: Density,
    /// Interface scale percentage; validated to `90..=150`.
    pub ui_scale: u16,
    /// Tab corner shape.
    pub tab_style: TabStyle,
    /// Render icons in a single color.
    pub monochrome_icons: bool,
    /// Reduce animations and transitions.
    pub reduce_motion: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: ThemeName::Dark,
            accent: None,
            density: Density::Comfortable,
            ui_scale: 100,
            tab_style: TabStyle::Rounded,
            monochrome_icons: false,
            reduce_motion: false,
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
    #[error("appearance.ui_scale must be between {min} and {max}, got {found}")]
    UiScaleOutOfRange { found: u16, min: u16, max: u16 },
    #[error("appearance.accent must be in #RRGGBB hex format, got {value:?}")]
    InvalidAccent { value: String },
    #[error("locale.language must not be empty")]
    EmptyLanguage,
}

/// `#RRGGBB` with exactly six ASCII hex digits.
fn is_valid_accent(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}

impl Config {
    /// Load config from `path`; a missing file yields [`Config::default`].
    ///
    /// v1 documents are migrated in memory to v2 (existing settings preserved,
    /// new fields defaulted) and are written as v2 on the next save. Any other
    /// schema version is rejected before field parsing so that future config
    /// files report [`ConfigError::UnsupportedSchemaVersion`] rather than an
    /// unknown-field parse error. The file on disk is never modified by `load`.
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

        let mut value: serde_json::Value = serde_json::from_slice(&bytes)?;
        let version = value
            .get("schema_version")
            .and_then(|raw| serde_json::from_value::<u32>(raw.clone()).ok());
        match version {
            Some(version) if version == CONFIG_SCHEMA_VERSION => {}
            Some(1) => {
                // v1 is a subset of v2: bump the version so defaults fill the new
                // appearance fields and the next save writes v2.
                if let Some(object) = value.as_object_mut() {
                    object.insert(
                        "schema_version".to_owned(),
                        serde_json::Value::from(CONFIG_SCHEMA_VERSION),
                    );
                }
            }
            Some(version) => {
                return Err(ConfigError::UnsupportedSchemaVersion {
                    found: version,
                    expected: CONFIG_SCHEMA_VERSION,
                });
            }
            // Missing or non-integer version: let serde report/default it.
            None => {}
        }

        let config: Config = serde_json::from_value(value)?;
        config.validate()?;
        Ok(config)
    }

    /// Validate the config, then write it as pretty JSON via a temp file in the
    /// same directory and a rename. Parent directories are created as needed.
    ///
    /// Refuses to overwrite an existing file whose `schema_version` is newer
    /// than [`CONFIG_SCHEMA_VERSION`].
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        self.validate()?;
        reject_future_existing(path)?;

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

    /// Check schema version, numeric bounds, accent format, and non-empty language.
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
        if !(MIN_UI_SCALE_PERCENT..=MAX_UI_SCALE_PERCENT).contains(&self.appearance.ui_scale) {
            return Err(ConfigError::UiScaleOutOfRange {
                found: self.appearance.ui_scale,
                min: MIN_UI_SCALE_PERCENT,
                max: MAX_UI_SCALE_PERCENT,
            });
        }
        if let Some(accent) = &self.appearance.accent
            && !is_valid_accent(accent)
        {
            return Err(ConfigError::InvalidAccent {
                value: accent.clone(),
            });
        }
        if self.locale.language.trim().is_empty() {
            return Err(ConfigError::EmptyLanguage);
        }
        Ok(())
    }
}

/// Refuse to overwrite an on-disk config written by a newer schema version.
/// Unreadable or non-JSON files fall through so the normal write error path wins.
fn reject_future_existing(path: &Path) -> Result<(), ConfigError> {
    let Ok(bytes) = fs::read(path) else {
        return Ok(());
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return Ok(());
    };
    if let Some(raw_version) = value.get("schema_version")
        && let Ok(version) = serde_json::from_value::<u32>(raw_version.clone())
        && version > CONFIG_SCHEMA_VERSION
    {
        return Err(ConfigError::UnsupportedSchemaVersion {
            found: version,
            expected: CONFIG_SCHEMA_VERSION,
        });
    }
    Ok(())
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
        assert_eq!(config.appearance.theme, ThemeName::Dark);
        assert!(config.appearance.accent.is_none());
        assert_eq!(config.appearance.density, Density::Comfortable);
        assert_eq!(config.appearance.ui_scale, 100);
        assert_eq!(config.appearance.tab_style, TabStyle::Rounded);
        assert!(!config.appearance.monochrome_icons);
        assert!(!config.appearance.reduce_motion);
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
        config.appearance.density = Density::Spacious;
        config.appearance.ui_scale = 125;
        config.appearance.tab_style = TabStyle::Pill;
        config.appearance.monochrome_icons = true;
        config.appearance.reduce_motion = true;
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
        let json = r#"{"schema_version":2,"downloads":{"max_connections":4}}"#;
        let config: Config = serde_json::from_str(json).expect("parse partial config");
        assert_eq!(config.downloads.max_connections, 4);
        assert_eq!(config.appearance.density, Density::Comfortable);
        assert_eq!(config.appearance.ui_scale, 100);
        assert_eq!(config.appearance.tab_style, TabStyle::Rounded);
        assert!(!config.appearance.monochrome_icons);
        assert!(!config.appearance.reduce_motion);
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
    fn schema_v2_loads_legacy_v1_and_rejects_future_versions() {
        let current = Config::default();
        assert!(current.validate().is_ok());

        let dir = unique_temp_dir("schema");
        fs::create_dir_all(&dir).expect("create temp dir");

        // A legacy v1 file loads in memory as v2 without touching the file on disk.
        let legacy = dir.join("legacy.json");
        let legacy_json = r##"{"schema_version":1,"appearance":{"theme":"light","accent":"#112233"},"downloads":{"max_connections":4},"tabs":{"vertical_tabs":true}}"##;
        fs::write(&legacy, legacy_json).expect("write legacy fixture");
        let migrated = Config::load(&legacy).expect("migrate legacy config in memory");
        assert_eq!(migrated.schema_version, 2);
        assert_eq!(migrated.appearance.theme, ThemeName::Light);
        assert_eq!(migrated.appearance.accent.as_deref(), Some("#112233"));
        assert_eq!(migrated.appearance.density, Density::Comfortable);
        assert_eq!(migrated.downloads.max_connections, 4);
        assert!(migrated.tabs.vertical_tabs);
        assert_eq!(
            fs::read_to_string(&legacy).expect("read legacy file"),
            legacy_json
        );
        migrated.save(&legacy).expect("save migrated config");
        assert_eq!(
            serde_json::from_str::<Config>(&fs::read_to_string(&legacy).expect("read migrated"))
                .expect("parse migrated")
                .schema_version,
            2
        );

        // Future schema versions are rejected and never overwritten by save.
        let future = dir.join("future.json");
        let future_json = r#"{"schema_version":3,"future_field":true}"#;
        fs::write(&future, future_json).expect("write future fixture");
        assert!(matches!(
            Config::load(&future),
            Err(ConfigError::UnsupportedSchemaVersion {
                found: 3,
                expected: 2
            })
        ));
        assert!(matches!(
            current.save(&future),
            Err(ConfigError::UnsupportedSchemaVersion {
                found: 3,
                expected: 2
            })
        ));
        assert_eq!(
            fs::read_to_string(&future).expect("read future file"),
            future_json
        );

        // Saving an invalid in-memory version is refused and writes nothing.
        let invalid = Config {
            schema_version: 1,
            ..Config::default()
        };
        let target = dir.join("out.json");
        assert!(matches!(
            invalid.save(&target),
            Err(ConfigError::UnsupportedSchemaVersion {
                found: 1,
                expected: 2
            })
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
        let json = r#"{"schema_version":2,"downloads":{"max_connections":4,"directory":null}}"#;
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

    #[test]
    fn density_and_tab_style_use_lowercase_strings() {
        let density: Density = serde_json::from_str("\"compact\"").expect("compact density");
        assert_eq!(density, Density::Compact);
        assert_eq!(density.as_str(), "compact");
        assert_eq!(
            serde_json::to_string(&Density::Spacious).expect("serialize density"),
            "\"spacious\""
        );
        assert_eq!(TabStyle::Square.as_str(), "square");
        assert_eq!(
            serde_json::from_str::<TabStyle>("\"pill\"").expect("pill tab style"),
            TabStyle::Pill
        );
        let config = Config::default();
        assert_eq!(
            serde_json::to_value(&config.appearance).expect("serialize appearance")["density"],
            serde_json::json!("comfortable")
        );
        assert_eq!(
            serde_json::to_value(&config.appearance).expect("serialize appearance")["tab_style"],
            serde_json::json!("rounded")
        );
    }

    #[test]
    fn ui_scale_is_validated_across_full_range() {
        for valid in [MIN_UI_SCALE_PERCENT, 100, MAX_UI_SCALE_PERCENT] {
            let mut config = Config::default();
            config.appearance.ui_scale = valid;
            assert!(
                config.validate().is_ok(),
                "ui_scale {valid} should be valid"
            );
        }
        for invalid in [
            0,
            MIN_UI_SCALE_PERCENT - 1,
            MAX_UI_SCALE_PERCENT + 1,
            u16::MAX,
        ] {
            let mut config = Config::default();
            config.appearance.ui_scale = invalid;
            assert!(matches!(
                config.validate(),
                Err(ConfigError::UiScaleOutOfRange {
                    found,
                    min: MIN_UI_SCALE_PERCENT,
                    max: MAX_UI_SCALE_PERCENT
                }) if found == invalid
            ));
        }
    }

    #[test]
    fn accent_is_validated_on_load_and_save() {
        for valid in ["#F26B2E", "#000000", "#abcdef"] {
            let mut config = Config::default();
            config.appearance.accent = Some(valid.to_owned());
            assert!(config.validate().is_ok(), "accent {valid} should be valid");
        }
        for invalid in ["F26B2E", "#12345", "#GGGGGG", "#1234567", "#"] {
            let mut config = Config::default();
            config.appearance.accent = Some(invalid.to_owned());
            assert!(matches!(
                config.validate(),
                Err(ConfigError::InvalidAccent { value }) if value == invalid
            ));

            let dir = unique_temp_dir("accent");
            fs::create_dir_all(&dir).expect("create temp dir");
            let path = dir.join("config.json");
            let json = serde_json::json!({
                "schema_version": 2,
                "appearance": { "accent": invalid }
            });
            fs::write(&path, serde_json::to_vec(&json).expect("encode fixture"))
                .expect("write fixture");
            assert!(matches!(
                Config::load(&path),
                Err(ConfigError::InvalidAccent { value }) if value == invalid
            ));
            let target = dir.join("out.json");
            assert!(matches!(
                config.save(&target),
                Err(ConfigError::InvalidAccent { .. })
            ));
            assert!(!target.exists());
            let _ = fs::remove_dir_all(&dir);
        }
    }
}
