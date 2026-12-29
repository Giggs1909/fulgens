//! Fulgens CEF engine host (spike).
//!
//! Native CEF 158 window (Alloy/Views) hosting the real Fulgens chrome on a
//! custom `fulgens://` scheme, real multi-tab content `BrowserView`s, Shields
//! request blocking + cosmetic filtering through `fulgens-shields`, and
//! JS -> Rust IPC through the scheme handler.

use cef::*;
use fulgens_core::config::{Appearance, Density, TabStyle};
use fulgens_core::theme::ThemeName;
use fulgens_shields::{CosmeticResult, ShieldLevel, ShieldsRuntime};
use std::cell::RefCell;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

mod scheme;
mod win;

use scheme::FulgensSchemeFactory;

const APP_ICON_ID: i32 = 101;
const CHROME_HEIGHT: i32 = 81;
const INITIAL_WIDTH: i32 = 1280;
const INITIAL_HEIGHT: i32 = 800;
const CHROME_URL: &str = "fulgens://localhost/index.html";
const START_URL: &str = "fulgens://localhost/start.html";
const SEARCH_ENDPOINT: &str = "https://duckduckgo.com/";

#[derive(Clone)]
pub(crate) struct Shared {
    pub(crate) shields: Arc<Mutex<ShieldsRuntime>>,
    pub(crate) appearance: Arc<Mutex<Appearance>>,
}

static SHARED: OnceLock<Shared> = OnceLock::new();

pub(crate) fn shared() -> Shared {
    SHARED
        .get()
        .expect("Fulgens shared state must be initialized before CEF")
        .clone()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

// ---------------------------------------------------------------- UI-thread tasks

wrap_task! {
    struct UiTask {
        job: Arc<Mutex<Option<Box<dyn FnOnce() + Send + 'static>>>>,
    }

    impl Task {
        fn execute(&self) {
            let job = lock(&self.job).take();
            if let Some(job) = job {
                job();
            }
        }
    }
}

pub(crate) fn post_ui(job: impl FnOnce() + Send + 'static) {
    let job: Box<dyn FnOnce() + Send + 'static> = Box::new(job);
    let mut task = UiTask::new(Arc::new(Mutex::new(Some(job))));
    post_task(ThreadId::UI, Some(&mut task));
}

// ---------------------------------------------------------------- library / entry

pub struct Library;

pub fn load_cef() -> Library {
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    Library
}

pub fn run_main(main_args: &MainArgs, cmd_line: &CommandLine, sandbox_info: *mut u8) {
    let switch = CefString::from("type");
    let is_browser_process = cmd_line.has_switch(Some(&switch)) != 1;

    // Custom schemes must be registered in every process, so the subprocess
    // path needs the app too.
    let mut app = FulgensApp::new();
    let ret = execute_process(Some(main_args), Some(&mut app), sandbox_info);
    if is_browser_process {
        assert_eq!(ret, -1, "cannot execute browser process");
    } else {
        let process_type = CefString::from(&cmd_line.switch_value(Some(&switch))).to_string();
        assert!(
            ret >= 0,
            "cannot execute non-browser process: {process_type}"
        );
        return;
    }

    let _ = SHARED.set(Shared {
        shields: Arc::new(Mutex::new(ShieldsRuntime::new(
            fulgens_core::paths::data_dir(),
        ))),
        appearance: Arc::new(Mutex::new(Appearance::default())),
    });

    if let Some(global) = command_line_get_global() {
        global.append_switch(Some(&CefString::from("use-alloy-style")));
    }

    let settings = Settings {
        no_sandbox: !cfg!(feature = "sandbox") as _,
        chrome_app_icon_id: APP_ICON_ID as _,
        ..Default::default()
    };
    assert_eq!(
        initialize(
            Some(main_args),
            Some(&settings),
            Some(&mut app),
            sandbox_info
        ),
        1,
        "cef_initialize failed"
    );

    run_message_loop();
    shutdown();
}

// ---------------------------------------------------------------- input resolution

fn search_url(query: &str) -> String {
    let params = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("q", query)
        .finish();
    format!("{SEARCH_ENDPOINT}?{params}")
}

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

fn resolve_input(raw: &str) -> Option<String> {
    let input = raw.trim();
    if input.is_empty() {
        return None;
    }
    let lower = input.to_ascii_lowercase();
    for scheme in ["http://", "https://", "fulgens://", "about:", "file://"] {
        if lower.starts_with(scheme) {
            if input.len() > scheme.len()
                && let Ok(url) = url::Url::parse(input)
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
    if looks_like_host && let Ok(url) = url::Url::parse(&format!("https://{input}")) {
        return Some(url.to_string());
    }
    Some(search_url(input))
}

fn apply_https_only(url: &str, enabled: bool) -> String {
    if !enabled {
        return url.to_owned();
    }
    let Ok(mut parsed) = url::Url::parse(url) else {
        return url.to_owned();
    };
    if parsed.scheme() == "http" && parsed.set_scheme("https").is_ok() {
        parsed.to_string()
    } else {
        url.to_owned()
    }
}

fn web_host(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed.host_str()?;
    if host.is_empty() {
        None
    } else {
        Some(host.to_ascii_lowercase())
    }
}

// ---------------------------------------------------------------- enum string maps

fn theme_name(theme: ThemeName) -> &'static str {
    match theme {
        ThemeName::Light => "light",
        ThemeName::Dark => "dark",
        ThemeName::Amoled => "amoled",
    }
}

fn parse_theme(value: &str) -> Option<ThemeName> {
    match value {
        "light" => Some(ThemeName::Light),
        "dark" => Some(ThemeName::Dark),
        "amoled" => Some(ThemeName::Amoled),
        _ => None,
    }
}

fn density_name(density: Density) -> &'static str {
    match density {
        Density::Compact => "compact",
        Density::Comfortable => "comfortable",
        Density::Spacious => "spacious",
    }
}

fn parse_density(value: &str) -> Option<Density> {
    match value {
        "compact" => Some(Density::Compact),
        "comfortable" => Some(Density::Comfortable),
        "spacious" => Some(Density::Spacious),
        _ => None,
    }
}

fn tab_style_name(style: TabStyle) -> &'static str {
    match style {
        TabStyle::Rounded => "rounded",
        TabStyle::Square => "square",
        TabStyle::Pill => "pill",
    }
}

fn parse_tab_style(value: &str) -> Option<TabStyle> {
    match value {
        "rounded" => Some(TabStyle::Rounded),
        "square" => Some(TabStyle::Square),
        "pill" => Some(TabStyle::Pill),
        _ => None,
    }
}

fn shield_level_name(level: ShieldLevel) -> &'static str {
    match level {
        ShieldLevel::Off => "off",
        ShieldLevel::Relaxed => "relaxed",
        ShieldLevel::Standard => "standard",
        ShieldLevel::Strict => "strict",
    }
}

fn parse_shield_level(value: &str) -> Option<ShieldLevel> {
    match value {
        "off" => Some(ShieldLevel::Off),
        "relaxed" => Some(ShieldLevel::Relaxed),
        "standard" => Some(ShieldLevel::Standard),
        "strict" => Some(ShieldLevel::Strict),
        _ => None,
    }
}

fn resource_type_name(resource_type: ResourceType) -> &'static str {
    match resource_type {
        ResourceType::MAIN_FRAME => "main_frame",
        ResourceType::SUB_FRAME => "subdocument",
        ResourceType::STYLESHEET => "stylesheet",
        ResourceType::SCRIPT => "script",
        ResourceType::IMAGE => "image",
        ResourceType::FONT_RESOURCE => "font",
        ResourceType::MEDIA => "media",
        ResourceType::XHR => "xhr",
        ResourceType::PING => "ping",
        ResourceType::CSP_REPORT => "csp_report",
        _ => "other",
    }
}

fn cosmetic_script(resources: &CosmeticResult) -> Option<String> {
    let css = fulgens_shields::cosmetic_css(resources);
    let scriptlet = resources.injected_script.trim();
    if css.is_empty() && scriptlet.is_empty() {
        return None;
    }
    let mut script = String::new();
    if !css.is_empty() {
        let css = serde_json::to_string(&css).ok()?;
        script.push_str("(function(){var s=document.getElementById('__fulgens_cosmetic');if(!s){s=document.createElement('style');s.id='__fulgens_cosmetic';(document.head||document.documentElement).appendChild(s);}s.textContent=");
        script.push_str(&css);
        script.push_str(";})();");
    }
    if !scriptlet.is_empty() {
        script.push_str("try{");
        script.push_str(scriptlet);
        script.push_str("}catch(e){}");
    }
    Some(script)
}

fn cosmetic_script_for(url: &str) -> Option<String> {
    if web_host(url).is_none() {
        return None;
    }
    let shared = shared();
    let resources = lock(&shared.shields).cosmetic_resources(url);
    cosmetic_script(&resources)
}

// ---------------------------------------------------------------- host state (UI thread)

struct Tab {
    id: u64,
    title: String,
    url: String,
    loading: bool,
    can_back: bool,
    can_forward: bool,
    view: BrowserView,
    browser: Option<Browser>,
}

struct Host {
    window: Window,
    chrome_browser: Option<Browser>,
    tabs: Vec<Tab>,
    active: Option<u64>,
    next_id: u64,
    panel: String,
    https_only: bool,
    vertical_tabs: bool,
    split_view: bool,
    refreshing_shields: bool,
    window_layout: Option<BoxLayout>,
}

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
    static PENDING_CHROME: RefCell<Option<BrowserView>> = const { RefCell::new(None) };
}

impl Host {
    fn relayout(&mut self) {
        // Absolute positioning of child views is not supported in CEF Views;
        // the box layout sizes the chrome view (preferred height 81) and gives
        // the rest to the visible tab view (flex 1).
        for tab in &self.tabs {
            let active = Some(tab.id) == self.active;
            let view = View::from(&tab.view);
            view.set_visible(active as i32);
        }
        self.window.layout();
    }
}

fn with_host<R>(f: impl FnOnce(&mut Host) -> R) -> Option<R> {
    HOST.with(|cell| cell.borrow_mut().as_mut().map(f))
}

fn take_host() -> Option<Host> {
    HOST.with(|cell| cell.borrow_mut().take())
}

fn put_host(host: Host) {
    HOST.with(|cell| *cell.borrow_mut() = Some(host));
}

/// Relayouts without holding the HOST borrow, so CEF callbacks may re-enter.
fn relayout_host() {
    let Some(mut host) = take_host() else {
        return;
    };
    host.relayout();
    put_host(host);
}

fn update_tab(tab_id: u64, f: impl FnOnce(&mut Tab)) -> bool {
    with_host(|host| {
        let Some(tab) = host.tabs.iter_mut().find(|tab| tab.id == tab_id) else {
            return false;
        };
        f(tab);
        true
    })
    .unwrap_or(false)
}

fn snapshot_json(host: &Host, shared: &Shared) -> String {
    let tabs: Vec<serde_json::Value> = host
        .tabs
        .iter()
        .map(|tab| {
            serde_json::json!({
                "id": tab.id,
                "title": if tab.title.is_empty() { "Untitled".to_string() } else { tab.title.clone() },
                "url": tab.url,
                "loading": tab.loading,
                "active": Some(tab.id) == host.active,
                "can_back": tab.can_back,
                "can_forward": tab.can_forward,
            })
        })
        .collect();

    let active_url = host
        .tabs
        .iter()
        .find(|tab| Some(tab.id) == host.active)
        .map(|tab| tab.url.as_str())
        .unwrap_or("");
    let host_name = web_host(active_url).unwrap_or_default();
    let shields = lock(&shared.shields);
    let stats = shields.stats();
    let level = if host_name.is_empty() {
        ShieldLevel::Standard
    } else {
        shields.site_level(&host_name)
    };
    let shields_view = serde_json::json!({
        "host": host_name,
        "level": shield_level_name(level),
        "blocked": stats.blocked_requests,
        "lists": stats.lists_enabled,
        "updated": stats.last_updated,
        "refreshing": host.refreshing_shields,
    });
    drop(shields);

    let appearance = lock(&shared.appearance).clone();
    serde_json::json!({
        "tabs": tabs,
        "active_id": host.active,
        "theme": theme_name(appearance.theme),
        "accent": appearance.accent,
        "density": density_name(appearance.density),
        "ui_scale": appearance.ui_scale,
        "tab_style": tab_style_name(appearance.tab_style),
        "monochrome_icons": appearance.monochrome_icons,
        "reduce_motion": appearance.reduce_motion,
        "https_only": host.https_only,
        "vertical_tabs": host.vertical_tabs,
        "split_view": host.split_view,
        "strings": {},
        "panel": host.panel,
        "shields": shields_view,
        "mods": [],
        "downloads": [],
        "speed_limit_kbps": 0,
        "bookmarks": [],
        "history": [],
        "closed": [],
        "version": env!("CARGO_PKG_VERSION"),
    })
    .to_string()
}

fn push_snapshot() {
    let shared = shared();
    let script = HOST.with(|cell| {
        let borrowed = cell.borrow();
        let host = borrowed.as_ref()?;
        let frame = host
            .chrome_browser
            .as_ref()
            .and_then(|browser| browser.main_frame())?;
        let snapshot = snapshot_json(host, &shared);
        Some((
            frame,
            format!("window.__fulgens && window.__fulgens.update({snapshot});"),
        ))
    });
    if let Some((frame, script)) = script {
        frame.execute_java_script(Some(&CefString::from(script.as_str())), None, 0);
    }
}

// ---------------------------------------------------------------- tab management

fn create_tab(url: &str) -> Option<u64> {
    let id = with_host(|host| {
        let id = host.next_id;
        host.next_id += 1;
        id
    })?;

    let page_url = Arc::new(Mutex::new(url.to_string()));
    let mut client = FulgensClient::new(
        TabRequestHandler::new(id, page_url.clone()),
        TabLoadHandler::new(id, page_url.clone()),
        TabDisplayHandler::new(id, page_url.clone()),
        TabLifeSpanHandler::new(),
    );
    let settings = BrowserSettings::default();
    let mut view_delegate = FulgensBrowserViewDelegate::new(Size {
        width: 0,
        height: 0,
    });
    let target = CefString::from(url);
    let browser_view = browser_view_create(
        Some(&mut client),
        Some(&target),
        Some(&settings),
        None,
        None,
        Some(&mut view_delegate),
    )?;
    let mut tab_view = View::from(&browser_view);

    let mut host = take_host()?;
    host.window.add_child_view(Some(&mut tab_view));
    if let Some(layout) = host.window_layout.as_ref() {
        layout.set_flex_for_view(Some(&mut tab_view), 1);
    }
    // The Browser is only created once the view is attached to a window.
    let browser = browser_view.browser();
    host.tabs.push(Tab {
        id,
        title: String::new(),
        url: url.to_string(),
        loading: true,
        can_back: false,
        can_forward: false,
        view: browser_view,
        browser,
    });
    host.active = Some(id);
    host.relayout();
    put_host(host);
    Some(id)
}

fn close_tab(id: u64) {
    let Some(mut host) = take_host() else {
        return;
    };
    let Some(index) = host.tabs.iter().position(|tab| tab.id == id) else {
        put_host(host);
        return;
    };
    let tab = host.tabs.remove(index);
    let mut view = View::from(&tab.view);
    host.window.remove_child_view(Some(&mut view));
    let was_active = host.active == Some(id);
    let empty = host.tabs.is_empty();
    if was_active {
        host.active = if empty {
            None
        } else {
            Some(host.tabs[index.min(host.tabs.len() - 1)].id)
        };
    }
    host.relayout();
    let window = host.window.clone();
    let keep_open = !empty;
    put_host(host);

    if let Some(browser_host) = tab.browser.as_ref().and_then(|browser| browser.host()) {
        browser_host.try_close_browser();
    }
    if keep_open {
        if was_active {
            push_snapshot();
        }
    } else {
        window.close();
        if HOST.with(|cell| cell.borrow().is_none()) {
            quit_message_loop();
        }
    }
}

fn activate_tab(id: u64) {
    let changed = with_host(|host| {
        if host.active == Some(id) || !host.tabs.iter().any(|tab| tab.id == id) {
            return false;
        }
        host.active = Some(id);
        true
    })
    .unwrap_or(false);
    if changed {
        relayout_host();
        push_snapshot();
    }
}

fn navigate_active(input: &str) {
    let Some(target) = resolve_input(input) else {
        return;
    };
    let https_only = with_host(|host| host.https_only).unwrap_or(true);
    let target = apply_https_only(&target, https_only);
    let frame = with_host(|host| {
        let active = host.active?;
        let tab = host.tabs.iter_mut().find(|tab| tab.id == active)?;
        tab.url = target.clone();
        tab.loading = true;
        tab.browser
            .as_ref()
            .and_then(|browser| browser.main_frame())
    })
    .flatten();
    if let Some(frame) = frame {
        frame.load_url(Some(&CefString::from(target.as_str())));
    }
    push_snapshot();
}

fn with_active_browser<R>(f: impl FnOnce(&Browser) -> R) -> Option<R> {
    let browser = with_host(|host| {
        let active = host.active?;
        let tab = host.tabs.iter().find(|tab| tab.id == active)?;
        tab.browser.clone()
    })
    .flatten()?;
    Some(f(&browser))
}

// ---------------------------------------------------------------- IPC commands

pub(crate) fn handle_ipc(body: &str) {
    let Ok(command) = serde_json::from_str::<serde_json::Value>(body) else {
        eprintln!("IPC_BAD {body}");
        return;
    };
    let cmd = command
        .get("cmd")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_string();
    match cmd.as_str() {
        "ready" => push_snapshot(),
        "new_tab" => {
            if create_tab(START_URL).is_some() {
                push_snapshot();
            }
        }
        "close_tab" => {
            if let Some(id) = command.get("id").and_then(|value| value.as_u64()) {
                close_tab(id);
            }
        }
        "activate_tab" => {
            if let Some(id) = command.get("id").and_then(|value| value.as_u64()) {
                activate_tab(id);
            }
        }
        "navigate" => {
            if let Some(input) = command.get("input").and_then(|value| value.as_str()) {
                navigate_active(input);
            }
        }
        "back" => {
            with_active_browser(|browser| browser.go_back());
        }
        "forward" => {
            with_active_browser(|browser| browser.go_forward());
        }
        "reload" => {
            with_active_browser(|browser| browser.reload());
        }
        "set_panel" => {
            let panel = command
                .get("panel")
                .and_then(|value| value.as_str())
                .unwrap_or("none")
                .to_string();
            with_host(|host| host.panel = panel);
            push_snapshot();
        }
        "cycle_theme" => {
            let shared = shared();
            let mut appearance = lock(&shared.appearance);
            appearance.theme = match appearance.theme {
                ThemeName::Dark => ThemeName::Light,
                ThemeName::Light => ThemeName::Amoled,
                ThemeName::Amoled => ThemeName::Dark,
            };
            drop(appearance);
            push_snapshot();
        }
        "set_theme" => {
            let theme = command
                .get("theme")
                .and_then(|value| value.as_str())
                .and_then(parse_theme);
            if let Some(theme) = theme {
                let shared = shared();
                lock(&shared.appearance).theme = theme;
                push_snapshot();
            }
        }
        "set_accent" => {
            let accent = command
                .get("accent")
                .and_then(|value| value.as_str())
                .filter(|value| !value.is_empty())
                .map(str::to_string);
            let shared = shared();
            lock(&shared.appearance).accent = accent;
            push_snapshot();
        }
        "set_density" => {
            let density = command
                .get("density")
                .and_then(|value| value.as_str())
                .and_then(parse_density);
            if let Some(density) = density {
                let shared = shared();
                lock(&shared.appearance).density = density;
                push_snapshot();
            }
        }
        "set_ui_scale" => {
            if let Some(scale) = command.get("scale").and_then(|value| value.as_u64()) {
                let shared = shared();
                lock(&shared.appearance).ui_scale = scale.clamp(50, 300) as u16;
                push_snapshot();
            }
        }
        "set_tab_style" => {
            let style = command
                .get("style")
                .and_then(|value| value.as_str())
                .and_then(parse_tab_style);
            if let Some(style) = style {
                let shared = shared();
                lock(&shared.appearance).tab_style = style;
                push_snapshot();
            }
        }
        "set_monochrome_icons" | "set_reduce_motion" => {
            if let Some(enabled) = command.get("enabled").and_then(|value| value.as_bool()) {
                let shared = shared();
                let mut appearance = lock(&shared.appearance);
                if cmd == "set_monochrome_icons" {
                    appearance.monochrome_icons = enabled;
                } else {
                    appearance.reduce_motion = enabled;
                }
                drop(appearance);
                push_snapshot();
            }
        }
        "set_https_only" | "set_vertical_tabs" | "set_split_view" => {
            if let Some(enabled) = command.get("enabled").and_then(|value| value.as_bool()) {
                with_host(|host| match cmd.as_str() {
                    "set_https_only" => host.https_only = enabled,
                    "set_vertical_tabs" => host.vertical_tabs = enabled,
                    _ => host.split_view = enabled,
                });
                push_snapshot();
            }
        }
        "set_shield_level" => {
            let site = command
                .get("host")
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_string();
            let level = command
                .get("level")
                .and_then(|value| value.as_str())
                .and_then(parse_shield_level);
            if let (Some(level), false) = (level, site.is_empty()) {
                let shared = shared();
                if let Err(err) = lock(&shared.shields).set_site_level(&site, level) {
                    println!("SHIELDS_POLICY_ERROR {err}");
                }
                push_snapshot();
            }
        }
        "refresh_shields" => {
            let already = with_host(|host| {
                if host.refreshing_shields {
                    return true;
                }
                host.refreshing_shields = true;
                false
            })
            .unwrap_or(true);
            if !already {
                push_snapshot();
                let shared = shared();
                std::thread::spawn(move || {
                    lock(&shared.shields).refresh();
                    post_ui(|| {
                        with_host(|host| host.refreshing_shields = false);
                        push_snapshot();
                    });
                });
            }
        }
        other => println!("CMD_UNHANDLED {other}"),
    }
}

// ---------------------------------------------------------------- request blocking / shields

wrap_resource_request_handler! {
    struct TabResourceRequestHandler {
        tab_id: u64,
        page_url: Arc<Mutex<String>>,
    }

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            let Some(request) = request else {
                return ReturnValue::CONTINUE;
            };
            let url = CefString::from(&request.url()).to_string();
            if web_host(&url).is_none() {
                return ReturnValue::CONTINUE;
            }
            let page_url = lock(&self.page_url).clone();
            let request_type = resource_type_name(request.resource_type());
            let method = CefString::from(&request.method()).to_string();
            let shared = shared();
            let decision = lock(&shared.shields).check_request(&url, &page_url, request_type, &method);
            match decision {
                Ok(decision) if decision.blocked => {
                    println!("SHIELDS_BLOCKED tab={} {url}", self.tab_id);
                    post_ui(push_snapshot);
                    ReturnValue::CANCEL
                }
                Ok(_) => ReturnValue::CONTINUE,
                Err(err) => {
                    println!("SHIELDS_ERROR {err}");
                    ReturnValue::CONTINUE
                }
            }
        }
    }
}

wrap_request_handler! {
    struct TabRequestHandler {
        tab_id: u64,
        page_url: Arc<Mutex<String>>,
    }

    impl RequestHandler {
        fn resource_request_handler(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            _is_navigation: i32,
            _is_download: i32,
            _request_initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut i32>,
        ) -> Option<ResourceRequestHandler> {
            Some(TabResourceRequestHandler::new(
                self.tab_id,
                self.page_url.clone(),
            ))
        }
    }
}

// ---------------------------------------------------------------- load / display / lifespan handlers

wrap_load_handler! {
    struct TabLoadHandler {
        tab_id: u64,
        page_url: Arc<Mutex<String>>,
    }

    impl LoadHandler {
        fn on_loading_state_change(
            &self,
            _browser: Option<&mut Browser>,
            is_loading: i32,
            can_go_back: i32,
            can_go_forward: i32,
        ) {
            if update_tab(self.tab_id, |tab| {
                tab.loading = is_loading != 0;
                tab.can_back = can_go_back != 0;
                tab.can_forward = can_go_forward != 0;
            }) {
                push_snapshot();
            }
        }

        fn on_load_start(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _transition_type: TransitionType,
        ) {
            let Some(frame) = frame else { return };
            if frame.is_main() == 0 {
                return;
            }
            let url = CefString::from(&frame.url()).to_string();
            *lock(&self.page_url) = url.clone();
            if update_tab(self.tab_id, |tab| tab.url = url) {
                push_snapshot();
            }
        }

        fn on_load_end(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _http_status_code: i32,
        ) {
            let Some(frame) = frame else { return };
            if frame.is_main() == 0 {
                return;
            }
            let url = CefString::from(&frame.url()).to_string();
            *lock(&self.page_url) = url.clone();
            if update_tab(self.tab_id, |tab| {
                tab.url = url.clone();
                tab.loading = false;
            }) {
                push_snapshot();
            }
            if let Some(script) = cosmetic_script_for(&url) {
                frame.execute_java_script(Some(&CefString::from(script.as_str())), None, 0);
            }
        }

        fn on_load_error(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _error_code: Errorcode,
            error_text: Option<&CefString>,
            failed_url: Option<&CefString>,
        ) {
            let Some(frame) = frame else { return };
            if frame.is_main() == 0 {
                return;
            }
            let failed = failed_url.map(CefString::to_string).unwrap_or_default();
            let text = error_text.map(CefString::to_string).unwrap_or_default();
            println!("LOAD_ERROR {failed} {text}");
            if update_tab(self.tab_id, |tab| tab.loading = false) {
                push_snapshot();
            }
        }
    }
}

wrap_display_handler! {
    struct TabDisplayHandler {
        tab_id: u64,
        page_url: Arc<Mutex<String>>,
    }

    impl DisplayHandler {
        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            let title = title.map(CefString::to_string).unwrap_or_default();
            if update_tab(self.tab_id, |tab| tab.title = title) {
                push_snapshot();
            }
        }

        fn on_address_change(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            url: Option<&CefString>,
        ) {
            let url = url.map(CefString::to_string).unwrap_or_default();
            if url.is_empty() {
                return;
            }
            if web_host(&url).is_some() {
                *lock(&self.page_url) = url.clone();
            }
            if update_tab(self.tab_id, |tab| tab.url = url) {
                push_snapshot();
            }
        }

    }
}

wrap_life_span_handler! {
    struct TabLifeSpanHandler {}

    impl LifeSpanHandler {}
}

wrap_load_handler! {
    struct ChromeLoadHandler;

    impl LoadHandler {
        fn on_load_end(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _http_status_code: i32,
        ) {
            let Some(frame) = frame else { return };
            if frame.is_main() != 0 {
                push_snapshot();
            }
        }
    }
}

wrap_display_handler! {
    struct ChromeDisplayHandler;

    impl DisplayHandler {}
}

// ---------------------------------------------------------------- clients

wrap_client! {
    struct FulgensClient {
        request_handler: RequestHandler,
        load_handler: LoadHandler,
        display_handler: DisplayHandler,
        life_span_handler: LifeSpanHandler,
    }

    impl Client {
        fn request_handler(&self) -> Option<RequestHandler> {
            Some(self.request_handler.clone())
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(self.load_handler.clone())
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(self.display_handler.clone())
        }

        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(self.life_span_handler.clone())
        }
    }
}

wrap_client! {
    struct ChromeClient {
        load_handler: LoadHandler,
        display_handler: DisplayHandler,
    }

    impl Client {
        fn load_handler(&self) -> Option<LoadHandler> {
            Some(self.load_handler.clone())
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(self.display_handler.clone())
        }
    }
}

// ---------------------------------------------------------------- views/window

wrap_window_delegate! {
    struct FulgensWindowDelegate {
        runtime_style: RuntimeStyle,
        initial_show_state: ShowState,
    }

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            Size {
                width: INITIAL_WIDTH,
                height: INITIAL_HEIGHT,
            }
        }
    }

    impl PanelDelegate {}

    impl WindowDelegate {
        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(window) = window else { return };
            window.set_title(Some(&CefString::from("Fulgens")));
            let chrome_view = PENDING_CHROME.with(|slot| slot.borrow_mut().take());
            let Some(chrome_view) = chrome_view else { return };
            let window_layout = window.set_to_box_layout(Some(&BoxLayoutSettings {
                horizontal: 0,
                cross_axis_alignment: AxisAlignment::STRETCH,
                ..Default::default()
            }));
            let mut chrome_as_view = View::from(&chrome_view);
            window.add_child_view(Some(&mut chrome_as_view));
            let chrome_browser = chrome_view.browser();
            HOST.with(|cell| {
                *cell.borrow_mut() = Some(Host {
                    window: window.clone(),
                    chrome_browser,
                    tabs: Vec::new(),
                    active: None,
                    next_id: 1,
                    panel: "none".to_string(),
                    https_only: true,
                    vertical_tabs: false,
                    split_view: false,
                    refreshing_shields: false,
                    window_layout,
                });
            });
            relayout_host();
            create_tab(START_URL);
            push_snapshot();
            if self.initial_show_state != ShowState::HIDDEN {
                window.show();
            }
        }

        fn on_window_bounds_changed(
            &self,
            _window: Option<&mut Window>,
            _new_bounds: Option<&Rect>,
        ) {
            relayout_host();
        }

        fn on_window_destroyed(&self, _window: Option<&mut Window>) {
            let host = HOST.with(|cell| cell.borrow_mut().take());
            drop(host);
            quit_message_loop();
        }

        fn can_close(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        fn initial_show_state(&self, _window: Option<&mut Window>) -> ShowState {
            self.initial_show_state
        }

        fn window_runtime_style(&self) -> RuntimeStyle {
            self.runtime_style
        }
    }
}

wrap_browser_view_delegate! {
    struct FulgensBrowserViewDelegate {
        preferred: Size,
    }

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            // CefSize::IsEmpty() is true when either dimension is <= 0, and an
            // empty preferred size makes CEF fall back to the view's current
            // bounds. Keep the width non-zero so the box layout honors the
            // height. Empty (0x0) means "let the layout/flex decide".
            self.preferred.clone()
        }
    }

    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle {
            RuntimeStyle::ALLOY
        }
    }
}

// ---------------------------------------------------------------- app

wrap_app! {
    struct FulgensApp;

    impl App {
        fn on_register_custom_schemes(&self, registrar: Option<&mut SchemeRegistrar>) {
            let Some(registrar) = registrar else { return };
            let options = SchemeOptions::STANDARD.get_raw()
                | SchemeOptions::SECURE.get_raw()
                | SchemeOptions::CORS_ENABLED.get_raw()
                | SchemeOptions::FETCH_ENABLED.get_raw();
            registrar.add_custom_scheme(Some(&CefString::from("fulgens")), options);
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(FulgensBrowserProcessHandler::new())
        }
    }
}

wrap_browser_process_handler! {
    struct FulgensBrowserProcessHandler;

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            let mut factory = FulgensSchemeFactory::new();
            register_scheme_handler_factory(
                Some(&CefString::from("fulgens")),
                None,
                Some(&mut factory),
            );

            let url = CefString::from(CHROME_URL);
            let settings = BrowserSettings::default();
            let mut client = ChromeClient::new(ChromeLoadHandler::new(), ChromeDisplayHandler::new());
            let mut view_delegate = FulgensBrowserViewDelegate::new(Size {
                width: INITIAL_WIDTH,
                height: CHROME_HEIGHT,
            });
            let browser_view = browser_view_create(
                Some(&mut client),
                Some(&url),
                Some(&settings),
                None,
                None,
                Some(&mut view_delegate),
            );
            PENDING_CHROME.with(|slot| {
                *slot.borrow_mut() = browser_view;
            });

            let mut window_delegate =
                FulgensWindowDelegate::new(RuntimeStyle::ALLOY, ShowState::NORMAL);
            window_create_top_level(Some(&mut window_delegate));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_resolution() {
        assert_eq!(
            resolve_input("example.com").as_deref(),
            Some("https://example.com/")
        );
        assert_eq!(resolve_input("   ").as_deref(), None);
        assert!(
            resolve_input("hello world")
                .unwrap()
                .starts_with("https://duckduckgo.com/?q=hello+world")
        );
        assert_eq!(
            apply_https_only("http://example.com/", true),
            "https://example.com/"
        );
        assert_eq!(
            apply_https_only("http://example.com/", false),
            "http://example.com/"
        );
    }

    #[test]
    fn scheme_paths() {
        assert_eq!(
            scheme::scheme_path("fulgens://localhost/index.html"),
            "/index.html"
        );
        assert_eq!(
            scheme::scheme_path("fulgens://localhost/theme.css?theme=dark&accent=%23fff"),
            "/theme.css"
        );
        assert_eq!(scheme::scheme_path("fulgens://localhost/__ipc"), "/__ipc");
    }

    #[test]
    fn web_host_only_web() {
        assert_eq!(
            web_host("https://Example.com/x").as_deref(),
            Some("example.com")
        );
        assert_eq!(web_host("fulgens://localhost/index.html"), None);
    }
}
