//! Fulgens CEF engine spike.
//!
//! Proves a native CEF 158 window (Alloy/Views) hosting the real Fulgens chrome
//! assets, embedded Fulgens icon id, request blocking (Shields-shaped), and
//! JS -> Rust IPC against an in-process localhost server.

use cef::*;
use std::cell::RefCell;
use std::sync::OnceLock;

mod server;
mod win;

const APP_ICON_ID: i32 = 101;

static SPIKE_SNAPSHOT: &str = r##"{
  "tabs":[{"id":1,"title":"Fulgens - CEF engine spike","url":"https://example.com/","loading":false,"active":true,"can_back":false,"can_forward":false}],
  "active_id":1,"theme":"dark","accent":"#f5a623","density":"comfortable","ui_scale":100,
  "tab_style":"rounded","monochrome_icons":false,"reduce_motion":false,"https_only":true,
  "vertical_tabs":false,"split_view":false,"strings":{},"panel":"none",
  "shields":{"host":"example.com","level":"standard","blocked":1,"lists":1,"updated":null,"refreshing":false},
  "mods":[],"downloads":[],"speed_limit_kbps":0,"bookmarks":[],"history":[],"closed":[],"version":"0.1.0"
}"##;

const COSMETIC_TEST: &str = r#"
(function () {
  var probe = document.createElement('div');
  probe.className = 'ad';
  probe.id = 'fulgens-cosmetic-probe';
  document.body.appendChild(probe);
  document.querySelectorAll('.ad').forEach(function (node) { node.remove(); });
  var removed = !document.getElementById('fulgens-cosmetic-probe');
  fetch('/__ipc', { method: 'POST', body: JSON.stringify({ cmd: 'spike_cosmetic', removed: removed }) });
})();
"#;

const BLOCK_TEST: &str = r#"
(function () {
  fetch('/__ipc', { method: 'POST', body: JSON.stringify({ cmd: 'spike_block_test_start' }) });
  var img = new Image();
  img.src = 'https://doubleclick.net/fulgens-spike-ad.png';
  document.body.appendChild(img);
})();
"#;

static SERVER_PORT: OnceLock<u16> = OnceLock::new();

fn blocked_host(host: &str) -> bool {
    const BLOCKED: &[&str] = &[
        "doubleclick.net",
        "googletagmanager.com",
        "google-analytics.com",
        "googleadservices.com",
    ];
    let host = host.to_ascii_lowercase();
    BLOCKED
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

fn host_of(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?.split(':').next()?;
    Some(host.to_string())
}

pub struct Library;

pub fn load_cef() -> Library {
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    Library
}

pub fn run_main(main_args: &MainArgs, cmd_line: &CommandLine, sandbox_info: *mut u8) {
    let switch = CefString::from("type");
    let is_browser_process = cmd_line.has_switch(Some(&switch)) != 1;

    let ret = execute_process(Some(main_args), None, sandbox_info);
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

    let port = server::start();
    SERVER_PORT.set(port).ok();

    if let Some(global) = command_line_get_global() {
        global.append_switch(Some(&CefString::from("use-alloy-style")));
    }

    let mut app = SpikeApp::new();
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

// ---------------------------------------------------------------- request blocking

wrap_resource_request_handler! {
    struct SpikeResourceRequestHandler;

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            let url = request
                .map(|r| CefString::from(&r.url()).to_string())
                .unwrap_or_default();
            if host_of(&url).is_some_and(|h| blocked_host(&h)) {
                println!("SHIELDS_BLOCKED {url}");
                return ReturnValue::CANCEL;
            }
            ReturnValue::CONTINUE
        }
    }
}

wrap_request_handler! {
    struct SpikeRequestHandler;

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
            Some(SpikeResourceRequestHandler::new())
        }
    }
}

// ---------------------------------------------------------------- load / display

wrap_load_handler! {
    struct SpikeLoadHandler;

    impl LoadHandler {
        fn on_load_end(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            http_status_code: i32,
        ) {
            let Some(frame) = frame else { return };
            if frame.is_main() == 0 {
                return;
            }
            let url = CefString::from(&frame.url()).to_string();
            println!("LOAD_END {http_status_code} {url}");
            if url.contains("/index.html") {
                let script = format!(
                    "window.__fulgens && window.__fulgens.update({SPIKE_SNAPSHOT});\n{COSMETIC_TEST}\n{BLOCK_TEST}"
                );
                frame.execute_java_script(Some(&CefString::from(script.as_str())), None, 0);
            }
        }
    }
}

wrap_display_handler! {
    struct SpikeDisplayHandler;

    impl DisplayHandler {
        fn on_console_message(
            &self,
            _browser: Option<&mut Browser>,
            level: LogSeverity,
            message: Option<&CefString>,
            source: Option<&CefString>,
            line: i32,
        ) -> i32 {
            let message = message.map(CefString::to_string).unwrap_or_default();
            let source = source.map(CefString::to_string).unwrap_or_default();
            println!("CONSOLE {level:?} {source}:{line} {message}");
            1
        }
    }
}

// ---------------------------------------------------------------- lifecycle

wrap_life_span_handler! {
    struct SpikeLifeSpanHandler;

    impl LifeSpanHandler {
        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            println!("LIFESPAN_CLOSED");
            quit_message_loop();
        }
    }
}

wrap_client! {
    struct SpikeClient {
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

// ---------------------------------------------------------------- views/window

wrap_window_delegate! {
    struct SpikeWindowDelegate {
        browser_view: RefCell<Option<BrowserView>>,
        runtime_style: RuntimeStyle,
        initial_show_state: ShowState,
    }

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            Size {
                width: 1280,
                height: 800,
            }
        }
    }

    impl PanelDelegate {}

    impl WindowDelegate {
        fn on_window_created(&self, window: Option<&mut Window>) {
            let browser_view = self.browser_view.borrow();
            let (Some(window), Some(browser_view)) = (window, browser_view.as_ref()) else {
                return;
            };
            let mut view = View::from(browser_view);
            window.add_child_view(Some(&mut view));
            window.set_title(Some(&CefString::from("Fulgens")));

            if self.initial_show_state != ShowState::HIDDEN {
                window.show();
            }
        }

        fn on_window_destroyed(&self, _window: Option<&mut Window>) {
            *self.browser_view.borrow_mut() = None;
        }

        fn can_close(&self, _window: Option<&mut Window>) -> i32 {
            let browser_view = self.browser_view.borrow();
            let Some(browser_view) = browser_view.as_ref() else {
                return 1;
            };
            if let Some(browser) = browser_view.browser() {
                let Some(host) = browser.host() else {
                    return 1;
                };
                host.try_close_browser()
            } else {
                1
            }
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
    struct SpikeBrowserViewDelegate {}

    impl ViewDelegate {}

    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle {
            RuntimeStyle::ALLOY
        }
    }
}

// ---------------------------------------------------------------- app

wrap_app! {
    struct SpikeApp;

    impl App {
        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(SpikeBrowserProcessHandler::new())
        }
    }
}

wrap_browser_process_handler! {
    struct SpikeBrowserProcessHandler;

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            let port = SERVER_PORT.get().copied().unwrap_or(0);
            let url = CefString::from(format!("http://127.0.0.1:{port}/index.html").as_str());
            let settings = BrowserSettings::default();

            let mut client = SpikeClient::new(
                SpikeRequestHandler::new(),
                SpikeLoadHandler::new(),
                SpikeDisplayHandler::new(),
                SpikeLifeSpanHandler::new(),
            );
            let mut view_delegate = SpikeBrowserViewDelegate::new();
            let browser_view = browser_view_create(
                Some(&mut client),
                Some(&url),
                Some(&settings),
                None,
                None,
                Some(&mut view_delegate),
            );

            let mut window_delegate = SpikeWindowDelegate::new(
                RefCell::new(browser_view),
                RuntimeStyle::ALLOY,
                ShowState::NORMAL,
            );
            window_create_top_level(Some(&mut window_delegate));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shields_host_matching() {
        assert!(blocked_host("doubleclick.net"));
        assert!(blocked_host("ad.doubleclick.net"));
        assert!(!blocked_host("notdoubleclick.net"));
        assert_eq!(
            host_of("https://ad.doubleclick.net:443/x.png").as_deref(),
            Some("ad.doubleclick.net")
        );
        assert_eq!(host_of("not a url"), None);
    }
}
