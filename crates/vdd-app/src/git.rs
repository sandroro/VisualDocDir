//! Git queries of the editor: state of fragments (COL-002), history
//! (LIN-005) and file versions (COL-004) – as `editors/vscode/src/git.ts`.
//! Git is optional: without it the functions return empty results.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::Serialize;
use vdd_core::path_key;

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = vdd_core::proc::local("git");
    cmd.args(args).current_dir(dir).stdin(Stdio::null()).stderr(Stdio::null()).hidden();
    let out = cmd.output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).to_string())
}

/// Root of the repository containing `dir`.
pub fn repo_root(dir: &Path) -> Option<PathBuf> {
    let d = if dir.is_dir() { dir } else { dir.parent()? };
    git(d, &["rev-parse", "--show-toplevel"]).map(|s| PathBuf::from(s.trim()))
}

/// URL of the remote `origin` (for the data branch of imports).
pub fn remote_url(dir: &Path) -> Option<String> {
    git(dir, &["remote", "get-url", "origin"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Git state of the fragments of a document.
#[derive(Debug, Default, Serialize)]
pub struct FragmentStatus {
    /// Fragment directory → `new` or `modified`.
    pub fragments: BTreeMap<String, &'static str>,
    /// Deleted fragments, relative to the document.
    pub deleted: Vec<String>,
}

/// State of the fragments `dirs` relative to HEAD: new if its `name.txt` is
/// new, modified if any of its own files changed.
pub fn fragment_status(doc: &Path, dirs: &[PathBuf]) -> FragmentStatus {
    let mut result = FragmentStatus::default();
    let Some(root) = repo_root(doc) else { return result };
    let doc_s = doc.to_string_lossy().to_string();
    let Some(out) = git(&root, &["status", "--porcelain=v1", "-z", "--untracked-files=all", "--", &doc_s]) else { return result };
    let by_dir: BTreeMap<String, &PathBuf> = dirs.iter().map(|d| (path_key(d), d)).collect();
    let entries: Vec<&str> = out.split('\0').filter(|e| !e.is_empty()).collect();
    let mut i = 0;
    while i < entries.len() {
        let e = entries[i];
        i += 1;
        if e.len() < 4 {
            continue;
        }
        let code = &e[..2];
        if code.starts_with('R') {
            i += 1; // the next entry is the old name
        }
        let file = root.join(&e[3..]);
        let Some(dir) = file.parent() else { continue };
        let is_name = file.file_name().is_some_and(|n| n == "name.txt");
        match by_dir.get(&path_key(dir)) {
            None => {
                if code.contains('D') && is_name {
                    if let Ok(rel) = dir.strip_prefix(doc) {
                        result.deleted.push(rel.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
            Some(frag) => {
                let key = frag.to_string_lossy().to_string();
                if is_name && (code == "??" || code.contains('A')) {
                    result.fragments.insert(key, "new");
                } else {
                    result.fragments.entry(key).or_insert("modified");
                }
            }
        }
    }
    result
}

#[derive(Debug, Serialize)]
pub struct Commit {
    pub hash: String,
    pub author: String,
    pub date: String,
    pub subject: String,
}

/// Commits touching the files of a fragment directory (not its subfragments).
pub fn history(dir: &Path) -> Vec<Commit> {
    let Some(root) = repo_root(dir) else { return Vec::new() };
    let spec = dir.join("*.*").to_string_lossy().to_string();
    let Some(out) = git(&root, &["log", "-n", "50", "--date=short", "--format=%h%x1f%an%x1f%ad%x1f%s", "--", &spec]) else { return Vec::new() };
    out.lines()
        .filter_map(|l| {
            let mut p = l.split('\x1f');
            Some(Commit { hash: p.next()?.into(), author: p.next()?.into(), date: p.next()?.into(), subject: p.next().unwrap_or("").into() })
        })
        .collect()
}

/// Content of `file` in commit `rev`; None if it does not exist there.
pub fn file_at(file: &Path, rev: &str) -> Option<String> {
    if rev.is_empty() || rev.starts_with('-') || !rev.chars().all(|c| c.is_alphanumeric() || "^~./-_".contains(c)) {
        return None;
    }
    let root = repo_root(file.parent()?)?;
    let rel = pathdiff(file, &root)?;
    git(&root, &["show", &format!("{rev}:{rel}")])
}

/// `file` relative to `root`, `/`-separated (case-insensitive on Windows).
fn pathdiff(file: &Path, root: &Path) -> Option<String> {
    let f = path_key(file);
    let r = path_key(root);
    let rest = f.strip_prefix(&format!("{r}/"))?;
    // path_key lower-cases on Windows: take the original spelling of the tail.
    let orig = file.to_string_lossy().replace('\\', "/");
    Some(orig[orig.len() - rest.len()..].to_string())
}
