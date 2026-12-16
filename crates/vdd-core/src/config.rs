//! Configuration folders and fragment types (SCH-008, SCH-009).
//!
//! VisualDocDir reads document templates (`templates/`) and fragment types
//! (`types/`) from configuration folders, in this order (the first folder
//! with a name wins):
//!
//! 1. `.vdd/` in the repository root (project configuration, next to the code),
//! 2. the folders listed in `.vdd/config.json` under `include` (relative to the
//!    repository root or absolute, e.g. a shared network drive),
//! 3. personal folders from the editor or app settings,
//! 4. the folders shipped with VisualDocDir (`templates/`, types in
//!    `templates/types/`).
//!
//! Only local paths: no URLs, nothing is downloaded (air-gapped target network).
//!
//! A fragment type is a directory with `type.json` (`name`, `description`,
//! `kind`, `ask`), an optional `meta.yaml` with default meta data, optional
//! content files (`text.md` …) and optional subfragments. Types need no
//! `name.txt`: every new fragment gets a fresh URN.
//!
//! dd:urn:uuid:9f3ce14f-b85d-4ad3-9334-12c49797af3e?rel=implement
//! dd:urn:uuid:fea22da2-e12f-4523-a6a2-9be1ac9dc2c6?rel=implement

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Folder of the project configuration in the repository root.
pub const CONFIG_DIR: &str = ".vdd";
/// Configuration file inside [`CONFIG_DIR`].
pub const CONFIG_FILE: &str = "config.json";
/// Marks a fragment type directory.
pub const TYPE_FILE: &str = "type.json";

/// Where a template or type comes from; also the precedence (first wins).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    /// `.vdd/` in the repository.
    Project,
    /// A folder listed in `.vdd/config.json`.
    Include,
    /// A folder from the personal settings.
    Personal,
    /// Shipped with VisualDocDir.
    #[default]
    Builtin,
}

/// One configuration folder: where its templates and types live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigSource {
    pub templates: PathBuf,
    pub types: PathBuf,
    pub origin: Origin,
}

/// The configuration folders of a repository and problems found on the way.
#[derive(Debug, Clone, Default)]
pub struct Config {
    pub sources: Vec<ConfigSource>,
    /// Missing folders, unreadable `config.json` (English; shown to the user).
    pub warnings: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ConfigFile {
    include: Vec<String>,
}

/// Resolves a configured folder: absolute as given, relative to `base`.
fn resolve_path(base: &Path, p: &str) -> Option<PathBuf> {
    let p = p.trim();
    if p.is_empty() {
        return None;
    }
    let path = PathBuf::from(p);
    Some(if path.is_absolute() { path } else { base.join(path) })
}

/// The configuration folders for `repo` (the repository root).
///
/// `personal` are the folders of the editor settings (relative paths are
/// taken from the repository root), `builtin` the template folders shipped
/// with VisualDocDir (their types are in `<dir>/types`).
pub fn resolve(repo: &Path, personal: &[PathBuf], builtin: &[PathBuf]) -> Config {
    let mut cfg = Config::default();
    let project = repo.join(CONFIG_DIR);
    // The same folder twice (e.g. `include: [".vdd"]`) counts once.
    let mut seen: Vec<String> = Vec::new();
    let mut push = |cfg: &mut Config, dir: PathBuf, origin: Origin, templates: PathBuf, types: PathBuf| {
        let key = crate::path_key(&dir);
        if !seen.contains(&key) {
            seen.push(key);
            cfg.sources.push(ConfigSource { templates, types, origin });
        }
    };
    push(&mut cfg, project.clone(), Origin::Project, project.join("templates"), project.join("types"));

    let file = project.join(CONFIG_FILE);
    if let Ok(text) = fs::read_to_string(&file) {
        match serde_json::from_str::<ConfigFile>(&text) {
            Ok(c) => {
                for p in &c.include {
                    if p.contains("://") {
                        cfg.warnings.push(format!("{}: only local folders are allowed, not '{p}'", file.display()));
                        continue;
                    }
                    let Some(dir) = resolve_path(repo, p) else { continue };
                    if !dir.is_dir() {
                        cfg.warnings.push(format!("configuration folder not found: {}", dir.display()));
                        continue;
                    }
                    push(&mut cfg, dir.clone(), Origin::Include, dir.join("templates"), dir.join("types"));
                }
            }
            Err(e) => cfg.warnings.push(format!("{}: {e}", file.display())),
        }
    }
    for p in personal {
        let dir = if p.is_absolute() { p.clone() } else { repo.join(p) };
        if !dir.is_dir() {
            cfg.warnings.push(format!("configuration folder not found: {}", dir.display()));
            continue;
        }
        push(&mut cfg, dir.clone(), Origin::Personal, dir.join("templates"), dir.join("types"));
    }
    for b in builtin {
        cfg.sources.push(ConfigSource { templates: b.clone(), types: b.join("types"), origin: Origin::Builtin });
    }
    cfg
}

/// Repository root of `dir`: the nearest directory with `.git`.
pub fn repo_root(dir: &Path) -> Option<PathBuf> {
    dir.ancestors().find(|a| a.join(".git").exists()).map(Path::to_path_buf)
}

// ------------------------------------------------------------------- types

/// A fragment type (SCH-009): `type.json` plus default meta data.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TypeInfo {
    pub name: String,
    pub description: String,
    /// `section` (with heading) or `text`; empty: as the menu entry chose.
    pub kind: String,
    /// Meta fields asked for in the create dialog, in this order.
    pub ask: Vec<String>,
    /// Type directory.
    pub dir: PathBuf,
    pub origin: Origin,
    /// Default meta data from the type's `meta.yaml` (read, not configured).
    #[serde(skip_deserializing)]
    pub meta: BTreeMap<String, serde_json::Value>,
}

/// Default meta data of a type directory (`meta.yaml`, `date` left out).
fn type_meta(dir: &Path) -> BTreeMap<String, serde_json::Value> {
    let Some(map) = fs::read_to_string(dir.join("meta.yaml")).ok().and_then(|s| serde_yaml::from_str::<serde_yaml::Mapping>(&s).ok()) else {
        return BTreeMap::new();
    };
    map.iter()
        .filter_map(|(k, v)| Some((k.as_str()?.to_string(), serde_json::to_value(v).ok()?)))
        .filter(|(k, _)| k != "date")
        .collect()
}

/// Fragment types in the subdirectories of `dir`, sorted by name.
pub fn list_types(dir: &Path, origin: Origin) -> Vec<TypeInfo> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<TypeInfo> = entries
        .flatten()
        .filter_map(|e| {
            let d = e.path();
            let mut t: TypeInfo = serde_json::from_str(&fs::read_to_string(d.join(TYPE_FILE)).ok()?).ok()?;
            if t.name.trim().is_empty() {
                t.name = d.file_name()?.to_string_lossy().into_owned();
            }
            if t.kind != "section" && t.kind != "text" {
                // A heading in text.md makes a section.
                let heading = fs::read_to_string(d.join("text.md")).is_ok_and(|s| s.starts_with("# "));
                t.kind = if heading { "section".into() } else { String::new() };
            }
            t.meta = type_meta(&d);
            t.dir = d;
            t.origin = origin;
            Some(t)
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// All fragment types of a configuration; a name is taken from the first
/// folder that has it (project before include before personal before builtin).
pub fn types(cfg: &Config) -> Vec<TypeInfo> {
    let mut out: Vec<TypeInfo> = Vec::new();
    for s in &cfg.sources {
        for t in list_types(&s.types, s.origin) {
            if !out.iter().any(|x| x.name == t.name) {
                out.push(t);
            }
        }
    }
    out
}

/// All document templates of a configuration, by the same precedence.
pub fn templates(cfg: &Config) -> Vec<crate::ops::TemplateInfo> {
    let mut out: Vec<crate::ops::TemplateInfo> = Vec::new();
    for s in &cfg.sources {
        for mut t in crate::ops::list_templates(&s.templates, s.origin == Origin::Builtin) {
            t.origin = s.origin;
            if !out.iter().any(|x| x.name == t.name) {
                out.push(t);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_and_absolute_paths() {
        let base = Path::new("/repo");
        assert_eq!(resolve_path(base, "../shared"), Some(PathBuf::from("/repo/../shared")));
        assert_eq!(resolve_path(base, " "), None);
        #[cfg(unix)]
        assert_eq!(resolve_path(base, "/srv/vdd"), Some(PathBuf::from("/srv/vdd")));
    }
}
