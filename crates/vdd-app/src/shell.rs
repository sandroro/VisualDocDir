//! App window with Tauri (PLT-004, feature `tauri`): a WebView2 window per
//! editor that loads the page of the local server – host, server and editor
//! stay the same as with the browser window. Links that open a new window
//! (another document) get a new Tauri window; the window only navigates
//! within the local server, anything else opens in the system.
//!
//! dd:urn:uuid:2179e76e-00bf-4db4-96ab-1f591ef033c3?rel=implement

use std::sync::atomic::{AtomicUsize, Ordering};

use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Url, WebviewUrl, WebviewWindowBuilder};

static WINDOWS: AtomicUsize = AtomicUsize::new(0);

/// Runs the app with a first window on `url` (the start URL with token);
/// returns when the last window is closed.
pub fn run(url: &str) {
    let start: Url = url.parse().expect("start URL");
    tauri::Builder::default()
        .setup(move |app| {
            open(app.handle(), start.clone())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Tauri");
}

/// Same origin as the local server (scheme, host and port).
fn local(base: &Url, u: &Url) -> bool {
    u.scheme() == base.scheme() && u.host_str() == base.host_str() && u.port_or_known_default() == base.port_or_known_default()
}

fn open(app: &AppHandle, url: Url) -> tauri::Result<()> {
    let n = WINDOWS.fetch_add(1, Ordering::Relaxed);
    let base = url.clone();
    let nav_base = url.clone();
    let handle = app.clone();
    WebviewWindowBuilder::new(app, format!("editor-{n}"), WebviewUrl::External(url))
        .title("VisualDocDir")
        .inner_size(1280.0, 860.0)
        // No updates, Safe Browsing, SmartScreen, metrics … from WebView2 (ENV-008).
        .additional_browser_args(&crate::os::webview2_args())
        .on_document_title_changed(|w, title| {
            let _ = w.set_title(&title);
        })
        .on_navigation(move |u| {
            if local(&nav_base, u) {
                return true;
            }
            if matches!(u.scheme(), "http" | "https") {
                crate::os::open(u.as_str());
            }
            false
        })
        .on_new_window(move |u, _features| {
            if local(&base, &u) {
                // Windows must not be created inside the WebView2 callback.
                let h = handle.clone();
                std::thread::spawn(move || {
                    let _ = open(&h, u);
                });
            } else if matches!(u.scheme(), "http" | "https") {
                crate::os::open(u.as_str());
            }
            NewWindowResponse::Deny
        })
        .build()?;
    Ok(())
}
