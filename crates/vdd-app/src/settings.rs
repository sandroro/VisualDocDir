//! Settings of the standalone app: language, own keyboard shortcuts
//! (EDT-019, as `visualdocdir.editor.keybindings` in VS Code), recently
//! opened folders and the browser for the app window. Stored as JSON in the
//! user's configuration directory; never secrets.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// UI language (`de`, `en`); empty: German.
    pub lang: String,
    /// Light or dark mode (PLT-009): `light`, `dark`; else the system decides.
    pub theme: String,
    /// Own keys of editor actions (action id → key, "" disables).
    pub keybindings: BTreeMap<String, String>,
    /// Recently opened folders, newest first.
    pub recent: Vec<PathBuf>,
    /// Browser executable for the app window; empty: Edge/Chromium/Chrome.
    pub browser: String,
    /// DocDir builds (as `visualdocdir.build.*` in VS Code, PRV-002).
    pub build: BuildSettings,
    /// Import connections (as `visualdocdir.import.sources`; secrets are in the secret store).
    pub imports: Vec<crate::importer::ImportSource>,
    /// Offline mode (ENV-006, as `visualdocdir.offline`), on by default:
    /// nothing leaves the machine – no web links, builds without network;
    /// only an import the user starts runs DocDir with network. On Linux the
    /// app runs in an own network namespace (ENV-007).
    pub offline: bool,
    /// Personal configuration folders with `templates/` and `types/`
    /// (SCH-008, as `visualdocdir.configDirs`).
    pub config_dirs: Vec<PathBuf>,
    /// Areas around the text in the visual editor (EDT-024), as the web editor
    /// stores it; null: default layout.
    pub layout: serde_json::Value,
    /// Display of the comparison (COL-004), as the web editor stores it.
    pub compare: serde_json::Value,
    #[serde(skip)]
    path: PathBuf,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: String::new(),
            theme: "system".into(),
            keybindings: BTreeMap::new(),
            recent: Vec::new(),
            browser: String::new(),
            build: BuildSettings::default(),
            imports: Vec::new(),
            offline: true,
            config_dirs: Vec::new(),
            layout: serde_json::Value::Null,
            compare: serde_json::Value::Null,
            path: PathBuf::new(),
        }
    }
}

/// Settings of DocDir builds; defaults as in the VS Code extension.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BuildSettings {
    /// `auto` (Nix if installed, else Docker), `nix` or `docker`.
    pub backend: String,
    /// `auto` (DocDir's image if it is on this machine, else `nixos/nix`) or an image.
    pub docker_image: String,
    /// Docker volume for the Nix store (keeps downloads between builds); empty: none.
    pub nix_store_volume: String,
    /// Flake attribute; `{alias}` and `{format}` are replaced.
    pub attribute: String,
    /// Build with DocDir from `external/DocDir` of the collection.
    pub use_doc_dir_submodule: bool,
    pub extra_args: Vec<String>,
    /// Build annotations along with each build (messages at the elements, CHK-002).
    pub collect_annotations: bool,
    /// Only what is in the Nix store or image (air-gapped network, ENV-001).
    pub offline: bool,
}

impl Default for BuildSettings {
    fn default() -> Self {
        BuildSettings {
            backend: "auto".into(),
            docker_image: crate::image::AUTO.into(),
            nix_store_volume: "vdd-nix".into(),
            attribute: crate::image::ATTRIBUTE.into(),
            use_doc_dir_submodule: false,
            extra_args: Vec::new(),
            collect_annotations: true,
            offline: false,
        }
    }
}

impl BuildSettings {
    /// What decides which DocDir a build takes (CHK-005).
    pub fn docdir(&self) -> vdd_core::docdir::DocdirSettings {
        vdd_core::docdir::DocdirSettings {
            docdir: String::new(),
            backend: self.backend.clone(),
            docker_image: self.docker_image.clone(),
            attribute: self.attribute.clone(),
            use_doc_dir_submodule: self.use_doc_dir_submodule,
            extra_args: self.extra_args.clone(),
        }
    }
}

/// Configuration directory of the app (`%APPDATA%\VisualDocDir`,
/// `$XDG_CONFIG_HOME/visualdocdir`); `VDD_APP_CONFIG` overrides it.
pub fn config_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("VDD_APP_CONFIG") {
        return PathBuf::from(d);
    }
    if cfg!(windows) {
        if let Some(a) = std::env::var_os("APPDATA") {
            return PathBuf::from(a).join("VisualDocDir");
        }
    }
    if let Some(x) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(x).join("visualdocdir");
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_default();
    PathBuf::from(home).join(".config").join("visualdocdir")
}

impl Settings {
    /// Loads `settings.json` of `dir` (defaults if missing or invalid).
    pub fn load(dir: &Path) -> Settings {
        let path = dir.join("settings.json");
        let mut s: Settings = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        // Up to 26.1.1 every saved file had the default of that time; who really
        // wants this image writes `nixos/nix:latest`.
        if s.build.docker_image == crate::image::NIX {
            s.build.docker_image = crate::image::AUTO.into();
        }
        s.path = path;
        s
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn save(&self) -> std::io::Result<()> {
        if let Some(p) = self.path.parent() {
            std::fs::create_dir_all(p)?;
        }
        let text = serde_json::to_string_pretty(self).unwrap_or_default();
        std::fs::write(&self.path, format!("{text}\n"))
    }

    pub fn lang(&self) -> String {
        if self.lang.is_empty() {
            "de".into()
        } else {
            self.lang.clone()
        }
    }

    pub fn keybindings(&self) -> &BTreeMap<String, String> {
        &self.keybindings
    }

    /// Remembers a folder as most recent (at most 10).
    pub fn add_recent(&mut self, folder: &Path) {
        let k = vdd_core::path_key(folder);
        self.recent.retain(|r| vdd_core::path_key(r) != k);
        self.recent.insert(0, folder.to_path_buf());
        self.recent.truncate(10);
    }
}
