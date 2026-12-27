//! WebView2 network-request interception for Fulgens Shields.
//!
//! Every child-tab WebView gets a `WebResourceRequested` handler that asks the
//! shared [`ShieldsRuntime`] about http(s) requests and answers blocked ones
//! with an empty `403 Forbidden` response.

use std::sync::{Arc, Mutex};

use fulgens_shields::ShieldsRuntime;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{WebResourceRequestedEventHandler, take_pwstr};
use windows::core::{HSTRING, PWSTR};
use wry::WebViewExtWindows;

/// Maps a WebView2 resource context onto an adblock-rust request type.
pub fn request_type_for_context(context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
    match context.0 {
        1 => "document",
        2 => "stylesheet",
        3 => "image",
        4 => "media",
        5 => "font",
        6 => "script",
        // XHR, fetch and EventSource are all counted as xhr by adblock filters.
        7 | 8 | 10 => "xhr",
        11 => "websocket",
        14 => "ping",
        15 => "csp_report",
        _ => "other",
    }
}

/// Installs a `WebResourceRequested` handler on `webview`.
///
/// `page_url` tracks the tab's current URL so first-party checks use the real
/// page; `on_blocked` runs whenever a request is answered with the block
/// response.
pub fn install_request_guard(
    webview: &wry::WebView,
    shields: Arc<Mutex<ShieldsRuntime>>,
    page_url: Arc<Mutex<String>>,
    on_blocked: impl Fn() + 'static,
) {
    let core = webview.webview();
    let env = webview.environment();
    if let Err(err) = unsafe {
        core.AddWebResourceRequestedFilter(
            &HSTRING::from("*"),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        )
    } {
        eprintln!("fulgens: failed to register the WebView2 request filter: {err}");
        return;
    }

    let handler = WebResourceRequestedEventHandler::create(Box::new(move |_sender, args| {
        let Some(args) = args else {
            return Ok(());
        };
        // SAFETY: WebView2 invokes this handler on the UI thread with valid COM
        // arguments; every call below happens inside that callback.
        unsafe {
            let request = args.Request()?;
            let uri = {
                let mut uri = PWSTR::null();
                request.Uri(&mut uri)?;
                take_pwstr(uri)
            };
            let method = {
                let mut method = PWSTR::null();
                request.Method(&mut method)?;
                take_pwstr(method)
            };

            // Only http(s) traffic is subject to Shields. wry rewrites internal
            // `fulgens://` pages to `http://fulgens.<host>/...` on Windows, so
            // those hosts must be skipped too.
            let lower = uri.to_ascii_lowercase();
            if !lower.starts_with("http://") && !lower.starts_with("https://") {
                return Ok(());
            }
            if lower.starts_with("http://fulgens.") || lower.starts_with("https://fulgens.") {
                return Ok(());
            }

            let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;
            args.ResourceContext(&mut context)?;
            let request_type = request_type_for_context(context);
            let page = page_url
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone();
            let blocked = shields
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .check_request(&uri, &page, request_type, &method)
                .is_ok_and(|decision| decision.blocked);
            if !blocked {
                return Ok(());
            }

            // Fail open on errors: failing to answer lets WebView2 continue the
            // request instead of breaking the page.
            match env.CreateWebResourceResponse(
                None,
                403,
                &HSTRING::from("Forbidden"),
                &HSTRING::from(""),
            ) {
                Ok(response) => match args.SetResponse(&response) {
                    Ok(()) => on_blocked(),
                    Err(err) => {
                        eprintln!("fulgens: failed to attach the blocked response for {uri}: {err}")
                    }
                },
                Err(err) => {
                    eprintln!("fulgens: failed to build the blocked response for {uri}: {err}")
                }
            }
        }
        Ok(())
    }));

    let mut token = 0i64;
    if let Err(err) = unsafe { core.add_WebResourceRequested(&handler, &mut token) } {
        eprintln!("fulgens: failed to install the WebView2 request guard: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::request_type_for_context;
    use webview2_com::Microsoft::Web::WebView2::Win32::*;

    #[test]
    fn request_type_for_context_maps_webview2_contexts_to_adblock_types() {
        let cases = [
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, "document"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET, "stylesheet"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE, "image"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA, "media"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT, "font"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT, "script"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST, "xhr"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH, "xhr"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_EVENT_SOURCE, "xhr"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET, "websocket"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING, "ping"),
            (
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_CSP_VIOLATION_REPORT,
                "csp_report",
            ),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER, "other"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, "other"),
            (COREWEBVIEW2_WEB_RESOURCE_CONTEXT(999), "other"),
        ];
        for (context, expected) in cases {
            assert_eq!(request_type_for_context(context), expected, "{context:?}");
        }
    }
}
