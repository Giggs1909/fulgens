//! `fulgens://localhost/*` custom-scheme handler.
//!
//! Serves the embedded Fulgens chrome assets, generates `theme.css` from the
//! live `Appearance`, and turns `POST /__ipc` bodies into UI-thread tasks.

use cef::*;
use fulgens_core::config::Appearance;
use fulgens_core::theme::ThemeName;
use std::cell::RefCell;

const CHROME_TEMPLATE: &str = include_str!("../../../src/chrome/index.html");
const APP_CSS: &str = include_str!("../../../src/chrome/app.css");
const APP_JS: &str = include_str!("../../../src/chrome/app.js");
const START_TEMPLATE: &str = include_str!("../../../src/chrome/start.html");
const START_CSS: &str = include_str!("../../../src/chrome/start.css");
const START_JS: &str = include_str!("../../../src/chrome/start.js");
const BRAND_128: &[u8] = include_bytes!("../../../assets/fulgens-128.png");

const IPC_SHIM: &str = r#"<script>window.ipc = window.ipc || { postMessage: function (message) { return fetch('/__ipc', { method: 'POST', body: String(message) }); } };</script>"#;

pub(crate) fn scheme_path(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    let path = match rest.find('/') {
        Some(index) => &rest[index..],
        None => "/",
    };
    path.split(['?', '#']).next().unwrap_or("/").to_string()
}

pub(crate) fn inject_ipc(template: &str) -> String {
    template.replacen("</head>", &format!("{IPC_SHIM}</head>"), 1)
}

pub(crate) fn theme_css(appearance: &Appearance) -> String {
    let tokens = appearance.theme.tokens();
    let color_scheme = match appearance.theme {
        ThemeName::Light => "light",
        _ => "dark",
    };
    let accent_vars = match appearance.accent.as_deref() {
        Some(custom) => format!(
            "--accent: {custom}; --accent-hover: color-mix(in srgb, {custom} 82%, white); --accent-pressed: color-mix(in srgb, {custom} 82%, black);"
        ),
        None => format!(
            "--accent: {}; --accent-hover: {}; --accent-pressed: {};",
            tokens.accent, tokens.accent_hover, tokens.accent_pressed
        ),
    };
    format!(
        ":root {{ color-scheme: {color_scheme}; --bg-base: {}; --surface-1: {}; --surface-2: {}; --border-subtle: {}; --text-1: {}; --text-2: {}; {accent_vars} --success: {}; --warning: {}; --danger: {}; }}\n",
        tokens.bg_base,
        tokens.surface_1,
        tokens.surface_2,
        tokens.border_subtle,
        tokens.text_1,
        tokens.text_2,
        tokens.success,
        tokens.warning,
        tokens.danger
    )
}

fn respond(status: i32, mime: &'static str, body: impl Into<Vec<u8>>) -> ResourceHandler {
    let status_text = match status {
        200 => "OK",
        204 => "No Content",
        404 => "Not Found",
        _ => "OK",
    };
    FulgensResourceHandler::new(
        status,
        status_text.to_string(),
        mime.to_string(),
        body.into(),
        RefCell::new(0),
    )
}

fn post_body(request: &Request) -> Vec<u8> {
    let mut out = Vec::new();
    let Some(post) = request.post_data() else {
        return out;
    };
    // `elements()` is in/out: the vector must be pre-sized to the element count.
    let mut elements: Vec<Option<PostDataElement>> = vec![None; post.element_count()];
    post.elements(Some(&mut elements));
    for element in elements.into_iter().flatten() {
        if element.get_type() == PostdataelementType::BYTES {
            let count = element.bytes_count();
            if count > 0 {
                let mut buffer = vec![0u8; count];
                element.bytes(count, buffer.as_mut_ptr());
                out.extend_from_slice(&buffer);
            }
        }
    }
    out
}

wrap_scheme_handler_factory! {
    pub(crate) struct FulgensSchemeFactory;

    impl SchemeHandlerFactory {
        fn create(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _scheme_name: Option<&CefString>,
            request: Option<&mut Request>,
        ) -> Option<ResourceHandler> {
            let request = request?;
            let url = CefString::from(&request.url()).to_string();
            let method = CefString::from(&request.method()).to_string();
            let path = scheme_path(&url);

            if path == "/__ipc" {
                if method.eq_ignore_ascii_case("POST") {
                    let body = post_body(request);
                    if !body.is_empty() {
                        let body = String::from_utf8_lossy(&body).into_owned();
                        crate::post_ui(move || crate::handle_ipc(&body));
                    }
                }
                return Some(respond(204, "application/json", Vec::new()));
            }

            let response = match path.as_str() {
                "/" | "/index.html" => respond(200, "text/html", inject_ipc(CHROME_TEMPLATE)),
                "/start.html" => respond(200, "text/html", START_TEMPLATE),
                "/app.css" => respond(200, "text/css", APP_CSS),
                "/start.css" => respond(200, "text/css", START_CSS),
                "/app.js" => respond(200, "text/javascript", APP_JS),
                "/start.js" => respond(200, "text/javascript", START_JS),
                "/theme.css" => {
                    let appearance = crate::shared()
                        .appearance
                        .lock()
                        .unwrap_or_else(|err| err.into_inner())
                        .clone();
                    respond(200, "text/css", theme_css(&appearance))
                }
                "/i18n.json" => respond(200, "application/json", "{}"),
                "/fulgens-128.png" => respond(200, "image/png", BRAND_128.to_vec()),
                "/favicon.ico" => respond(204, "image/x-icon", Vec::new()),
                _ => respond(404, "text/plain", format!("not found: {path}")),
            };
            Some(response)
        }
    }
}

wrap_resource_handler! {
    struct FulgensResourceHandler {
        status_code: i32,
        status_text: String,
        mime_type: String,
        data: Vec<u8>,
        pos: RefCell<usize>,
    }

    impl ResourceHandler {
        fn open(
            &self,
            _request: Option<&mut Request>,
            handle_request: Option<&mut i32>,
            _callback: Option<&mut Callback>,
        ) -> i32 {
            if let Some(handle_request) = handle_request {
                *handle_request = 1;
            }
            1
        }

        fn response_headers(
            &self,
            response: Option<&mut Response>,
            response_length: Option<&mut i64>,
            _redirect_url: Option<&mut CefString>,
        ) {
            let Some(response) = response else {
                return;
            };
            response.set_status(self.status_code);
            response.set_status_text(Some(&CefString::from(self.status_text.as_str())));
            response.set_mime_type(Some(&CefString::from(self.mime_type.as_str())));
            if let Some(response_length) = response_length {
                *response_length = self.data.len() as i64;
            }
        }

        fn read(
            &self,
            data_out: *mut u8,
            bytes_to_read: i32,
            bytes_read: Option<&mut i32>,
            _callback: Option<&mut ResourceReadCallback>,
        ) -> i32 {
            let Some(bytes_read) = bytes_read else {
                return 0;
            };
            *bytes_read = 0;
            if bytes_to_read <= 0 {
                return 0;
            }
            let mut pos = self.pos.borrow_mut();
            let remaining = self.data.len().saturating_sub(*pos);
            if remaining == 0 {
                return 0;
            }
            let count = remaining.min(bytes_to_read as usize);
            // SAFETY: CEF guarantees `data_out` is writable for `bytes_to_read` bytes.
            unsafe {
                std::ptr::copy_nonoverlapping(self.data.as_ptr().add(*pos), data_out, count);
            }
            *pos += count;
            *bytes_read = count as i32;
            1
        }
    }
}
