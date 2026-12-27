//! Design tokens for the three Ailurus themes (see `docs/UI_UX.md` §2).

use serde::{Deserialize, Serialize};

/// Selectable theme; serialized lowercase (`"dark"`, `"light"`, `"amoled"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeName {
    #[default]
    Dark,
    Light,
    Amoled,
}

impl ThemeName {
    /// Stable lowercase identifier, also used in config and CSS selectors.
    pub const fn as_str(&self) -> &'static str {
        match self {
            ThemeName::Dark => "dark",
            ThemeName::Light => "light",
            ThemeName::Amoled => "amoled",
        }
    }

    /// Resolve the color tokens for this theme.
    ///
    /// Light and AMOLED reuse the dark semantic colors (success/warning/danger)
    /// where the design doc does not specify separate values.
    pub fn tokens(self) -> ThemeTokens {
        match self {
            ThemeName::Dark => DARK,
            ThemeName::Light => ThemeTokens {
                bg_base: "#FAF7F2",
                surface_1: "#FFFFFF",
                surface_2: "#F3EEE7",
                border_subtle: "rgba(20,16,12,.08)",
                text_1: "#1A1614",
                text_2: "#5D5750",
                accent: "#D9541C",
                accent_hover: "#E96A33",
                accent_pressed: "#B54214",
                ..DARK
            },
            ThemeName::Amoled => ThemeTokens {
                bg_base: "#000000",
                surface_1: "#0A0B0D",
                surface_2: "#121418",
                border_subtle: "rgba(255,255,255,.05)",
                ..DARK
            },
        }
    }
}

/// Resolved CSS color values for a theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeTokens {
    pub bg_base: &'static str,
    pub surface_1: &'static str,
    pub surface_2: &'static str,
    pub border_subtle: &'static str,
    pub text_1: &'static str,
    pub text_2: &'static str,
    pub accent: &'static str,
    pub accent_hover: &'static str,
    pub accent_pressed: &'static str,
    pub success: &'static str,
    pub warning: &'static str,
    pub danger: &'static str,
}

const DARK: ThemeTokens = ThemeTokens {
    bg_base: "#0B0D10",
    surface_1: "#14181F",
    surface_2: "#1B2029",
    border_subtle: "rgba(255,255,255,.07)",
    text_1: "#F6EDE3",
    text_2: "#B6B3AD",
    accent: "#F26B2E",
    accent_hover: "#FF7F42",
    accent_pressed: "#C63D1A",
    success: "#3FB68B",
    warning: "#E9B949",
    danger: "#E5484D",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_tokens_match_design_spec() {
        let tokens = ThemeName::Dark.tokens();
        assert_eq!(tokens.bg_base, "#0B0D10");
        assert_eq!(tokens.surface_1, "#14181F");
        assert_eq!(tokens.surface_2, "#1B2029");
        assert_eq!(tokens.border_subtle, "rgba(255,255,255,.07)");
        assert_eq!(tokens.text_1, "#F6EDE3");
        assert_eq!(tokens.text_2, "#B6B3AD");
        assert_eq!(tokens.accent, "#F26B2E");
        assert_eq!(tokens.accent_hover, "#FF7F42");
        assert_eq!(tokens.accent_pressed, "#C63D1A");
        assert_eq!(tokens.success, "#3FB68B");
        assert_eq!(tokens.warning, "#E9B949");
        assert_eq!(tokens.danger, "#E5484D");
    }

    #[test]
    fn light_and_amoled_tokens_follow_design_spec() {
        let light = ThemeName::Light.tokens();
        assert_eq!(light.bg_base, "#FAF7F2");
        assert_eq!(light.surface_1, "#FFFFFF");
        assert_eq!(light.surface_2, "#F3EEE7");
        assert_eq!(light.border_subtle, "rgba(20,16,12,.08)");
        assert_eq!(light.text_1, "#1A1614");
        assert_eq!(light.text_2, "#5D5750");
        assert_eq!(light.accent, "#D9541C");

        let amoled = ThemeName::Amoled.tokens();
        assert_eq!(amoled.bg_base, "#000000");
        assert_eq!(amoled.surface_1, "#0A0B0D");
        assert_eq!(amoled.surface_2, "#121418");
        assert_eq!(amoled.accent, "#F26B2E");
    }

    #[test]
    fn theme_name_defaults_serde_and_as_str_agree() {
        assert_eq!(ThemeName::default(), ThemeName::Dark);
        assert_eq!(ThemeName::Dark.as_str(), "dark");
        assert_eq!(ThemeName::Light.as_str(), "light");
        assert_eq!(ThemeName::Amoled.as_str(), "amoled");
        assert_eq!(
            serde_json::to_string(&ThemeName::Amoled).expect("serialize theme"),
            "\"amoled\""
        );
        let parsed: ThemeName = serde_json::from_str("\"light\"").expect("deserialize theme");
        assert_eq!(parsed, ThemeName::Light);
    }
}
