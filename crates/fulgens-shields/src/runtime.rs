//! Persistent filter-list manager and policy store for Fulgens Shields.
//!
//! On-disk layout under `<data>`:
//!
//! ```text
//! <data>/shields/policy.json        per-site shield levels
//! <data>/shields/lists/meta.json    ETag / Last-Modified / timestamps / rule counts
//! <data>/shields/lists/list-<id>.txt  cached filter list text
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::{
    CosmeticResult, ShieldDecision, ShieldLevel, Shields, ShieldsError, ShieldsPolicy,
    cosmetic_css, count_rule_lines,
};

/// EasyList filter list URL (enabled by default).
pub const EASYLIST_URL: &str = "https://easylist.to/easylist/easylist.txt";
/// EasyPrivacy filter list URL (enabled by default).
pub const EASYPRIVACY_URL: &str = "https://easylist.to/easylist/easyprivacy.txt";
/// uBlock Origin filters list URL (enabled by default alongside EasyList and
/// EasyPrivacy).
pub const UBLOCK_FILTERS_URL: &str = "https://ublockorigin.github.io/uAssets/filters/filters.txt";
/// Optional AdGuard Base filter URL (without EasyList). Not part of
/// [`ShieldList::defaults`]; enable it with [`ShieldList::adguard_base`].
pub const ADGUARD_BASE_URL: &str =
    "https://filters.adtidy.org/extension/ublock/filters/2_without_easylist.txt";
/// How long cached default lists stay fresh before [`ShieldsRuntime::needs_refresh`]
/// asks for another fetch.
pub const DEFAULT_REFRESH_AGE_SECS: u64 = 24 * 60 * 60;
/// Identifier of the local list written by [`ShieldsRuntime::append_custom_rule`].
pub const CUSTOM_LIST_ID: &str = "custom";
/// Display name of the local custom rules list.
pub const CUSTOM_LIST_NAME: &str = "Custom filters";

const META_FILE: &str = "meta.json";
const POLICY_FILE: &str = "policy.json";
const LISTS_DIR: &str = "lists";
const MAX_LIST_BYTES: u64 = 32 * 1024 * 1024;
const MAX_CUSTOM_RULE_BYTES: usize = 1024;
const HTTP_TIMEOUT: Duration = Duration::from_secs(30);

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Descriptor of a filter list source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShieldList {
    /// Stable identifier; also names the cache file (`list-<id>.txt`).
    pub id: String,
    /// Human-readable name shown in the UI.
    pub name: String,
    /// Source URL. Empty for lists loaded only via
    /// [`ShieldsRuntime::add_list_from_text`].
    pub url: String,
    /// Disabled lists stay cached but are not fetched or loaded into the engine.
    pub enabled: bool,
}

impl ShieldList {
    /// Creates an enabled list descriptor.
    pub fn new(id: impl Into<String>, name: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            url: url.into(),
            enabled: true,
        }
    }

    /// EasyList descriptor.
    pub fn easylist() -> Self {
        Self::new("easylist", "EasyList", EASYLIST_URL)
    }

    /// EasyPrivacy descriptor.
    pub fn easyprivacy() -> Self {
        Self::new("easyprivacy", "EasyPrivacy", EASYPRIVACY_URL)
    }

    /// Default list set: EasyList, EasyPrivacy, and uBlock Origin filters, all
    /// enabled.
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::easylist(),
            Self::easyprivacy(),
            Self::ublock_filters(),
        ]
    }

    /// uBlock Origin filters descriptor (enabled by default).
    pub fn ublock_filters() -> Self {
        Self::new("ublock-filters", "uBlock filters", UBLOCK_FILTERS_URL)
    }

    /// Optional AdGuard Base descriptor without EasyList (disabled; set
    /// `enabled = true` to opt in).
    pub fn adguard_base() -> Self {
        Self {
            enabled: false,
            ..Self::new("adguard-base", "AdGuard Base", ADGUARD_BASE_URL)
        }
    }
}

/// Cached metadata for one filter list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListCacheMeta {
    /// `ETag` header from the last successful fetch, sent back as `If-None-Match`.
    pub etag: Option<String>,
    /// `Last-Modified` header from the last successful fetch, sent back as
    /// `If-Modified-Since`.
    pub last_modified: Option<String>,
    /// Unix timestamp (seconds) of the last successful fetch or local update;
    /// `0` when unknown.
    pub fetched_at: u64,
    /// Non-comment rule lines in the cached list.
    pub rule_count: usize,
}

/// Outcome of refreshing one list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshStatus {
    /// HTTP 200: the cached list text and metadata were replaced.
    Updated,
    /// HTTP 304: the cached list text was kept and `fetched_at` was bumped.
    NotModified,
    /// Fetch failed; any previously cached list is left untouched.
    Failed(String),
}

/// Result of refreshing one enabled list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListRefreshResult {
    /// Id of the list descriptor.
    pub id: String,
    /// What happened to the list.
    pub status: RefreshStatus,
}

/// State of one configured list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListStatus {
    /// The configured descriptor.
    pub list: ShieldList,
    /// Whether a cached list file exists on disk.
    pub cached: bool,
    /// Rule count of the cached list (`0` when not cached).
    pub rule_count: usize,
    /// Cached metadata (validators, timestamps), when present.
    pub meta: Option<ListCacheMeta>,
}

/// Aggregate runtime statistics.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuntimeStats {
    /// Number of configured list descriptors.
    pub lists_total: usize,
    /// Number of enabled list descriptors.
    pub lists_enabled: usize,
    /// Number of lists with a cached file on disk (enabled or not).
    pub lists_cached: usize,
    /// Total rule lines loaded into the engine from enabled, cached lists.
    pub total_rules: usize,
    /// Cumulative blocked network requests.
    pub blocked_requests: u64,
    /// Cumulative cosmetic hide selectors injected.
    pub cosmetic_hides: u64,
    /// Unix timestamp (seconds) of the most recent successful fetch among
    /// enabled, cached lists.
    pub last_updated: Option<u64>,
}

/// Runtime Shields manager: owns a [`Shields`] engine plus list descriptors,
/// cached list metadata, persisted per-site policy and activity counters.
///
/// Construction never touches the network; it loads `policy.json`, `meta.json`
/// and cached list files from `<data>/shields/`. Call [`ShieldsRuntime::refresh`]
/// to fetch lists (blocking conditional GET).
///
/// `ShieldsRuntime` is `Send + Sync` and fits a sync `&mut App` event loop.
/// `refresh` blocks the calling thread, so for an async UI either call it from a
/// worker thread owning the runtime and swap the value in when done, or store
/// it in an `Arc<Mutex<ShieldsRuntime>>` and refresh from a spawned thread.
pub struct ShieldsRuntime {
    data_dir: PathBuf,
    lists: Vec<ShieldList>,
    meta: BTreeMap<String, ListCacheMeta>,
    shields: Shields,
    debug: bool,
}

impl ShieldsRuntime {
    /// Creates a runtime for `data_dir` with [`ShieldList::defaults`] (EasyList,
    /// EasyPrivacy and uBlock filters), loading `policy.json` and cached lists
    /// from disk.
    ///
    /// Cached lists added offline with [`ShieldsRuntime::add_list_from_text`]
    /// under an id outside the default set are adopted as enabled lists so they
    /// survive a restart. Missing, unreadable or corrupt state files are treated
    /// as absent. Never performs network I/O.
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        let mut runtime = Self::with_lists(data_dir, ShieldList::defaults());
        let mut extra = Vec::new();
        for (id, meta) in &runtime.meta {
            if meta.fetched_at > 0
                && !runtime.lists.iter().any(|list| &list.id == id)
                && runtime.cache_file(id).is_some_and(|path| path.is_file())
            {
                extra.push(id.clone());
            }
        }
        if !extra.is_empty() {
            for id in extra {
                let name = if id == CUSTOM_LIST_ID {
                    CUSTOM_LIST_NAME
                } else {
                    id.as_str()
                };
                runtime.lists.push(ShieldList::new(id.clone(), name, ""));
            }
            runtime.rebuild();
        }
        runtime
    }

    /// Creates a runtime with explicit list descriptors, loading persisted
    /// policy and cached list text by list id. Never performs network I/O.
    pub fn with_lists(data_dir: impl Into<PathBuf>, lists: Vec<ShieldList>) -> Self {
        Self::with_options(data_dir, lists, false)
    }

    /// Like [`ShieldsRuntime::with_lists`], with adblock `debug` rule capture
    /// enabled or disabled ([`Shields::from_rules`] explains the trade-off).
    pub fn with_options(data_dir: impl Into<PathBuf>, lists: Vec<ShieldList>, debug: bool) -> Self {
        let mut runtime = Self {
            data_dir: data_dir.into(),
            lists,
            meta: BTreeMap::new(),
            shields: Shields::with_debug(debug),
            debug,
        };
        if let Ok(policy) = Self::read_policy(&runtime.policy_path()) {
            runtime.shields.set_policy(policy);
        }
        runtime.meta = Self::read_meta(&runtime.lists_dir()).unwrap_or_default();
        runtime.rebuild();
        runtime
    }

    /// Root `<data>` directory this runtime persists under.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// `<data>/shields`.
    pub fn shields_dir(&self) -> PathBuf {
        self.data_dir.join("shields")
    }

    /// `<data>/shields/lists`.
    pub fn lists_dir(&self) -> PathBuf {
        self.shields_dir().join(LISTS_DIR)
    }

    /// `<data>/shields/policy.json`.
    pub fn policy_path(&self) -> PathBuf {
        self.shields_dir().join(POLICY_FILE)
    }

    fn meta_path(&self) -> PathBuf {
        self.lists_dir().join(META_FILE)
    }

    fn list_path(&self, id: &str) -> PathBuf {
        self.lists_dir().join(format!("list-{id}.txt"))
    }

    /// Cache file path for `id`, or `None` when `id` is not safe as a file name.
    fn cache_file(&self, id: &str) -> Option<PathBuf> {
        validate_list_id(id).ok().map(|()| self.list_path(id))
    }

    // ---- queries -----------------------------------------------------------

    /// Configured list descriptors in display order.
    pub fn lists(&self) -> &[ShieldList] {
        &self.lists
    }

    /// Cached metadata for list `id`, when known.
    pub fn list_meta(&self, id: &str) -> Option<&ListCacheMeta> {
        self.meta.get(id)
    }

    /// Per-list state (cache presence, rule count, metadata) in display order.
    pub fn list_statuses(&self) -> Vec<ListStatus> {
        self.lists
            .iter()
            .map(|list| {
                let cached = self.cache_file(&list.id).is_some_and(|path| path.is_file());
                let meta = self.meta.get(&list.id).cloned();
                let rule_count = if cached {
                    meta.as_ref().map_or(0, |meta| meta.rule_count)
                } else {
                    0
                };
                ListStatus {
                    list: list.clone(),
                    cached,
                    rule_count,
                    meta,
                }
            })
            .collect()
    }

    /// Aggregate statistics: list counts, rule counts, last update and activity
    /// counters.
    pub fn stats(&self) -> RuntimeStats {
        let counters = self.shields.stats();
        let mut lists_cached = 0;
        let mut total_rules = 0;
        let mut last_updated: Option<u64> = None;
        for list in &self.lists {
            let cached = self.cache_file(&list.id).is_some_and(|path| path.is_file());
            if cached {
                lists_cached += 1;
            }
            if list.enabled
                && cached
                && let Some(meta) = self.meta.get(&list.id)
            {
                total_rules += meta.rule_count;
                if meta.fetched_at > 0 {
                    last_updated = Some(
                        last_updated.map_or(meta.fetched_at, |time| time.max(meta.fetched_at)),
                    );
                }
            }
        }
        RuntimeStats {
            lists_total: self.lists.len(),
            lists_enabled: self.lists.iter().filter(|list| list.enabled).count(),
            lists_cached,
            total_rules,
            blocked_requests: counters.blocked_requests,
            cosmetic_hides: counters.cosmetic_hides,
            last_updated,
        }
    }

    /// Read-only access to the underlying engine/value.
    pub fn shields(&self) -> &Shields {
        &self.shields
    }

    /// Read-only access to the per-site policy.
    pub fn policy(&self) -> &ShieldsPolicy {
        self.shields.policy()
    }

    /// Effective shield level for `host` (hostname or URL).
    pub fn site_level(&self, host: &str) -> ShieldLevel {
        self.shields.level(host)
    }

    // ---- request blocking + cosmetic CSS ------------------------------------

    /// Evaluates a network request against the filter lists and the page host's
    /// shield level. Blocked requests increment [`RuntimeStats::blocked_requests`].
    pub fn check_request(
        &self,
        url: &str,
        page_url: &str,
        request_type: &str,
        method: &str,
    ) -> Result<ShieldDecision, ShieldsError> {
        self.shields.check(url, page_url, request_type, method)
    }

    /// Cosmetic filtering result for `page_url`. Increments
    /// [`RuntimeStats::cosmetic_hides`] by the number of hide selectors.
    pub fn cosmetic_resources(&self, page_url: &str) -> CosmeticResult {
        let result = self.shields.cosmetic_resources(page_url);
        self.shields
            .record_cosmetic_hides(result.hide_selectors.len() as u64);
        result
    }

    /// CSS for the hide selectors of `page_url`, ready to inject into the page.
    /// Increments [`RuntimeStats::cosmetic_hides`] by the number of hide
    /// selectors.
    pub fn cosmetic_css(&self, page_url: &str) -> String {
        cosmetic_css(&self.cosmetic_resources(page_url))
    }

    // ---- list loading + refresh ---------------------------------------------

    /// Re-reads `meta.json` and rebuilds the engine from all enabled cached
    /// lists, preserving policy and counters. Never performs network I/O.
    ///
    /// Returns the number of rule lines loaded. Returns an error only when
    /// `meta.json` exists but cannot be read or parsed.
    pub fn reload_cache(&mut self) -> Result<usize, ShieldsError> {
        self.meta = Self::read_meta(&self.lists_dir())?;
        Ok(self.rebuild())
    }

    /// Loads list text offline: writes `list-<id>.txt` and its metadata
    /// atomically, adds an enabled descriptor if `id` is not configured yet (or
    /// re-enables an existing one) and rebuilds the engine.
    ///
    /// Returns the number of non-comment rule lines in `text`.
    pub fn add_list_from_text(&mut self, id: &str, text: &str) -> Result<usize, ShieldsError> {
        validate_list_id(id)?;
        let path = self.list_path(id);
        write_atomic(&path, text.as_bytes())?;
        let rules = count_rule_lines(text);
        self.meta.insert(
            id.to_owned(),
            ListCacheMeta {
                etag: None,
                last_modified: None,
                fetched_at: now_unix(),
                rule_count: rules,
            },
        );
        self.save_meta()?;
        match self.lists.iter_mut().find(|list| list.id == id) {
            Some(list) => list.enabled = true,
            None => self.lists.push(ShieldList::new(id, id, "")),
        }
        self.rebuild();
        Ok(rules)
    }

    /// Adds a local filter rule (for example `example.com##.sponsored` from the
    /// element zapper) to `<data>/shields/lists/list-custom.txt`, enables the
    /// custom list and rebuilds the engine. Returns `false` when the exact rule
    /// was already present. Rules may not be empty, multiline or longer than
    /// 1024 bytes.
    pub fn append_custom_rule(&mut self, rule: &str) -> Result<bool, ShieldsError> {
        let rule = rule.trim();
        if rule.is_empty() || rule.len() > MAX_CUSTOM_RULE_BYTES || rule.contains(['\r', '\n']) {
            return Err(ShieldsError::InvalidRule(rule.to_owned()));
        }
        let path = self.list_path(CUSTOM_LIST_ID);
        let mut text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
            Err(error) => return Err(error.into()),
        };
        if text.lines().any(|line| line.trim() == rule) {
            return Ok(false);
        }
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(rule);
        text.push('\n');
        write_atomic(&path, text.as_bytes())?;
        self.meta.insert(
            CUSTOM_LIST_ID.to_owned(),
            ListCacheMeta {
                fetched_at: now_unix(),
                rule_count: count_rule_lines(&text),
                ..ListCacheMeta::default()
            },
        );
        self.save_meta()?;
        match self.lists.iter_mut().find(|list| list.id == CUSTOM_LIST_ID) {
            Some(list) => {
                list.enabled = true;
                list.name = CUSTOM_LIST_NAME.to_owned();
            }
            None => self
                .lists
                .push(ShieldList::new(CUSTOM_LIST_ID, CUSTOM_LIST_NAME, "")),
        }
        self.rebuild();
        Ok(true)
    }

    /// Whether any enabled remote list is missing its cache, has no fetch
    /// timestamp, or was last fetched at least `max_age_secs` ago. Local lists
    /// without a URL never trigger a refresh.
    pub fn needs_refresh(&self, max_age_secs: u64) -> bool {
        let now = now_unix();
        self.lists.iter().filter(|list| list.enabled).any(|list| {
            if list.url.trim().is_empty() {
                return false;
            }
            let cached = self.cache_file(&list.id).is_some_and(|path| path.is_file());
            let fetched_at = self.meta.get(&list.id).map_or(0, |meta| meta.fetched_at);
            !cached || fetched_at == 0 || now.saturating_sub(fetched_at) >= max_age_secs
        })
    }

    /// Blocking conditional GET for every enabled list with a source URL.
    ///
    /// Local lists (empty URL, e.g. the custom-rules list) are skipped. Sends
    /// `If-None-Match` / `If-Modified-Since` when a cached list and its
    /// validators exist. A `200` atomically replaces the cached text and
    /// metadata and rebuilds the engine; a `304` keeps the cached text and only
    /// bumps `fetched_at`. Failures leave the cached list and its metadata
    /// untouched and are reported in the returned status for that list.
    ///
    /// Each enabled remote list produces exactly one result, in descriptor order.
    pub fn refresh(&mut self) -> Vec<ListRefreshResult> {
        let agent = http_agent();
        let targets: Vec<ShieldList> = self
            .lists
            .iter()
            .filter(|list| list.enabled && !list.url.trim().is_empty())
            .cloned()
            .collect();
        let mut results = Vec::with_capacity(targets.len());
        for list in targets {
            let status = self.refresh_one(&agent, &list);
            results.push(ListRefreshResult {
                id: list.id,
                status,
            });
        }
        results
    }

    fn refresh_one(&mut self, agent: &ureq::Agent, list: &ShieldList) -> RefreshStatus {
        if list.url.trim().is_empty() {
            return RefreshStatus::Failed("list has no URL".to_owned());
        }
        let Some(path) = self.cache_file(&list.id) else {
            return RefreshStatus::Failed(format!("invalid list id: {:?}", list.id));
        };
        let cached_text = match fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => return RefreshStatus::Failed(format!("cache read: {error}")),
        };
        let old_meta = self.meta.get(&list.id).cloned();
        let conditional = cached_text.as_ref().and(old_meta.as_ref());
        let outcome = match fetch_http(agent, &list.url, conditional) {
            Ok(outcome) => outcome,
            Err(error) => return RefreshStatus::Failed(error),
        };
        match outcome {
            FetchOutcome::NotModified => {
                let Some(text) = cached_text else {
                    return RefreshStatus::Failed("HTTP 304 but no cached list exists".to_owned());
                };
                let mut meta = old_meta.unwrap_or_default();
                meta.fetched_at = now_unix();
                meta.rule_count = count_rule_lines(&text);
                self.meta.insert(list.id.clone(), meta);
                if let Err(error) = self.save_meta() {
                    return RefreshStatus::Failed(format!("cache metadata: {error}"));
                }
                RefreshStatus::NotModified
            }
            FetchOutcome::Updated {
                body,
                etag,
                last_modified,
            } => {
                if let Err(error) = write_atomic(&path, body.as_bytes()) {
                    return RefreshStatus::Failed(format!("cache write: {error}"));
                }
                let meta = ListCacheMeta {
                    etag,
                    last_modified,
                    fetched_at: now_unix(),
                    rule_count: count_rule_lines(&body),
                };
                self.meta.insert(list.id.clone(), meta);
                if let Err(error) = self.save_meta() {
                    return RefreshStatus::Failed(format!("cache metadata: {error}"));
                }
                self.rebuild();
                RefreshStatus::Updated
            }
        }
    }

    /// Enables or disables a configured list, rebuilding the engine on change.
    /// Cached files are kept either way. Returns `false` for an unknown id.
    pub fn set_list_enabled(&mut self, id: &str, enabled: bool) -> bool {
        let Some(list) = self.lists.iter_mut().find(|list| list.id == id) else {
            return false;
        };
        if list.enabled != enabled {
            list.enabled = enabled;
            self.rebuild();
        }
        true
    }

    /// Flips a list's `enabled` flag and returns the new state, or `None` for
    /// an unknown id.
    pub fn toggle_list(&mut self, id: &str) -> Option<bool> {
        let list = self.lists.iter_mut().find(|list| list.id == id)?;
        list.enabled = !list.enabled;
        let enabled = list.enabled;
        self.rebuild();
        Some(enabled)
    }

    /// Rebuilds the engine from all enabled cached lists, preserving the
    /// in-memory policy and activity counters, and updates cached rule counts.
    /// Returns the number of rule lines loaded.
    fn rebuild(&mut self) -> usize {
        let counters = self.shields.stats();
        let policy = self.shields.policy().clone();
        let mut fresh = Shields::with_debug(self.debug);
        fresh.set_policy(policy);
        fresh.restore_stats(counters);

        let lists = self.lists.clone();
        let mut texts = Vec::new();
        let mut total_rules = 0;
        for list in &lists {
            if !list.enabled {
                continue;
            }
            let Some(path) = self.cache_file(&list.id) else {
                self.meta.remove(&list.id);
                continue;
            };
            match fs::read_to_string(&path) {
                Ok(text) => {
                    let rules = count_rule_lines(&text);
                    self.meta.entry(list.id.clone()).or_default().rule_count = rules;
                    total_rules += rules;
                    texts.push(text);
                }
                Err(_) => {
                    self.meta.remove(&list.id);
                }
            }
        }
        let _ = fresh.add_filter_lists(texts.iter().map(String::as_str));
        self.shields = fresh;
        total_rules
    }

    fn save_meta(&self) -> Result<(), ShieldsError> {
        let json = serde_json::to_vec_pretty(&self.meta)?;
        write_atomic(&self.meta_path(), &json)?;
        Ok(())
    }

    fn read_meta(lists_dir: &Path) -> Result<BTreeMap<String, ListCacheMeta>, ShieldsError> {
        let path = lists_dir.join(META_FILE);
        match fs::read(&path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(error) => Err(error.into()),
        }
    }

    // ---- policy persistence --------------------------------------------------

    /// Sets the shield level for `host` (hostname or URL) and saves
    /// `<data>/shields/policy.json`. Setting `Standard` removes the override.
    /// The in-memory level is updated even if saving fails.
    pub fn set_site_level(&mut self, host: &str, level: ShieldLevel) -> Result<(), ShieldsError> {
        self.shields.set_level(host, level);
        self.save_policy()
    }

    /// Writes the current per-site policy to `<data>/shields/policy.json`
    /// atomically.
    pub fn save_policy(&self) -> Result<(), ShieldsError> {
        let json = serde_json::to_vec_pretty(self.shields.policy())?;
        write_atomic(&self.policy_path(), &json)?;
        Ok(())
    }

    /// Reloads the per-site policy from disk, replacing the in-memory policy.
    /// A missing file yields the default policy.
    pub fn reload_policy(&mut self) -> Result<(), ShieldsError> {
        let policy = Self::read_policy(&self.policy_path())?;
        self.shields.set_policy(policy);
        Ok(())
    }

    fn read_policy(path: &Path) -> Result<ShieldsPolicy, ShieldsError> {
        match fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(ShieldsPolicy::new()),
            Err(error) => Err(error.into()),
        }
    }
}

// ---- HTTP --------------------------------------------------------------------

enum FetchOutcome {
    NotModified,
    Updated {
        body: String,
        etag: Option<String>,
        last_modified: Option<String>,
    },
}

fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(HTTP_TIMEOUT))
        .user_agent(concat!("Fulgens/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

fn fetch_http(
    agent: &ureq::Agent,
    url: &str,
    conditional: Option<&ListCacheMeta>,
) -> Result<FetchOutcome, String> {
    let mut request = agent.get(url);
    if let Some(meta) = conditional {
        if let Some(etag) = meta.etag.as_deref() {
            request = request.header("If-None-Match", etag);
        }
        if let Some(last_modified) = meta.last_modified.as_deref() {
            request = request.header("If-Modified-Since", last_modified);
        }
    }
    let mut response = request.call().map_err(|error| error.to_string())?;
    let status = response.status().as_u16();
    if status == 304 {
        return Ok(FetchOutcome::NotModified);
    }
    if !(200..300).contains(&status) {
        return Err(format!("HTTP {status}"));
    }
    let header = |name: &str| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    };
    let etag = header("etag");
    let last_modified = header("last-modified");
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_LIST_BYTES)
        .read_to_string()
        .map_err(|error| error.to_string())?;
    Ok(FetchOutcome::Updated {
        body,
        etag,
        last_modified,
    })
}

// ---- filesystem helpers ------------------------------------------------------

/// Returns `Ok(())` when `id` can safely be part of a cache file name.
fn validate_list_id(id: &str) -> Result<(), ShieldsError> {
    let valid = !id.is_empty()
        && id.len() <= 64
        && !id.starts_with('.')
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));
    if valid {
        Ok(())
    } else {
        Err(ShieldsError::InvalidListId(id.to_owned()))
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

/// Writes `bytes` to a temp file next to `path`, then renames it over `path`.
fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let Some(parent) = path.parent() else {
        return Err(std::io::Error::new(
            ErrorKind::InvalidInput,
            "path has no parent directory",
        ));
    };
    fs::create_dir_all(parent)?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = parent.join(format!(".{file_name}.{}.{unique}.tmp", std::process::id()));
    fs::write(&tmp, bytes)?;
    if let Err(error) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ShieldStats;
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};
    use std::thread;

    const LIST_V1: &str = "! Title: Test List\n||ads.example.com^\nexample.com##.ad-banner\n";

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    fn temp_data_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fulgens-shields-test-{}-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed),
            name
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn read_http_request(stream: &mut TcpStream) -> String {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut bytes = Vec::new();
        let mut buf = [0u8; 1024];
        loop {
            match stream.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    bytes.extend_from_slice(&buf[..n]);
                    if bytes.windows(4).any(|window| window == b"\r\n\r\n") {
                        break;
                    }
                }
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn header_value<'a>(request: &'a str, name: &str) -> Option<&'a str> {
        request.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            if key.trim().eq_ignore_ascii_case(name) {
                Some(value.trim())
            } else {
                None
            }
        })
    }

    /// In-process HTTP/1.1 server on 127.0.0.1. Records every raw request
    /// before answering so tests can assert on it without races.
    #[allow(clippy::type_complexity)]
    fn spawn_http_server(
        expected: usize,
        handler: impl Fn(usize, &str) -> (u16, Vec<(String, String)>, String) + Send + 'static,
    ) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr: SocketAddr = listener.local_addr().unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        thread::spawn(move || {
            for (index, stream) in listener.incoming().take(expected).enumerate() {
                let Ok(mut stream) = stream else {
                    break;
                };
                let raw = read_http_request(&mut stream);
                seen.lock().unwrap().push(raw.clone());
                let (status, headers, body) = handler(index, &raw);
                let reason = match status {
                    200 => "OK",
                    304 => "Not Modified",
                    _ => "Status",
                };
                let mut response = format!("HTTP/1.1 {status} {reason}\r\nConnection: close\r\n");
                if status != 304 {
                    response.push_str(&format!("Content-Length: {}\r\n", body.len()));
                }
                for (key, value) in headers {
                    response.push_str(&format!("{key}: {value}\r\n"));
                }
                response.push_str("\r\n");
                if status != 304 {
                    response.push_str(&body);
                }
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        });
        (format!("http://{addr}"), requests)
    }

    #[test]
    fn default_list_descriptors() {
        let defaults = ShieldList::defaults();
        assert_eq!(defaults.len(), 3);
        assert_eq!(defaults[0].id, "easylist");
        assert_eq!(defaults[0].name, "EasyList");
        assert_eq!(defaults[0].url, "https://easylist.to/easylist/easylist.txt");
        assert!(defaults[0].enabled);
        assert_eq!(defaults[1].id, "easyprivacy");
        assert_eq!(defaults[1].name, "EasyPrivacy");
        assert_eq!(
            defaults[1].url,
            "https://easylist.to/easylist/easyprivacy.txt"
        );
        assert!(defaults[1].enabled);
        assert_eq!(defaults[2].id, "ublock-filters");
        assert_eq!(defaults[2].name, "uBlock filters");
        assert_eq!(defaults[2].url, UBLOCK_FILTERS_URL);
        assert!(defaults[2].enabled);
        assert_eq!(EASYLIST_URL, defaults[0].url);
        assert_eq!(EASYPRIVACY_URL, defaults[1].url);

        let ublock = ShieldList::ublock_filters();
        let adguard = ShieldList::adguard_base();
        assert!(ublock.enabled && !adguard.enabled);
        assert!(ublock.url.starts_with("https://") && adguard.url.starts_with("https://"));
        assert_ne!(ublock.id, adguard.id);
        assert!(defaults.iter().all(|list| list.id != adguard.id));
        assert_eq!(defaults[2], ublock);
    }

    #[test]
    fn fetch_stores_cache_then_revalidates_with_304() {
        let dir = temp_data_dir("conditional");
        let (base, requests) = spawn_http_server(2, |index, raw| {
            if index == 0 {
                (
                    200,
                    vec![
                        ("ETag".to_owned(), "\"v1\"".to_owned()),
                        (
                            "Last-Modified".to_owned(),
                            "Mon, 01 Jan 2026 00:00:00 GMT".to_owned(),
                        ),
                    ],
                    LIST_V1.to_owned(),
                )
            } else if header_value(raw, "if-none-match") == Some("\"v1\"")
                && header_value(raw, "if-modified-since") == Some("Mon, 01 Jan 2026 00:00:00 GMT")
            {
                (
                    304,
                    vec![("ETag".to_owned(), "\"v1\"".to_owned())],
                    String::new(),
                )
            } else {
                (200, vec![], "||changed.example^\n".to_owned())
            }
        });

        let lists = vec![ShieldList::new(
            "test",
            "Test List",
            format!("{base}/list.txt"),
        )];
        let mut runtime = ShieldsRuntime::with_lists(&dir, lists);
        let first = runtime.refresh();
        assert_eq!(
            first,
            vec![ListRefreshResult {
                id: "test".to_owned(),
                status: RefreshStatus::Updated
            }]
        );

        let list_path = runtime.lists_dir().join("list-test.txt");
        assert_eq!(fs::read_to_string(&list_path).unwrap(), LIST_V1);
        let meta_raw = fs::read_to_string(runtime.lists_dir().join("meta.json")).unwrap();
        assert!(meta_raw.contains("\"etag\": \"\\\"v1\\\"\""), "{meta_raw}");
        assert!(
            meta_raw.contains("Mon, 01 Jan 2026 00:00:00 GMT"),
            "{meta_raw}"
        );
        let meta = runtime.list_meta("test").unwrap().clone();
        assert_eq!(meta.etag.as_deref(), Some("\"v1\""));
        assert_eq!(
            meta.last_modified.as_deref(),
            Some("Mon, 01 Jan 2026 00:00:00 GMT")
        );
        assert!(meta.fetched_at > 0);
        assert_eq!(meta.rule_count, 2);

        let stats = runtime.stats();
        assert_eq!(stats.lists_total, 1);
        assert_eq!(stats.lists_enabled, 1);
        assert_eq!(stats.lists_cached, 1);
        assert_eq!(stats.total_rules, 2);
        assert_eq!(stats.last_updated, Some(meta.fetched_at));
        assert!(
            runtime
                .check_request(
                    "https://ads.example.com/a.js",
                    "https://example.com/",
                    "script",
                    "GET"
                )
                .unwrap()
                .blocked
        );
        assert_eq!(runtime.stats().blocked_requests, 1);

        let second = runtime.refresh();
        assert_eq!(
            second,
            vec![ListRefreshResult {
                id: "test".to_owned(),
                status: RefreshStatus::NotModified
            }]
        );
        assert_eq!(
            fs::read_to_string(&list_path).unwrap(),
            LIST_V1,
            "304 must keep the cached list"
        );
        assert!(
            runtime
                .check_request(
                    "https://ads.example.com/a.js",
                    "https://example.com/",
                    "script",
                    "GET"
                )
                .unwrap()
                .blocked
        );
        let stats = runtime.stats();
        assert_eq!(stats.total_rules, 2);
        assert_eq!(stats.blocked_requests, 2);

        let seen = requests.lock().unwrap();
        assert_eq!(seen.len(), 2);
        let second_request = seen[1].to_ascii_lowercase();
        assert!(!seen[0].to_ascii_lowercase().contains("if-none-match"));
        assert!(
            second_request.contains("if-none-match: \"v1\""),
            "{}",
            seen[1]
        );
        assert!(
            second_request.contains("if-modified-since: mon, 01 jan 2026 00:00:00 gmt"),
            "{}",
            seen[1]
        );
        drop(seen);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cache_reloads_after_restart_without_network() {
        let dir = temp_data_dir("restart");
        let (base, _requests) = spawn_http_server(1, |_index, _raw| {
            (
                200,
                vec![("ETag".to_owned(), "\"r1\"".to_owned())],
                LIST_V1.to_owned(),
            )
        });
        let lists = vec![ShieldList::new(
            "test",
            "Test List",
            format!("{base}/list.txt"),
        )];
        let mut runtime = ShieldsRuntime::with_lists(&dir, lists);
        assert_eq!(runtime.refresh()[0].status, RefreshStatus::Updated);
        runtime
            .set_site_level("example.com", ShieldLevel::Off)
            .unwrap();
        drop(runtime);

        // The cache is keyed by list id, so the descriptor URL is irrelevant at
        // startup (here an unreachable loopback URL proves no network is used).
        let offline_lists = vec![ShieldList::new(
            "test",
            "Test List",
            "http://127.0.0.1:1/unreachable.txt",
        )];
        let mut reloaded = ShieldsRuntime::with_lists(&dir, offline_lists);
        assert!(
            reloaded
                .check_request(
                    "https://ads.example.com/a.js",
                    "https://other.example/",
                    "script",
                    "GET"
                )
                .unwrap()
                .blocked
        );
        assert_eq!(reloaded.stats().total_rules, 2);
        assert_eq!(reloaded.stats().lists_cached, 1);
        assert_eq!(reloaded.site_level("example.com"), ShieldLevel::Off);
        assert_eq!(reloaded.site_level("news.example.com"), ShieldLevel::Off);
        assert!(
            !reloaded
                .check_request(
                    "https://ads.example.com/a.js",
                    "https://example.com/",
                    "script",
                    "GET"
                )
                .unwrap()
                .blocked
        );
        assert_eq!(
            reloaded.list_meta("test").unwrap().etag.as_deref(),
            Some("\"r1\"")
        );

        // A failed refresh keeps the cached list loaded and reports the error.
        let results = reloaded.refresh();
        assert_eq!(results.len(), 1);
        assert!(
            matches!(results[0].status, RefreshStatus::Failed(_)),
            "{:?}",
            results[0].status
        );
        assert!(
            reloaded
                .check_request(
                    "https://ads.example.com/a.js",
                    "https://other.example/",
                    "script",
                    "GET"
                )
                .unwrap()
                .blocked
        );
        assert_eq!(reloaded.stats().total_rules, 2);
        assert_eq!(
            reloaded.list_meta("test").unwrap().etag.as_deref(),
            Some("\"r1\"")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn offline_add_list_from_text_blocks_and_survives_restart() {
        let dir = temp_data_dir("offline");
        let mut runtime = ShieldsRuntime::new(&dir);
        assert_eq!(runtime.lists().len(), 3);
        assert_eq!(runtime.add_list_from_text("local", LIST_V1).unwrap(), 2);
        assert_eq!(runtime.lists().len(), 4);
        let statuses = runtime.list_statuses();
        let local = statuses
            .iter()
            .find(|status| status.list.id == "local")
            .unwrap();
        assert!(local.cached);
        assert_eq!(local.rule_count, 2);
        assert_eq!(runtime.stats().total_rules, 2);

        let decision = runtime
            .check_request(
                "https://ads.example.com/a.js",
                "https://example.com/",
                "script",
                "GET",
            )
            .unwrap();
        assert!(decision.blocked);
        let css = runtime.cosmetic_css("https://example.com/page");
        assert_eq!(css, ".ad-banner { display: none !important; }\n");
        let stats = runtime.stats();
        assert_eq!(stats.blocked_requests, 1);
        assert_eq!(stats.cosmetic_hides, 1);
        assert!(runtime.list_meta("local").unwrap().etag.is_none());

        // Offline lists are adopted on the next `new` start.
        drop(runtime);
        let restarted = ShieldsRuntime::new(&dir);
        assert!(
            restarted
                .lists()
                .iter()
                .any(|list| list.id == "local" && list.enabled)
        );
        assert!(
            restarted
                .check_request(
                    "https://ads.example.com/a.js",
                    "https://example.com/",
                    "script",
                    "GET"
                )
                .unwrap()
                .blocked
        );
        assert_eq!(restarted.stats().total_rules, 2);

        let mut fresh = ShieldsRuntime::with_lists(&dir, Vec::new());
        assert!(matches!(
            fresh.add_list_from_text("../escape", "||x^"),
            Err(ShieldsError::InvalidListId(_))
        ));
        assert!(matches!(
            fresh.add_list_from_text("", "||x^"),
            Err(ShieldsError::InvalidListId(_))
        ));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn needs_refresh_tracks_missing_stale_and_local_lists() {
        let dir = temp_data_dir("stale");
        let mut runtime = ShieldsRuntime::with_lists(
            &dir,
            vec![ShieldList::new(
                "test",
                "Test",
                "http://127.0.0.1:1/list.txt",
            )],
        );
        assert!(runtime.needs_refresh(DEFAULT_REFRESH_AGE_SECS));
        runtime.add_list_from_text("test", LIST_V1).unwrap();
        assert!(!runtime.needs_refresh(DEFAULT_REFRESH_AGE_SECS));

        runtime.meta.get_mut("test").unwrap().fetched_at = 1;
        assert!(runtime.needs_refresh(DEFAULT_REFRESH_AGE_SECS));

        let mut local = ShieldsRuntime::with_lists(&dir, Vec::new());
        local.add_list_from_text("local", LIST_V1).unwrap();
        assert!(!local.needs_refresh(DEFAULT_REFRESH_AGE_SECS));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn append_custom_rule_deduplicates_and_persists() {
        let dir = temp_data_dir("custom-rule");
        let mut runtime = ShieldsRuntime::with_lists(&dir, Vec::new());
        assert!(runtime.append_custom_rule("example.com##.zapped").unwrap());
        assert!(
            !runtime
                .append_custom_rule("  example.com##.zapped  ")
                .unwrap()
        );
        assert!(
            runtime
                .cosmetic_css("https://example.com/page")
                .contains(".zapped")
        );
        assert_eq!(runtime.lists().len(), 1);
        assert_eq!(runtime.lists()[0].id, CUSTOM_LIST_ID);
        assert_eq!(runtime.lists()[0].name, CUSTOM_LIST_NAME);
        assert!(runtime.lists()[0].enabled);
        assert_eq!(runtime.list_meta(CUSTOM_LIST_ID).unwrap().rule_count, 1);

        assert!(matches!(
            runtime.append_custom_rule(""),
            Err(ShieldsError::InvalidRule(_))
        ));
        assert!(matches!(
            runtime.append_custom_rule("a.example##.ad\nb.example##.ad"),
            Err(ShieldsError::InvalidRule(_))
        ));
        assert!(matches!(
            runtime.append_custom_rule(&"x".repeat(MAX_CUSTOM_RULE_BYTES + 1)),
            Err(ShieldsError::InvalidRule(_))
        ));
        drop(runtime);

        let mut restarted = ShieldsRuntime::new(&dir);
        let custom = restarted
            .lists()
            .iter()
            .find(|list| list.id == CUSTOM_LIST_ID)
            .unwrap();
        assert!(custom.enabled);
        assert_eq!(custom.name, CUSTOM_LIST_NAME);
        assert!(
            restarted
                .cosmetic_css("https://example.com/other")
                .contains(".zapped")
        );
        assert!(
            !restarted
                .append_custom_rule("example.com##.zapped")
                .unwrap()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn policy_persists_roundtrip_and_applies_to_checks() {
        let dir = temp_data_dir("policy");
        let mut runtime = ShieldsRuntime::new(&dir);
        runtime.add_list_from_text("local", LIST_V1).unwrap();
        runtime
            .set_site_level("news.example", ShieldLevel::Relaxed)
            .unwrap();
        runtime
            .set_site_level("ads.news.example", ShieldLevel::Off)
            .unwrap();
        runtime
            .set_site_level("https://Strict.Example:443/path", ShieldLevel::Strict)
            .unwrap();
        let policy_json = fs::read_to_string(runtime.policy_path()).unwrap();
        assert!(policy_json.contains("\"relaxed\""), "{policy_json}");
        assert!(policy_json.contains("\"strict\""), "{policy_json}");

        // Relaxed on news.example: scripts blocked, images allowed.
        let page = "https://news.example/story";
        assert_eq!(runtime.site_level("news.example"), ShieldLevel::Relaxed);
        assert!(
            runtime
                .check_request("https://ads.example.com/a.js", page, "script", "GET")
                .unwrap()
                .blocked
        );
        assert!(
            !runtime
                .check_request("https://ads.example.com/a.png", page, "image", "GET")
                .unwrap()
                .blocked
        );
        // The Off override on the subdomain wins.
        assert_eq!(runtime.site_level("ads.news.example"), ShieldLevel::Off);
        assert!(
            !runtime
                .check_request(
                    "https://ads.example.com/a.js",
                    "https://ads.news.example/",
                    "script",
                    "GET"
                )
                .unwrap()
                .blocked
        );
        drop(runtime);
        let mut reloaded = ShieldsRuntime::new(&dir);
        assert_eq!(reloaded.site_level("news.example"), ShieldLevel::Relaxed);
        assert_eq!(reloaded.site_level("ads.news.example"), ShieldLevel::Off);
        assert_eq!(reloaded.site_level("strict.example"), ShieldLevel::Strict);
        assert_eq!(reloaded.site_level("other.example"), ShieldLevel::Standard);
        assert!(
            reloaded
                .check_request("https://ads.example.com/a.js", page, "script", "GET")
                .unwrap()
                .blocked
        );
        assert!(
            !reloaded
                .check_request("https://ads.example.com/a.png", page, "image", "GET")
                .unwrap()
                .blocked
        );

        // Setting Standard removes the override and persists the removal.
        reloaded
            .set_site_level("news.example", ShieldLevel::Standard)
            .unwrap();
        drop(reloaded);
        let again = ShieldsRuntime::new(&dir);
        assert_eq!(again.site_level("news.example"), ShieldLevel::Standard);
        assert_eq!(again.site_level("ads.news.example"), ShieldLevel::Off);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stats_count_blocked_requests_and_cosmetic_hides_across_rebuilds() {
        let mut shields = Shields::new().unwrap();
        shields
            .add_filter_list("||ads.example.com^\nexample.com##.ad-banner\n")
            .unwrap();
        assert_eq!(shields.stats(), ShieldStats::default());
        assert!(
            !shields
                .check(
                    "https://example.com/logo.png",
                    "https://example.com/",
                    "image",
                    "GET"
                )
                .unwrap()
                .blocked
        );
        assert!(
            shields
                .check(
                    "https://ads.example.com/a.js",
                    "https://example.com/",
                    "script",
                    "GET"
                )
                .unwrap()
                .blocked
        );
        assert!(
            shields
                .check(
                    "https://ads.example.com/b.js",
                    "https://example.com/",
                    "script",
                    "GET"
                )
                .unwrap()
                .blocked
        );
        shields.record_blocked();
        shields.record_cosmetic_hides(2);
        let stats = shields.stats();
        assert_eq!(stats.blocked_requests, 3);
        assert_eq!(stats.cosmetic_hides, 2);
        assert_eq!(
            shields.cosmetic_css("https://example.com/"),
            ".ad-banner { display: none !important; }\n"
        );
        shields.reset_stats();
        assert_eq!(shields.stats(), ShieldStats::default());

        // Runtime counters survive engine rebuilds (cache reload, text add, toggle).
        let dir = temp_data_dir("stats");
        let mut runtime =
            ShieldsRuntime::with_lists(&dir, vec![ShieldList::new("local", "Local", "")]);
        runtime.add_list_from_text("local", LIST_V1).unwrap();
        assert!(
            runtime
                .check_request(
                    "https://ads.example.com/a.js",
                    "https://example.com/",
                    "script",
                    "GET"
                )
                .unwrap()
                .blocked
        );
        assert!(
            runtime
                .check_request(
                    "https://ads.example.com/b.js",
                    "https://example.com/",
                    "script",
                    "GET"
                )
                .unwrap()
                .blocked
        );
        assert_eq!(
            runtime.cosmetic_css("https://example.com/"),
            ".ad-banner { display: none !important; }\n"
        );
        assert!(
            !runtime
                .check_request(
                    "https://example.com/x.png",
                    "https://example.com/",
                    "image",
                    "GET"
                )
                .unwrap()
                .blocked
        );
        let stats = runtime.stats();
        assert_eq!(stats.blocked_requests, 2);
        assert_eq!(stats.cosmetic_hides, 1);

        runtime.reload_cache().unwrap();
        runtime
            .add_list_from_text("extra", "||extra.example^\n")
            .unwrap();
        let stats = runtime.stats();
        assert_eq!(stats.blocked_requests, 2);
        assert_eq!(stats.cosmetic_hides, 1);
        assert_eq!(stats.total_rules, 3);
        assert_eq!(stats.lists_total, 2);
        assert_eq!(stats.lists_enabled, 2);
        assert_eq!(stats.lists_cached, 2);
        assert!(stats.last_updated.is_some());

        // Disabling a list drops its rules from the engine but keeps the cache.
        assert!(runtime.set_list_enabled("extra", false));
        assert!(
            !runtime
                .check_request(
                    "https://extra.example/a.js",
                    "https://example.com/",
                    "script",
                    "GET"
                )
                .unwrap()
                .blocked
        );
        let stats = runtime.stats();
        assert_eq!(stats.total_rules, 2);
        assert_eq!(stats.lists_enabled, 1);
        assert_eq!(stats.lists_cached, 2);
        assert_eq!(runtime.toggle_list("extra"), Some(true));
        assert!(
            runtime
                .check_request(
                    "https://extra.example/a.js",
                    "https://example.com/",
                    "script",
                    "GET"
                )
                .unwrap()
                .blocked
        );
        assert_eq!(runtime.toggle_list("missing"), None);
        assert!(!runtime.set_list_enabled("missing", true));
        assert_eq!(runtime.stats().blocked_requests, 3);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn runtime_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<ShieldsRuntime>();
    }
}
