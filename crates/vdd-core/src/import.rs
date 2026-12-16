//! Imports from Jira and DOORS as DocDir documents of a collection
//! (IMP-001, IMP-005). VisualDocDir only connects DocDir's importers: the
//! gathering (`gather-jira`, `gather-doors`, usually DocDir's gather
//! services) and the conversion (`import-jira`, `import-doors`) are DocDir's.
//!
//! An import consists of
//! - the gathered data (DocDir's `gather-jira` output plus `inputs.json`),
//!   a flake input `<kind>-<alias>` of the collection: by default the
//!   branch `data/<kind>-<alias>` (DocDir workflow), alternatively a local
//!   directory or a Docker volume that VisualDocDir passes to Nix with
//!   `--override-input` when building;
//! - the document frame in the repository (`import.json`, `name.txt`,
//!   `text.md.in`, `@origin/meta.json.in`), filled by DocDir's `mergeIssues`
//!   stage, and its entry in the collection's `flake.nix`;
//! - `nix/vdd-import.nix`, the glue between both and DocDir's Jira support.
//!
//! A DOORS import has no frame content: DocDir's `import-doors` creates the
//! whole document from the gathered module (`module`: its directory in the data).
//!
//! For display, VisualDocDir keeps the WorkingDir created by DocDir's
//! `import-jira`/`import-doors` in `.vdd/import/<alias>/workdir` (read only, IMP-004).
//!
//! dd:urn:uuid:0f257263-43ba-42d8-a174-da473c0c29f2?rel=implement

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::structure::{edit, lf_text, text_file, Plan, PlanResult};

/// `nix/vdd-import.nix` written into collections.
pub const IMPORT_NIX: &str = include_str!("import.nix");

/// Marker file of an import frame; such directories are no documents of the
/// workspace (the imported WorkingDir is shown instead).
pub const IMPORT_FILE: &str = "import.json";

const INPUTS_BEGIN: &str = "# vdd:imports:begin";
const INPUTS_END: &str = "# vdd:imports:end";
const DOCS_END: &str = "# vdd:documents:end";

/// Where the gathered data is kept (IMP-005).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Storage {
    /// Branch `data/<input>` of the repository (DocDir workflow, default).
    Branch,
    /// Directory `.vdd/import/<alias>/data`, not versioned.
    Local,
    /// Docker volume of the build backend.
    Volume,
}

impl Storage {
    pub fn as_str(self) -> &'static str {
        match self {
            Storage::Branch => "branch",
            Storage::Local => "local",
            Storage::Volume => "volume",
        }
    }
}

/// Content of `import.json` in the frame.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImportInfo {
    /// `jira` or `doors`.
    pub kind: String,
    pub alias: String,
    /// Flake input with the data, `<kind>-<alias>`.
    pub input: String,
    pub storage: Storage,
    /// DOORS: directory of the module in the gathered data (empty: the data itself).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
}

/// Request to set up an import in a collection.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSpec {
    pub kind: String,
    pub alias: String,
    pub title: String,
    pub storage: Storage,
    /// Parent directory of the frame (default `<collection>/imports`).
    #[serde(default)]
    pub parent: Option<PathBuf>,
    /// URL of the repository for the `data/*` branch (`git+…`); without it
    /// the flake refers to the local repository.
    #[serde(default)]
    pub repo_url: Option<String>,
    /// DOORS: directory of the module in the gathered data.
    #[serde(default)]
    pub module: Option<String>,
}

/// Name of the flake input (and data branch suffix) of an import.
pub fn input_name(kind: &str, alias: &str) -> String {
    format!("{kind}-{alias}")
}

/// Flake reference of the data of an import.
pub fn input_url(
    storage: Storage,
    input: &str,
    alias: &str,
    repo_url: Option<&str>,
    root: &Path,
) -> String {
    match storage {
        Storage::Branch => {
            let repo = repo_url.map(str::to_string).unwrap_or_else(|| {
                format!("git+file://{}", root.to_string_lossy().replace('\\', "/"))
            });
            let sep = if repo.contains('?') { '&' } else { '?' };
            format!("{repo}{sep}ref=data/{input}")
        }
        // Overridden at build time; the path documents where the data is.
        Storage::Local | Storage::Volume => format!("path:./.vdd/import/{alias}/data"),
    }
}

/// Converts a Git remote (`https://…`, `ssh://…`, `user@host:path`) into a
/// flake URL (`git+https://…`).
pub fn flake_git_url(remote: &str) -> Option<String> {
    let r = remote.trim();
    if r.is_empty() {
        return None;
    }
    if r.starts_with("git+") {
        return Some(r.to_string());
    }
    if r.starts_with("https://")
        || r.starts_with("http://")
        || r.starts_with("ssh://")
        || r.starts_with("file://")
    {
        return Some(format!("git+{r}"));
    }
    // scp-like syntax: user@host:path
    if let Some((host, path)) = r.split_once(':') {
        if !host.contains('/') && !path.starts_with("//") {
            return Some(format!("git+ssh://{host}/{}", path.trim_start_matches('/')));
        }
    }
    if Path::new(r).is_absolute() {
        return Some(format!("git+file://{}", r.replace('\\', "/")));
    }
    None
}

fn valid_alias(alias: &str) -> bool {
    !alias.is_empty()
        && alias
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && alias.as_bytes()[0].is_ascii_alphanumeric()
}

fn read(path: &Path) -> PlanResult<String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Adds what imports need to a collection flake: input markers, the
/// `inputs` argument and `vddImport`. Returns the flake text unchanged when
/// already present.
pub fn enable_imports(flake: &str) -> PlanResult<String> {
    let mut text = flake.to_string();
    if !text.contains(INPUTS_BEGIN) {
        let anchor = "nixpkgs.follows = \"docdir/nixpkgs\";";
        let at = text.find(anchor).ok_or("flake.nix: `nixpkgs.follows = \"docdir/nixpkgs\";` not found – add the import input manually")?;
        let line_end = text[at..]
            .find('\n')
            .map(|i| at + i + 1)
            .unwrap_or(text.len());
        let indent = indent_of(&text, at);
        text.insert_str(line_end, &format!("{indent}# Imported data (IMP-005), maintained by VisualDocDir.\n{indent}{INPUTS_BEGIN}\n{indent}{INPUTS_END}\n"));
    }
    if !text.contains("}@inputs") && !text.contains("} @inputs") {
        let open = text
            .find("outputs = {")
            .ok_or("flake.nix: `outputs = { … }:` not found")?;
        let close = open
            + text[open..]
                .find('}')
                .ok_or("flake.nix: outputs arguments not closed")?;
        let args = text[open + "outputs = {".len()..close]
            .trim()
            .trim_end_matches(',')
            .to_string();
        let args = if args.contains("...") {
            args
        } else {
            format!("{args}, ...")
        };
        text.replace_range(open..close + 1, &format!("outputs = {{ {args} }}@inputs"));
    }
    if !text.contains("vddImport =") {
        let at = text
            .find("extraStages = old:")
            .ok_or("flake.nix: `extraStages` not found – add vddImport manually")?;
        let line_end = text[at..]
            .find('\n')
            .map(|i| at + i + 1)
            .unwrap_or(text.len());
        let indent = indent_of(&text, at);
        text.insert_str(
            line_end,
            &format!("\n{indent}# Jira imports as documents (IMP-005), see nix/vdd-import.nix.\n{indent}vddImport = import ./nix/vdd-import.nix {{ inherit dd wrapDir extraStages; lib = pkgs.lib; }};\n"),
        );
    }
    Ok(text)
}

fn indent_of(text: &str, at: usize) -> String {
    let start = text[..at].rfind('\n').map(|i| i + 1).unwrap_or(0);
    text[start..at]
        .chars()
        .take_while(|c| c.is_whitespace())
        .collect()
}

/// Sets up an import in the collection whose `flake.nix` is in `root`.
pub fn plan_import(root: &Path, spec: &ImportSpec) -> PlanResult<Plan> {
    if spec.kind != "jira" && spec.kind != "doors" {
        return Err(format!(
            "import kind '{}' is not supported (jira, doors)",
            spec.kind
        ));
    }
    let module = spec
        .module
        .as_deref()
        .map(|m| m.trim().trim_matches('/').to_string())
        .filter(|m| !m.is_empty());
    if module
        .as_deref()
        .is_some_and(|m| m.contains("..") || m.contains(['"', '\\', '$']))
    {
        return Err(format!(
            "invalid module directory '{}'",
            module.unwrap_or_default()
        ));
    }
    if !valid_alias(&spec.alias) {
        return Err(format!(
            "invalid alias '{}' (letters, digits, - and _)",
            spec.alias
        ));
    }
    let flake = root.join("flake.nix");
    let original = read(&flake)?;
    if !original.contains(DOCS_END) {
        return Err(format!(
            "{} is not maintained by VisualDocDir (no `{DOCS_END}` marker)",
            flake.display()
        ));
    }
    let input = input_name(&spec.kind, &spec.alias);
    if original.contains(&format!("{input} = {{")) {
        return Err(format!("flake.nix already contains the import '{input}'"));
    }
    let parent = spec.parent.clone().unwrap_or_else(|| root.join("imports"));
    let dir = parent.join(&spec.alias);
    if dir.exists() {
        return Err(format!("'{}' already exists", dir.display()));
    }

    let mut plan = Plan::default();
    let doors = spec.kind == "doors";
    let info = ImportInfo {
        kind: spec.kind.clone(),
        alias: spec.alias.clone(),
        input: input.clone(),
        storage: spec.storage,
        module: module.clone(),
    };
    let json = serde_json::to_string_pretty(&info).map_err(|e| e.to_string())? + "\n";
    plan.creates.push(text_file(dir.join(IMPORT_FILE), json));
    if !doors {
        plan.creates
            .push(text_file(dir.join("name.txt"), crate::new_urn()));
        let title = spec.title.trim();
        let title = if title.is_empty() {
            spec.alias.as_str()
        } else {
            title
        };
        // DocDir's mergeIssues stage fills in the JQL and the link to the query.
        plan.creates.push(text_file(
            dir.join("text.md.in"),
            format!("# {title}\n\nVorgänge aus Jira, Abfrage: @@JQL@@\n"),
        ));
        plan.creates.push(text_file(
        dir.join("@origin").join("meta.json.in"),
        "{\"@xmlns:origin\":\"http://docdir.esg-gmbh.de/annotation/origin\",\"origin:url\":\"@@URL@@\"}\n".into(),
    ));
        plan.creates.push(text_file(
            dir.join("default.xml.attrs.do"),
            "echo 'xmlns:jira=\"http://docdir.esg-gmbh.de/jira\"'\n".into(),
        ));
    }

    let nix = root.join("nix").join("vdd-import.nix");
    if !nix.exists() {
        plan.creates.push(text_file(nix, lf_text(IMPORT_NIX)));
    }

    // flake.nix: input and document.
    let mut text = enable_imports(&original)?;
    let url = input_url(
        spec.storage,
        &input,
        &spec.alias,
        spec.repo_url.as_deref(),
        root,
    );
    let end = text.find(INPUTS_END).expect("inserted above");
    let line_start = text[..end].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let indent = indent_of(&text, end);
    text.insert_str(
        line_start,
        &format!(
            "{indent}{input} = {{ url = \"{url}\"; flake = false; }}; # vdd:import {}\n",
            spec.storage.as_str()
        ),
    );
    let rel = dir
        .strip_prefix(root)
        .unwrap_or(&dir)
        .to_string_lossy()
        .replace('\\', "/");
    let end = text.find(DOCS_END).expect("marker checked");
    let close = text[..end]
        .rfind("};")
        .ok_or("flake.nix: documents block not found")?;
    let line_start = text[..close].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let alias = &spec.alias;
    let entry = if doors {
        let module = module.as_deref().unwrap_or("");
        format!("        {alias} = vddImport.doors {{ name = \"{alias}\"; data = inputs.{input}; module = \"{module}\"; }};\n")
    } else {
        format!("        {alias} = vddImport.jira {{ name = \"{alias}\"; src = ./{rel}; data = inputs.{input}; }};\n")
    };
    text.insert_str(line_start, &entry);
    plan.edits
        .push(edit(&flake, &original, 0, original.len(), text));

    // Imported data and the display copy are not versioned.
    let ignore = root.join(".gitignore");
    match fs::read_to_string(&ignore) {
        Ok(t)
            if t.lines()
                .any(|l| l.trim() == ".vdd/import/" || l.trim() == ".vdd/") => {}
        Ok(t) => {
            let add = if t.is_empty() || t.ends_with('\n') {
                ".vdd/import/\n".to_string()
            } else {
                "\n.vdd/import/\n".to_string()
            };
            plan.edits.push(edit(&ignore, &t, t.len(), t.len(), add));
        }
        Err(_) => plan
            .creates
            .push(text_file(ignore, ".vdd/import/\n".into())),
    }
    plan.focus = Some(dir);
    Ok(plan)
}

/// An import frame found in a collection.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportFrame {
    #[serde(flatten)]
    pub info: ImportInfo,
    /// Directory of the frame.
    pub dir: PathBuf,
    /// Collection root (directory of `flake.nix`).
    pub root: Option<PathBuf>,
    /// The imported WorkingDir for display, when gathered.
    pub workdir: Option<PathBuf>,
}

/// All import frames below `path`.
pub fn find_imports(path: &Path) -> Vec<ImportFrame> {
    let mut out = Vec::new();
    find_into(path, &mut out, 0);
    out
}

fn find_into(path: &Path, out: &mut Vec<ImportFrame>, depth: usize) {
    let file = path.join(IMPORT_FILE);
    if file.is_file() {
        if let Some(info) = fs::read_to_string(&file)
            .ok()
            .and_then(|t| serde_json::from_str::<ImportInfo>(&t).ok())
        {
            let root = path
                .ancestors()
                .find(|a| a.join("flake.nix").is_file())
                .map(Path::to_path_buf);
            let workdir = root
                .as_ref()
                .map(|r| {
                    r.join(".vdd")
                        .join("import")
                        .join(&info.alias)
                        .join("workdir")
                })
                .filter(|w| w.join("name.txt").is_file());
            out.push(ImportFrame {
                info,
                dir: path.to_path_buf(),
                root,
                workdir,
            });
        }
        return;
    }
    if depth > 8 {
        return;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            !n.starts_with('.')
                && !n.starts_with('@')
                && !matches!(
                    n.as_str(),
                    "node_modules" | "target" | "external" | "result"
                )
        })
        .map(|e| e.path())
        .collect();
    dirs.sort();
    for d in dirs {
        find_into(&d, out, depth + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_urls() {
        assert_eq!(
            flake_git_url("https://host/scm/p/r.git").unwrap(),
            "git+https://host/scm/p/r.git"
        );
        assert_eq!(
            flake_git_url("git@host:p/r.git").unwrap(),
            "git+ssh://git@host/p/r.git"
        );
        assert_eq!(
            flake_git_url("ssh://git@host:7999/p/r.git").unwrap(),
            "git+ssh://git@host:7999/p/r.git"
        );
        assert_eq!(flake_git_url(""), None);
        assert_eq!(
            input_url(
                Storage::Branch,
                "jira-X",
                "X",
                Some("git+https://h/r.git"),
                Path::new("/c")
            ),
            "git+https://h/r.git?ref=data/jira-X"
        );
        assert_eq!(
            input_url(Storage::Local, "jira-X", "X", None, Path::new("/c")),
            "path:./.vdd/import/X/data"
        );
    }
}
