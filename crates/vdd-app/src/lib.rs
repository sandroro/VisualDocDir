//! Standalone application of VisualDocDir (PLT-004): the visual editor
//! without an IDE, on the same editor (`editors/web`) and core
//! (`vdd-core`, `vdd-lsp` state) as the VS Code extension.
//!
//! - [`host`]: answers the editor's messages (plans, undo, Git, navigation).
//! - [`server`]: serves editor and messages on 127.0.0.1 with a token.
//! - [`docdir`], [`buildlog`]: DocDir builds, their messages and output.
//! - [`os`]: app window (browser in app mode), opening files and URLs.
//! - `shell` (feature `tauri`): app window with Tauri instead of the browser.
//!
//! dd:urn:uuid:2179e76e-00bf-4db4-96ab-1f591ef033c3?rel=implement

pub mod buildlog;
pub mod docdir;
pub mod git;
pub mod host;
pub mod image;
pub mod importer;
pub mod os;
pub mod server;
pub mod secrets;
pub mod settings;
pub mod source;
pub mod theme;
#[cfg(feature = "tauri")]
pub mod shell;

use std::path::{Path, PathBuf};

/// First existing directory among `<exe dir>/<name>`, `<exe dir>/../<name>`,
/// `<exe dir>/../share/visualdocdir/<name>` (Linux package, `bin/` and
/// `share/`) and the development location `editors/vscode/<name>`.
pub fn resource_dir(name: &str) -> Option<PathBuf> {
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    let mut c: Vec<PathBuf> = Vec::new();
    if let Some(d) = exe_dir {
        c.push(d.join(name));
        c.push(d.join("..").join(name));
        c.push(d.join("../share/visualdocdir").join(name));
    }
    c.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../editors/vscode").join(name));
    c.into_iter().find(|p| p.is_dir())
}
