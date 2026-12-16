//! `vdd-app` – VisualDocDir as a standalone application (PLT-004).
//!
//! ```text
//! vdd-app [<folder>] [--lang de|en] [--port N] [--no-window] [--token T]
//!         [--media DIR] [--idle-exit SECONDS] [--offline | --online]
//! ```
//!
//! Opens the documents of `<folder>` (default: the last folder, else the
//! current directory) in an app window (Tauri with feature `tauri`, else
//! Edge/Chromium in app mode). `--no-window` only prints the URL
//! (for a browser of your choice or automated recordings). The offline mode
//! (ENV-006) is on by default; `--online` (or `"offline": false` in the
//! settings) switches it off for this start, `--offline` forces it. On Linux
//! the offline app moves into an own network namespace (ENV-007); a helper
//! outside it runs only the imports the user starts.
//!
//! dd:urn:uuid:8d36c7ae-ec26-4db9-b91d-fadfe02c9eeb?rel=implement
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use vdd_app::host::Host;
use vdd_app::server::{new_token, Server};
use vdd_app::settings::{config_dir, Settings};
use vdd_app::{os, resource_dir};
use vdd_core::proc::{self, Isolation};

fn main() {
    // Relay of one import command (offline + isolated, see proc::import_relay).
    let all: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if all.get(1).is_some_and(|a| a == proc::RELAY_ARG) {
        std::process::exit(proc::import_relay(&all[2..]));
    }
    let mut args = std::env::args().skip(1);
    let mut folder: Option<PathBuf> = None;
    let (mut port, mut window, mut token, mut media, mut lang, mut idle_exit, mut offline) = (0u16, true, None, None, None, None, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--port" => port = args.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--no-window" => window = false,
            "--token" => token = args.next(),
            "--media" => media = args.next().map(PathBuf::from),
            "--lang" => lang = args.next(),
            "--idle-exit" => idle_exit = args.next().and_then(|v| v.parse::<u64>().ok()),
            "--offline" => offline = Some(true),
            "--online" => offline = Some(false),
            "-h" | "--help" => {
                println!("usage: vdd-app [<folder>] [--lang de|en] [--port N] [--no-window] [--token T] [--media DIR] [--idle-exit SECONDS] [--offline | --online]");
                return;
            }
            "--version" => {
                println!("vdd-app {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            _ => folder = Some(PathBuf::from(a)),
        }
    }
    let config = config_dir();
    let mut settings = Settings::load(&config);
    if let Some(l) = lang {
        settings.lang = l;
    }
    // Offline mode (ENV-006); on Linux before the first thread: the network
    // namespace is only possible in a single-threaded process (ENV-007).
    let offline = offline.unwrap_or(settings.offline);
    proc::set_offline(offline);
    // With --no-window the page opens in a browser outside the namespace,
    // which could not reach the server: then only the offline rules apply.
    let isolate = offline && window && cfg!(target_os = "linux");
    if isolate {
        // Imports the user starts run outside the namespace (helper forked now).
        if let Err(e) = proc::start_import_helper() {
            eprintln!("vdd-app: no import helper, imports are not possible: {e}");
        }
    }
    let isolation = isolate.then(proc::isolate_network);
    if let Some(Isolation::Unavailable(e)) = &isolation {
        eprintln!("vdd-app: offline mode without network isolation: {e}");
    } else if offline && !window && cfg!(target_os = "linux") {
        eprintln!("vdd-app: offline mode; no network isolation with --no-window (the browser runs outside)");
    }
    let folder = folder
        .or_else(|| settings.recent.first().filter(|r| r.is_dir()).cloned())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));
    let folder = std::fs::canonicalize(&folder).map(strip_verbatim).unwrap_or(folder);
    settings.add_recent(&folder);
    let _ = settings.save();
    let browser = os::find_browser(&settings.browser);

    let Some(media) = media.or_else(|| resource_dir("media")) else {
        eprintln!("vdd-app: editor bundle not found (media/editor.js); build editors/web or pass --media");
        std::process::exit(1);
    };
    let templates: Vec<PathBuf> = resource_dir("templates").into_iter().collect();
    let mut host = Host::new(vec![folder], settings, templates);
    let isolated = isolation == Some(Isolation::Isolated);
    host.isolation = isolation;
    let mut server = Server::new(host, media, token.unwrap_or_else(new_token));
    let listener = match server.bind(port) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("vdd-app: {e}");
            std::process::exit(1);
        }
    };
    let url = server.start_url();
    println!("VisualDocDir: {url}");
    let server = Arc::new(server);
    // With Tauri the app ends with its last window; the server runs beside it.
    #[cfg(feature = "tauri")]
    if window {
        let s = Arc::clone(&server);
        std::thread::spawn(move || s.serve(listener));
        vdd_app::shell::run(&url);
        let _ = browser;
        return;
    }
    // A browser of another (isolated) instance cannot reach this server: then an own profile.
    let mut profile = config.join("window-profile");
    let mut temp_profile = None;
    if isolated && os::profile_in_use(&profile) {
        profile = std::env::temp_dir().join(format!("vdd-window-{}-{:x}", std::process::id(), vdd_app::server::random_u64()));
        temp_profile = Some(profile.clone());
    }
    if window {
        os::start_window(&url, browser.as_deref(), &profile);
    }
    // Ends when no window has asked for a while (closed).
    let idle = idle_exit.unwrap_or(if window { 90 } else { 0 });
    if idle > 0 {
        let s = Arc::clone(&server);
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(5));
            if s.idle() > Duration::from_secs(idle) {
                if let Some(p) = &temp_profile {
                    let _ = std::fs::remove_dir_all(p);
                }
                std::process::exit(0);
            }
        });
    }
    server.serve(listener);
}

/// `\\?\C:\…` (canonicalize on Windows) → `C:\…`.
fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => p,
    }
}
