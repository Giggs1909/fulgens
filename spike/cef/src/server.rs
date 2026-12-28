//! Tiny in-process localhost server for the CEF spike: serves Fulgens' embedded
//! chrome assets and logs IPC POSTs from the page.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

const INDEX_HTML: &str = include_str!("../../../src/chrome/index.html");
const APP_CSS: &str = include_str!("../../../src/chrome/app.css");
const APP_JS: &str = include_str!("../../../src/chrome/app.js");
const START_HTML: &str = include_str!("../../../src/chrome/start.html");
const START_CSS: &str = include_str!("../../../src/chrome/start.css");
const START_JS: &str = include_str!("../../../src/chrome/start.js");

const THEME_CSS: &str = ":root { color-scheme: dark; --bg-base: #0e1014; --surface-1: #161a21; --surface-2: #1e242d; --border-subtle: #2b3440; --text-1: #e8edf3; --text-2: #98a6b5; --accent: #f5a623; --accent-hover: #ffbd57; --accent-pressed: #d88a0f; --success: #2ecc71; --warning: #f1c40f; --danger: #e74c3c; }\n";

const IPC_SHIM: &str = r#"<script>
window.ipc = window.ipc || { postMessage: function (message) {
  try { fetch('/__ipc', { method: 'POST', body: String(message) }).catch(function () {}); } catch (e) {}
} };
</script>"#;

static PORT: OnceLock<u16> = OnceLock::new();

pub fn start() -> u16 {
    *PORT.get_or_init(|| {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind spike server");
        let port = listener.local_addr().expect("spike server addr").port();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                thread::spawn(move || handle(stream));
            }
        });
        port
    })
}

fn handle(mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let (head_end, body_start, content_length) = loop {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break (None, 0, 0),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
        if let Some(pos) = find(&buf, b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buf[..pos]).to_string();
            let cl = head
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    if name.eq_ignore_ascii_case("content-length") {
                        value.trim().parse::<usize>().ok()
                    } else {
                        None
                    }
                })
                .unwrap_or(0);
            if buf.len() >= pos + 4 + cl {
                break (Some(pos), pos + 4, cl);
            }
        }
        if buf.len() > 1 << 20 {
            break (None, 0, 0);
        }
    };
    let Some(head_end) = head_end else {
        return;
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut first = head.lines().next().unwrap_or("").split_whitespace();
    let method = first.next().unwrap_or("");
    let target = first.next().unwrap_or("/");
    let path = target.split('?').next().unwrap_or("/");

    if method == "POST" && path == "/__ipc" {
        let body_end = (body_start + content_length).min(buf.len());
        let body = String::from_utf8_lossy(&buf[body_start..body_end]);
        println!("IPC {body}");
        respond(&mut stream, 204, "text/plain", b"");
        return;
    }

    let (status, content_type, body): (u16, &str, Vec<u8>) = match path {
        "/" | "/index.html" => {
            let html = INDEX_HTML.replace("</head>", &format!("{IPC_SHIM}\n</head>"));
            (200, "text/html; charset=utf-8", html.into_bytes())
        }
        "/app.css" => (200, "text/css; charset=utf-8", APP_CSS.as_bytes().to_vec()),
        "/app.js" => (
            200,
            "text/javascript; charset=utf-8",
            APP_JS.as_bytes().to_vec(),
        ),
        "/start.html" => (
            200,
            "text/html; charset=utf-8",
            START_HTML.as_bytes().to_vec(),
        ),
        "/start.css" => (
            200,
            "text/css; charset=utf-8",
            START_CSS.as_bytes().to_vec(),
        ),
        "/start.js" => (
            200,
            "text/javascript; charset=utf-8",
            START_JS.as_bytes().to_vec(),
        ),
        "/theme.css" => (
            200,
            "text/css; charset=utf-8",
            THEME_CSS.as_bytes().to_vec(),
        ),
        "/i18n.json" => (200, "application/json", b"{}".to_vec()),
        "/favicon.ico" => (204, "text/plain", Vec::new()),
        _ => (404, "text/plain", b"not found".to_vec()),
    };
    respond(&mut stream, status, content_type, &body);
}

fn respond(stream: &mut TcpStream, status: u16, content_type: &str, body: &[u8]) {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        404 => "Not Found",
        _ => "OK",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}
