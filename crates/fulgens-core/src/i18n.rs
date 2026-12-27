//! Embedded Fluent localization for English and Indonesian.

use fluent::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

const EN_FTL: &str = include_str!("../../../locales/en/main.txt");
const ID_FTL: &str = include_str!("../../../locales/id/main.txt");

/// UI locale backed by a bundled Fluent file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Locale {
    #[default]
    En,
    Id,
}

impl Locale {
    /// Parse a language tag (`"id"`, `"id-ID"`, `"en-US"`, ...); unknown tags fall back to [`Locale::En`].
    pub fn parse(tag: &str) -> Self {
        let language = tag.trim().split(['-', '_']).next().unwrap_or_default();
        if language.eq_ignore_ascii_case("id") {
            Locale::Id
        } else {
            Locale::En
        }
    }

    /// BCP 47 language code (`"en"` or `"id"`).
    pub const fn code(&self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::Id => "id",
        }
    }
}

/// Fluent-backed translator with English as the fallback bundle.
pub struct I18n {
    locale: Locale,
    /// Selected-locale bundle; `None` for English, where the fallback bundle is used.
    primary: Option<FluentBundle<FluentResource>>,
    fallback: FluentBundle<FluentResource>,
}

impl I18n {
    /// Build the translator for `locale`; English is always loaded as fallback.
    pub fn new(locale: Locale) -> Self {
        let fallback = build_bundle(Locale::En, EN_FTL);
        let primary = match locale {
            Locale::En => None,
            Locale::Id => Some(build_bundle(Locale::Id, ID_FTL)),
        };
        Self {
            locale,
            primary,
            fallback,
        }
    }

    /// Selected locale.
    pub fn locale(&self) -> Locale {
        self.locale
    }

    /// Translate `key` without arguments; returns `key` itself when missing everywhere.
    pub fn t(&self, key: &str) -> String {
        self.lookup(key, None).unwrap_or_else(|| key.to_owned())
    }

    /// Translate `key` with `$name` placeholders filled from `args`.
    ///
    /// Falls back to the English bundle, then to `key` itself when missing.
    pub fn t_with(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut fluent_args = FluentArgs::new();
        for (name, value) in args {
            fluent_args.set(*name, FluentValue::from(*value));
        }
        self.lookup(key, Some(&fluent_args))
            .unwrap_or_else(|| key.to_owned())
    }

    fn lookup(&self, key: &str, args: Option<&FluentArgs<'_>>) -> Option<String> {
        if let Some(primary) = &self.primary
            && let Some(text) = format_in(primary, key, args)
        {
            return Some(text);
        }
        format_in(&self.fallback, key, args)
    }
}

fn build_bundle(locale: Locale, source: &str) -> FluentBundle<FluentResource> {
    let lang = locale
        .code()
        .parse::<LanguageIdentifier>()
        .unwrap_or_default();
    let mut bundle = FluentBundle::new(vec![lang]);
    // `t_with` fills plain values; skip the Unicode isolation marks Fluent adds by default.
    bundle.set_use_isolating(false);
    let resource = match FluentResource::try_new(source.to_owned()) {
        Ok(resource) => resource,
        // Keep whatever parsed from an embedded file; unit tests guard the bundled strings.
        Err((resource, _errors)) => resource,
    };
    let _ = bundle.add_resource(resource);
    bundle
}

fn format_in(
    bundle: &FluentBundle<FluentResource>,
    key: &str,
    args: Option<&FluentArgs<'_>>,
) -> Option<String> {
    let message = bundle.get_message(key)?;
    let pattern = message.value()?;
    let mut errors = Vec::new();
    Some(
        bundle
            .format_pattern(pattern, args, &mut errors)
            .into_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const EN_KEYS: [(&str, &str); 3] = [
        ("app-name", "Fulgens"),
        ("omnibox-placeholder", "Search or enter address"),
        (
            "start-hint",
            "Type an address in the bar above to start browsing.",
        ),
    ];

    const ID_KEYS: [(&str, &str); 3] = [
        ("app-name", "Fulgens"),
        ("omnibox-placeholder", "Cari atau masukkan alamat"),
        (
            "start-hint",
            "Ketik alamat di bilah atas untuk mulai menjelajah.",
        ),
    ];

    #[test]
    fn english_bundle_translates_core_keys() {
        let i18n = I18n::new(Locale::En);
        assert_eq!(i18n.locale(), Locale::En);
        for (key, expected) in EN_KEYS {
            let value = i18n.t(key);
            assert_eq!(value, expected, "key {key}");
            assert!(!value.contains(key), "raw key leaked for {key}");
        }
    }

    #[test]
    fn indonesian_bundle_translates_core_keys() {
        let i18n = I18n::new(Locale::Id);
        assert_eq!(i18n.locale(), Locale::Id);
        for (key, expected) in ID_KEYS {
            let value = i18n.t(key);
            assert_eq!(value, expected, "key {key}");
            assert!(!value.contains(key), "raw key leaked for {key}");
        }
    }

    #[test]
    fn locale_parse_maps_tags_and_falls_back_to_english() {
        assert_eq!(Locale::parse("en"), Locale::En);
        assert_eq!(Locale::parse("en-US"), Locale::En);
        assert_eq!(Locale::parse("id"), Locale::Id);
        assert_eq!(Locale::parse("id-ID"), Locale::Id);
        assert_eq!(Locale::parse("  ID_id  "), Locale::Id);
        assert_eq!(Locale::parse("fr"), Locale::En);
        assert_eq!(Locale::parse(""), Locale::En);
        assert_eq!(Locale::En.code(), "en");
        assert_eq!(Locale::Id.code(), "id");
        assert_eq!(Locale::default(), Locale::En);
    }

    #[test]
    fn missing_keys_and_arguments_are_handled() {
        let i18n = I18n::new(Locale::Id);
        assert_eq!(i18n.t("no-such-key"), "no-such-key");
        assert_eq!(i18n.t_with("tab-new", &[]), "Tab baru");
        assert_eq!(
            i18n.t_with("no-such-key", &[("name", "Budi")]),
            "no-such-key"
        );

        let custom = I18n {
            locale: Locale::Id,
            primary: Some(build_bundle(
                Locale::Id,
                "greet = Halo, { $name }!\nonly-id = Hanya ID",
            )),
            fallback: build_bundle(Locale::En, "greet = Hello, { $name }!\nonly-en = Only EN"),
        };
        assert_eq!(custom.t("only-id"), "Hanya ID");
        assert_eq!(custom.t("only-en"), "Only EN");
        assert_eq!(custom.t_with("greet", &[("name", "Budi")]), "Halo, Budi!");
        assert_eq!(custom.t_with("missing", &[("name", "Budi")]), "missing");
    }
}
