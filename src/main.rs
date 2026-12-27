//! Fulgens desktop shell: one tao window, a chrome WebView, and one child WebView per tab.

#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use fulgens_core::config::{Appearance, Config, Density, TabStyle};
use fulgens_core::i18n::{I18n, Locale};
use fulgens_core::paths;
use fulgens_core::theme::{ThemeName, ThemeTokens};
use fulgens_download::{
    DownloadEngine, DownloadRequest, DownloadSnapshot, DownloadStatus, MAX_CONNECTIONS,
};
use fulgens_shields::{CosmeticResult, RefreshStatus, ShieldLevel, ShieldsRuntime};
use serde::{Deserialize, Serialize};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
#[cfg(target_os = "windows")]
use tao::platform::windows::WindowBuilderExtWindows;
use tao::window::{Icon, Window, WindowBuilder};
use url::Url;
use wry::dpi::{LogicalPosition, LogicalSize as WryLogicalSize};
use wry::http::header::{CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, HeaderValue};
use wry::http::{Request, Response, StatusCode};
use wry::{NewWindowResponse, PageLoadEvent, Rect, WebView, WebViewBuilder};

#[cfg(target_os = "windows")]
mod intercept;
mod mods;

const APP_NAME: &str = "Fulgens";
const CHROME_URL: &str = "fulgens://localhost/index.html";
const START_URL: &str = "fulgens://localhost/start.html";
const SEARCH_ENDPOINT: &str = "https://duckduckgo.com/";

/// Logical height of the chrome WebView: 40px tab strip + 41px toolbar.
const CHROME_HEIGHT: f64 = 81.0;
/// Logical width of the chrome WebView when vertical tabs are enabled.
const VERTICAL_CHROME_WIDTH: f64 = 240.0;
/// Gap between the active and companion panes in split view.
const SPLIT_GAP: f64 = 1.0;
const INITIAL_WIDTH: f64 = 1280.0;
const INITIAL_HEIGHT: f64 = 800.0;
const MIN_WIDTH: f64 = 480.0;
const MIN_HEIGHT: f64 = 480.0;

const SESSION_MAX_TABS: usize = 20;
const CLOSED_TAB_MAX: usize = 25;
const MAX_URL_LEN: usize = 8192;
/// Maximum number of bookmarks or history entries persisted in `library.json`.
const LIBRARY_MAX_ENTRIES: usize = 200;
const ZOOM_MIN: f64 = 0.5;
const ZOOM_MAX: f64 = 3.0;
const ZOOM_STEP: f64 = 0.1;
/// How often the background ticker asks the shell to push download progress.
const DOWNLOAD_TICK: Duration = Duration::from_millis(600);
/// Upper bound for `downloads.speed_limit_kbps` (1 GiB/s).
const MAX_SPEED_LIMIT_KBPS: u32 = 1_048_576;

const CSP: &str = "default-src 'self'; style-src 'self'; script-src 'self'; img-src 'self' data:; connect-src 'self'";

const CHROME_TEMPLATE: &str = include_str!("chrome/index.html");
const APP_CSS: &str = include_str!("chrome/app.css");
const APP_JS: &str = include_str!("chrome/app.js");
const START_TEMPLATE: &str = include_str!("chrome/start.html");
const START_CSS: &str = include_str!("chrome/start.css");
const START_JS: &str = include_str!("chrome/start.js");
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/fulgens-256.png");
const SMALL_ICON_PNG: &[u8] = include_bytes!("../assets/fulgens-32.png");
const LOGO_PNG: &[u8] = include_bytes!("../assets/fulgens-128.png");
const YOUTUBE_ADBLOCK_SCRIPT: &str = include_str!("youtube_adblock.js");
const ZAPPER_SCRIPT: &str = include_str!("zapper.js");

/// Periodic check for stale Shields lists (the runtime refreshes them at most
/// once per `DEFAULT_REFRESH_AGE_SECS`).
const SHIELDS_TIMER_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

/// Every Fluent key shipped in `locales/*/main.txt`. The chrome snapshot
/// exposes the same keys with `-` replaced by `_`.
const I18N_KEYS: [&str; 152] = [
    "app-name",
    "tab-new",
    "tab-close",
    "untitled",
    "omnibox-placeholder",
    "toolbar-back",
    "toolbar-forward",
    "toolbar-reload",
    "theme-toggle",
    "start-tagline",
    "start-hint",
    "toolbar-shields",
    "toolbar-downloads",
    "toolbar-library",
    "toolbar-menu",
    "shields-title",
    "panel-close",
    "shields-site",
    "shields-no-site",
    "shields-level",
    "shields-blocked",
    "shields-lists",
    "shields-updated",
    "shields-level-setting",
    "shields-level-off",
    "shields-level-relaxed",
    "shields-level-standard",
    "shields-level-strict",
    "shields-level-off-desc",
    "shields-level-relaxed-desc",
    "shields-level-standard-desc",
    "shields-level-strict-desc",
    "shields-refresh",
    "shields-never",
    "downloads-title",
    "downloads-open-folder",
    "downloads-add-placeholder",
    "downloads-add",
    "downloads-empty",
    "downloads-untitled",
    "downloads-progress",
    "downloads-state-queued",
    "downloads-state-running",
    "downloads-state-paused",
    "downloads-state-completed",
    "downloads-state-failed",
    "downloads-state-canceled",
    "downloads-pause",
    "downloads-resume",
    "downloads-cancel",
    "downloads-remove",
    "library-title",
    "library-bookmarks",
    "library-history",
    "library-current",
    "library-bookmarks-empty",
    "library-clear-history",
    "library-history-empty",
    "library-no-page",
    "library-bookmarked",
    "library-bookmark-page",
    "library-open",
    "library-remove",
    "settings-title",
    "settings-appearance",
    "settings-theme-dark",
    "settings-theme-light",
    "settings-theme-amoled",
    "settings-page-actions",
    "settings-zoom-out",
    "settings-zoom-reset",
    "settings-zoom-in",
    "settings-print",
    "settings-devtools",
    "settings-tab-actions",
    "settings-sleep-tab",
    "settings-close-tab",
    "settings-privacy",
    "settings-clear-note",
    "settings-clear-data",
    "settings-clear-confirm",
    "palette-title",
    "palette-placeholder",
    "palette-empty",
    "palette-group-actions",
    "palette-group-tabs",
    "palette-group-pages",
    "palette-action-new-tab",
    "palette-action-close-tab",
    "palette-action-reopen-tab",
    "palette-action-reload",
    "palette-action-back",
    "palette-action-forward",
    "palette-action-sleep-tab",
    "palette-action-find",
    "palette-action-bookmark",
    "palette-action-shields",
    "palette-action-downloads",
    "palette-action-library",
    "palette-action-settings",
    "palette-action-theme",
    "palette-action-zoom-in",
    "palette-action-zoom-out",
    "palette-action-zoom-reset",
    "palette-action-print",
    "palette-action-devtools",
    "palette-action-clear-data",
    "find-placeholder",
    "find-next",
    "find-prev",
    "find-close",
    "downloads-copy-url",
    "omnibox-suggestions",
    "settings-https-only",
    "settings-https-only-desc",
    "reader-mode",
    "palette-action-reader",
    "settings-vertical-tabs",
    "settings-vertical-tabs-desc",
    "settings-split-view",
    "settings-split-view-desc",
    "palette-action-vertical-tabs",
    "palette-action-split-view",
    "downloads-connections",
    "downloads-eta",
    "downloads-paste",
    "downloads-add-connections",
    "settings-speed-limit",
    "settings-speed-limit-desc",
    "shields-zap",
    "shields-zap-hint",
    "shields-refreshing",
    "mods-title",
    "mods-hint",
    "mods-empty",
    "settings-density",
    "settings-density-compact",
    "settings-density-comfortable",
    "settings-density-spacious",
    "settings-ui-scale",
    "settings-ui-scale-desc",
    "settings-tab-style",
    "settings-tab-style-rounded",
    "settings-tab-style-square",
    "settings-tab-style-pill",
    "settings-accent",
    "settings-accent-desc",
    "settings-accent-reset",
    "settings-monochrome-icons",
    "settings-monochrome-icons-desc",
    "settings-reduce-motion",
    "settings-reduce-motion-desc",
];

fn main() {
    if let Err(err) = run() {
        eprintln!("fulgens: fatal: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let config_path = paths::config_path();
    let config = load_config(&config_path);
    let appearance = config.appearance.clone();
    let locale = Locale::parse(&config.locale.language);
    let strings = Strings::new(locale);
    let server = Arc::new(Mutex::new(ServeState { appearance, locale }));

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let mut builder = WindowBuilder::new()
        .with_title(APP_NAME)
        .with_inner_size(LogicalSize::new(INITIAL_WIDTH, INITIAL_HEIGHT))
        .with_min_inner_size(LogicalSize::new(MIN_WIDTH, MIN_HEIGHT))
        .with_visible(false);
    if let Some(icon) = load_icon(SMALL_ICON_PNG).or_else(|| load_icon(APP_ICON_PNG)) {
        builder = builder.with_window_icon(Some(icon));
    }
    #[cfg(target_os = "windows")]
    if let Some(icon) = load_icon(APP_ICON_PNG) {
        builder = builder.with_taskbar_icon(Some(icon));
    }
    let window = builder.build(&event_loop)?;

    let mut app = App::new(window, proxy, config, config_path, server, strings)?;
    app.window.set_visible(true);

    event_loop.run(move |event, _, control_flow| {
        if let Event::NewEvents(_) = event {
            *control_flow = ControlFlow::Wait;
        }
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                app.save_session();
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(size),
                ..
            } => {
                if size.width > 0 && size.height > 0 {
                    app.relayout();
                }
            }
            Event::WindowEvent {
                event: WindowEvent::ScaleFactorChanged { .. },
                ..
            } => app.relayout(),
            Event::UserEvent(user_event) => app.handle_user_event(user_event),
            _ => {}
        }
    })
}

fn load_icon(png: &[u8]) -> Option<Icon> {
    let image = match image::load_from_memory(png) {
        Ok(image) => image.to_rgba8(),
        Err(err) => {
            eprintln!("fulgens: failed to decode the window icon: {err}");
            return None;
        }
    };
    let (width, height) = image.dimensions();
    match Icon::from_rgba(image.into_raw(), width, height) {
        Ok(icon) => Some(icon),
        Err(err) => {
            eprintln!("fulgens: failed to build the window icon: {err}");
            None
        }
    }
}

/// Load config, writing defaults on first run. An invalid existing file is reported
/// on stderr and left untouched; defaults are used in memory instead.
fn load_config(path: &Path) -> Config {
    match Config::load(path) {
        Ok(config) => {
            if !path.exists()
                && let Err(err) = config.save(path)
            {
                eprintln!(
                    "fulgens: failed to write default config to {}: {err}",
                    path.display()
                );
            }
            config
        }
        Err(err) => {
            eprintln!("fulgens: ignoring invalid config {}: {err}", path.display());
            Config::default()
        }
    }
}

// ---------------------------------------------------------------------------
// URL handling
// ---------------------------------------------------------------------------

/// wry only applies its Windows custom-protocol workaround to `with_url`, not to
/// `load_url`, so callers rewrite `fulgens://` URLs themselves when targeting WebView2.
#[cfg(target_os = "windows")]
fn to_wry_url(url: &str) -> String {
    match url.strip_prefix("fulgens://") {
        Some(rest) => format!("http://fulgens.{rest}"),
        None => url.to_owned(),
    }
}

#[cfg(not(target_os = "windows"))]
fn to_wry_url(url: &str) -> String {
    url.to_owned()
}

/// Inverse of [`to_wry_url`] for URLs reported back by the WebView.
#[cfg(target_os = "windows")]
fn from_wry_url(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    for prefix in ["http://fulgens.", "https://fulgens."] {
        if !lower.starts_with(prefix) {
            continue;
        }
        let rest = &url[prefix.len()..];
        if rest.len() >= "localhost".len()
            && rest.as_bytes()[.."localhost".len()].eq_ignore_ascii_case(b"localhost")
        {
            let tail = &rest["localhost".len()..];
            if tail.is_empty() || tail.starts_with(['/', '?', '#', ':']) {
                return format!("fulgens://localhost{tail}");
            }
        }
    }
    url.to_owned()
}

#[cfg(not(target_os = "windows"))]
fn from_wry_url(url: &str) -> String {
    url.to_owned()
}

/// Only the bundled chrome document may load inside the chrome WebView.
fn is_chrome_url(url: &str) -> bool {
    match Url::parse(url) {
        Ok(parsed) => {
            parsed.scheme() == "fulgens"
                && parsed.host_str() == Some("localhost")
                && matches!(parsed.path(), "/" | "/index.html")
        }
        Err(_) => false,
    }
}

fn search_url(query: &str) -> String {
    let params = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("q", query)
        .finish();
    format!("{SEARCH_ENDPOINT}?{params}")
}

/// True when the input starts with a `scheme:` prefix that is not one of the
/// schemes we navigate to directly. `host:port` inputs are not schemes.
fn has_unknown_scheme(input: &str) -> bool {
    let Some((scheme, rest)) = input.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        return false;
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 {
        let after_port = &rest[digits..];
        if after_port.is_empty() || after_port.starts_with(['/', '?', '#']) {
            return false;
        }
    }
    true
}

/// Rewrites an `http://` URL to `https://` when HTTPS-only mode is enabled.
/// Every other scheme (including `fulgens://` and search URLs) passes through.
fn apply_https_only(url: &str, enabled: bool) -> String {
    if !enabled {
        return url.to_owned();
    }
    let Ok(mut parsed) = Url::parse(url) else {
        return url.to_owned();
    };
    if parsed.scheme() == "http" && parsed.set_scheme("https").is_ok() {
        parsed.to_string()
    } else {
        url.to_owned()
    }
}

/// Turn omnibox input into a URL to load, or `None` when there is nothing to do.
fn resolve_input(raw: &str) -> Option<String> {
    let input = raw.trim();
    if input.is_empty() {
        return None;
    }
    let lower = input.to_ascii_lowercase();
    for scheme in ["http://", "https://", "fulgens://", "about:", "file://"] {
        if lower.starts_with(scheme) {
            if input.len() > scheme.len()
                && let Ok(url) = Url::parse(input)
            {
                return Some(url.to_string());
            }
            return Some(search_url(input));
        }
    }
    if has_unknown_scheme(input) {
        return Some(search_url(input));
    }
    let looks_like_host = !input.chars().any(char::is_whitespace)
        && (input.contains('.')
            || input.contains(':')
            || lower.starts_with("localhost")
            || input.starts_with('['));
    if looks_like_host && let Ok(url) = Url::parse(&format!("https://{input}")) {
        return Some(url.to_string());
    }
    Some(search_url(input))
}

// ---------------------------------------------------------------------------
// Built-in pages (fulgens:// custom protocol)
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct ServeState {
    appearance: Appearance,
    locale: Locale,
}

/// Localized chrome strings keyed by Fluent key with `-` replaced by `_`.
#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
struct Strings(BTreeMap<String, String>);

impl Strings {
    fn new(locale: Locale) -> Self {
        let i18n = I18n::new(locale);
        let mut map = BTreeMap::new();
        for key in I18N_KEYS {
            map.insert(key.replace('-', "_"), i18n.t(key));
        }
        Self(map)
    }

    fn untitled(&self) -> &str {
        self.0
            .get("untitled")
            .map(String::as_str)
            .unwrap_or("Untitled")
    }
}

fn theme_css(appearance: &Appearance) -> String {
    let ThemeTokens {
        bg_base,
        surface_1,
        surface_2,
        border_subtle,
        text_1,
        text_2,
        accent,
        accent_hover,
        accent_pressed,
        success,
        warning,
        danger,
    } = appearance.theme.tokens();
    let color_scheme = match appearance.theme {
        ThemeName::Light => "light",
        ThemeName::Dark | ThemeName::Amoled => "dark",
    };
    // A custom accent derives its hover/pressed steps from the same color.
    let accent_vars = match appearance.accent.as_deref() {
        Some(custom) => format!(
            "--accent: {custom}; --accent-hover: color-mix(in srgb, {custom} 82%, white); --accent-pressed: color-mix(in srgb, {custom} 82%, black);"
        ),
        None => format!(
            "--accent: {accent}; --accent-hover: {accent_hover}; --accent-pressed: {accent_pressed};"
        ),
    };
    format!(
        ":root {{ color-scheme: {color_scheme}; --bg-base: {bg_base}; --surface-1: {surface_1}; --surface-2: {surface_2}; --border-subtle: {border_subtle}; --text-1: {text_1}; --text-2: {text_2}; {accent_vars} --success: {success}; --warning: {warning}; --danger: {danger}; }}\n"
    )
}

fn localize_html(template: &str, locale: Locale) -> String {
    let open_tag = format!("<html lang=\"{}\">", locale.code());
    template.replace("<html lang=\"en\">", &open_tag)
}

fn locale_json(locale: Locale) -> Vec<u8> {
    let i18n = I18n::new(locale);
    let mut map = serde_json::Map::new();
    for key in I18N_KEYS {
        map.insert(key.to_owned(), serde_json::Value::String(i18n.t(key)));
    }
    serde_json::to_vec(&map).unwrap_or_else(|_| b"{}".to_vec())
}

fn respond(
    content_type: &'static str,
    body: Cow<'static, [u8]>,
    csp: Option<&'static str>,
) -> Response<Cow<'static, [u8]>> {
    let mut response = Response::new(body);
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Some(policy) = csp {
        headers.insert(CONTENT_SECURITY_POLICY, HeaderValue::from_static(policy));
    }
    response
}

fn html_response(html: String) -> Response<Cow<'static, [u8]>> {
    respond(
        "text/html; charset=utf-8",
        Cow::Owned(html.into_bytes()),
        Some(CSP),
    )
}

fn static_response(
    content_type: &'static str,
    body: Cow<'static, [u8]>,
) -> Response<Cow<'static, [u8]>> {
    respond(content_type, body, None)
}

fn not_found() -> Response<Cow<'static, [u8]>> {
    let mut response = respond(
        "text/plain; charset=utf-8",
        Cow::Borrowed(&b"Not Found"[..]),
        None,
    );
    *response.status_mut() = StatusCode::NOT_FOUND;
    response
}

fn serve(state: &ServeState, path: &str) -> Response<Cow<'static, [u8]>> {
    match path {
        "/" | "/index.html" => html_response(localize_html(CHROME_TEMPLATE, state.locale)),
        "/start.html" => html_response(localize_html(START_TEMPLATE, state.locale)),
        "/theme.css" => static_response(
            "text/css; charset=utf-8",
            Cow::Owned(theme_css(&state.appearance).into_bytes()),
        ),
        "/app.css" => static_response("text/css; charset=utf-8", Cow::Borrowed(APP_CSS.as_bytes())),
        "/start.css" => static_response(
            "text/css; charset=utf-8",
            Cow::Borrowed(START_CSS.as_bytes()),
        ),
        "/app.js" => static_response(
            "text/javascript; charset=utf-8",
            Cow::Borrowed(APP_JS.as_bytes()),
        ),
        "/start.js" => static_response(
            "text/javascript; charset=utf-8",
            Cow::Borrowed(START_JS.as_bytes()),
        ),
        "/i18n.json" => static_response(
            "application/json; charset=utf-8",
            Cow::Owned(locale_json(state.locale)),
        ),
        "/fulgens-128.png" => static_response("image/png", Cow::Borrowed(LOGO_PNG)),
        _ => not_found(),
    }
}

fn serve_request(
    server: &Arc<Mutex<ServeState>>,
    request: &Request<Vec<u8>>,
) -> Response<Cow<'static, [u8]>> {
    let state = server
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    serve(&state, request.uri().path())
}

// ---------------------------------------------------------------------------
// Session persistence
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
struct SessionFile {
    #[serde(default)]
    active: usize,
    #[serde(default)]
    urls: Vec<String>,
}

fn is_restorable_url(url: &str) -> bool {
    if url.is_empty() || url.len() > MAX_URL_LEN {
        return false;
    }
    match Url::parse(url) {
        Ok(parsed) => match parsed.scheme() {
            "http" | "https" => parsed.host().is_some(),
            "fulgens" => parsed.host_str() == Some("localhost"),
            "about" => true,
            _ => false,
        },
        Err(_) => false,
    }
}

/// Parse `session.json`, keeping only restorable URLs (up to [`SESSION_MAX_TABS`])
/// and clamping the active index. Returns `None` when nothing can be restored.
fn parse_session(bytes: &[u8]) -> Option<(Vec<String>, usize)> {
    let file: SessionFile = serde_json::from_slice(bytes).ok()?;
    let urls: Vec<String> = file
        .urls
        .into_iter()
        .map(|url| url.trim().to_owned())
        .filter(|url| is_restorable_url(url))
        .take(SESSION_MAX_TABS)
        .collect();
    if urls.is_empty() {
        return None;
    }
    let active = file.active.min(urls.len() - 1);
    Some((urls, active))
}

fn load_session(path: &Path) -> (Vec<String>, usize) {
    let fallback = || (vec![START_URL.to_owned()], 0);
    match fs::read(path) {
        Ok(bytes) => match parse_session(&bytes) {
            Some(session) => session,
            None => {
                eprintln!(
                    "fulgens: session file {} has no restorable tabs; starting fresh",
                    path.display()
                );
                fallback()
            }
        },
        Err(err) if err.kind() == io::ErrorKind::NotFound => fallback(),
        Err(err) => {
            eprintln!(
                "fulgens: failed to read session file {}: {err}; starting fresh",
                path.display()
            );
            fallback()
        }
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

fn write_session_file(path: &Path, session: &SessionFile) -> io::Result<()> {
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let bytes = serde_json::to_vec(session).map_err(io::Error::other)?;
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, &bytes)?;
    if let Err(err) = replace_file(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Library, download, and panel helpers
// ---------------------------------------------------------------------------

/// A saved bookmark or history entry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct LinkEntry {
    #[serde(default)]
    url: String,
    #[serde(default)]
    title: String,
}

/// On-disk shape of `<data>/library.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct LibraryFile {
    #[serde(default)]
    bookmarks: Vec<LinkEntry>,
    #[serde(default)]
    history: Vec<LinkEntry>,
}

/// Which overlay panel the chrome WebView shows; `None` is the regular bar layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Panel {
    #[default]
    None,
    Shields,
    Downloads,
    Library,
    Settings,
}

/// Shields state exposed to the chrome UI.
#[derive(Serialize)]
struct ShieldsView {
    host: String,
    level: ShieldLevel,
    blocked: u64,
    lists: usize,
    updated: Option<u64>,
    refreshing: bool,
}

/// Download entry exposed to the chrome UI.
#[derive(Serialize)]
struct DownloadView {
    id: String,
    file_name: String,
    url: String,
    state: &'static str,
    downloaded: u64,
    total: Option<u64>,
    bytes_per_sec: u64,
    connections: u8,
    error: String,
}

impl DownloadView {
    fn from_snapshot(snapshot: &DownloadSnapshot) -> Self {
        Self {
            id: snapshot.id.clone(),
            file_name: snapshot.file_name.clone(),
            url: snapshot.url.clone(),
            state: download_state_label(snapshot.state),
            downloaded: snapshot.downloaded,
            total: snapshot.total,
            bytes_per_sec: snapshot.bytes_per_sec,
            connections: snapshot.connections,
            error: snapshot.error.clone().unwrap_or_default(),
        }
    }
}

/// Maps the engine's lifecycle states onto the six UI states.
fn download_state_label(state: DownloadStatus) -> &'static str {
    match state {
        DownloadStatus::Queued => "queued",
        DownloadStatus::Probing | DownloadStatus::Downloading => "running",
        DownloadStatus::Paused => "paused",
        DownloadStatus::Completed => "completed",
        DownloadStatus::Failed => "failed",
    }
}

fn is_web_url(url: &str) -> bool {
    if url.is_empty() || url.len() > MAX_URL_LEN {
        return false;
    }
    match Url::parse(url) {
        Ok(parsed) => matches!(parsed.scheme(), "http" | "https") && parsed.host().is_some(),
        Err(_) => false,
    }
}

fn web_host(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    parsed.host_str().map(|host| host.to_ascii_lowercase())
}

/// Only explicit http(s) URLs are accepted from the downloads panel.
fn parse_download_url(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_URL_LEN {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return None;
    }
    let parsed = Url::parse(trimmed).ok()?;
    is_web_url(parsed.as_str()).then(|| parsed.to_string())
}

fn clean_links(entries: Vec<LinkEntry>, limit: usize) -> Vec<LinkEntry> {
    let mut seen = HashSet::new();
    let mut cleaned = Vec::new();
    for mut entry in entries {
        entry.url = entry.url.trim().to_owned();
        entry.title = entry.title.trim().to_owned();
        if !is_restorable_url(&entry.url) || !seen.insert(entry.url.clone()) {
            continue;
        }
        cleaned.push(entry);
        if cleaned.len() >= limit {
            break;
        }
    }
    cleaned
}

fn load_library_file(path: &Path) -> LibraryFile {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return LibraryFile::default(),
        Err(err) => {
            eprintln!(
                "fulgens: failed to read library {}: {err}; starting empty",
                path.display()
            );
            return LibraryFile::default();
        }
    };
    let library: LibraryFile = match serde_json::from_slice(&bytes) {
        Ok(library) => library,
        Err(err) => {
            eprintln!(
                "fulgens: ignoring invalid library {}: {err}",
                path.display()
            );
            return LibraryFile::default();
        }
    };
    LibraryFile {
        bookmarks: clean_links(library.bookmarks, LIBRARY_MAX_ENTRIES),
        history: clean_links(library.history, LIBRARY_MAX_ENTRIES),
    }
}

fn write_library_file(path: &Path, library: &LibraryFile) -> io::Result<()> {
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let bytes = serde_json::to_vec(library).map_err(io::Error::other)?;
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, &bytes)?;
    if let Err(err) = replace_file(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}

/// Records a page visit, moving an existing entry to the front. Returns whether
/// anything changed.
fn push_history_entry(history: &mut Vec<LinkEntry>, url: &str, title: &str) -> bool {
    if !is_web_url(url) {
        return false;
    }
    let title = title.trim();
    if let Some(front) = history.first()
        && front.url == url
        && (title.is_empty() || front.title == title)
    {
        return false;
    }
    let mut entry = match history.iter().position(|entry| entry.url == url) {
        Some(index) => history.remove(index),
        None => LinkEntry {
            url: url.to_owned(),
            title: String::new(),
        },
    };
    if !title.is_empty() {
        entry.title = title.to_owned();
    }
    history.insert(0, entry);
    history.truncate(LIBRARY_MAX_ENTRIES);
    true
}

/// Records a closed tab at the front of the stack, skipping chrome documents and
/// URLs that could not be restored. Returns whether the stack changed.
fn push_closed_tab(closed: &mut Vec<LinkEntry>, url: &str, title: &str) -> bool {
    if !is_restorable_url(url) || is_chrome_url(url) {
        return false;
    }
    if closed.first().is_some_and(|front| front.url == url) {
        return false;
    }
    closed.insert(
        0,
        LinkEntry {
            url: url.to_owned(),
            title: title.trim().to_owned(),
        },
    );
    closed.truncate(CLOSED_TAB_MAX);
    true
}

/// JS snippet that asks the page's `window.find` to highlight the next or
/// previous match; empty text clears the current selection.
fn find_in_page_script(text: &str, forward: bool) -> String {
    let json = serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_owned());
    if text.is_empty() {
        return format!(
            "(function(){{var t={json};if(window.getSelection){{window.getSelection().removeAllRanges();}}}})();"
        );
    }
    let backward = !forward;
    format!(
        "(function(){{var t={json};if(typeof window.find==='function'){{window.find(t,false,{backward},true,false,true,false);}}}})();"
    )
}

/// JS IIFE that toggles a distraction-free reader overlay on the active page.
fn reader_mode_script() -> String {
    r##"(function(){try{var d=document,r=d.documentElement;var rm=function(o){var k=o.__fKey;if(k)d.removeEventListener('keydown',k,true);if(o.parentNode)o.parentNode.removeChild(o);var s=d.getElementById('__fulgens_reader_style');if(s&&s.parentNode)s.parentNode.removeChild(s);r.style.overflow=o.__fPrev||'';};var old=d.getElementById('__fulgens_reader');if(old){rm(old);return;}var src=d.querySelector('article')||d.querySelector('main')||d.body;if(!src||!d.body)return;var c=src.cloneNode(true);var junk=c.querySelectorAll('script,style,noscript,nav,aside,footer,header,form,iframe,svg,button,canvas,video,audio');for(var i=0;i<junk.length;i++)junk[i].parentNode.removeChild(junk[i]);var els=c.querySelectorAll('*');for(i=0;i<els.length;i++){var at=els[i].attributes;for(var j=at.length-1;j>=0;j--){var nm=at[j].name.toLowerCase();var vl=(at[j].value||'').replace(/[\s\u0000-\u001f]+/g,'').toLowerCase();if(nm.slice(0,2)==='on'||((nm==='href'||nm==='src'||nm==='xlink:href'||nm==='action'||nm==='formaction')&&vl.slice(0,11)==='javascript:'))els[i].removeAttribute(at[j].name);}}var html=c.innerHTML;if(!html||!html.replace(/\s+/g,''))html=String(c.textContent||'').replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;').replace(/\r?\n/g,'<br>');var title=(d.title||'').trim();var st=d.createElement('style');st.id='__fulgens_reader_style';st.textContent="#__fulgens_reader{position:fixed;top:0;right:0;bottom:0;left:0;z-index:2147483647;overflow-y:auto;background:#f7f4ee;color:#1c1c1c;font-family:Georgia,Cambria,'Times New Roman',serif;font-size:18px;line-height:1.7;text-align:left;-webkit-font-smoothing:auto}#__fulgens_reader *{box-sizing:border-box;max-width:100%}#__fulgens_reader .__f_card{max-width:680px;margin:0 auto;padding:32px 24px 72px;background:#f7f4ee;color:#1c1c1c}#__fulgens_reader .__f_head{display:flex;align-items:flex-start;justify-content:space-between;gap:16px;margin:0 0 24px;padding-bottom:16px;border-bottom:1px solid #d9d2c5}#__fulgens_reader .__f_title{margin:0;color:#1c1c1c;font-size:28px;font-weight:700;line-height:1.25}#__fulgens_reader .__f_exit{flex:0 0 auto;min-height:36px;padding:0 14px;border:1px solid #b9b0a0;border-radius:8px;background:#fff;color:#1c1c1c;font-family:inherit;font-size:15px;line-height:1;cursor:pointer}#__fulgens_reader .__f_exit:hover{background:#ece6da}#__fulgens_reader .__f_exit:focus-visible{outline:2px solid #1c1c1c;outline-offset:2px}#__fulgens_reader .__f_body{color:#1c1c1c;font-size:18px;line-height:1.7;overflow-wrap:break-word;user-select:text}#__fulgens_reader .__f_body h1,#__fulgens_reader .__f_body h2,#__fulgens_reader .__f_body h3,#__fulgens_reader .__f_body h4{color:#1c1c1c;line-height:1.3}#__fulgens_reader .__f_body img,#__fulgens_reader .__f_body video{max-width:100%;height:auto}#__fulgens_reader .__f_body a{color:#8a3b12;text-decoration:underline}#__fulgens_reader .__f_body pre,#__fulgens_reader .__f_body code{font-family:ui-monospace,Consolas,monospace;font-size:.9em;white-space:pre-wrap}#__fulgens_reader .__f_body pre{padding:12px;border-radius:8px;background:#ece6da;overflow-x:auto}#__fulgens_reader .__f_body blockquote{margin:1em 0;padding-left:1em;border-left:3px solid #b9b0a0;color:#4a453d}#__fulgens_reader .__f_body table{width:100%;border-collapse:collapse}#__fulgens_reader .__f_body td,#__fulgens_reader .__f_body th{padding:4px 8px;border:1px solid #d9d2c5}";(d.head||r).appendChild(st);var o=d.createElement('div');o.id='__fulgens_reader';o.setAttribute('role','document');o.setAttribute('aria-label',title||'Reader');o.__fPrev=r.style.overflow;var card=d.createElement('div');card.className='__f_card';var head=d.createElement('div');head.className='__f_head';var h=d.createElement('h1');h.className='__f_title';h.textContent=title||'Reader';var btn=d.createElement('button');btn.type='button';btn.className='__f_exit';btn.textContent='Exit';head.appendChild(h);head.appendChild(btn);var body=d.createElement('div');body.className='__f_body';body.innerHTML=html;card.appendChild(head);card.appendChild(body);o.appendChild(card);var close=function(){rm(o);};var key=function(e){if(e.key==='Escape'||e.keyCode===27){e.preventDefault();e.stopPropagation();close();}};o.__fKey=key;btn.addEventListener('click',close);d.addEventListener('keydown',key,true);r.style.overflow='hidden';d.body.appendChild(o);btn.focus();}catch(e){}})();"##.to_owned()
}

/// Adds or removes a bookmark. `fallback_title` is used when the caller sends
/// an empty title. Returns whether the list changed.
fn toggle_bookmark_entry(
    bookmarks: &mut Vec<LinkEntry>,
    url: &str,
    title: &str,
    fallback_title: &str,
) -> bool {
    let url = url.trim();
    if !is_web_url(url) {
        return false;
    }
    if let Some(index) = bookmarks.iter().position(|entry| entry.url == url) {
        bookmarks.remove(index);
        return true;
    }
    let title = title.trim();
    let title = if title.is_empty() {
        fallback_title.trim()
    } else {
        title
    };
    bookmarks.insert(
        0,
        LinkEntry {
            url: url.to_owned(),
            title: title.to_owned(),
        },
    );
    bookmarks.truncate(LIBRARY_MAX_ENTRIES);
    true
}

fn remove_bookmark_entry(bookmarks: &mut Vec<LinkEntry>, url: &str) -> bool {
    let before = bookmarks.len();
    bookmarks.retain(|entry| entry.url != url);
    bookmarks.len() != before
}

/// Propagates a freshly reported page title to matching bookmarks/history rows.
fn apply_library_title(
    bookmarks: &mut [LinkEntry],
    history: &mut [LinkEntry],
    url: &str,
    title: &str,
) -> bool {
    let title = title.trim();
    if title.is_empty() || !is_web_url(url) {
        return false;
    }
    let mut changed = false;
    for entry in bookmarks.iter_mut().chain(history.iter_mut()) {
        if entry.url == url && entry.title != title {
            entry.title = title.to_owned();
            changed = true;
        }
    }
    changed
}

/// Builds the script that injects cosmetic-filter CSS and scriptlets into a
/// page. Returns `None` when there is nothing to inject.
fn cosmetic_script(resources: &CosmeticResult) -> Option<String> {
    let css = fulgens_shields::cosmetic_css(resources);
    let scriptlet = resources.injected_script.trim();
    if css.is_empty() && scriptlet.is_empty() {
        return None;
    }
    let mut script = String::new();
    if !css.is_empty() {
        let css_json = serde_json::to_string(&css).ok()?;
        script.push_str(
            "(function(){var s=document.getElementById('__fulgens_cosmetic');if(!s){s=document.createElement('style');s.id='__fulgens_cosmetic';(document.head||document.documentElement).appendChild(s);}s.textContent=",
        );
        script.push_str(&css_json);
        script.push_str(";})();");
    }
    if !scriptlet.is_empty() {
        script.push_str("try{");
        script.push_str(scriptlet);
        script.push_str("}catch(e){}");
    }
    Some(script)
}

// ---------------------------------------------------------------------------
// Events, tabs, and the app state
// ---------------------------------------------------------------------------

enum UserEvent {
    ChromeIpc(String),
    TabNav {
        id: u64,
        url: String,
    },
    TabTitle {
        id: u64,
        title: String,
    },
    TabLoad {
        id: u64,
        event: PageLoadEvent,
        url: String,
    },
    /// Fired periodically by the background thread while a download is active.
    DownloadsTick,
    /// Sent by the shields refresh worker with the rebuilt runtime.
    ShieldsRefreshed(Box<ShieldsRuntime>),
    /// Periodic timer; refreshes lists only when they are stale.
    ShieldsTimer,
    /// Sent by a tab's zapper overlay with the chosen CSS selector.
    ZapperPick {
        id: u64,
        selector: String,
    },
    /// Sent by the WebView2 request guard when a request is blocked.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    ShieldsBlocked,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum ChromeCommand {
    Ready,
    NewTab,
    CloseTab {
        id: u64,
    },
    ActivateTab {
        id: u64,
    },
    Navigate {
        input: String,
    },
    Back,
    Forward,
    Reload,
    CycleTheme,
    SetPanel {
        panel: Panel,
    },
    SetShieldLevel {
        host: String,
        level: ShieldLevel,
    },
    RefreshShields,
    DownloadAdd {
        url: String,
        #[serde(default)]
        connections: Option<u8>,
    },
    SetSpeedLimit {
        kbps: u32,
    },
    OpenDownloadsDir,
    DownloadAction {
        id: String,
        action: String,
    },
    SetTheme {
        theme: String,
    },
    SetAccent {
        accent: String,
    },
    SetDensity {
        density: String,
    },
    SetUiScale {
        scale: u16,
    },
    SetTabStyle {
        style: String,
    },
    SetMonochromeIcons {
        enabled: bool,
    },
    SetReduceMotion {
        enabled: bool,
    },
    SetHttpsOnly {
        enabled: bool,
    },
    SetVerticalTabs {
        enabled: bool,
    },
    SetSplitView {
        enabled: bool,
    },
    ReaderMode,
    Zoom {
        action: String,
    },
    Print,
    Devtools,
    SleepTab,
    ClearData,
    ToggleBookmark {
        url: String,
        title: String,
    },
    RemoveBookmark {
        url: String,
    },
    ClearHistory,
    ReopenTab,
    FindInPage {
        text: String,
        #[serde(default = "default_true")]
        forward: bool,
    },
    StartZapper,
    SetModEnabled {
        id: String,
        enabled: bool,
    },
}

fn default_true() -> bool {
    true
}

struct Tab {
    id: u64,
    /// Empty until the page reports a non-empty document title.
    title: String,
    url: String,
    loading: bool,
    zoom: f64,
    webview: WebView,
}

#[derive(Serialize)]
struct TabSnapshot {
    id: u64,
    title: String,
    url: String,
    loading: bool,
    active: bool,
    can_back: bool,
    can_forward: bool,
}

#[derive(Serialize)]
struct Snapshot<'a> {
    tabs: Vec<TabSnapshot>,
    active_id: Option<u64>,
    theme: ThemeName,
    accent: Option<&'a str>,
    density: Density,
    ui_scale: u16,
    tab_style: TabStyle,
    monochrome_icons: bool,
    reduce_motion: bool,
    https_only: bool,
    vertical_tabs: bool,
    split_view: bool,
    strings: &'a Strings,
    panel: Panel,
    shields: ShieldsView,
    mods: Vec<mods::ModView>,
    downloads: Vec<DownloadView>,
    speed_limit_kbps: u32,
    bookmarks: &'a [LinkEntry],
    history: &'a [LinkEntry],
    closed: &'a [LinkEntry],
    version: &'static str,
}

struct App {
    window: Window,
    chrome: WebView,
    tabs: Vec<Tab>,
    active: Option<u64>,
    next_id: u64,
    theme: ThemeName,
    strings: Strings,
    config: Config,
    config_path: PathBuf,
    session_path: PathBuf,
    library_path: PathBuf,
    bookmarks: Vec<LinkEntry>,
    history: Vec<LinkEntry>,
    /// Recently closed tabs, newest first; session restore never loads these.
    closed_tabs: Vec<LinkEntry>,
    panel: Panel,
    shields: Arc<Mutex<ShieldsRuntime>>,
    refreshing_shields: bool,
    mods: mods::ModsRuntime,
    /// Throttles snapshot pushes triggered by blocked requests.
    last_shields_notice: Instant,
    data_dir: PathBuf,
    downloads: DownloadEngine,
    downloads_dir: PathBuf,
    /// Ids the user dismissed from the downloads panel; the engine keeps them.
    removed_downloads: HashSet<String>,
    tick_active: Arc<AtomicBool>,
    server: Arc<Mutex<ServeState>>,
    proxy: EventLoopProxy<UserEvent>,
}

fn window_logical_size(window: &Window) -> Option<(f64, f64)> {
    let size = window.inner_size().to_logical::<f64>(window.scale_factor());
    (size.width > 0.0 && size.height > 0.0).then_some((size.width, size.height))
}

fn rect_at(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(x, y).into(),
        size: WryLogicalSize::new(width, height).into(),
    }
}

/// Resolves the TurboDL destination directory. Relative configured paths are
/// anchored at the Fulgens data dir; no directory means `<data>/downloads`.
fn resolve_downloads_dir(data_dir: &Path, configured: Option<&Path>) -> PathBuf {
    match configured {
        Some(dir) if dir.is_absolute() => dir.to_path_buf(),
        Some(dir) if !dir.as_os_str().is_empty() => data_dir.join(dir),
        _ => data_dir.join("downloads"),
    }
}

/// Chrome WebView and page content rects for a window of `width` x `height`.
/// Vertical tabs put the chrome in a full-height left sidebar; otherwise it is a
/// top bar above the content. `ui_scale` (percent) grows the chrome to match the
/// CSS zoom applied by the chrome page.
fn layout_rects(width: f64, height: f64, vertical_tabs: bool, ui_scale: u16) -> (Rect, Rect) {
    let scale = f64::from(ui_scale) / 100.0;
    if vertical_tabs {
        let sidebar = (VERTICAL_CHROME_WIDTH * scale).min(width * 0.5).max(0.0);
        (
            rect_at(0.0, 0.0, sidebar, height),
            rect_at(sidebar, 0.0, (width - sidebar).max(0.0), height),
        )
    } else {
        let chrome_height = CHROME_HEIGHT * scale;
        (
            rect_at(0.0, 0.0, width, chrome_height),
            rect_at(0.0, chrome_height, width, (height - chrome_height).max(0.0)),
        )
    }
}

/// Splits the content area into active (left) and companion (right) panes,
/// separated by [`SPLIT_GAP`].
fn split_content_rects(content: Rect) -> (Rect, Rect) {
    let position = content.position.to_logical::<f64>(1.0);
    let size = content.size.to_logical::<f64>(1.0);
    let gap = SPLIT_GAP.min(size.width);
    let left_width = ((size.width - gap) / 2.0).max(0.0);
    let right_x = position.x + left_width + gap;
    let right_width = (size.width - left_width - gap).max(0.0);
    (
        rect_at(position.x, position.y, left_width, size.height),
        rect_at(right_x, position.y, right_width, size.height),
    )
}

/// Tab indices for `(active, companion)` in split view. The companion is the tab
/// right after the active one, wrapping to the first tab. `None` when split view
/// is off or fewer than two tabs exist.
fn split_pair(ids: &[u64], active: Option<u64>, split_view: bool) -> Option<(usize, usize)> {
    if !split_view || ids.len() < 2 {
        return None;
    }
    let active_index = active.and_then(|id| ids.iter().position(|&tab| tab == id))?;
    Some((active_index, (active_index + 1) % ids.len()))
}

fn build_chrome(
    window: &Window,
    proxy: EventLoopProxy<UserEvent>,
    server: Arc<Mutex<ServeState>>,
    vertical_tabs: bool,
    ui_scale: u16,
) -> Result<WebView, wry::Error> {
    let (width, height) = window_logical_size(window).unwrap_or((INITIAL_WIDTH, INITIAL_HEIGHT));
    WebViewBuilder::new()
        .with_url(to_wry_url(CHROME_URL))
        .with_bounds(layout_rects(width, height, vertical_tabs, ui_scale).0)
        .with_visible(true)
        .with_custom_protocol("fulgens".into(), move |_webview_id, request| {
            serve_request(&server, &request)
        })
        .with_ipc_handler(move |request: Request<String>| {
            let _ = proxy.send_event(UserEvent::ChromeIpc(request.into_body()));
        })
        .with_navigation_handler(|raw| is_chrome_url(&from_wry_url(&raw)))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .build_as_child(window)
}

fn is_youtube_host(host: &str) -> bool {
    host == "youtube.com" || host.ends_with(".youtube.com") || host == "youtu.be"
}

/// Initialization script injected before page scripts run: YouTube adblock on
/// YouTube hosts, cosmetic filters, and rewritten web mods.
fn tab_init_script(url: &str, shields: &ShieldsRuntime, mods: &mods::ModsRuntime) -> String {
    let mut script = String::new();
    if !is_web_url(url) {
        return script;
    }
    if web_host(url).is_some_and(|host| is_youtube_host(&host)) {
        script.push_str(YOUTUBE_ADBLOCK_SCRIPT);
        script.push('\n');
    }
    if let Some(cosmetic) = cosmetic_script(&shields.cosmetic_resources(url)) {
        script.push_str(&cosmetic);
        script.push('\n');
    }
    script.push_str(&mods.script_for_url(url));
    script
}

#[allow(clippy::too_many_arguments)]
fn build_tab(
    window: &Window,
    id: u64,
    url: &str,
    bounds: Rect,
    visible: bool,
    init_script: String,
    proxy: EventLoopProxy<UserEvent>,
    server: Arc<Mutex<ServeState>>,
    shields: Arc<Mutex<ShieldsRuntime>>,
) -> Result<WebView, wry::Error> {
    let page_url = Arc::new(Mutex::new(url.to_owned()));
    let nav_page_url = Arc::clone(&page_url);
    let nav_proxy = proxy.clone();
    let block_proxy = proxy.clone();
    let title_proxy = proxy.clone();
    let ipc_proxy = proxy.clone();
    let load_proxy = proxy;
    let mut builder = WebViewBuilder::new()
        .with_bounds(bounds)
        .with_visible(visible)
        .with_custom_protocol("fulgens".into(), move |_webview_id, request| {
            serve_request(&server, &request)
        })
        .with_ipc_handler(move |request: Request<String>| {
            let body = request.into_body();
            if let Some(selector) = body.strip_prefix("fulgens-zap:")
                && !selector.is_empty()
            {
                let _ = ipc_proxy.send_event(UserEvent::ZapperPick {
                    id,
                    selector: selector.to_owned(),
                });
            }
        })
        .with_navigation_handler(move |raw| {
            let url = from_wry_url(&raw);
            if !url.is_empty()
                && let Ok(mut current) = nav_page_url.lock()
            {
                *current = url.clone();
            }
            let _ = nav_proxy.send_event(UserEvent::TabNav { id, url });
            true
        })
        .with_document_title_changed_handler(move |title| {
            let _ = title_proxy.send_event(UserEvent::TabTitle { id, title });
        })
        .with_on_page_load_handler(move |event, raw| {
            let _ = load_proxy.send_event(UserEvent::TabLoad {
                id,
                event,
                url: from_wry_url(&raw),
            });
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny);
    if !init_script.is_empty() {
        builder = builder.with_initialization_script(init_script);
    }
    let webview = builder.build_as_child(window)?;
    // Install the request guard before the first navigation so the initial
    // document request is filtered too.
    #[cfg(target_os = "windows")]
    intercept::install_request_guard(&webview, shields, page_url, move || {
        let _ = block_proxy.send_event(UserEvent::ShieldsBlocked);
    });
    #[cfg(not(target_os = "windows"))]
    let _ = (&page_url, &shields, &block_proxy);
    if let Err(err) = webview.load_url(&to_wry_url(url)) {
        eprintln!("fulgens: failed to start navigation to {url}: {err}");
    }
    Ok(webview)
}

impl App {
    fn new(
        window: Window,
        proxy: EventLoopProxy<UserEvent>,
        config: Config,
        config_path: PathBuf,
        server: Arc<Mutex<ServeState>>,
        strings: Strings,
    ) -> Result<Self, wry::Error> {
        let theme = config.appearance.theme;
        let vertical_tabs = config.tabs.vertical_tabs;
        let ui_scale = config.appearance.ui_scale;
        let chrome = build_chrome(
            &window,
            proxy.clone(),
            Arc::clone(&server),
            vertical_tabs,
            ui_scale,
        )?;
        let data_dir = paths::data_dir();
        let session_path = data_dir.join("session.json");
        let library_path = data_dir.join("library.json");
        let library = load_library_file(&library_path);
        let downloads_dir = resolve_downloads_dir(&data_dir, config.downloads.directory.as_deref());
        let downloads = DownloadEngine::new(paths::downloads_journal_dir());
        if config.downloads.speed_limit_kbps > 0 {
            downloads.set_speed_limit(u64::from(config.downloads.speed_limit_kbps) * 1024);
        }
        let shields = Arc::new(Mutex::new(ShieldsRuntime::new(data_dir.clone())));
        let mods = mods::ModsRuntime::load(&data_dir);
        let tick_active = Arc::new(AtomicBool::new(false));
        {
            let proxy = proxy.clone();
            let tick_active = Arc::clone(&tick_active);
            thread::spawn(move || {
                loop {
                    thread::sleep(DOWNLOAD_TICK);
                    if !tick_active.load(Ordering::Relaxed) {
                        continue;
                    }
                    if proxy.send_event(UserEvent::DownloadsTick).is_err() {
                        break;
                    }
                }
            });
        }
        {
            let proxy = proxy.clone();
            thread::spawn(move || {
                loop {
                    thread::sleep(SHIELDS_TIMER_INTERVAL);
                    if proxy.send_event(UserEvent::ShieldsTimer).is_err() {
                        break;
                    }
                }
            });
        }
        let mut app = Self {
            window,
            chrome,
            tabs: Vec::new(),
            active: None,
            next_id: 1,
            theme,
            strings,
            config,
            config_path,
            session_path,
            library_path,
            bookmarks: library.bookmarks,
            history: library.history,
            closed_tabs: Vec::new(),
            panel: Panel::None,
            shields,
            refreshing_shields: false,
            mods,
            last_shields_notice: Instant::now(),
            data_dir,
            downloads,
            downloads_dir,
            removed_downloads: HashSet::new(),
            tick_active,
            server,
            proxy,
        };
        let needs_refresh = app
            .shields_lock()
            .needs_refresh(fulgens_shields::DEFAULT_REFRESH_AGE_SECS);
        app.relayout();
        let (urls, active_index) = load_session(&app.session_path);
        app.restore_tabs(&urls, active_index)?;
        if needs_refresh {
            app.refresh_shields();
        }
        Ok(app)
    }

    fn restore_tabs(&mut self, urls: &[String], active_index: usize) -> Result<(), wry::Error> {
        let mut ids = Vec::with_capacity(urls.len());
        for url in urls {
            match self.create_tab(url, false) {
                Ok(id) => ids.push(id),
                Err(err) => eprintln!("fulgens: failed to restore tab for {url}: {err}"),
            }
        }
        if ids.is_empty() {
            let id = self.create_tab(START_URL, false)?;
            ids.push(id);
        }
        if let Some(id) = ids
            .get(active_index)
            .copied()
            .or_else(|| ids.first().copied())
        {
            self.activate(id);
        }
        Ok(())
    }

    fn active_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|tab| Some(tab.id) == self.active)
    }

    fn tab_mut(&mut self, id: u64) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    fn shields_lock(&self) -> MutexGuard<'_, ShieldsRuntime> {
        self.shields
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn relayout(&self) {
        let Some((width, height)) = window_logical_size(&self.window) else {
            return;
        };
        let (chrome_rect, _) = layout_rects(
            width,
            height,
            self.config.tabs.vertical_tabs,
            self.config.appearance.ui_scale,
        );
        let chrome_bounds = if self.panel == Panel::None {
            chrome_rect
        } else {
            rect_at(0.0, 0.0, width, height)
        };
        if let Err(err) = self.chrome.set_bounds(chrome_bounds) {
            eprintln!("fulgens: failed to resize the chrome WebView: {err}");
        }
        self.sync_tab_visibility(width, height);
    }

    /// Shows the active tab, plus its companion when split view is on, while no
    /// overlay panel covers the content. Every other tab is hidden.
    fn sync_tab_visibility(&self, width: f64, height: f64) {
        let Some(active_id) = self.active else {
            return;
        };
        let (_, content) = layout_rects(
            width,
            height,
            self.config.tabs.vertical_tabs,
            self.config.appearance.ui_scale,
        );
        let ids: Vec<u64> = self.tabs.iter().map(|tab| tab.id).collect();
        let pair = split_pair(&ids, self.active, self.config.tabs.split_view);
        let split_rects = pair.map(|_| split_content_rects(content));
        for (index, tab) in self.tabs.iter().enumerate() {
            let bounds = match pair {
                Some((active_index, _)) if index == active_index => {
                    split_rects.map(|(left, _)| left)
                }
                Some((_, companion_index)) if index == companion_index => {
                    split_rects.map(|(_, right)| right)
                }
                _ if tab.id == active_id => Some(content),
                _ => None,
            };
            let visible = bounds.is_some() && self.panel == Panel::None;
            if let Err(err) = tab.webview.set_visible(visible) {
                eprintln!(
                    "fulgens: failed to toggle visibility of tab {}: {err}",
                    tab.id
                );
            }
            if let Some(bounds) = bounds
                && let Err(err) = tab.webview.set_bounds(bounds)
            {
                eprintln!("fulgens: failed to resize tab {}: {err}", tab.id);
            }
        }
    }

    fn activate(&mut self, id: u64) {
        if !self.tabs.iter().any(|tab| tab.id == id) {
            return;
        }
        self.active = Some(id);
        self.relayout();
        if self.panel == Panel::None
            && let Some(tab) = self.active_tab()
            && let Err(err) = tab.webview.focus()
        {
            eprintln!("fulgens: failed to focus tab {}: {err}", tab.id);
        }
    }

    fn create_tab(&mut self, url: &str, visible: bool) -> Result<u64, wry::Error> {
        let id = self.next_id;
        let url = apply_https_only(url, self.config.privacy.https_only);
        let bounds = window_logical_size(&self.window)
            .map(|(width, height)| {
                layout_rects(
                    width,
                    height,
                    self.config.tabs.vertical_tabs,
                    self.config.appearance.ui_scale,
                )
                .1
            })
            .unwrap_or_default();
        let init_script = {
            let shields = self.shields_lock();
            tab_init_script(&url, &shields, &self.mods)
        };
        let webview = build_tab(
            &self.window,
            id,
            &url,
            bounds,
            visible,
            init_script,
            self.proxy.clone(),
            Arc::clone(&self.server),
            Arc::clone(&self.shields),
        )?;
        self.next_id += 1;
        self.tabs.push(Tab {
            id,
            title: String::new(),
            url,
            loading: true,
            zoom: 1.0,
            webview,
        });
        Ok(id)
    }

    fn open_new_tab(&mut self) -> Result<(), wry::Error> {
        let id = self.create_tab(START_URL, false)?;
        self.panel = Panel::None;
        self.activate(id);
        // Hand focus back to the chrome so the start page's omnibox takes input right away.
        if let Err(err) = self.chrome.focus() {
            eprintln!("fulgens: failed to focus the chrome WebView: {err}");
        }
        self.save_session();
        self.push_snapshot();
        Ok(())
    }

    fn reopen_closed_tab(&mut self) {
        let entry = loop {
            if self.closed_tabs.is_empty() {
                return;
            }
            let entry = self.closed_tabs.remove(0);
            if is_restorable_url(&entry.url) && !is_chrome_url(&entry.url) {
                break entry;
            }
        };
        let id = match self.create_tab(&entry.url, false) {
            Ok(id) => id,
            Err(err) => {
                eprintln!("fulgens: failed to reopen {}: {err}", entry.url);
                return;
            }
        };
        self.panel = Panel::None;
        self.activate(id);
        self.save_session();
        self.push_snapshot();
    }

    fn close_tab(&mut self, id: u64) {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        let was_active = self.active == Some(id);
        if let Some(tab) = self.tabs.get(index) {
            push_closed_tab(&mut self.closed_tabs, &tab.url, &tab.title);
        }
        let tab = self.tabs.remove(index);
        let _ = tab.webview.set_visible(false);
        drop(tab);
        if was_active {
            self.active = None;
            let neighbor = self
                .tabs
                .get(index)
                .or_else(|| self.tabs.last())
                .map(|tab| tab.id);
            match neighbor {
                Some(next_id) => self.activate(next_id),
                None => match self.create_tab(START_URL, false) {
                    Ok(new_id) => self.activate(new_id),
                    Err(err) => eprintln!("fulgens: failed to create a replacement tab: {err}"),
                },
            }
        } else {
            // Closing the split-view companion promotes the next tab into its pane.
            self.relayout();
        }
        self.save_session();
        self.push_snapshot();
    }

    fn navigate(&mut self, input: &str) {
        let https_only = self.config.privacy.https_only;
        let Some(url) = resolve_input(input).map(|url| apply_https_only(&url, https_only)) else {
            return;
        };
        let Some(active_id) = self.active else {
            return;
        };
        let Some(tab) = self.tab_mut(active_id) else {
            return;
        };
        if let Err(err) = tab.webview.load_url(&to_wry_url(&url)) {
            eprintln!("fulgens: failed to navigate tab {} to {url}: {err}", tab.id);
            return;
        }
        tab.url = url.clone();
        tab.loading = true;
        if let Err(err) = tab.webview.focus() {
            eprintln!("fulgens: failed to focus tab {}: {err}", tab.id);
        }
        self.panel = Panel::None;
        self.relayout();
        self.record_history(&url, "");
        self.save_session();
        self.push_snapshot();
    }

    fn webview_command(&self, name: &str, action: fn(&WebView) -> Result<(), wry::Error>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        if let Err(err) = action(&tab.webview) {
            eprintln!("fulgens: {name} failed for tab {}: {err}", tab.id);
        }
    }

    fn find_in_page(&self, text: &str, forward: bool) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let script = find_in_page_script(text, forward);
        if let Err(err) = tab.webview.evaluate_script(&script) {
            eprintln!("fulgens: find in page failed for tab {}: {err}", tab.id);
        }
    }

    fn toggle_reader_mode(&self) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let script = reader_mode_script();
        if let Err(err) = tab.webview.evaluate_script(&script) {
            eprintln!("fulgens: reader mode failed for tab {}: {err}", tab.id);
        }
    }

    fn save_config(&self) {
        if let Err(err) = self.config.save(&self.config_path) {
            eprintln!(
                "fulgens: failed to save config to {}: {err}",
                self.config_path.display()
            );
        }
    }

    /// Persists the global TurboDL speed limit in KiB/s (`0` = unlimited).
    fn set_speed_limit(&mut self, kbps: u32) {
        let kbps = kbps.min(MAX_SPEED_LIMIT_KBPS);
        self.config.downloads.speed_limit_kbps = kbps;
        self.save_config();
        self.downloads.set_speed_limit(u64::from(kbps) * 1024);
        self.push_snapshot();
    }

    fn set_https_only(&mut self, enabled: bool) {
        self.config.privacy.https_only = enabled;
        self.save_config();
        self.push_snapshot();
    }

    fn set_vertical_tabs(&mut self, enabled: bool) {
        self.config.tabs.vertical_tabs = enabled;
        self.save_config();
        self.relayout();
        self.push_snapshot();
    }

    fn set_split_view(&mut self, enabled: bool) {
        self.config.tabs.split_view = enabled;
        self.save_config();
        self.relayout();
        self.push_snapshot();
    }

    /// Applies validated appearance settings to the theme stylesheet, persisted
    /// config, chrome layout, and snapshot. Invalid input is rejected untouched.
    fn set_appearance(&mut self, appearance: Appearance) {
        let mut config = self.config.clone();
        config.appearance = appearance;
        if let Err(err) = config.validate() {
            eprintln!("fulgens: ignored invalid appearance setting: {err}");
            return;
        }
        self.theme = config.appearance.theme;
        self.config = config;
        {
            let mut state = self
                .server
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.appearance = self.config.appearance.clone();
        }
        self.save_config();
        self.relayout();
        self.push_snapshot();
    }

    fn apply_theme(&mut self, next: ThemeName) {
        let mut appearance = self.config.appearance.clone();
        appearance.theme = next;
        self.set_appearance(appearance);
    }

    fn set_accent(&mut self, accent: &str) {
        let trimmed = accent.trim();
        let mut appearance = self.config.appearance.clone();
        appearance.accent = (!trimmed.is_empty()).then(|| trimmed.to_ascii_uppercase());
        self.set_appearance(appearance);
    }

    fn set_density(&mut self, density: &str) {
        let density = match density {
            "compact" => Density::Compact,
            "comfortable" => Density::Comfortable,
            "spacious" => Density::Spacious,
            _ => return,
        };
        let mut appearance = self.config.appearance.clone();
        appearance.density = density;
        self.set_appearance(appearance);
    }

    fn set_ui_scale(&mut self, scale: u16) {
        let mut appearance = self.config.appearance.clone();
        appearance.ui_scale = scale;
        self.set_appearance(appearance);
    }

    fn set_tab_style(&mut self, style: &str) {
        let style = match style {
            "rounded" => TabStyle::Rounded,
            "square" => TabStyle::Square,
            "pill" => TabStyle::Pill,
            _ => return,
        };
        let mut appearance = self.config.appearance.clone();
        appearance.tab_style = style;
        self.set_appearance(appearance);
    }

    fn set_monochrome_icons(&mut self, enabled: bool) {
        let mut appearance = self.config.appearance.clone();
        appearance.monochrome_icons = enabled;
        self.set_appearance(appearance);
    }

    fn set_reduce_motion(&mut self, enabled: bool) {
        let mut appearance = self.config.appearance.clone();
        appearance.reduce_motion = enabled;
        self.set_appearance(appearance);
    }

    fn cycle_theme(&mut self) {
        let next = match self.theme {
            ThemeName::Dark => ThemeName::Light,
            ThemeName::Light => ThemeName::Amoled,
            ThemeName::Amoled => ThemeName::Dark,
        };
        self.apply_theme(next);
    }

    fn set_theme(&mut self, theme: &str) {
        let next = match theme.to_ascii_lowercase().as_str() {
            "dark" => ThemeName::Dark,
            "light" => ThemeName::Light,
            "amoled" => ThemeName::Amoled,
            _ => return,
        };
        self.apply_theme(next);
    }

    fn set_panel(&mut self, panel: Panel) {
        self.panel = panel;
        self.relayout();
        if panel == Panel::None
            && let Some(tab) = self.active_tab()
            && let Err(err) = tab.webview.focus()
        {
            eprintln!("fulgens: failed to focus tab {}: {err}", tab.id);
        }
        self.push_snapshot();
    }

    fn zoom(&mut self, action: &str) {
        let Some(active_id) = self.active else {
            return;
        };
        let Some(tab) = self.tab_mut(active_id) else {
            return;
        };
        let step = |value: f64| (value * 10.0).round() / 10.0;
        let factor = match action {
            "in" => step(tab.zoom + ZOOM_STEP).clamp(ZOOM_MIN, ZOOM_MAX),
            "out" => step(tab.zoom - ZOOM_STEP).clamp(ZOOM_MIN, ZOOM_MAX),
            "reset" => 1.0,
            _ => return,
        };
        if let Err(err) = tab.webview.zoom(factor) {
            eprintln!("fulgens: failed to zoom tab {}: {err}", tab.id);
            return;
        }
        tab.zoom = factor;
    }

    fn open_devtools(&self) {
        if let Some(tab) = self.active_tab() {
            tab.webview.open_devtools();
        }
    }

    fn sleep_tab(&mut self) {
        let Some(active_id) = self.active else {
            return;
        };
        let Some(tab) = self.tab_mut(active_id) else {
            return;
        };
        if let Err(err) = tab.webview.load_url(&to_wry_url(START_URL)) {
            eprintln!("fulgens: failed to put tab {} to sleep: {err}", tab.id);
            return;
        }
        tab.url = START_URL.to_owned();
        tab.title = String::new();
        tab.loading = false;
        tab.zoom = 1.0;
        if let Err(err) = tab.webview.zoom(1.0) {
            eprintln!("fulgens: failed to reset zoom for tab {}: {err}", tab.id);
        }
        self.save_session();
        self.push_snapshot();
    }

    fn clear_data(&mut self) {
        for tab in &self.tabs {
            if let Err(err) = tab.webview.clear_all_browsing_data() {
                eprintln!(
                    "fulgens: failed to clear browsing data for tab {}: {err}",
                    tab.id
                );
            }
        }
        self.push_snapshot();
    }

    fn shields_view(&self) -> ShieldsView {
        let host = self
            .active_tab()
            .and_then(|tab| web_host(&tab.url))
            .unwrap_or_default();
        let shields = self.shields_lock();
        let stats = shields.stats();
        let level = if host.is_empty() {
            ShieldLevel::Standard
        } else {
            shields.site_level(&host)
        };
        ShieldsView {
            host,
            level,
            blocked: stats.blocked_requests,
            lists: stats.lists_enabled,
            updated: stats.last_updated,
            refreshing: self.refreshing_shields,
        }
    }

    fn set_shield_level(&mut self, host: &str, level: ShieldLevel) {
        let host = host.trim().to_ascii_lowercase();
        if host.is_empty() {
            return;
        }
        let result = self.shields_lock().set_site_level(&host, level);
        match result {
            Ok(()) => self.push_snapshot(),
            Err(err) => eprintln!("fulgens: failed to set shield level for {host}: {err}"),
        }
    }

    /// Combined cosmetic-filters + mods script for a web tab, or empty.
    fn page_assist_script(&self, url: &str) -> String {
        if !is_web_url(url) {
            return String::new();
        }
        let mut script = String::new();
        if let Some(cosmetic) = cosmetic_script(&self.shields_lock().cosmetic_resources(url)) {
            script.push_str(&cosmetic);
            script.push('\n');
        }
        script.push_str(&self.mods.script_for_url(url));
        script
    }

    fn inject_cosmetic_filters(&self, id: u64, url: &str) {
        let script = self.page_assist_script(url);
        if script.trim().is_empty() {
            return;
        }
        let Some(tab) = self.tabs.iter().find(|tab| tab.id == id) else {
            return;
        };
        if let Err(err) = tab.webview.evaluate_script(&script) {
            eprintln!("fulgens: failed to inject page filters into tab {id}: {err}");
        }
    }

    /// Re-applies cosmetic filters and mods to every open web tab.
    fn inject_page_assist_all(&self) {
        for tab in &self.tabs {
            self.inject_cosmetic_filters(tab.id, &tab.url);
        }
    }

    fn start_zapper(&mut self) {
        let Some(page_url) = self.active_tab().map(|tab| tab.url.clone()) else {
            return;
        };
        if !is_web_url(&page_url) {
            eprintln!("fulgens: zapper needs a web page");
            return;
        }
        // The panel overlay covers the whole window; close it so the page is clickable.
        if self.panel != Panel::None {
            self.panel = Panel::None;
            self.relayout();
            self.push_snapshot();
        }
        let Some(tab) = self.active_tab() else {
            return;
        };
        if let Err(err) = tab.webview.evaluate_script(ZAPPER_SCRIPT) {
            eprintln!(
                "fulgens: failed to start the zapper in tab {}: {err}",
                tab.id
            );
        }
    }

    fn handle_zapper_pick(&mut self, id: u64, selector: &str) {
        let selector = selector.trim();
        if selector.is_empty() || selector.len() > 300 || selector.contains(['\r', '\n', '\0']) {
            eprintln!("fulgens: ignoring invalid zapper selector");
            return;
        }
        let Some(url) = self
            .tabs
            .iter()
            .find(|tab| tab.id == id)
            .map(|tab| tab.url.clone())
        else {
            return;
        };
        let Some(host) = web_host(&url) else {
            return;
        };
        let rule = format!("{host}##{selector}");
        match self.shields_lock().append_custom_rule(&rule) {
            Ok(added) => {
                if added {
                    self.inject_page_assist_all();
                }
                self.push_snapshot();
            }
            Err(err) => eprintln!("fulgens: failed to save zapped rule {rule}: {err}"),
        }
    }

    fn set_mod_enabled(&mut self, id: &str, enabled: bool) {
        match self.mods.set_enabled(id, enabled) {
            Ok(()) => {
                self.inject_page_assist_all();
                self.push_snapshot();
            }
            Err(err) => eprintln!("fulgens: failed to update mod {id}: {err}"),
        }
    }

    fn on_shields_blocked(&mut self) {
        if self.panel != Panel::Shields {
            return;
        }
        let now = Instant::now();
        if now.saturating_duration_since(self.last_shields_notice) < Duration::from_millis(250) {
            return;
        }
        self.last_shields_notice = now;
        self.push_snapshot();
    }

    fn refresh_shields(&mut self) {
        if self.refreshing_shields {
            return;
        }
        self.refreshing_shields = true;
        let data_dir = self.data_dir.clone();
        let proxy = self.proxy.clone();
        thread::spawn(move || {
            let mut worker = ShieldsRuntime::new(data_dir);
            for result in worker.refresh() {
                if let RefreshStatus::Failed(message) = result.status {
                    eprintln!("fulgens: failed to refresh {}: {message}", result.id);
                }
            }
            let _ = proxy.send_event(UserEvent::ShieldsRefreshed(Box::new(worker)));
        });
    }

    fn download_views(&self) -> Vec<DownloadView> {
        self.downloads
            .snapshots()
            .into_iter()
            .filter(|snapshot| !self.removed_downloads.contains(&snapshot.id))
            .map(|snapshot| DownloadView::from_snapshot(&snapshot))
            .collect()
    }

    /// Flips the ticker flag: only queued or running downloads need progress pushes.
    fn refresh_download_tick(&self) {
        let mut active = false;
        for snapshot in self.downloads.snapshots() {
            if self.removed_downloads.contains(&snapshot.id) {
                continue;
            }
            if matches!(
                snapshot.state,
                DownloadStatus::Queued | DownloadStatus::Probing | DownloadStatus::Downloading
            ) {
                active = true;
                break;
            }
        }
        self.tick_active.store(active, Ordering::Relaxed);
    }

    fn download_add(&mut self, url: &str, connections: Option<u8>) {
        let Some(url) = parse_download_url(url) else {
            eprintln!("fulgens: ignoring download URL without an explicit http(s) scheme");
            return;
        };
        if let Err(err) = fs::create_dir_all(&self.downloads_dir) {
            eprintln!(
                "fulgens: failed to create downloads directory {}: {err}",
                self.downloads_dir.display()
            );
            return;
        }
        let wanted = connections.unwrap_or(self.config.downloads.max_connections);
        let n = wanted.clamp(1, MAX_CONNECTIONS);
        match self
            .downloads
            .enqueue(DownloadRequest::new(url, self.downloads_dir.clone()).with_connections(n))
        {
            Ok(id) => {
                self.removed_downloads.remove(&id);
                self.refresh_download_tick();
                self.push_snapshot();
            }
            Err(err) => eprintln!("fulgens: failed to enqueue download: {err}"),
        }
    }

    fn download_action(&mut self, id: &str, action: &str) {
        let id = id.trim();
        if id.is_empty() {
            return;
        }
        match action {
            "pause" => {
                self.downloads.pause(id);
            }
            "resume" => {
                self.downloads.resume(id);
            }
            "cancel" => {
                // Canceling removes the task from the engine's snapshots.
                self.downloads.cancel(id);
                self.removed_downloads.remove(id);
            }
            "remove" => {
                self.removed_downloads.insert(id.to_owned());
            }
            _ => return,
        }
        self.refresh_download_tick();
        self.push_snapshot();
    }

    fn open_downloads_dir(&self) {
        let dir = &self.downloads_dir;
        if let Err(err) = fs::create_dir_all(dir) {
            eprintln!(
                "fulgens: failed to create downloads directory {}: {err}",
                dir.display()
            );
            return;
        }
        let spawned = if cfg!(target_os = "windows") {
            Command::new("explorer").arg(dir).spawn()
        } else if cfg!(target_os = "macos") {
            Command::new("open").arg(dir).spawn()
        } else {
            Command::new("xdg-open").arg(dir).spawn()
        };
        if let Err(err) = spawned {
            eprintln!(
                "fulgens: failed to open downloads directory {}: {err}",
                dir.display()
            );
        }
    }

    fn persist_library(&self) {
        let library = LibraryFile {
            bookmarks: self.bookmarks.clone(),
            history: self.history.clone(),
        };
        if let Err(err) = write_library_file(&self.library_path, &library) {
            eprintln!(
                "fulgens: failed to save library to {}: {err}",
                self.library_path.display()
            );
        }
    }

    fn record_history(&mut self, url: &str, title: &str) {
        if push_history_entry(&mut self.history, url, title) {
            self.persist_library();
        }
    }

    fn toggle_bookmark(&mut self, url: &str, title: &str) {
        let fallback = self
            .active_tab()
            .filter(|tab| tab.url == url.trim())
            .map(|tab| tab.title.clone())
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| self.strings.untitled().to_owned());
        if toggle_bookmark_entry(&mut self.bookmarks, url, title, &fallback) {
            self.persist_library();
            self.push_snapshot();
        }
    }

    fn remove_bookmark(&mut self, url: &str) {
        if remove_bookmark_entry(&mut self.bookmarks, url.trim()) {
            self.persist_library();
            self.push_snapshot();
        }
    }

    fn clear_history(&mut self) {
        if self.history.is_empty() {
            return;
        }
        self.history.clear();
        self.persist_library();
        self.push_snapshot();
    }

    fn snapshot(&self) -> Snapshot<'_> {
        let tabs = self
            .tabs
            .iter()
            .map(|tab| TabSnapshot {
                id: tab.id,
                title: if tab.title.is_empty() {
                    self.strings.untitled().to_owned()
                } else {
                    tab.title.clone()
                },
                url: tab.url.clone(),
                loading: tab.loading,
                active: Some(tab.id) == self.active,
                can_back: tab.webview.can_go_back().unwrap_or(false),
                can_forward: tab.webview.can_go_forward().unwrap_or(false),
            })
            .collect();
        Snapshot {
            tabs,
            active_id: self.active,
            theme: self.theme,
            accent: self.config.appearance.accent.as_deref(),
            density: self.config.appearance.density,
            ui_scale: self.config.appearance.ui_scale,
            tab_style: self.config.appearance.tab_style,
            monochrome_icons: self.config.appearance.monochrome_icons,
            reduce_motion: self.config.appearance.reduce_motion,
            https_only: self.config.privacy.https_only,
            vertical_tabs: self.config.tabs.vertical_tabs,
            split_view: self.config.tabs.split_view,
            strings: &self.strings,
            panel: self.panel,
            shields: self.shields_view(),
            mods: self.mods.views(),
            downloads: self.download_views(),
            speed_limit_kbps: self.config.downloads.speed_limit_kbps,
            bookmarks: &self.bookmarks,
            history: &self.history,
            closed: &self.closed_tabs,
            version: env!("CARGO_PKG_VERSION"),
        }
    }

    fn push_snapshot(&self) {
        let snapshot = self.snapshot();
        let json = match serde_json::to_string(&snapshot) {
            Ok(json) => json,
            Err(err) => {
                eprintln!("fulgens: failed to serialize the chrome snapshot: {err}");
                return;
            }
        };
        let script = format!("window.__fulgens && window.__fulgens.update({json});");
        if let Err(err) = self.chrome.evaluate_script(&script) {
            eprintln!("fulgens: failed to push the snapshot to chrome: {err}");
        }
    }

    fn save_session(&self) {
        let Some(active_id) = self.active else {
            return;
        };
        let mut urls = Vec::with_capacity(self.tabs.len());
        let mut active = 0;
        for tab in &self.tabs {
            if !is_restorable_url(&tab.url) {
                continue;
            }
            if tab.id == active_id {
                active = urls.len();
            }
            urls.push(tab.url.clone());
        }
        if urls.is_empty() {
            return;
        }
        let session = SessionFile { active, urls };
        if let Err(err) = write_session_file(&self.session_path, &session) {
            eprintln!(
                "fulgens: failed to save session to {}: {err}",
                self.session_path.display()
            );
        }
    }

    fn handle_user_event(&mut self, event: UserEvent) {
        match event {
            UserEvent::ChromeIpc(payload) => self.handle_chrome_ipc(&payload),
            UserEvent::TabNav { id, url } => {
                let changed = match self.tab_mut(id) {
                    Some(tab) if !url.is_empty() => {
                        tab.url = url.clone();
                        true
                    }
                    _ => false,
                };
                if changed {
                    self.record_history(&url, "");
                    self.push_snapshot();
                }
            }
            UserEvent::TabTitle { id, title } => {
                let title = title.trim();
                let Some(tab) = self.tab_mut(id) else {
                    return;
                };
                let changed = tab.title != title;
                if changed {
                    tab.title = title.to_owned();
                }
                let url = tab.url.clone();
                if !title.is_empty()
                    && apply_library_title(&mut self.bookmarks, &mut self.history, &url, title)
                {
                    self.persist_library();
                }
                if changed {
                    self.push_snapshot();
                }
            }
            UserEvent::TabLoad { id, event, url } => {
                let finished = matches!(event, PageLoadEvent::Finished);
                let mut target_url = String::new();
                let updated = match self.tab_mut(id) {
                    Some(tab) => {
                        if !url.is_empty() {
                            tab.url = url.clone();
                        }
                        tab.loading = !finished;
                        target_url = tab.url.clone();
                        true
                    }
                    None => false,
                };
                if updated {
                    if !url.is_empty() {
                        self.record_history(&url, "");
                    }
                    if finished {
                        self.inject_cosmetic_filters(id, &target_url);
                    }
                    self.push_snapshot();
                }
            }
            UserEvent::DownloadsTick => {
                self.refresh_download_tick();
                self.push_snapshot();
            }
            UserEvent::ShieldsRefreshed(worker) => {
                {
                    let mut runtime = self.shields_lock();
                    *runtime = *worker;
                    // Site levels may have changed while the worker was fetching.
                    if let Err(err) = runtime.reload_policy() {
                        eprintln!("fulgens: failed to reload the shield policy: {err}");
                    }
                }
                self.refreshing_shields = false;
                self.inject_page_assist_all();
                self.push_snapshot();
            }
            UserEvent::ShieldsTimer => {
                if self
                    .shields_lock()
                    .needs_refresh(fulgens_shields::DEFAULT_REFRESH_AGE_SECS)
                {
                    self.refresh_shields();
                }
            }
            UserEvent::ZapperPick { id, selector } => self.handle_zapper_pick(id, &selector),
            UserEvent::ShieldsBlocked => self.on_shields_blocked(),
        }
    }

    fn handle_chrome_ipc(&mut self, payload: &str) {
        let command: ChromeCommand = match serde_json::from_str(payload) {
            Ok(command) => command,
            Err(err) => {
                eprintln!("fulgens: ignoring invalid chrome command: {err}");
                return;
            }
        };
        match command {
            ChromeCommand::Ready => self.push_snapshot(),
            ChromeCommand::NewTab => {
                if let Err(err) = self.open_new_tab() {
                    eprintln!("fulgens: failed to open a new tab: {err}");
                }
            }
            ChromeCommand::CloseTab { id } => self.close_tab(id),
            ChromeCommand::ReopenTab => self.reopen_closed_tab(),
            ChromeCommand::FindInPage { text, forward } => self.find_in_page(&text, forward),
            ChromeCommand::ActivateTab { id } => {
                self.activate(id);
                self.save_session();
                self.push_snapshot();
            }
            ChromeCommand::Navigate { input } => self.navigate(&input),
            ChromeCommand::Back => self.webview_command("back", WebView::go_back),
            ChromeCommand::Forward => self.webview_command("forward", WebView::go_forward),
            ChromeCommand::Reload => self.webview_command("reload", WebView::reload),
            ChromeCommand::CycleTheme => self.cycle_theme(),
            ChromeCommand::SetPanel { panel } => self.set_panel(panel),
            ChromeCommand::SetShieldLevel { host, level } => self.set_shield_level(&host, level),
            ChromeCommand::RefreshShields => self.refresh_shields(),
            ChromeCommand::StartZapper => self.start_zapper(),
            ChromeCommand::SetModEnabled { id, enabled } => self.set_mod_enabled(&id, enabled),
            ChromeCommand::DownloadAdd { url, connections } => self.download_add(&url, connections),
            ChromeCommand::SetSpeedLimit { kbps } => self.set_speed_limit(kbps),
            ChromeCommand::OpenDownloadsDir => self.open_downloads_dir(),
            ChromeCommand::DownloadAction { id, action } => self.download_action(&id, &action),
            ChromeCommand::SetTheme { theme } => self.set_theme(&theme),
            ChromeCommand::SetAccent { accent } => self.set_accent(&accent),
            ChromeCommand::SetDensity { density } => self.set_density(&density),
            ChromeCommand::SetUiScale { scale } => self.set_ui_scale(scale),
            ChromeCommand::SetTabStyle { style } => self.set_tab_style(&style),
            ChromeCommand::SetMonochromeIcons { enabled } => self.set_monochrome_icons(enabled),
            ChromeCommand::SetReduceMotion { enabled } => self.set_reduce_motion(enabled),
            ChromeCommand::SetHttpsOnly { enabled } => self.set_https_only(enabled),
            ChromeCommand::SetVerticalTabs { enabled } => self.set_vertical_tabs(enabled),
            ChromeCommand::SetSplitView { enabled } => self.set_split_view(enabled),
            ChromeCommand::ReaderMode => self.toggle_reader_mode(),
            ChromeCommand::Zoom { action } => self.zoom(&action),
            ChromeCommand::Print => self.webview_command("print", WebView::print),
            ChromeCommand::Devtools => self.open_devtools(),
            ChromeCommand::SleepTab => self.sleep_tab(),
            ChromeCommand::ClearData => self.clear_data(),
            ChromeCommand::ToggleBookmark { url, title } => self.toggle_bookmark(&url, &title),
            ChromeCommand::RemoveBookmark { url } => self.remove_bookmark(&url),
            ChromeCommand::ClearHistory => self.clear_history(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0);
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "fulgens-shell-{label}-{}-{nanos}-{seq}",
            std::process::id()
        ))
    }

    fn body_text(response: &Response<Cow<'static, [u8]>>) -> String {
        String::from_utf8_lossy(response.body()).into_owned()
    }

    fn header<'a>(
        response: &'a Response<Cow<'static, [u8]>>,
        name: wry::http::header::HeaderName,
    ) -> Option<&'a str> {
        response.headers().get(name).and_then(|v| v.to_str().ok())
    }

    #[test]
    fn search_url_encodes_duckduckgo_queries() {
        assert_eq!(
            search_url("rust browser"),
            "https://duckduckgo.com/?q=rust+browser"
        );
        assert_eq!(
            search_url("javascript:alert(1)"),
            "https://duckduckgo.com/?q=javascript%3Aalert%281%29"
        );
    }

    #[test]
    fn resolve_input_navigates_known_schemes_as_is() {
        assert_eq!(
            resolve_input("https://example.com").as_deref(),
            Some("https://example.com/")
        );
        assert_eq!(
            resolve_input("http://example.com/a?b=1#c").as_deref(),
            Some("http://example.com/a?b=1#c")
        );
        assert_eq!(
            resolve_input("fulgens://localhost/start.html").as_deref(),
            Some("fulgens://localhost/start.html")
        );
        assert_eq!(resolve_input("about:blank").as_deref(), Some("about:blank"));
        assert_eq!(
            resolve_input("file:///tmp/notes.txt").as_deref(),
            Some("file:///tmp/notes.txt")
        );
        assert_eq!(
            resolve_input("  HTTP://EXAMPLE.COM  ").as_deref(),
            Some("http://example.com/")
        );
        // A bare scheme has nothing to load, so it becomes a search.
        assert_eq!(resolve_input("https://"), Some(search_url("https://")));
    }

    #[test]
    fn resolve_input_routes_unknown_schemes_to_search() {
        assert_eq!(
            resolve_input("javascript:alert(1)"),
            Some("https://duckduckgo.com/?q=javascript%3Aalert%281%29".to_owned())
        );
        for query in [
            "mailto:user@example.com",
            "data:text/html,<b>x</b>",
            "vbscript:msgbox(1)",
        ] {
            assert_eq!(resolve_input(query), Some(search_url(query)), "{query}");
        }
    }

    #[test]
    fn resolve_input_prefixes_https_for_bare_hosts() {
        assert_eq!(
            resolve_input("example.com").as_deref(),
            Some("https://example.com/")
        );
        assert_eq!(
            resolve_input("example.com:8080/path?q=1").as_deref(),
            Some("https://example.com:8080/path?q=1")
        );
        assert_eq!(
            resolve_input("localhost:3000").as_deref(),
            Some("https://localhost:3000/")
        );
        assert_eq!(
            resolve_input("localhost").as_deref(),
            Some("https://localhost/")
        );
        assert_eq!(
            resolve_input("[::1]:8080").as_deref(),
            Some("https://[::1]:8080/")
        );
        // Host-like but with an invalid port: fall back to search instead of failing.
        assert_eq!(
            resolve_input("example.com:abc"),
            Some(search_url("example.com:abc"))
        );
    }

    #[test]
    fn resolve_input_searches_plain_text_and_ignores_blank_input() {
        assert_eq!(resolve_input(""), None);
        assert_eq!(resolve_input("   \t\n "), None);
        assert_eq!(
            resolve_input("  rust browser  "),
            Some("https://duckduckgo.com/?q=rust+browser".to_owned())
        );
        assert_eq!(
            resolve_input("two words."),
            Some("https://duckduckgo.com/?q=two+words.".to_owned())
        );
    }

    #[test]
    fn apply_https_only_upgrades_http_urls_only_when_enabled() {
        assert_eq!(
            apply_https_only("http://example.com/a?b=1#c", true),
            "https://example.com/a?b=1#c"
        );
        assert_eq!(
            apply_https_only("HTTP://EXAMPLE.COM/", true),
            "https://example.com/"
        );
        assert_eq!(
            apply_https_only("http://example.com/a?b=1#c", false),
            "http://example.com/a?b=1#c"
        );
        assert_eq!(
            apply_https_only("https://example.com/", true),
            "https://example.com/"
        );
        assert_eq!(
            apply_https_only("fulgens://localhost/start.html", true),
            "fulgens://localhost/start.html"
        );
        assert_eq!(apply_https_only("about:blank", true), "about:blank");
        assert_eq!(
            apply_https_only("file:///tmp/notes.txt", true),
            "file:///tmp/notes.txt"
        );
        assert_eq!(apply_https_only("not a url", true), "not a url");

        let resolved = resolve_input("http://example.com/a?b=1#c").expect("resolved url");
        assert_eq!(
            apply_https_only(&resolved, true),
            "https://example.com/a?b=1#c"
        );
        let search = resolve_input("rust browser").expect("search url");
        assert_eq!(apply_https_only(&search, true), search);
    }

    #[test]
    fn wry_url_helpers_roundtrip_internal_urls() {
        let internal = "fulgens://localhost/start.html";
        let wry_url = to_wry_url(internal);
        #[cfg(target_os = "windows")]
        assert_eq!(wry_url, "http://fulgens.localhost/start.html");
        #[cfg(not(target_os = "windows"))]
        assert_eq!(wry_url, internal);
        assert_eq!(from_wry_url(&wry_url), internal);
        assert_eq!(to_wry_url("https://example.com/"), "https://example.com/");
        assert_eq!(from_wry_url("https://example.com/"), "https://example.com/");

        #[cfg(target_os = "windows")]
        {
            assert_eq!(
                from_wry_url("http://fulgens.localhost"),
                "fulgens://localhost"
            );
            assert_eq!(
                from_wry_url("https://FULGENS.localhost/i18n.json?x=1"),
                "fulgens://localhost/i18n.json?x=1"
            );
            assert_eq!(
                from_wry_url("http://fulgens.localhost.evil.test/"),
                "http://fulgens.localhost.evil.test/"
            );
            assert_eq!(
                from_wry_url("http://fulgens.localhostx/"),
                "http://fulgens.localhostx/"
            );
        }
    }

    #[test]
    fn is_chrome_url_allows_only_the_bundled_chrome_document() {
        assert!(is_chrome_url("fulgens://localhost/index.html"));
        assert!(is_chrome_url("fulgens://localhost/"));
        assert!(is_chrome_url("fulgens://localhost/index.html?theme=dark"));
        assert!(!is_chrome_url("fulgens://localhost/start.html"));
        assert!(!is_chrome_url("fulgens://localhost/app.js"));
        assert!(!is_chrome_url("fulgens://evil.test/index.html"));
        assert!(!is_chrome_url("http://fulgens.localhost/index.html"));
        assert!(!is_chrome_url("https://example.com/"));
        assert!(!is_chrome_url("not a url"));
    }

    #[test]
    fn serve_returns_pages_assets_and_security_headers() {
        let state = ServeState {
            appearance: Appearance::default(),
            locale: Locale::Id,
        };
        let index = serve(&state, "/index.html");
        assert_eq!(index.status(), StatusCode::OK);
        assert_eq!(
            header(&index, CONTENT_TYPE),
            Some("text/html; charset=utf-8")
        );
        assert_eq!(header(&index, CONTENT_SECURITY_POLICY), Some(CSP));
        assert_eq!(header(&index, CACHE_CONTROL), Some("no-store"));
        let html = body_text(&index);
        assert!(html.contains("<html lang=\"id\">"));
        assert!(!html.contains("<html lang=\"en\">"));
        assert_eq!(serve(&state, "/").body(), index.body());

        let start = serve(&state, "/start.html");
        assert_eq!(start.status(), StatusCode::OK);
        assert_eq!(header(&start, CONTENT_SECURITY_POLICY), Some(CSP));
        let start_html = body_text(&start);
        assert!(start_html.contains("<html lang=\"id\">"));
        assert!(start_html.contains("href=\"theme.css\""));
        assert!(start_html.contains("action=\"https://duckduckgo.com/\""));
        assert!(start_html.contains("method=\"get\""));
        assert!(start_html.contains("name=\"q\""));

        for (path, content_type) in [
            ("/app.css", "text/css; charset=utf-8"),
            ("/app.js", "text/javascript; charset=utf-8"),
            ("/start.css", "text/css; charset=utf-8"),
            ("/start.js", "text/javascript; charset=utf-8"),
            ("/theme.css", "text/css; charset=utf-8"),
            ("/i18n.json", "application/json; charset=utf-8"),
            ("/fulgens-128.png", "image/png"),
        ] {
            let response = serve(&state, path);
            assert_eq!(response.status(), StatusCode::OK, "{path}");
            assert_eq!(
                header(&response, CONTENT_TYPE),
                Some(content_type),
                "{path}"
            );
            assert!(
                header(&response, CONTENT_SECURITY_POLICY).is_none(),
                "{path}"
            );
            assert!(!response.body().is_empty(), "{path}");
        }
        let logo = serve(&state, "/fulgens-128.png");
        assert_eq!(logo.body().as_ref(), LOGO_PNG);

        let missing = serve(&state, "/nope.html");
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        assert!(header(&missing, CONTENT_SECURITY_POLICY).is_none());
    }

    #[test]
    fn theme_css_follows_theme_tokens_and_color_scheme() {
        let themed = |theme, accent| Appearance {
            theme,
            accent,
            ..Appearance::default()
        };
        let dark = theme_css(&themed(ThemeName::Dark, None));
        assert!(dark.contains("color-scheme: dark"));
        assert!(dark.contains("--bg-base: #0B0D10"));
        assert!(dark.contains("--surface-1: #14181F"));
        assert!(dark.contains("--accent: #F26B2E"));
        assert!(dark.contains("--accent-hover: #FF7F42"));
        assert!(dark.contains("--accent-pressed: #C63D1A"));
        assert!(dark.contains("--danger: #E5484D"));

        let light = theme_css(&themed(ThemeName::Light, None));
        assert!(light.contains("color-scheme: light"));
        assert!(light.contains("--bg-base: #FAF7F2"));
        assert!(light.contains("--accent: #D9541C"));

        let amoled = theme_css(&themed(ThemeName::Amoled, None));
        assert!(amoled.contains("color-scheme: dark"));
        assert!(amoled.contains("--bg-base: #000000"));
        assert!(amoled.contains("--surface-1: #0A0B0D"));

        let custom = theme_css(&themed(ThemeName::Dark, Some("#112233".to_owned())));
        assert!(custom.contains("--accent: #112233"));
        assert!(custom.contains("--accent-hover: color-mix(in srgb, #112233 82%, white)"));
        assert!(!custom.contains("--accent: #F26B2E"));
    }

    #[test]
    fn downloads_dir_honours_configured_path() {
        let data = Path::new("data");
        assert_eq!(resolve_downloads_dir(data, None), data.join("downloads"));
        assert_eq!(
            resolve_downloads_dir(data, Some(Path::new(""))),
            data.join("downloads")
        );
        assert_eq!(
            resolve_downloads_dir(data, Some(Path::new("files/dl"))),
            data.join("files/dl")
        );
        let absolute = std::env::temp_dir().join("fulgens-dl");
        assert_eq!(
            resolve_downloads_dir(data, Some(absolute.as_path())),
            absolute
        );
    }

    #[test]
    fn i18n_json_and_snapshot_strings_cover_all_fluent_keys() {
        for locale in [Locale::En, Locale::Id] {
            let value: serde_json::Value =
                serde_json::from_slice(&locale_json(locale)).expect("valid i18n.json");
            let map = value.as_object().expect("i18n.json object");
            assert_eq!(map.len(), I18N_KEYS.len());
            for key in I18N_KEYS {
                let text = map
                    .get(key)
                    .and_then(|value| value.as_str())
                    .expect("translated key");
                assert!(!text.is_empty(), "{key}");
                assert_ne!(text, key, "{key} leaked as raw key");
            }

            let strings = serde_json::to_value(Strings::new(locale)).expect("serialize strings");
            let strings = strings.as_object().expect("strings object");
            assert_eq!(strings.len(), I18N_KEYS.len());
            for key in I18N_KEYS {
                let snake = key.replace('-', "_");
                assert_eq!(
                    strings.get(&snake).and_then(|value| value.as_str()),
                    map.get(key).and_then(|value| value.as_str()),
                    "{snake}"
                );
            }
        }

        let id: serde_json::Value =
            serde_json::from_slice(&locale_json(Locale::Id)).expect("valid i18n.json");
        assert_eq!(id["tab-new"], "Tab baru");
        assert_eq!(id["untitled"], "Tanpa judul");
        assert_eq!(id["start-tagline"], "Cepat, privat, ringan.");
        assert_eq!(
            id["start-hint"],
            "Ketik alamat di bilah atas untuk mulai menjelajah."
        );

        let en: serde_json::Value =
            serde_json::from_slice(&locale_json(Locale::En)).expect("valid i18n.json");
        assert_eq!(en["app-name"], "Fulgens");
        assert_eq!(en["untitled"], "Untitled");
        assert_eq!(en["theme-toggle"], "Toggle theme");
        assert_eq!(en["start-tagline"], "Fast, private, light.");
    }

    #[test]
    fn parse_session_filters_clamps_and_caps_urls() {
        let fixture = serde_json::json!({
            "active": 99,
            "urls": [
                "https://example.com/",
                "javascript:alert(1)",
                "file:///etc/passwd",
                "",
                "fulgens://localhost/start.html",
                "about:blank",
                "http://example.org/x",
                "fulgens://evil.test/x"
            ]
        });
        let bytes = serde_json::to_vec(&fixture).expect("serialize fixture");
        let (urls, active) = parse_session(&bytes).expect("session parses");
        assert_eq!(
            urls,
            vec![
                "https://example.com/",
                "fulgens://localhost/start.html",
                "about:blank",
                "http://example.org/x"
            ]
        );
        assert_eq!(active, 3);

        assert_eq!(parse_session(b"not json"), None);
        assert_eq!(parse_session(br#"{"active":0,"urls":[]}"#), None);
        assert_eq!(
            parse_session(br#"{"active":0,"urls":["file:///x","javascript:1"]}"#),
            None
        );
        let (urls, active) = parse_session(br#"{"urls":["https://a.test/","https://b.test/"]}"#)
            .expect("defaults active to zero");
        assert_eq!(active, 0);
        assert_eq!(urls.len(), 2);

        let many: Vec<String> = (0..25)
            .map(|i| format!("https://example.test/{i}"))
            .collect();
        let fixture = serde_json::json!({ "active": 24, "urls": many });
        let bytes = serde_json::to_vec(&fixture).expect("serialize fixture");
        let (urls, active) = parse_session(&bytes).expect("session parses");
        assert_eq!(urls.len(), SESSION_MAX_TABS);
        assert_eq!(urls[0], "https://example.test/0");
        assert_eq!(urls[19], "https://example.test/19");
        assert_eq!(active, 19);
    }

    #[test]
    fn session_file_roundtrips_and_cleans_up_its_temp_file() {
        let dir = unique_temp_dir("session");
        let path = dir.join("nested").join("session.json");
        let urls = vec![
            "https://example.com/".to_owned(),
            "fulgens://localhost/start.html".to_owned(),
        ];
        let session = SessionFile {
            active: 1,
            urls: urls.clone(),
        };
        write_session_file(&path, &session).expect("write session");
        assert!(path.is_file());
        assert!(!path.with_extension("json.tmp").exists());
        let bytes = fs::read(&path).expect("read session");
        assert_eq!(parse_session(&bytes), Some((urls, 1)));

        // A second save must replace the existing file cleanly.
        let session = SessionFile {
            active: 0,
            urls: vec!["about:blank".to_owned()],
        };
        write_session_file(&path, &session).expect("overwrite session");
        assert_eq!(load_session(&path), (vec!["about:blank".to_owned()], 0));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_session_falls_back_without_touching_corrupt_files() {
        let dir = unique_temp_dir("corrupt");
        fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join("session.json");
        fs::write(&path, b"{ not json").expect("write fixture");
        assert_eq!(load_session(&path), (vec![START_URL.to_owned()], 0));
        assert_eq!(
            fs::read(&path).expect("read fixture"),
            b"{ not json".to_vec()
        );

        let empty = dir.join("empty-dir").join("session.json");
        assert_eq!(load_session(&empty), (vec![START_URL.to_owned()], 0));
        assert!(!empty.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bundled_pages_link_shared_assets_without_inline_code() {
        for (name, html) in [
            ("index.html", CHROME_TEMPLATE),
            ("start.html", START_TEMPLATE),
        ] {
            let lower = html.to_ascii_lowercase();
            assert!(lower.contains("<html lang=\"en\">"), "{name}");
            assert!(!lower.contains("<style"), "{name}");
            assert!(!lower.contains(" style="), "{name}");
            assert!(!lower.contains("javascript:"), "{name}");
            assert!(!lower.contains(" onclick="), "{name}");
            assert!(!lower.contains(" onload="), "{name}");
            for chunk in lower.split("<script").skip(1) {
                let tag = chunk.split('>').next().unwrap_or_default();
                assert!(tag.contains("src="), "{name} has an inline script: {tag}");
            }
        }
        assert!(CHROME_TEMPLATE.contains("href=\"theme.css\""));
        assert!(CHROME_TEMPLATE.contains("src=\"app.js\""));
        assert!(CHROME_TEMPLATE.contains("role=\"tablist\""));
        assert!(START_TEMPLATE.contains("href=\"theme.css\""));
        assert!(START_TEMPLATE.contains("src=\"start.js\""));
        assert!(START_TEMPLATE.contains("src=\"fulgens-128.png\""));
    }

    #[test]
    fn download_urls_require_an_explicit_http_scheme() {
        assert_eq!(
            parse_download_url(" https://example.com/file.zip ").as_deref(),
            Some("https://example.com/file.zip")
        );
        assert_eq!(
            parse_download_url("HTTP://example.com/a").as_deref(),
            Some("http://example.com/a")
        );
        assert_eq!(parse_download_url("example.com/file.zip"), None);
        assert_eq!(parse_download_url("ftp://example.com/file.zip"), None);
        assert_eq!(parse_download_url("file:///etc/passwd"), None);
        assert_eq!(parse_download_url("https://"), None);
        assert_eq!(parse_download_url("    "), None);
        let too_long = format!("https://example.com/{}", "a".repeat(MAX_URL_LEN));
        assert_eq!(parse_download_url(&too_long), None);
    }

    #[test]
    fn download_states_map_to_the_ui_vocabulary() {
        assert_eq!(download_state_label(DownloadStatus::Queued), "queued");
        assert_eq!(download_state_label(DownloadStatus::Probing), "running");
        assert_eq!(download_state_label(DownloadStatus::Downloading), "running");
        assert_eq!(download_state_label(DownloadStatus::Paused), "paused");
        assert_eq!(download_state_label(DownloadStatus::Completed), "completed");
        assert_eq!(download_state_label(DownloadStatus::Failed), "failed");
    }

    #[test]
    fn download_add_command_parses_optional_connections() {
        let with_connections = serde_json::from_str::<ChromeCommand>(
            r#"{"cmd":"download_add","url":"https://example.com/big.iso","connections":4}"#,
        )
        .expect("download_add with connections");
        match with_connections {
            ChromeCommand::DownloadAdd { url, connections } => {
                assert_eq!(url, "https://example.com/big.iso");
                assert_eq!(connections, Some(4));
            }
            other => panic!("unexpected command: {other:?}"),
        }

        let legacy = serde_json::from_str::<ChromeCommand>(
            r#"{"cmd":"download_add","url":"https://example.com/big.iso"}"#,
        )
        .expect("download_add without connections");
        match legacy {
            ChromeCommand::DownloadAdd { url, connections } => {
                assert_eq!(url, "https://example.com/big.iso");
                assert_eq!(connections, None);
            }
            other => panic!("unexpected command: {other:?}"),
        }
    }

    #[test]
    fn set_speed_limit_command_parses_kbps() {
        let command =
            serde_json::from_str::<ChromeCommand>(r#"{"cmd":"set_speed_limit","kbps":256}"#)
                .expect("set speed limit");
        assert!(matches!(
            command,
            ChromeCommand::SetSpeedLimit { kbps: 256 }
        ));
    }

    #[test]
    fn download_view_exposes_connections_and_throughput() {
        let snapshot = DownloadSnapshot {
            id: "dl-0001".to_owned(),
            url: "https://example.com/big.iso".to_owned(),
            final_url: Some("https://cdn.example.com/big.iso".to_owned()),
            file_name: "big.iso".to_owned(),
            directory: "C:\\Downloads".to_owned(),
            path: "C:\\Downloads\\big.iso".to_owned(),
            state: DownloadStatus::Downloading,
            downloaded: 512,
            total: Some(4096),
            progress: Some(0.125),
            bytes_per_sec: 1024,
            connections: 6,
            error: None,
            segments: Vec::new(),
            created_at_unix: 1,
            updated_at_unix: 2,
        };
        let view = DownloadView::from_snapshot(&snapshot);
        assert_eq!(view.connections, 6);
        assert_eq!(view.bytes_per_sec, 1024);
        assert_eq!(view.state, "running");
        let value = serde_json::to_value(&view).expect("serialize download view");
        assert_eq!(value["connections"], serde_json::json!(6));
        assert_eq!(value["bytes_per_sec"], serde_json::json!(1024));
    }

    #[test]
    fn history_push_dedupes_moves_to_front_and_caps() {
        let mut history = Vec::new();
        assert!(push_history_entry(&mut history, "https://a.test/", "A"));
        assert!(push_history_entry(&mut history, "https://b.test/", "B"));
        assert_eq!(history[0].url, "https://b.test/");
        // Revisiting moves the existing entry to the front and keeps its title.
        assert!(push_history_entry(&mut history, "https://a.test/", ""));
        assert_eq!(history[0].url, "https://a.test/");
        assert_eq!(history[0].title, "A");
        assert_eq!(history.len(), 2);
        // Repeating the same front entry without a new title is a no-op.
        assert!(!push_history_entry(&mut history, "https://a.test/", ""));
        assert!(!push_history_entry(&mut history, "https://a.test/", "A"));
        // A new title updates the front entry in place.
        assert!(push_history_entry(&mut history, "https://a.test/", "A2"));
        assert_eq!(history[0].title, "A2");
        // Internal pages and blank URLs never enter history.
        assert!(!push_history_entry(
            &mut history,
            "fulgens://localhost/start.html",
            "x"
        ));
        assert!(!push_history_entry(&mut history, "about:blank", "x"));
        assert!(!push_history_entry(&mut history, "", "x"));
        let mut capped = Vec::new();
        for index in 0..300 {
            push_history_entry(&mut capped, &format!("https://example.test/{index}"), "");
        }
        assert_eq!(capped.len(), LIBRARY_MAX_ENTRIES);
        assert_eq!(capped[0].url, "https://example.test/299");
    }

    #[test]
    fn push_closed_tab_keeps_newest_first_and_skips_unrestorable() {
        let mut closed = Vec::new();
        assert!(push_closed_tab(&mut closed, "https://a.test/", "A"));
        assert!(push_closed_tab(&mut closed, "https://b.test/", " B "));
        assert_eq!(
            closed,
            vec![
                LinkEntry {
                    url: "https://b.test/".to_owned(),
                    title: "B".to_owned(),
                },
                LinkEntry {
                    url: "https://a.test/".to_owned(),
                    title: "A".to_owned(),
                },
            ]
        );
        // Closing the same URL twice in a row keeps a single entry.
        assert!(!push_closed_tab(&mut closed, "https://b.test/", "B"));
        // Chrome documents, empty and non-restorable URLs never enter the stack.
        assert!(!push_closed_tab(&mut closed, CHROME_URL, "Fulgens"));
        assert!(!push_closed_tab(
            &mut closed,
            "fulgens://localhost/index.html",
            ""
        ));
        assert!(!push_closed_tab(&mut closed, "", "x"));
        assert!(!push_closed_tab(&mut closed, "javascript:alert(1)", "x"));
        assert!(!push_closed_tab(&mut closed, "file:///etc/passwd", "x"));
        assert_eq!(closed.len(), 2);
        // The same URL is allowed again once another tab closed in between.
        assert!(push_closed_tab(&mut closed, "https://a.test/", "A2"));
        assert_eq!(closed[0].url, "https://a.test/");
        assert_eq!(closed[0].title, "A2");
        assert_eq!(closed.len(), 3);
        // Internal start pages stay restorable.
        assert!(push_closed_tab(&mut closed, START_URL, "Start"));
        assert_eq!(closed[0].url, START_URL);

        let mut capped = Vec::new();
        for index in 0..300 {
            assert!(push_closed_tab(
                &mut capped,
                &format!("https://example.test/{index}"),
                ""
            ));
        }
        assert_eq!(CLOSED_TAB_MAX, 25);
        assert_eq!(capped.len(), CLOSED_TAB_MAX);
        assert_eq!(capped[0].url, "https://example.test/299");
        assert_eq!(capped[24].url, "https://example.test/275");
    }

    #[test]
    fn find_in_page_script_embeds_text_safely_and_sets_direction() {
        let forward = find_in_page_script("a \"b\" \\ c\n", true);
        assert!(forward.starts_with("(function(){var t="));
        assert!(!forward.contains('\n'));
        let expected_json = serde_json::to_string("a \"b\" \\ c\n").unwrap();
        assert_eq!(expected_json, "\"a \\\"b\\\" \\\\ c\\n\"");
        assert!(forward.contains(&format!("var t={expected_json};")));
        assert!(
            forward.contains("window.find(t,false,false,true,false,true,false)"),
            "{forward}"
        );
        assert!(forward.ends_with("})();"));

        let backward = find_in_page_script("next", false);
        assert!(backward.contains("var t=\"next\";"));
        assert!(backward.contains("window.find(t,false,true,true,false,true,false)"));

        // Unicode survives as a valid JS string literal.
        let unicode = find_in_page_script("cari: \"kopi\" ☕ / ü", true);
        let json = serde_json::to_string("cari: \"kopi\" ☕ / ü").unwrap();
        assert!(unicode.contains(&format!("var t={json};")));
        assert!(!unicode.contains('\n'));

        let empty = find_in_page_script("", true);
        assert!(empty.contains("if(window.getSelection)"));
        assert!(empty.contains("window.getSelection().removeAllRanges()"));
        assert!(!empty.contains("window.find("));
        assert!(!empty.contains('\n'));
    }

    #[test]
    fn reader_mode_script_toggles_a_scoped_reader_overlay() {
        let script = reader_mode_script();
        assert!(script.starts_with("(function(){try{"), "{script}");
        assert!(script.ends_with("}catch(e){}})();"), "{script}");
        assert!(!script.contains('\n'));
        assert!(!script.contains('\r'));
        assert!(script.contains("getElementById('__fulgens_reader')"));
        assert!(script.contains("querySelector('article')||d.querySelector('main')||d.body"));
        assert!(script.contains("cloneNode(true)"));
        assert!(script.contains(
            "script,style,noscript,nav,aside,footer,header,form,iframe,svg,button,canvas,video,audio"
        ));
        assert!(script.contains("c.innerHTML"));
        assert!(script.contains("c.textContent"));
        assert!(script.contains("st.id='__fulgens_reader_style'"));
        assert!(script.contains("o.id='__fulgens_reader'"));
        assert!(script.contains("setAttribute('role','document')"));
        assert!(script.contains("setAttribute('aria-label'"));
        assert!(script.contains("z-index:2147483647"));
        assert!(script.contains("background:#f7f4ee"));
        assert!(script.contains("color:#1c1c1c"));
        assert!(script.contains("font-size:18px"));
        assert!(script.contains("line-height:1.7"));
        assert!(script.contains("max-width:680px"));
        assert!(script.contains("btn.type='button'"));
        assert!(script.contains("d.body.appendChild(o)"));
        assert!(script.contains("'Escape'"));
        assert!(script.contains("removeEventListener('keydown',k,true)"));
        assert!(script.contains("r.style.overflow=o.__fPrev||''"));
        assert!(script.contains("d.addEventListener('keydown',key,true)"));

        // Every rule in the injected stylesheet must stay scoped to the overlay id.
        let start = "st.textContent=\"";
        let from = script.find(start).expect("style assignment") + start.len();
        let rest = &script[from..];
        let end = rest.find("\";").expect("style end");
        let css = &rest[..end];
        assert!(css.contains("#__fulgens_reader .__f_card"));
        assert!(css.contains("#__fulgens_reader .__f_body"));
        let mut rules = 0;
        for rule in css.split('}') {
            let rule = rule.trim();
            if rule.is_empty() {
                continue;
            }
            let (selectors, _) = rule.split_once('{').expect("rule has a block");
            for selector in selectors.split(',') {
                assert!(
                    selector.trim_start().starts_with("#__fulgens_reader"),
                    "unscoped selector: {selector}"
                );
            }
            rules += 1;
        }
        assert!(rules >= 10, "expected a full stylesheet, got {rules} rules");
    }

    #[test]
    fn chrome_commands_parse_https_only_and_reader_mode() {
        let set =
            serde_json::from_str::<ChromeCommand>(r#"{"cmd":"set_https_only","enabled":false}"#)
                .expect("set https only");
        assert!(matches!(
            set,
            ChromeCommand::SetHttpsOnly { enabled: false }
        ));

        let enabled =
            serde_json::from_str::<ChromeCommand>(r#"{"cmd":"set_https_only","enabled":true}"#)
                .expect("set https only enabled");
        assert!(matches!(
            enabled,
            ChromeCommand::SetHttpsOnly { enabled: true }
        ));

        let reader =
            serde_json::from_str::<ChromeCommand>(r#"{"cmd":"reader_mode"}"#).expect("reader");
        assert!(matches!(reader, ChromeCommand::ReaderMode));
        let zapper =
            serde_json::from_str::<ChromeCommand>(r#"{"cmd":"start_zapper"}"#).expect("zapper");
        assert!(matches!(zapper, ChromeCommand::StartZapper));
        let mod_command = serde_json::from_str::<ChromeCommand>(
            r#"{"cmd":"set_mod_enabled","id":"spotify-web","enabled":false}"#,
        )
        .expect("set mod enabled");
        assert!(matches!(
            mod_command,
            ChromeCommand::SetModEnabled {
                id,
                enabled: false
            } if id == "spotify-web"
        ));
    }

    #[test]
    fn snapshot_exposes_https_only_flag() {
        let strings = Strings::new(Locale::En);
        let snapshot = Snapshot {
            tabs: Vec::new(),
            active_id: None,
            theme: ThemeName::Dark,
            accent: None,
            density: Density::Comfortable,
            ui_scale: 100,
            tab_style: TabStyle::Rounded,
            monochrome_icons: false,
            reduce_motion: false,
            https_only: false,
            vertical_tabs: false,
            split_view: false,
            strings: &strings,
            panel: Panel::None,
            shields: ShieldsView {
                host: String::new(),
                level: ShieldLevel::Standard,
                blocked: 0,
                lists: 0,
                updated: None,
                refreshing: false,
            },
            mods: Vec::new(),
            downloads: Vec::new(),
            speed_limit_kbps: 0,
            bookmarks: &[],
            history: &[],
            closed: &[],
            version: "0.0.0",
        };
        let value = serde_json::to_value(&snapshot).expect("serialize snapshot");
        assert_eq!(value["https_only"], serde_json::json!(false));
        assert_eq!(value["vertical_tabs"], serde_json::json!(false));
        assert_eq!(value["split_view"], serde_json::json!(false));
        assert_eq!(value["speed_limit_kbps"], serde_json::json!(0));
    }

    #[test]
    fn snapshot_exposes_vertical_tabs_and_split_view_flags() {
        let strings = Strings::new(Locale::En);
        let snapshot = Snapshot {
            tabs: Vec::new(),
            active_id: None,
            theme: ThemeName::Dark,
            accent: Some("#112233"),
            density: Density::Compact,
            ui_scale: 125,
            tab_style: TabStyle::Pill,
            monochrome_icons: true,
            reduce_motion: true,
            https_only: true,
            vertical_tabs: true,
            split_view: true,
            strings: &strings,
            panel: Panel::None,
            shields: ShieldsView {
                host: String::new(),
                level: ShieldLevel::Standard,
                blocked: 0,
                lists: 0,
                updated: None,
                refreshing: false,
            },
            mods: Vec::new(),
            downloads: Vec::new(),
            speed_limit_kbps: 512,
            bookmarks: &[],
            history: &[],
            closed: &[],
            version: "0.0.0",
        };
        let value = serde_json::to_value(&snapshot).expect("serialize snapshot");
        assert_eq!(value["vertical_tabs"], serde_json::json!(true));
        assert_eq!(value["split_view"], serde_json::json!(true));
        assert_eq!(value["speed_limit_kbps"], serde_json::json!(512));
        assert_eq!(value["accent"], serde_json::json!("#112233"));
        assert_eq!(value["density"], serde_json::json!("compact"));
        assert_eq!(value["ui_scale"], serde_json::json!(125));
        assert_eq!(value["tab_style"], serde_json::json!("pill"));
        assert_eq!(value["monochrome_icons"], serde_json::json!(true));
        assert_eq!(value["reduce_motion"], serde_json::json!(true));
    }

    #[test]
    fn chrome_commands_parse_vertical_tabs_and_split_view() {
        let vertical =
            serde_json::from_str::<ChromeCommand>(r#"{"cmd":"set_vertical_tabs","enabled":true}"#)
                .expect("set vertical tabs");
        assert!(matches!(
            vertical,
            ChromeCommand::SetVerticalTabs { enabled: true }
        ));
        let split =
            serde_json::from_str::<ChromeCommand>(r#"{"cmd":"set_split_view","enabled":false}"#)
                .expect("set split view");
        assert!(matches!(
            split,
            ChromeCommand::SetSplitView { enabled: false }
        ));
    }

    #[test]
    fn layout_rects_switches_between_top_bar_and_left_sidebar() {
        assert_eq!(
            layout_rects(1000.0, 700.0, false, 100),
            (
                rect_at(0.0, 0.0, 1000.0, CHROME_HEIGHT),
                rect_at(0.0, CHROME_HEIGHT, 1000.0, 700.0 - CHROME_HEIGHT),
            )
        );
        assert_eq!(
            layout_rects(1000.0, 700.0, true, 100),
            (
                rect_at(0.0, 0.0, VERTICAL_CHROME_WIDTH, 700.0),
                rect_at(VERTICAL_CHROME_WIDTH, 0.0, 760.0, 700.0),
            )
        );
        // Narrow windows cap the sidebar at half the window width.
        assert_eq!(
            layout_rects(400.0, 700.0, true, 100),
            (
                rect_at(0.0, 0.0, 200.0, 700.0),
                rect_at(200.0, 0.0, 200.0, 700.0),
            )
        );
        // Short windows clamp the horizontal content height at zero.
        assert_eq!(
            layout_rects(500.0, 50.0, false, 100),
            (
                rect_at(0.0, 0.0, 500.0, CHROME_HEIGHT),
                rect_at(0.0, CHROME_HEIGHT, 500.0, 0.0),
            )
        );
        // UI scale grows the chrome so the CSS zoom matches the WebView bounds.
        let scaled_chrome = CHROME_HEIGHT * 1.5;
        assert_eq!(
            layout_rects(1000.0, 700.0, false, 150),
            (
                rect_at(0.0, 0.0, 1000.0, scaled_chrome),
                rect_at(0.0, scaled_chrome, 1000.0, 700.0 - scaled_chrome),
            )
        );
    }

    #[test]
    fn split_content_rects_divides_content_with_a_one_pixel_gap() {
        let (left, right) = split_content_rects(rect_at(0.0, 81.0, 1000.0, 619.0));
        assert_eq!(left, rect_at(0.0, 81.0, 499.5, 619.0));
        assert_eq!(right, rect_at(500.5, 81.0, 499.5, 619.0));

        let (left, right) = split_content_rects(rect_at(240.0, 0.0, 760.0, 700.0));
        assert_eq!(left, rect_at(240.0, 0.0, 379.5, 700.0));
        assert_eq!(right, rect_at(620.5, 0.0, 379.5, 700.0));

        // Degenerate widths never produce negative sizes.
        let (left, right) = split_content_rects(rect_at(10.0, 20.0, 0.0, 30.0));
        assert_eq!(left, rect_at(10.0, 20.0, 0.0, 30.0));
        assert_eq!(right, rect_at(10.0, 20.0, 0.0, 30.0));
    }

    #[test]
    fn split_pair_selects_next_tab_and_wraps_around() {
        let ids = [10, 20, 30];
        assert_eq!(split_pair(&ids, Some(10), true), Some((0, 1)));
        assert_eq!(split_pair(&ids, Some(20), true), Some((1, 2)));
        assert_eq!(split_pair(&ids, Some(30), true), Some((2, 0)));
        assert_eq!(split_pair(&ids, Some(10), false), None);
        assert_eq!(split_pair(&[10], Some(10), true), None);
        assert_eq!(split_pair(&[], None, true), None);
        assert_eq!(split_pair(&ids, None, true), None);
        assert_eq!(split_pair(&ids, Some(99), true), None);
    }

    #[test]
    fn chrome_commands_parse_reopen_and_find_with_default_forward() {
        let reopen: ChromeCommand =
            serde_json::from_str(r#"{"cmd":"reopen_tab"}"#).expect("reopen");
        assert!(matches!(reopen, ChromeCommand::ReopenTab));

        let found =
            serde_json::from_str::<ChromeCommand>(r#"{"cmd":"find_in_page","text":"rust"}"#)
                .expect("find default forward");
        match found {
            ChromeCommand::FindInPage { text, forward } => {
                assert_eq!(text, "rust");
                assert!(forward, "missing forward must default to true");
            }
            other => panic!("unexpected command: {other:?}"),
        }
        assert!(matches!(
            serde_json::from_str::<ChromeCommand>(
                r#"{"cmd":"find_in_page","text":"rust","forward":false}"#
            ),
            Ok(ChromeCommand::FindInPage { forward: false, .. })
        ));
    }

    #[test]
    fn i18n_key_table_lists_every_chrome_string_once() {
        assert_eq!(I18N_KEYS.len(), 152);
        let unique: HashSet<&str> = I18N_KEYS.into_iter().collect();
        assert_eq!(unique.len(), I18N_KEYS.len());
    }

    #[test]
    fn bookmarks_toggle_remove_and_keep_titles_in_sync() {
        let mut bookmarks = Vec::new();
        assert!(toggle_bookmark_entry(
            &mut bookmarks,
            "https://a.test/",
            "A",
            "Untitled"
        ));
        assert_eq!(bookmarks.len(), 1);
        assert_eq!(bookmarks[0].title, "A");
        // An empty title falls back to the caller-provided title.
        assert!(toggle_bookmark_entry(
            &mut bookmarks,
            "https://b.test/",
            "",
            "Untitled"
        ));
        assert_eq!(bookmarks[0].url, "https://b.test/");
        assert_eq!(bookmarks[0].title, "Untitled");
        // Toggling an existing URL removes it; non-web URLs are ignored.
        assert!(toggle_bookmark_entry(
            &mut bookmarks,
            "https://b.test/",
            "B",
            "Untitled"
        ));
        assert_eq!(bookmarks.len(), 1);
        assert!(!toggle_bookmark_entry(
            &mut bookmarks,
            "javascript:alert(1)",
            "x",
            "Untitled"
        ));
        // Removing a missing bookmark changes nothing.
        assert!(!remove_bookmark_entry(
            &mut bookmarks,
            "https://missing.test/"
        ));
        assert!(remove_bookmark_entry(&mut bookmarks, "https://a.test/"));
        assert!(bookmarks.is_empty());
        // Late page titles propagate to matching bookmark and history rows.
        let mut history = vec![LinkEntry {
            url: "https://a.test/".to_owned(),
            title: String::new(),
        }];
        assert!(toggle_bookmark_entry(
            &mut bookmarks,
            "https://a.test/",
            "",
            "Untitled"
        ));
        assert!(apply_library_title(
            &mut bookmarks,
            &mut history,
            "https://a.test/",
            " Title "
        ));
        assert_eq!(bookmarks[0].title, "Title");
        assert_eq!(history[0].title, "Title");
        assert!(!apply_library_title(
            &mut bookmarks,
            &mut history,
            "https://a.test/",
            "Title"
        ));
        assert!(!apply_library_title(
            &mut bookmarks,
            &mut history,
            "https://a.test/",
            ""
        ));
    }

    #[test]
    fn library_file_roundtrips_and_drops_invalid_entries() {
        let dir = unique_temp_dir("library");
        let path = dir.join("library.json");
        let file = LibraryFile {
            bookmarks: vec![
                LinkEntry {
                    url: " https://a.test/ ".to_owned(),
                    title: " A ".to_owned(),
                },
                LinkEntry {
                    url: "https://a.test/".to_owned(),
                    title: "dup".to_owned(),
                },
                LinkEntry {
                    url: "file:///etc/passwd".to_owned(),
                    title: "bad".to_owned(),
                },
            ],
            history: vec![
                LinkEntry {
                    url: "https://b.test/".to_owned(),
                    title: String::new(),
                },
                LinkEntry {
                    url: String::new(),
                    title: "empty".to_owned(),
                },
            ],
        };
        write_library_file(&path, &file).expect("write library");
        assert!(!path.with_extension("json.tmp").exists());
        let loaded = load_library_file(&path);
        assert_eq!(loaded.bookmarks.len(), 1);
        assert_eq!(loaded.bookmarks[0].url, "https://a.test/");
        assert_eq!(loaded.bookmarks[0].title, "A");
        assert_eq!(loaded.history.len(), 1);
        assert_eq!(loaded.history[0].url, "https://b.test/");
        // Missing or corrupt files yield an empty library instead of failing.
        assert!(
            load_library_file(&dir.join("missing.json"))
                .bookmarks
                .is_empty()
        );
        fs::write(&path, b"{not json").expect("write corrupt library");
        let corrupt = load_library_file(&path);
        assert!(corrupt.bookmarks.is_empty());
        assert!(corrupt.history.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn web_host_extracts_lowercase_host_for_web_urls_only() {
        assert_eq!(
            web_host("https://Example.COM/path?q=1").as_deref(),
            Some("example.com")
        );
        assert_eq!(
            web_host("http://sub.example.com:8080/").as_deref(),
            Some("sub.example.com")
        );
        assert_eq!(web_host("fulgens://localhost/start.html"), None);
        assert_eq!(web_host("about:blank"), None);
        assert_eq!(web_host("file:///tmp/x"), None);
        assert_eq!(web_host("not a url"), None);
    }

    #[test]
    fn cosmetic_script_is_none_when_nothing_is_injected() {
        assert_eq!(cosmetic_script(&CosmeticResult::default()), None);
        let blank = CosmeticResult {
            hide_selectors: vec!["  ".to_owned()],
            injected_script: " \n ".to_owned(),
            generichide: false,
        };
        assert_eq!(cosmetic_script(&blank), None);
    }

    #[test]
    fn cosmetic_script_injects_hide_selectors_as_a_style_tag() {
        let result = CosmeticResult {
            hide_selectors: vec![".ad-banner".to_owned()],
            injected_script: String::new(),
            generichide: false,
        };
        let script = cosmetic_script(&result).expect("cosmetic script");
        assert!(script.contains("__fulgens_cosmetic"));
        assert!(script.contains("createElement('style')"));
        let css_json = serde_json::to_string(&fulgens_shields::cosmetic_css(&result)).unwrap();
        assert!(script.contains(&css_json));
    }

    #[test]
    fn cosmetic_script_wraps_scriptlets_in_try_catch() {
        let result = CosmeticResult {
            hide_selectors: Vec::new(),
            injected_script: "console.log('fulgens')".to_owned(),
            generichide: false,
        };
        let script = cosmetic_script(&result).expect("cosmetic script");
        assert_eq!(script, "try{console.log('fulgens')}catch(e){}");
    }

    #[test]
    fn cosmetic_script_combines_hide_selectors_and_scriptlets() {
        let result = CosmeticResult {
            hide_selectors: vec![".ad-banner".to_owned()],
            injected_script: "console.log('fulgens')".to_owned(),
            generichide: false,
        };
        let script = cosmetic_script(&result).expect("cosmetic script");
        assert!(script.contains("createElement('style')"));
        let css_json = serde_json::to_string(&fulgens_shields::cosmetic_css(&result)).unwrap();
        assert!(script.contains(&css_json));
        assert!(script.contains("try{console.log('fulgens')}catch(e){}"));
    }
}
