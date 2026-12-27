//! Core state for Ailurus: configuration, paths, theme tokens, and localization.

pub mod config;
pub mod i18n;
pub mod paths;
pub mod theme;

pub use config::{Config, ConfigError};
pub use i18n::{I18n, Locale};
pub use theme::{ThemeName, ThemeTokens};
