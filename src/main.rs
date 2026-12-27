//! Fulgens desktop shell: one tao window, a chrome WebView, and one child WebView per tab.

#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

use std::borrow::Cow;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use fulgens_core::config::Config;
use fulgens_core::i18n::{I18n, Locale};
use fulgens_core::paths;
use fulgens_core::theme::{ThemeName, ThemeTokens};
use serde::{Deserialize, Serialize};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Icon, Window, WindowBuilder};
use url::Url;
use wry::dpi::{LogicalPosition, LogicalSize as WryLogicalSize};
use wry::http::header::{CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, HeaderValue};
use wry::http::{Request, Response, StatusCode};
use wry::{NewWindowResponse, PageLoadEvent, Rect, WebView, WebViewBuilder};

const APP_NAME: &str = "Fulgens";
const CHROME_URL: &str = "fulgens://localhost/index.html";
const START_URL: &str = "fulgens://localhost/start.html";
const SEARCH_ENDPOINT: &str = "https://duckduckgo.com/";

/// Logical height of the chrome WebView: 40px tab strip + 41px toolbar.
const CHROME_HEIGHT: f64 = 81.0;
const INITIAL_WIDTH: f64 = 1280.0;
const INITIAL_HEIGHT: f64 = 800.0;
const MIN_WIDTH: f64 = 720.0;
const MIN_HEIGHT: f64 = 480.0;

const SESSION_MAX_TABS: usize = 20;
const MAX_URL_LEN: usize = 8192;

const CSP: &str = "default-src 'self'; style-src 'self'; script-src 'self'; img-src 'self' data:; connect-src 'self'";

const CHROME_TEMPLATE: &str = include_str!("chrome/index.html");
const APP_CSS: &str = include_str!("chrome/app.css");
const APP_JS: &str = include_str!("chrome/app.js");
const START_TEMPLATE: &str = include_str!("chrome/start.html");
const START_CSS: &str = include_str!("chrome/start.css");
const START_JS: &str = include_str!("chrome/start.js");
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/fulgens-256.png");
const LOGO_PNG: &[u8] = include_bytes!("../assets/fulgens-128.png");

/// Every Fluent key shipped in `locales/*/main.txt`.
const I18N_KEYS: [&str; 11] = [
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
    let theme = config.appearance.theme;
    let locale = Locale::parse(&config.locale.language);
    let strings = Strings::new(locale);
    let server = Arc::new(Mutex::new(ServeState { theme, locale }));

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let mut builder = WindowBuilder::new()
        .with_title(APP_NAME)
        .with_inner_size(LogicalSize::new(INITIAL_WIDTH, INITIAL_HEIGHT))
        .with_min_inner_size(LogicalSize::new(MIN_WIDTH, MIN_HEIGHT))
        .with_visible(false);
    if let Some(icon) = load_icon() {
        builder = builder.with_window_icon(Some(icon));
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

fn load_icon() -> Option<Icon> {
    let image = match image::load_from_memory(APP_ICON_PNG) {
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

#[derive(Clone, Copy)]
struct ServeState {
    theme: ThemeName,
    locale: Locale,
}

#[derive(Clone, Serialize)]
struct Strings {
    app_name: String,
    tab_new: String,
    tab_close: String,
    untitled: String,
    omnibox_placeholder: String,
    toolbar_back: String,
    toolbar_forward: String,
    toolbar_reload: String,
    theme_toggle: String,
}

impl Strings {
    fn new(locale: Locale) -> Self {
        let i18n = I18n::new(locale);
        Self {
            app_name: i18n.t("app-name"),
            tab_new: i18n.t("tab-new"),
            tab_close: i18n.t("tab-close"),
            untitled: i18n.t("untitled"),
            omnibox_placeholder: i18n.t("omnibox-placeholder"),
            toolbar_back: i18n.t("toolbar-back"),
            toolbar_forward: i18n.t("toolbar-forward"),
            toolbar_reload: i18n.t("toolbar-reload"),
            theme_toggle: i18n.t("theme-toggle"),
        }
    }
}

fn theme_css(theme: ThemeName) -> String {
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
    } = theme.tokens();
    let color_scheme = match theme {
        ThemeName::Light => "light",
        ThemeName::Dark | ThemeName::Amoled => "dark",
    };
    format!(
        ":root {{ color-scheme: {color_scheme}; --bg-base: {bg_base}; --surface-1: {surface_1}; --surface-2: {surface_2}; --border-subtle: {border_subtle}; --text-1: {text_1}; --text-2: {text_2}; --accent: {accent}; --accent-hover: {accent_hover}; --accent-pressed: {accent_pressed}; --success: {success}; --warning: {warning}; --danger: {danger}; }}\n"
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
            Cow::Owned(theme_css(state.theme).into_bytes()),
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
    let state = *server
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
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
}

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum ChromeCommand {
    Ready,
    NewTab,
    CloseTab { id: u64 },
    ActivateTab { id: u64 },
    Navigate { input: String },
    Back,
    Forward,
    Reload,
    CycleTheme,
}

struct Tab {
    id: u64,
    /// Empty until the page reports a non-empty document title.
    title: String,
    url: String,
    loading: bool,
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
    strings: &'a Strings,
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
    server: Arc<Mutex<ServeState>>,
    proxy: EventLoopProxy<UserEvent>,
}

fn window_logical_size(window: &Window) -> Option<(f64, f64)> {
    let size = window.inner_size().to_logical::<f64>(window.scale_factor());
    (size.width > 0.0 && size.height > 0.0).then_some((size.width, size.height))
}

fn chrome_rect(width: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(0.0, 0.0).into(),
        size: WryLogicalSize::new(width, CHROME_HEIGHT).into(),
    }
}

fn content_rect(width: f64, height: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(0.0, CHROME_HEIGHT).into(),
        size: WryLogicalSize::new(width, (height - CHROME_HEIGHT).max(0.0)).into(),
    }
}

fn build_chrome(
    window: &Window,
    proxy: EventLoopProxy<UserEvent>,
    server: Arc<Mutex<ServeState>>,
) -> Result<WebView, wry::Error> {
    let width = window_logical_size(window)
        .map(|(width, _)| width)
        .unwrap_or(INITIAL_WIDTH);
    WebViewBuilder::new()
        .with_url(to_wry_url(CHROME_URL))
        .with_bounds(chrome_rect(width))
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

fn build_tab(
    window: &Window,
    id: u64,
    url: &str,
    bounds: Rect,
    visible: bool,
    proxy: EventLoopProxy<UserEvent>,
    server: Arc<Mutex<ServeState>>,
) -> Result<WebView, wry::Error> {
    let nav_proxy = proxy.clone();
    let title_proxy = proxy.clone();
    let load_proxy = proxy;
    WebViewBuilder::new()
        .with_url(to_wry_url(url))
        .with_bounds(bounds)
        .with_visible(visible)
        .with_custom_protocol("fulgens".into(), move |_webview_id, request| {
            serve_request(&server, &request)
        })
        .with_navigation_handler(move |raw| {
            let _ = nav_proxy.send_event(UserEvent::TabNav {
                id,
                url: from_wry_url(&raw),
            });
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
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .build_as_child(window)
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
        let chrome = build_chrome(&window, proxy.clone(), Arc::clone(&server))?;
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
            session_path: paths::data_dir().join("session.json"),
            server,
            proxy,
        };
        app.relayout();
        let (urls, active_index) = load_session(&app.session_path);
        app.restore_tabs(&urls, active_index)?;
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

    fn relayout(&self) {
        let Some((width, height)) = window_logical_size(&self.window) else {
            return;
        };
        if let Err(err) = self.chrome.set_bounds(chrome_rect(width)) {
            eprintln!("fulgens: failed to resize the chrome WebView: {err}");
        }
        if height <= CHROME_HEIGHT {
            return;
        }
        if let Some(tab) = self.active_tab()
            && let Err(err) = tab.webview.set_bounds(content_rect(width, height))
        {
            eprintln!("fulgens: failed to resize tab {}: {err}", tab.id);
        }
    }

    fn activate(&mut self, id: u64) {
        if !self.tabs.iter().any(|tab| tab.id == id) {
            return;
        }
        self.active = Some(id);
        for tab in &self.tabs {
            let visible = tab.id == id;
            if let Err(err) = tab.webview.set_visible(visible) {
                eprintln!(
                    "fulgens: failed to toggle visibility of tab {}: {err}",
                    tab.id
                );
            }
        }
        self.relayout();
        if let Some(tab) = self.active_tab()
            && let Err(err) = tab.webview.focus()
        {
            eprintln!("fulgens: failed to focus tab {}: {err}", tab.id);
        }
    }

    fn create_tab(&mut self, url: &str, visible: bool) -> Result<u64, wry::Error> {
        let id = self.next_id;
        let bounds = window_logical_size(&self.window)
            .map(|(width, height)| content_rect(width, height))
            .unwrap_or_default();
        let webview = build_tab(
            &self.window,
            id,
            url,
            bounds,
            visible,
            self.proxy.clone(),
            Arc::clone(&self.server),
        )?;
        self.next_id += 1;
        self.tabs.push(Tab {
            id,
            title: String::new(),
            url: url.to_owned(),
            loading: true,
            webview,
        });
        Ok(id)
    }

    fn open_new_tab(&mut self) -> Result<(), wry::Error> {
        let id = self.create_tab(START_URL, false)?;
        self.activate(id);
        // Hand focus back to the chrome so the start page's omnibox takes input right away.
        if let Err(err) = self.chrome.focus() {
            eprintln!("fulgens: failed to focus the chrome WebView: {err}");
        }
        self.save_session();
        self.push_snapshot();
        Ok(())
    }

    fn close_tab(&mut self, id: u64) {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        let was_active = self.active == Some(id);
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
        }
        self.save_session();
        self.push_snapshot();
    }

    fn navigate(&mut self, input: &str) {
        let Some(url) = resolve_input(input) else {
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
        tab.url = url;
        tab.loading = true;
        if let Err(err) = tab.webview.focus() {
            eprintln!("fulgens: failed to focus tab {}: {err}", tab.id);
        }
        self.push_snapshot();
        self.save_session();
    }

    fn webview_command(&self, name: &str, action: fn(&WebView) -> Result<(), wry::Error>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        if let Err(err) = action(&tab.webview) {
            eprintln!("fulgens: {name} failed for tab {}: {err}", tab.id);
        }
    }

    fn cycle_theme(&mut self) {
        let next = match self.theme {
            ThemeName::Dark => ThemeName::Light,
            ThemeName::Light => ThemeName::Amoled,
            ThemeName::Amoled => ThemeName::Dark,
        };
        self.theme = next;
        self.config.appearance.theme = next;
        {
            let mut state = self
                .server
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.theme = next;
        }
        if let Err(err) = self.config.save(&self.config_path) {
            eprintln!(
                "fulgens: failed to save config to {}: {err}",
                self.config_path.display()
            );
        }
        self.push_snapshot();
    }

    fn snapshot(&self) -> Snapshot<'_> {
        let tabs = self
            .tabs
            .iter()
            .map(|tab| TabSnapshot {
                id: tab.id,
                title: if tab.title.is_empty() {
                    self.strings.untitled.clone()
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
            strings: &self.strings,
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
                        tab.url = url;
                        true
                    }
                    _ => false,
                };
                if changed {
                    self.push_snapshot();
                }
            }
            UserEvent::TabTitle { id, title } => {
                let title = title.trim();
                let changed = match self.tab_mut(id) {
                    Some(tab) if tab.title != title => {
                        tab.title = title.to_owned();
                        true
                    }
                    _ => false,
                };
                if changed {
                    self.push_snapshot();
                }
            }
            UserEvent::TabLoad { id, event, url } => {
                let updated = match self.tab_mut(id) {
                    Some(tab) => {
                        if !url.is_empty() {
                            tab.url = url;
                        }
                        tab.loading = matches!(event, PageLoadEvent::Started);
                        true
                    }
                    None => false,
                };
                if updated {
                    self.push_snapshot();
                }
            }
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
            theme: ThemeName::Dark,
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
        let dark = theme_css(ThemeName::Dark);
        assert!(dark.contains("color-scheme: dark"));
        assert!(dark.contains("--bg-base: #0B0D10"));
        assert!(dark.contains("--surface-1: #14181F"));
        assert!(dark.contains("--accent: #F26B2E"));
        assert!(dark.contains("--accent-hover: #FF7F42"));
        assert!(dark.contains("--accent-pressed: #C63D1A"));
        assert!(dark.contains("--danger: #E5484D"));

        let light = theme_css(ThemeName::Light);
        assert!(light.contains("color-scheme: light"));
        assert!(light.contains("--bg-base: #FAF7F2"));
        assert!(light.contains("--accent: #D9541C"));

        let amoled = theme_css(ThemeName::Amoled);
        assert!(amoled.contains("color-scheme: dark"));
        assert!(amoled.contains("--bg-base: #000000"));
        assert!(amoled.contains("--surface-1: #0A0B0D"));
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
            assert_eq!(strings.len(), 9);
            for key in [
                "app_name",
                "tab_new",
                "tab_close",
                "untitled",
                "omnibox_placeholder",
                "toolbar_back",
                "toolbar_forward",
                "toolbar_reload",
                "theme_toggle",
            ] {
                assert!(strings.contains_key(key), "{key}");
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
}
