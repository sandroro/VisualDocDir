//! Operating system integration: open files and URLs, folder dialog and the
//! app window (Edge, Chromium or Chrome in app mode with an own profile).
//! Programs start through `vdd_core::proc` (ENV-005).

use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};

use vdd_core::proc;

/// Opens a file or URL with the default application; in the offline mode
/// (ENV-006) only files.
pub fn open(target: &str) {
    if let Err(e) = proc::open(target) {
        eprintln!("vdd-app: {e}");
    }
}

/// Native folder dialog (PLT-006): Windows Forms via PowerShell, `zenity`
/// on Linux, AppleScript on macOS. Title and start folder go through the
/// environment, never into the script text. `None` if cancelled.
pub fn pick_folder(title: &str, start: &Path) -> Option<PathBuf> {
    let mut cmd = if cfg!(windows) {
        const SCRIPT: &str = "Add-Type -AssemblyName System.Windows.Forms; \
            [Console]::OutputEncoding = [Text.Encoding]::UTF8; \
            $o = New-Object System.Windows.Forms.Form -Property @{ TopMost = $true; ShowInTaskbar = $false }; \
            $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
            $d.Description = $env:VDD_DIALOG_TITLE; $d.ShowNewFolderButton = $true; \
            if ($env:VDD_DIALOG_DIR) { $d.SelectedPath = $env:VDD_DIALOG_DIR }; \
            if ($d.ShowDialog($o) -eq [System.Windows.Forms.DialogResult]::OK) { $d.SelectedPath }";
        let mut c = proc::local("powershell.exe");
        c.args(["-NoProfile", "-NonInteractive", "-STA", "-ExecutionPolicy", "Bypass", "-Command", SCRIPT]).hidden();
        // As in secrets.rs: no module path of PowerShell 7 for Windows PowerShell.
        c.env_remove("PSModulePath");
        c
    } else if cfg!(target_os = "macos") {
        let mut c = proc::local("osascript");
        c.args(["-e", "POSIX path of (choose folder with prompt (system attribute \"VDD_DIALOG_TITLE\"))"]);
        c
    } else {
        let mut c = proc::local("zenity");
        c.args(["--file-selection", "--directory", "--title", title]);
        c.arg(format!("--filename={}/", start.display()));
        c
    };
    cmd.env("VDD_DIALOG_TITLE", title).env("VDD_DIALOG_DIR", start).stdin(Stdio::null()).stderr(Stdio::null());
    let out = cmd.output().ok()?;
    let path = String::from_utf8_lossy(&out.stdout).trim().trim_start_matches('\u{feff}').to_string();
    (out.status.success() && !path.is_empty()).then(|| PathBuf::from(path)).filter(|p| p.is_dir())
}

/// Browsers with an app mode (`--app=URL`), in order of preference.
fn candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if cfg!(windows) {
        for base in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
            if let Some(b) = std::env::var_os(base) {
                let b = PathBuf::from(b);
                v.push(b.join("Microsoft/Edge/Application/msedge.exe"));
                v.push(b.join("Google/Chrome/Application/chrome.exe"));
                v.push(b.join("Chromium/Application/chrome.exe"));
            }
        }
    } else {
        for name in ["chromium", "chromium-browser", "google-chrome", "google-chrome-stable", "microsoft-edge", "microsoft-edge-stable"] {
            if let Some(paths) = std::env::var_os("PATH") {
                for d in std::env::split_paths(&paths) {
                    v.push(d.join(name));
                }
            }
        }
    }
    v
}

/// The browser for the app window: configured or the first one found.
pub fn find_browser(configured: &str) -> Option<PathBuf> {
    if !configured.is_empty() {
        let p = PathBuf::from(configured);
        return p.is_file().then_some(p);
    }
    candidates().into_iter().find(|p| p.is_file())
}

/// Whether a running browser uses `profile` (its `SingletonLock` names a
/// live process): a new window would then open in that browser.
pub fn profile_in_use(profile: &Path) -> bool {
    let Ok(target) = std::fs::read_link(profile.join("SingletonLock")) else { return false };
    let pid = target.to_string_lossy().rsplit('-').next().and_then(|p| p.parse::<u32>().ok());
    pid.is_some_and(|p| Path::new(&format!("/proc/{p}")).exists())
}

/// Switches of the app window that stop the browser's own services
/// (updates, Safe Browsing lists, field trials, crash reports, sync,
/// translation): the window shows only the local server.
pub const QUIET_BROWSER: [&str; 12] = [
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-sync",
    "--disable-features=Translate,OptimizationHints,MediaRouter,AutofillServerCommunication,SpellcheckService",
    "--disable-background-networking",
    "--disable-component-update",
    "--disable-domain-reliability",
    "--disable-client-side-phishing-detection",
    "--disable-breakpad",
    "--metrics-recording-only",
    "--no-pings",
    "--no-service-autorun",
];

/// Features Tauri disables in WebView2 by default (its own
/// `additional_browser_args` replace them, so they are repeated here).
const TAURI_WEBVIEW2_FEATURES: &str = "msWebOOUI,msPdfOOUI,msSmartScreenProtection";

/// Browser arguments of the Tauri window (WebView2 on Windows): the same
/// switches as [`QUIET_BROWSER`], always – not only in the offline mode – so
/// that the window never talks to Microsoft or Google services (ENV-008).
/// The `--disable-features` lists are merged into one switch.
pub fn webview2_args() -> String {
    let mut features: Vec<&str> = TAURI_WEBVIEW2_FEATURES.split(',').collect();
    let mut out = Vec::new();
    for a in QUIET_BROWSER {
        match a.strip_prefix("--disable-features=") {
            Some(list) => features.extend(list.split(',')),
            None => out.push(a.to_string()),
        }
    }
    out.push(format!("--disable-features={}", features.join(",")));
    out.join(" ")
}

/// Starts the app window: the browser in app mode with an own profile, so
/// that the window is separate from the user's browser. Without a suitable
/// browser the default browser opens the URL (not in the offline mode).
pub fn start_window(url: &str, browser: Option<&Path>, profile: &Path) -> Option<Child> {
    match browser {
        Some(b) => {
            let mut cmd = proc::local(b);
            cmd.arg(format!("--app={url}"))
                .arg(format!("--user-data-dir={}", profile.display()))
                .args(QUIET_BROWSER)
                .arg("--window-size=1280,900")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            cmd.spawn().ok()
        }
        None => {
            open(url);
            None
        }
    }
}
