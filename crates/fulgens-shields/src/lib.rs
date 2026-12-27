//! Shields content blocker for Fulgens.
//!
//! Wraps the `adblock` engine (network blocking + cosmetic resources) and adds
//! Fulgens' per-site shield levels (`Off` / `Relaxed` / `Standard` / `Strict`),
//! a persistent filter-list manager ([`ShieldsRuntime`]) and policy
//! persistence (`<data>/shields/policy.json`).
//!
//! The engine is rebuilt from all lists added so far whenever
//! [`Shields::add_filter_list`] / [`Shields::add_filter_lists`] is called, so
//! callers should batch list loads (or use [`ShieldsRuntime`], which does it).
//!
//! # Example
//!
//! ```no_run
//! use fulgens_shields::{ShieldLevel, ShieldList, ShieldsRuntime};
//!
//! # fn main() -> Result<(), fulgens_shields::ShieldsError> {
//! // Loads `<data>/shields/policy.json` and cached lists; no network I/O.
//! let mut shields = ShieldsRuntime::new("/path/to/app-data");
//!
//! // Blocking conditional GET for every enabled remote list (EasyList,
//! // EasyPrivacy + uBlock Origin filters by default).
//! // Call from a worker thread if the UI must stay responsive.
//! for result in shields.refresh() {
//!     println!("{}: {:?}", result.id, result.status);
//! }
//!
//! // ...or load local rules without any network access.
//! let rules = "||ads.example.com^\nexample.com##.ad-banner\n";
//! shields.add_list_from_text("local", rules)?;
//!
//! // Network decision for a page (updates the blocked-requests counter).
//! let decision = shields.check_request(
//!     "https://ads.example.com/banner.js",
//!     "https://example.com/",
//!     "script",
//!     "GET",
//! )?;
//! if decision.blocked {
//!     // cancel the request in the webview
//! }
//!
//! // CSS to inject into the page (updates the cosmetic-hides counter).
//! let css = shields.cosmetic_css("https://example.com/");
//!
//! // Per-site override, persisted to `<data>/shields/policy.json`.
//! shields.set_site_level("example.com", ShieldLevel::Off)?;
//! println!("{:?} {}", shields.stats(), css.len());
//! # Ok(())
//! # }
//! ```
//!
//! For custom list sets (for example AdGuard lists) build the runtime with
//! [`ShieldsRuntime::with_lists`] and [`ShieldList`] descriptors. Rules added by
//! the element zapper live in the local `custom` list
//! ([`ShieldsRuntime::append_custom_rule`]).

mod runtime;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use adblock::lists::ParseOptions;
use adblock::request::{Request, RequestError};
use adblock::{Engine, FilterSet};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

pub use runtime::{
    ADGUARD_BASE_URL, CUSTOM_LIST_ID, CUSTOM_LIST_NAME, DEFAULT_REFRESH_AGE_SECS, EASYLIST_URL,
    EASYPRIVACY_URL, ListCacheMeta, ListRefreshResult, ListStatus, RefreshStatus, RuntimeStats,
    ShieldList, ShieldsRuntime, UBLOCK_FILTERS_URL,
};

/// Default shield level for hosts without an explicit policy entry.
pub const DEFAULT_SHIELD_LEVEL: ShieldLevel = ShieldLevel::Standard;

/// Errors returned by [`Shields`] and [`ShieldsRuntime`] operations.
#[derive(Debug, Error)]
pub enum ShieldsError {
    /// The URL, page URL, request type, or method could not be turned into an
    /// adblock request.
    #[error("invalid request: {0}")]
    Request(#[from] RequestError),
    /// A filter list could not be fetched or the HTTP response was unusable.
    #[error("http error: {0}")]
    Http(String),
    /// A cache, metadata or policy file could not be read or written.
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    /// A JSON cache metadata or policy file was malformed.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    /// A list id contains characters that are not safe for a file name.
    #[error("invalid list id: {0:?}")]
    InvalidListId(String),
    /// A custom filter rule is empty, multiline or too long.
    #[error("invalid filter rule: {0:?}")]
    InvalidRule(String),
}

/// Result of checking a network request against the filter lists and the
/// per-site shield level.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShieldDecision {
    /// Whether the request should be blocked.
    pub blocked: bool,
    /// Original filter line that matched, when the engine was built with
    /// `debug = true`. `None` when debug info is off or nothing matched.
    pub matched_rule: Option<String>,
    /// A matched `$important` rule: exceptions do not apply.
    pub important: bool,
    /// Body of the `$redirect` / `$redirect-rule` resource to substitute, as
    /// returned by the adblock engine. It is *not* a URL, and it is only
    /// populated when matching resources have been loaded into the engine.
    pub redirect: Option<String>,
    /// URL with `$removeparam` parameters removed, when a rule rewrote it.
    pub rewritten_url: Option<String>,
}

/// Cosmetic filtering actions for a single page.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CosmeticResult {
    /// CSS selectors whose elements should be hidden (`display: none`).
    pub hide_selectors: Vec<String>,
    /// Scriptlet code to inject into the page.
    pub injected_script: String,
    /// `true` when the page has a `$generichide` exception: generic class/id
    /// selectors must not be applied on top of `hide_selectors`.
    pub generichide: bool,
}

/// Cumulative Shields activity counters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShieldStats {
    /// Network requests blocked by [`Shields::check`] / [`ShieldsRuntime::check_request`]
    /// or counted explicitly with [`Shields::record_blocked`].
    pub blocked_requests: u64,
    /// Cosmetic hide selectors injected into pages, counted with
    /// [`Shields::record_cosmetic_hides`] / [`ShieldsRuntime::cosmetic_css`].
    pub cosmetic_hides: u64,
}

/// Converts cosmetic filtering results into CSS for injection into a page.
///
/// Every hide selector becomes one `selector { display: none !important; }`
/// rule. Returns an empty string when there is nothing to hide.
pub fn cosmetic_css(result: &CosmeticResult) -> String {
    let mut css = String::new();
    for selector in &result.hide_selectors {
        let selector = selector.trim();
        if selector.is_empty() {
            continue;
        }
        css.push_str(selector);
        css.push_str(" { display: none !important; }\n");
    }
    css
}

/// Per-site shield level.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShieldLevel {
    /// No blocking at all: network requests are allowed and cosmetic
    /// filtering is disabled.
    Off,
    /// Blocks only scripts and XMLHttpRequests; everything else is allowed.
    Relaxed,
    /// Blocks every request type except top-level document navigations
    /// (`document` / `main_frame`).
    #[default]
    Standard,
    /// Blocks every request type, including top-level document navigations.
    Strict,
}

/// Whether a request of `request_type` may be blocked at the given level.
///
/// `request_type` is matched case-insensitively and understands both
/// Chromium/WebView (`main_frame`, `sub_frame`, `xhr`, `imageset`) and
/// adblock (`document`, `subdocument`, `xmlhttprequest`, `image`) names.
/// Unknown or empty types are treated as `other`, i.e. blocked at `Standard`
/// and `Strict` and allowed at `Relaxed` and `Off`.
pub fn should_block(level: ShieldLevel, request_type: &str) -> bool {
    let t = request_type.trim();
    let is_document = t.eq_ignore_ascii_case("document") || t.eq_ignore_ascii_case("main_frame");
    let is_script = t.eq_ignore_ascii_case("script");
    let is_xhr = t.eq_ignore_ascii_case("xmlhttprequest") || t.eq_ignore_ascii_case("xhr");
    match level {
        ShieldLevel::Off => false,
        ShieldLevel::Relaxed => is_script || is_xhr,
        ShieldLevel::Standard => !is_document,
        ShieldLevel::Strict => true,
    }
}

/// In-memory per-site shield levels.
///
/// Hosts are normalized (lowercased, scheme/port/path stripped, trailing dot
/// removed) and matched against the host itself and its parent domains, so a
/// level set for `example.com` also applies to `news.example.com`. The most
/// specific entry wins. Hosts without an entry use [`DEFAULT_SHIELD_LEVEL`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShieldsPolicy {
    levels: HashMap<String, ShieldLevel>,
}

impl ShieldsPolicy {
    /// Creates an empty policy (every host uses [`DEFAULT_SHIELD_LEVEL`]).
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the level for `host` (a hostname or full URL). Setting `Standard`
    /// removes the override. Empty hosts are ignored.
    pub fn set_level(&mut self, host: &str, level: ShieldLevel) {
        let host = normalize_host(host);
        if host.is_empty() {
            return;
        }
        if level == DEFAULT_SHIELD_LEVEL {
            self.levels.remove(&host);
        } else {
            self.levels.insert(host, level);
        }
    }

    /// Returns the effective level for `host`, walking parent domains.
    pub fn level(&self, host: &str) -> ShieldLevel {
        let host = normalize_host(host);
        let mut candidate = host.as_str();
        while !candidate.is_empty() {
            if let Some(level) = self.levels.get(candidate) {
                return *level;
            }
            candidate = match candidate.split_once('.') {
                Some((_, parent)) => parent,
                None => break,
            };
        }
        DEFAULT_SHIELD_LEVEL
    }

    /// Whether any per-host override is stored.
    pub fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }
}

/// Shields engine plus per-site policy.
///
/// `Shields` is `Send + Sync` (the adblock `single-thread` feature is off), so
/// it can live behind a `Mutex` / `RwLock` shared by the UI and network hooks.
/// Its activity counters are atomics, so [`Shields::check`] updates them
/// through `&self`.
pub struct Shields {
    engine: Engine,
    filter_set: FilterSet,
    policy: ShieldsPolicy,
    blocked_requests: AtomicU64,
    cosmetic_hides: AtomicU64,
}

impl Shields {
    /// Creates an empty Shields instance (no filters, default policy).
    pub fn new() -> Result<Self, ShieldsError> {
        Ok(Self::with_debug(false))
    }

    /// Creates a Shields instance from individual filter rules.
    ///
    /// `debug` stores the original rule text so [`ShieldDecision::matched_rule`]
    /// can report it; keep it off for production lists to save memory.
    pub fn from_rules(rules: &[&str], debug: bool) -> Result<Self, ShieldsError> {
        let mut shields = Self::with_debug(debug);
        if !rules.is_empty() {
            shields.add_filter_list(&rules.join("\n"))?;
        }
        Ok(shields)
    }

    pub(crate) fn with_debug(debug: bool) -> Self {
        let filter_set = FilterSet::new(debug);
        Self {
            engine: Engine::new_with_filter_set(filter_set.clone()),
            filter_set,
            policy: ShieldsPolicy::new(),
            blocked_requests: AtomicU64::new(0),
            cosmetic_hides: AtomicU64::new(0),
        }
    }

    /// Adds a filter list (EasyList syntax, one rule per line) and rebuilds the
    /// engine from every list added so far.
    ///
    /// Returns the number of non-comment rule lines in `rules` (rules the
    /// engine rejects are still counted).
    pub fn add_filter_list(&mut self, rules: &str) -> Result<usize, ShieldsError> {
        self.add_filter_lists([rules])
    }

    /// Adds several filter lists and rebuilds the engine once.
    ///
    /// Prefer this over repeated [`Shields::add_filter_list`] calls: every call
    /// recompiles the whole engine from all rules added so far.
    ///
    /// Returns the total number of non-comment rule lines across `lists`.
    pub fn add_filter_lists<'a, I>(&mut self, lists: I) -> Result<usize, ShieldsError>
    where
        I: IntoIterator<Item = &'a str>,
    {
        let mut filter_set = self.filter_set.clone();
        let mut count = 0;
        for rules in lists {
            filter_set.add_filter_list(rules.to_owned(), ParseOptions::default());
            count += count_rule_lines(rules);
        }
        let engine = Engine::new_with_filter_set(filter_set.clone());
        self.engine = engine;
        self.filter_set = filter_set;
        Ok(count)
    }

    /// Checks a network request.
    ///
    /// The shield level of the page host is applied first: if the level allows
    /// the request type (see [`should_block`]), the engine is not consulted and
    /// an all-`false`/`None` decision is returned. Otherwise the filter lists
    /// decide.
    ///
    /// `method` may be empty or an HTTP method; `request_type` accepts the same
    /// names as `should_block`.
    pub fn check(
        &self,
        url: &str,
        page_url: &str,
        request_type: &str,
        method: &str,
    ) -> Result<ShieldDecision, ShieldsError> {
        let request = Request::new(url, page_url, request_type, method)?;
        let level = self.policy.level(&page_host(page_url));
        if !should_block(level, request_type) {
            return Ok(ShieldDecision::default());
        }
        let result = self.engine.check_network_request(&request);
        let blocked = result.should_block();
        if blocked {
            self.record_blocked();
        }
        Ok(ShieldDecision {
            blocked,
            matched_rule: result.filter.and_then(|info| info.raw_line),
            important: result.important,
            redirect: result.redirect,
            rewritten_url: result.rewritten_url,
        })
    }

    /// Returns the hide selectors and scriptlet for `page_url`.
    ///
    /// When the page host's level is [`ShieldLevel::Off`], an empty result is
    /// returned. `hide_selectors` is sorted for deterministic output.
    pub fn cosmetic_resources(&self, page_url: &str) -> CosmeticResult {
        let level = self.policy.level(&page_host(page_url));
        if level == ShieldLevel::Off {
            return CosmeticResult::default();
        }
        let resources = self.engine.url_cosmetic_resources(page_url);
        let mut hide_selectors: Vec<String> = resources.hide_selectors.into_iter().collect();
        hide_selectors.sort();
        CosmeticResult {
            hide_selectors,
            injected_script: resources.injected_script,
            generichide: resources.generichide,
        }
    }

    /// Returns CSS for the hide selectors of `page_url`, ready to inject into
    /// the page (see [`cosmetic_css`]).
    pub fn cosmetic_css(&self, page_url: &str) -> String {
        cosmetic_css(&self.cosmetic_resources(page_url))
    }

    /// Counts one blocked network request in [`Shields::stats`].
    pub fn record_blocked(&self) {
        self.blocked_requests.fetch_add(1, Ordering::Relaxed);
    }

    /// Counts `count` cosmetic hide selectors in [`Shields::stats`].
    pub fn record_cosmetic_hides(&self, count: u64) {
        if count > 0 {
            self.cosmetic_hides.fetch_add(count, Ordering::Relaxed);
        }
    }

    /// Snapshot of the cumulative activity counters.
    pub fn stats(&self) -> ShieldStats {
        ShieldStats {
            blocked_requests: self.blocked_requests.load(Ordering::Relaxed),
            cosmetic_hides: self.cosmetic_hides.load(Ordering::Relaxed),
        }
    }

    /// Overwrites both activity counters (used when swapping in a rebuilt engine).
    pub(crate) fn restore_stats(&self, stats: ShieldStats) {
        self.blocked_requests
            .store(stats.blocked_requests, Ordering::Relaxed);
        self.cosmetic_hides
            .store(stats.cosmetic_hides, Ordering::Relaxed);
    }

    /// Resets both activity counters to zero.
    pub fn reset_stats(&self) {
        self.blocked_requests.store(0, Ordering::Relaxed);
        self.cosmetic_hides.store(0, Ordering::Relaxed);
    }

    /// Replaces the in-memory per-site policy (used when loading `policy.json`).
    pub fn set_policy(&mut self, policy: ShieldsPolicy) {
        self.policy = policy;
    }

    /// Sets the shield level for a host (hostname or full URL).
    pub fn set_level(&mut self, host: &str, level: ShieldLevel) {
        self.policy.set_level(host, level);
    }

    /// Returns the effective shield level for a host.
    pub fn level(&self, host: &str) -> ShieldLevel {
        self.policy.level(host)
    }

    /// Read-only access to the per-site policy.
    pub fn policy(&self) -> &ShieldsPolicy {
        &self.policy
    }

    /// Mutable access to the per-site policy.
    pub fn policy_mut(&mut self) -> &mut ShieldsPolicy {
        &mut self.policy
    }
}

pub(crate) fn count_rule_lines(rules: &str) -> usize {
    rules
        .lines()
        .map(str::trim)
        .filter(|line| {
            !line.is_empty()
                && !line.starts_with('!')
                && !line.starts_with('[')
                && !line.starts_with('#')
        })
        .count()
}

fn page_host(page_url: &str) -> String {
    if page_url.is_empty() {
        return String::new();
    }
    Url::parse(page_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_default()
}

fn normalize_host(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let host = if trimmed.contains("://") {
        Url::parse(trimmed)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_default()
    } else {
        let authority = trimmed.split(['/', '?', '#']).next().unwrap_or_default();
        match authority.rsplit_once(':') {
            Some((host, port))
                if !host.contains(':') && port.chars().all(|c| c.is_ascii_digit()) =>
            {
                host.to_owned()
            }
            _ => authority.to_owned(),
        }
    };
    host.trim_end_matches('.').to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &[&str] = &[
        "||ads.example.com^",
        "@@||ads.example.com/ok.js$script",
        "example.com##.ad-banner",
        "||tracker.example^$third-party",
    ];

    #[test]
    fn blocks_ad_script_and_allows_first_party_image() {
        let shields = Shields::from_rules(RULES, false).unwrap();

        let blocked = shields
            .check(
                "https://ads.example.com/banner.js",
                "https://news.example/",
                "script",
                "GET",
            )
            .unwrap();
        assert!(blocked.blocked);
        assert!(!blocked.important);
        assert_eq!(blocked.matched_rule, None, "debug info is off");

        let allowed = shields
            .check(
                "https://news.example/a.png",
                "https://news.example/",
                "image",
                "GET",
            )
            .unwrap();
        assert_eq!(allowed, ShieldDecision::default());
    }

    #[test]
    fn debug_build_reports_matched_rule() {
        let shields = Shields::from_rules(&["||ads.example.com^"], true).unwrap();
        let decision = shields
            .check(
                "https://ads.example.com/banner.js",
                "https://news.example/",
                "script",
                "GET",
            )
            .unwrap();
        assert!(decision.blocked);
        assert_eq!(decision.matched_rule.as_deref(), Some("||ads.example.com^"));
    }

    #[test]
    fn exception_rule_allows_matching_script() {
        let shields = Shields::from_rules(RULES, false).unwrap();
        let decision = shields
            .check(
                "https://ads.example.com/ok.js",
                "https://news.example/",
                "script",
                "GET",
            )
            .unwrap();
        assert!(!decision.blocked);
    }

    #[test]
    fn third_party_rule_blocks_only_cross_site_requests() {
        let shields = Shields::from_rules(&["||tracker.example^$third-party"], true).unwrap();
        let cross_site = shields
            .check(
                "https://tracker.example/t.gif",
                "https://news.example/",
                "image",
                "GET",
            )
            .unwrap();
        assert!(cross_site.blocked);
        assert_eq!(
            cross_site.matched_rule.as_deref(),
            Some("||tracker.example^$third-party")
        );

        let same_site = shields
            .check(
                "https://tracker.example/t.gif",
                "https://tracker.example/",
                "image",
                "GET",
            )
            .unwrap();
        assert!(!same_site.blocked);
    }

    #[test]
    fn lists_accumulate_across_calls() {
        let mut shields = Shields::new().unwrap();
        assert_eq!(
            shields
                .add_filter_list("! comment\n||ads.example.com^\n")
                .unwrap(),
            1
        );
        assert_eq!(
            shields
                .add_filter_list("||tracker.example^\n\n# comment\n")
                .unwrap(),
            1
        );

        for url in [
            "https://ads.example.com/banner.js",
            "https://tracker.example/t.gif",
        ] {
            let decision = shields
                .check(url, "https://news.example/", "script", "GET")
                .unwrap();
            assert!(decision.blocked, "{url} should be blocked");
        }

        let allowed = shields
            .check(
                "https://news.example/a.png",
                "https://news.example/",
                "image",
                "GET",
            )
            .unwrap();
        assert!(!allowed.blocked);
    }

    #[test]
    fn cosmetic_rule_yields_hide_selector() {
        let shields = Shields::from_rules(&["example.com##.ad-banner"], false).unwrap();
        let cosmetic = shields.cosmetic_resources("https://example.com/article");
        assert_eq!(cosmetic.hide_selectors, vec![".ad-banner".to_owned()]);
        assert!(!cosmetic.generichide);

        let other_site = shields.cosmetic_resources("https://other.example/");
        assert!(other_site.hide_selectors.is_empty());
    }

    #[test]
    fn cosmetic_resources_are_empty_when_shields_are_off() {
        let mut shields = Shields::from_rules(&["example.com##.ad-banner"], false).unwrap();
        shields.set_level("example.com", ShieldLevel::Off);
        assert!(
            shields
                .cosmetic_resources("https://example.com/")
                .hide_selectors
                .is_empty()
        );
    }

    #[test]
    fn shield_level_matrix() {
        let cases = [
            // (level, request_type, expected)
            (ShieldLevel::Off, "script", false),
            (ShieldLevel::Off, "document", false),
            (ShieldLevel::Relaxed, "script", true),
            (ShieldLevel::Relaxed, "xhr", true),
            (ShieldLevel::Relaxed, "xmlhttprequest", true),
            (ShieldLevel::Relaxed, "SCRIPT", true),
            (ShieldLevel::Relaxed, "image", false),
            (ShieldLevel::Relaxed, "subdocument", false),
            (ShieldLevel::Relaxed, "document", false),
            (ShieldLevel::Relaxed, "other", false),
            (ShieldLevel::Standard, "script", true),
            (ShieldLevel::Standard, "image", true),
            (ShieldLevel::Standard, "xmlhttprequest", true),
            (ShieldLevel::Standard, "subdocument", true),
            (ShieldLevel::Standard, "sub_frame", true),
            (ShieldLevel::Standard, "media", true),
            (ShieldLevel::Standard, "other", true),
            (ShieldLevel::Standard, "document", false),
            (ShieldLevel::Standard, "main_frame", false),
            (ShieldLevel::Strict, "document", true),
            (ShieldLevel::Strict, "main_frame", true),
            (ShieldLevel::Strict, "script", true),
            (ShieldLevel::Strict, "other", true),
        ];
        for (level, request_type, expected) in cases {
            assert_eq!(
                should_block(level, request_type),
                expected,
                "{level:?} / {request_type}"
            );
        }
    }

    #[test]
    fn policy_controls_check_and_cosmetic() {
        let shields_rules = &[
            "||ads.example.com^",
            "||news.example^$document",
            "news.example##.ad",
        ];
        let mut shields = Shields::from_rules(shields_rules, false).unwrap();
        let ad_url = "https://ads.example.com/banner.js";
        let page = "https://news.example/story";

        // Standard: ad script blocked, document allowed, cosmetic applied.
        assert!(
            shields
                .check(ad_url, page, "script", "GET")
                .unwrap()
                .blocked
        );
        assert!(
            !shields
                .check("https://news.example/", page, "document", "GET")
                .unwrap()
                .blocked
        );
        assert_eq!(shields.cosmetic_resources(page).hide_selectors.len(), 1);

        // Relaxed: script still blocked.
        shields.set_level("news.example", ShieldLevel::Relaxed);
        assert!(
            shields
                .check(ad_url, page, "script", "GET")
                .unwrap()
                .blocked
        );

        // Off: nothing is blocked and cosmetic filtering is off.
        shields.set_level("news.example", ShieldLevel::Off);
        assert!(
            !shields
                .check(ad_url, page, "script", "GET")
                .unwrap()
                .blocked
        );
        assert!(shields.cosmetic_resources(page).hide_selectors.is_empty());

        // Strict: document filters now apply too.
        shields.set_level("news.example", ShieldLevel::Strict);
        assert!(
            shields
                .check("https://news.example/", page, "document", "GET")
                .unwrap()
                .blocked
        );
        assert!(
            shields
                .check(ad_url, page, "script", "GET")
                .unwrap()
                .blocked
        );
    }

    #[test]
    fn policy_normalizes_hosts_and_inherits_parent_domains() {
        let mut policy = ShieldsPolicy::new();
        assert_eq!(policy.level("news.example"), ShieldLevel::Standard);

        policy.set_level("https://News.Example:443/path", ShieldLevel::Relaxed);
        assert_eq!(policy.level("news.example"), ShieldLevel::Relaxed);
        assert_eq!(policy.level("news.example:8443"), ShieldLevel::Relaxed);
        assert_eq!(policy.level("a.news.example."), ShieldLevel::Relaxed);
        assert_eq!(policy.level("other.example"), ShieldLevel::Standard);

        // A more specific entry wins over the parent domain.
        policy.set_level("ads.news.example", ShieldLevel::Off);
        assert_eq!(policy.level("ads.news.example"), ShieldLevel::Off);
        assert_eq!(policy.level("news.example"), ShieldLevel::Relaxed);

        // Setting the default removes the override.
        policy.set_level("news.example", ShieldLevel::Standard);
        assert_eq!(policy.level("news.example"), ShieldLevel::Standard);
        assert_eq!(policy.level("ads.news.example"), ShieldLevel::Off);

        // Empty hosts are ignored.
        policy.set_level("   ", ShieldLevel::Off);
        assert_eq!(policy.level(""), ShieldLevel::Standard);
    }

    #[test]
    fn policy_serde_roundtrip_uses_lowercase_levels() {
        let mut policy = ShieldsPolicy::new();
        policy.set_level("news.example", ShieldLevel::Strict);
        let json = serde_json::to_string(&policy).unwrap();
        assert!(json.contains("\"strict\""), "{json}");
        let back: ShieldsPolicy = serde_json::from_str(&json).unwrap();
        assert_eq!(back, policy);

        assert_eq!(serde_json::to_string(&ShieldLevel::Off).unwrap(), "\"off\"");
        assert_eq!(
            serde_json::from_str::<ShieldLevel>("\"standard\"").unwrap(),
            ShieldLevel::Standard
        );
    }

    #[test]
    fn invalid_urls_return_errors() {
        let shields = Shields::new().unwrap();
        assert!(
            shields
                .check("not a url", "https://news.example/", "script", "GET")
                .is_err()
        );
        assert!(
            shields
                .check("https://ads.example.com/a.js", "not a url", "script", "GET")
                .is_err()
        );
    }

    #[test]
    fn empty_shields_allow_everything() {
        let shields = Shields::new().unwrap();
        let decision = shields
            .check(
                "https://ads.example.com/banner.js",
                "https://news.example/",
                "script",
                "GET",
            )
            .unwrap();
        assert_eq!(decision, ShieldDecision::default());
        assert!(
            shields
                .cosmetic_resources("https://news.example/")
                .hide_selectors
                .is_empty()
        );
    }

    #[test]
    fn shields_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Shields>();
    }
}
