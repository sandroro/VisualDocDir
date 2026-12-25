//! Which DocDir builds a document, and what it can draw (CHK-005): the one of
//! the `flake.lock` or another one from the build settings of this machine.
//! Only files are read; nothing of DocDir, Nix or Docker is started.
//!
//! dd:urn:uuid:493f5b00-8f5c-4399-821d-061adc64c967?rel=implement

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use crate::check::Severity;
use crate::objects::{ObjectType, OBJECT_TYPES};

/// Releases of DocDir with their commits, oldest first; `tools/docdir-update`
/// adds a line for each new one.
const RELEASES: &str = include_str!("docdir-releases.txt");
/// Rule of DocDir that draws `object.*`; it names the formats.
const DEFAULT_DO: &str = "pkgs/compile-workdir/lib/redo/default.do";
/// Flake attribute of the documents; only with it `docdir.toml` can stand in for the flake.
pub const ATTRIBUTE: &str = "legacyPackages.x86_64-linux.doc.{alias}.{format}";

/// Settings that decide which DocDir a build takes, named as in the VS Code
/// extension (`visualdocdir.build.*`) and the standalone app.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DocdirSettings {
    /// The DocDir that is used, whatever else is set: folder, version
    /// (`1.2.0`) or flake reference. For the command line and other editors.
    pub docdir: String,
    /// `auto` (Nix if installed, else Docker), `nix` or `docker`.
    pub backend: String,
    pub docker_image: String,
    pub attribute: String,
    pub use_doc_dir_submodule: bool,
    pub extra_args: Vec<String>,
}

/// What is known about a DocDir.
#[derive(Debug, Clone, PartialEq)]
pub struct DocDir {
    pub version: Option<String>,
    /// Formats its source draws; known if the source is on this machine.
    pub formats: Option<Vec<String>>,
    /// Where it comes from, for messages (`flake.lock`, `external/DocDir` …).
    pub origin: String,
}

/// The DocDir of a document's builds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Usage {
    /// Taken by a build on this machine; none if there is no `flake.lock`.
    pub used: Option<DocDir>,
    /// The one of the `flake.lock`, which others and the CI take, if the
    /// settings of this machine choose another one.
    pub shared: Option<DocDir>,
}

fn parse_version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.strip_prefix('v').unwrap_or(s).split('.').map(|p| p.parse().ok());
    let v = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(v)
}

fn version_name(v: [u32; 3]) -> String {
    format!("{}.{}.{}", v[0], v[1], v[2])
}

/// Version of a release commit.
pub fn release(commit: &str) -> Option<&'static str> {
    RELEASES.lines().filter_map(|l| l.split_once(' ')).find(|(_, c)| *c == commit).map(|(v, _)| v)
}

/// Formats DocDir's `default.do` draws, in its order: the loop
/// `for ext in …; do` (since 1.2.0), else each `"$2.<ext>"`.
pub fn formats_of(script: &str) -> Vec<String> {
    let list = regex::Regex::new(r"(?m)^\s*for ext in ([a-z0-9 ]+); do\r?$").expect("valid regex");
    if let Some(c) = list.captures(script) {
        return c[1].split_whitespace().map(String::from).collect();
    }
    let each = regex::Regex::new(r"\$\{?2\}?\.([A-Za-z0-9]+)").expect("valid regex");
    let mut out: Vec<String> = Vec::new();
    for c in each.captures_iter(script) {
        if !out.iter().any(|x| *x == c[1]) {
            out.push(c[1].to_string());
        }
    }
    out
}

/// Whether `docdir.toml` has a table for the document.
pub fn toml_lists(toml: &str, alias: &str) -> bool {
    toml.lines().any(|l| {
        let l = l.split('#').next().unwrap_or("").trim();
        l == format!("[documents.{alias}]") || l == format!("[documents.\"{alias}\"]")
    })
}

/// Repository a build runs in: the nearest folder with a `flake.nix`.
fn flake_root(dir: &Path) -> Option<&Path> {
    dir.ancestors().find(|a| a.join("flake.nix").is_file())
}

impl DocDir {
    fn unknown(origin: &str) -> DocDir {
        DocDir { version: None, formats: None, origin: origin.into() }
    }

    fn of_version(version: Option<String>, origin: &str) -> DocDir {
        DocDir { version, ..DocDir::unknown(origin) }
    }

    /// Source of DocDir in a folder: what it draws counts, not its version.
    fn of_folder(dir: &Path, origin: &str) -> DocDir {
        let formats = fs::read_to_string(dir.join(DEFAULT_DO)).ok().map(|s| formats_of(&s)).filter(|f| !f.is_empty());
        DocDir { formats, ..DocDir::unknown(origin) }
    }

    /// Flake reference. In a container only the repository (`/work`) is there.
    fn of_ref(reference: &str, root: &Path, container: bool) -> DocDir {
        let (base, query) = reference.split_once('?').unwrap_or((reference, ""));
        let commit = reference.split(|c: char| !c.is_ascii_hexdigit()).find(|p| p.len() == 40);
        if let Some(c) = commit {
            return DocDir::of_version(release(c).map(String::from), reference);
        }
        let folder = base
            .strip_prefix("path:")
            .or_else(|| base.strip_prefix("git+file://"))
            .or_else(|| (base.starts_with(['/', '.']) || Path::new(base).is_absolute()).then_some(base));
        if let Some(f) = folder {
            // A branch or tag of a local clone is not what lies in its folder.
            if query.split('&').any(|q| q.starts_with("ref=")) {
                return DocDir::unknown(reference);
            }
            return match f.strip_prefix("/work").filter(|r| container && (r.is_empty() || r.starts_with('/'))) {
                Some(rel) => DocDir::of_folder(&root.join(rel.trim_start_matches('/')), reference),
                None if container && Path::new(f).has_root() => DocDir::unknown(reference),
                None => DocDir::of_folder(&root.join(f), reference),
            };
        }
        // A tag: github:owner/DocDir/v1.2.0, …?ref=v1.2.0, …?ref=refs/tags/v1.2.0
        let tag = query.split('&').find_map(|q| q.strip_prefix("ref=")).unwrap_or(base).rsplit('/').next().unwrap_or("");
        DocDir::of_version(parse_version(tag).map(version_name), reference)
    }

    /// DocDir's own image: its tag names the version.
    fn of_image(image: &str) -> DocDir {
        let name = image.rsplit('/').next().unwrap_or("").split('@').next().unwrap_or("");
        let tag = name.split_once(':').map(|(_, t)| t).unwrap_or("");
        let version = parse_version(tag).map(version_name).or_else(|| release(tag.strip_prefix("sha-")?).map(String::from));
        DocDir::of_version(version, image)
    }

    fn of_lock(root: &Path) -> Option<DocDir> {
        const ORIGIN: &str = "flake.lock";
        let v: Value = serde_json::from_str(&fs::read_to_string(root.join(ORIGIN)).ok()?).ok()?;
        let nodes = &v["nodes"];
        let locked = &nodes[nodes[v["root"].as_str()?]["inputs"]["docdir"].as_str()?]["locked"];
        if let Some(rev) = locked["rev"].as_str() {
            return Some(DocDir::of_version(release(rev).map(String::from), ORIGIN));
        }
        match (locked["type"].as_str()?, locked["path"].as_str()) {
            ("path", Some(p)) => Some(DocDir::of_folder(&root.join(p), p)),
            _ => Some(DocDir::unknown(ORIGIN)),
        }
    }

    /// Whether it draws the format; none if that cannot be told.
    pub fn draws(&self, o: &ObjectType) -> Option<bool> {
        if let Some(f) = &self.formats {
            return Some(f.iter().any(|x| x == o.ext));
        }
        let Some(since) = o.since.and_then(parse_version) else { return Some(true) };
        Some(parse_version(self.version.as_deref()?)? >= since)
    }
}

/// Whether Nix is installed, by the search path (nothing is started).
fn has_nix() -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| ["nix", "nix.exe", "nix.cmd", "nix.bat"].iter().any(|n| d.join(n).is_file())))
}

/// The DocDir the settings choose instead of the one in the `flake.lock`;
/// the same order as in the build (`docdir.rs` of vdd-app, `build.ts`).
fn from_settings(root: &Path, alias: &str, s: &DocdirSettings) -> Option<DocDir> {
    let docker = match s.backend.as_str() {
        "docker" => true,
        "nix" => false,
        _ => !has_nix(),
    };
    let image = if docker && !matches!(s.docker_image.as_str(), "" | "auto") { s.docker_image.as_str() } else { "" };
    let name = image.rsplit('/').next().unwrap_or("").split([':', '@']).next().unwrap_or("");
    let own_image = name == "docdir";
    if own_image {
        let by_toml = (s.attribute.is_empty() || s.attribute == ATTRIBUTE) && fs::read_to_string(root.join("docdir.toml")).is_ok_and(|t| toml_lists(&t, alias));
        if by_toml {
            return Some(DocDir::of_image(image));
        }
    }
    // Nix takes the last of several overrides; extra arguments come last.
    if let Some(w) = s.extra_args.windows(3).rev().find(|w| w[0] == "--override-input" && w[1] == "docdir") {
        return Some(DocDir::of_ref(&w[2], root, docker));
    }
    let submodule = root.join("external").join("DocDir");
    if s.use_doc_dir_submodule && submodule.join("flake.nix").is_file() {
        return Some(DocDir::of_folder(&submodule, "external/DocDir"));
    }
    if own_image {
        return Some(DocDir::of_image(image));
    }
    // An image with Nix takes DocDir from the flake.lock; another one may be
    // DocDir's under another name, which only Docker could tell.
    (!name.is_empty() && !name.contains("nix")).then(|| DocDir::unknown(image))
}

/// The DocDir of the builds of document `alias` in `dir`.
pub fn usage(dir: &Path, alias: &str, s: &DocdirSettings) -> Usage {
    let root = flake_root(dir);
    if !s.docdir.is_empty() {
        let base: PathBuf = root.unwrap_or(dir).to_path_buf();
        let d = match parse_version(&s.docdir) {
            Some(v) => DocDir::of_version(Some(version_name(v)), &s.docdir),
            None if base.join(&s.docdir).is_dir() => DocDir::of_folder(&base.join(&s.docdir), &s.docdir),
            None => DocDir::of_ref(&s.docdir, &base, false),
        };
        return Usage { used: Some(d), shared: None };
    }
    let Some(root) = root else { return Usage::default() };
    let lock = DocDir::of_lock(root);
    match from_settings(root, alias, s) {
        Some(d) => Usage { used: Some(d), shared: lock },
        None => Usage { used: lock, shared: None },
    }
}

impl Usage {
    /// Message for the format if the DocDir of this machine does not draw it.
    pub fn lacks(&self, o: &ObjectType, de: bool) -> Option<String> {
        let d = self.used.as_ref().filter(|d| d.draws(o) == Some(false))?;
        let (name, origin) = (o.name, &d.origin);
        Some(match (o.since, &d.version) {
            (Some(since), Some(v)) if de => format!("{name} braucht DocDir {since}, dieses Dokument wird mit DocDir {v} gebaut ({origin})"),
            (Some(since), Some(v)) => format!("{name} needs DocDir {since}, this document is built with DocDir {v} ({origin})"),
            (Some(since), None) if de => format!("{name} braucht DocDir {since}, das verwendete DocDir zeichnet es nicht ({origin})"),
            (Some(since), None) => format!("{name} needs DocDir {since}, the DocDir in use does not draw it ({origin})"),
            (None, _) if de => format!("Das verwendete DocDir zeichnet {name} nicht ({origin})"),
            (None, _) => format!("the DocDir in use does not draw {name} ({origin})"),
        })
    }

    /// What to tell about an object of this format.
    pub fn problem(&self, o: &ObjectType, de: bool) -> Option<(Severity, String)> {
        if let Some(m) = self.lacks(o, de) {
            return Some((Severity::Warning, m));
        }
        let used = self.used.as_ref()?;
        let (name, origin) = (o.name, &used.origin);
        let since = o.since.unwrap_or("?");
        if let Some(s) = self.shared.as_ref().filter(|s| s.draws(o) == Some(false)) {
            let v = s.version.as_deref().map(|v| format!(" {v}")).unwrap_or_default();
            let m = if de {
                format!("{name} braucht DocDir {since}, in der flake.lock steht DocDir{v}: Ohne die lokalen Einstellungen ({origin}), also bei anderen und in der CI, schlägt der Build fehl")
            } else {
                format!("{name} needs DocDir {since}, the flake.lock has DocDir{v}: without the local settings ({origin}), so for others and in the CI, the build fails")
            };
            return Some((Severity::Info, m));
        }
        if used.draws(o).is_none() {
            let m = if de {
                format!("{name} braucht DocDir {since}; die Version des verwendeten DocDir lässt sich nicht bestimmen ({origin})")
            } else {
                format!("{name} needs DocDir {since}; the version of the DocDir in use is not known ({origin})")
            };
            return Some((Severity::Info, m));
        }
        None
    }
}

/// Format of an object file (`object.dot`).
pub fn format_of(content_file: &str) -> Option<&'static ObjectType> {
    let ext = content_file.strip_prefix("object.")?;
    OBJECT_TYPES.iter().find(|o| o.ext == ext)
}
