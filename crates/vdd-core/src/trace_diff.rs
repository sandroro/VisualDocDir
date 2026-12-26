//! Traceability diff between two Git states (TRC-010): relations that are
//! new, removed, or to be checked because their target changed since the
//! base (or their pinned `rev=` is outdated), e.g. for a pull request.
//!
//! The base is read with `git archive <rev>:<root>` into a temporary
//! directory (an own tar reader – no dependency on the `tar` in PATH), loaded
//! as a second workspace, compared and deleted again. The working tree is
//! never touched.
//!
//! dd:urn:uuid:edcbdcbc-67cd-4174-aca2-cfdeef5877dc?rel=implement

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;

use serde::Serialize;

use crate::model::FragmentId;
use crate::revisions::Revisions;
use crate::trace::{TraceFilter, TraceIndex, TraceNode};
use crate::uri::RecordType;
use crate::workspace::Workspace;

/// A relation in the diff.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffEdge {
    pub from: TraceNode,
    pub to: TraceNode,
    pub rel: String,
    /// File and line of the link (current state; base state for removed ones).
    pub file: String,
    pub line: u32,
    /// The target changed between base and current state.
    pub target_changed: bool,
    /// Pinned `rev=` differs from the target's current revision (TRC-003).
    pub suspect: bool,
    /// Source or target no longer exists (removed relations): no jump.
    pub gone: bool,
}

/// Result of [`diff`].
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceDiff {
    /// The Git revision compared against.
    pub base: String,
    pub added: Vec<DiffEdge>,
    pub removed: Vec<DiffEdge>,
    /// Relations in both states whose target changed or which are suspect.
    pub check: Vec<DiffEdge>,
    /// Roots that do not exist in the base (everything in them is new).
    pub new_roots: Vec<String>,
}

type Key = (String, String, String);

/// Edges keyed by (source URN, target URN, relation type).
fn edges(ws: &Workspace, idx: &TraceIndex<'_>, filter: &TraceFilter) -> BTreeMap<Key, (FragmentId, FragmentId, String, u32, bool, RecordType)> {
    let mut out = BTreeMap::new();
    for (from, to, rel, r) in idx.all_edges() {
        if ws.is_external(from) || !(filter.rels.is_empty() || filter.rels.iter().any(|x| x == rel)) {
            continue;
        }
        if !(idx.matches(from, filter) || idx.matches(to, filter)) {
            continue;
        }
        let (Some(a), Some(b)) = (ws.get(from).urn.clone(), ws.get(to).urn.clone()) else { continue };
        let l = ws.link(r);
        let suspect = idx.edge_suspect(r);
        out.entry((a, b, rel.to_string())).or_insert((from, to, l.file.clone(), l.start.line, suspect, l.uri.record.clone()));
    }
    out
}

/// Fingerprint of a fragment's own content (content file, meta data, type, classes).
fn own_print(ws: &Workspace, id: FragmentId) -> u64 {
    let f = ws.get(id);
    let mut h = DefaultHasher::new();
    f.content_file.hash(&mut h);
    match (&f.text, &f.content_file) {
        (Some(t), _) => t.replace("\r\n", "\n").hash(&mut h),
        (None, Some(file)) => std::fs::read(f.dir.join(file)).unwrap_or_default().hash(&mut h),
        _ => {}
    }
    serde_yaml::to_string(&f.meta).unwrap_or_default().hash(&mut h);
    f.item_type.hash(&mut h);
    f.classes.hash(&mut h);
    h.finish()
}

/// Fingerprints per URN: own content, and for `/fragment` records the subtree.
struct Prints<'a> {
    ws: &'a Workspace,
    own: HashMap<FragmentId, u64>,
    tree: HashMap<FragmentId, u64>,
}

impl<'a> Prints<'a> {
    fn new(ws: &'a Workspace) -> Self {
        Prints { ws, own: HashMap::new(), tree: HashMap::new() }
    }

    fn own(&mut self, id: FragmentId) -> u64 {
        if let Some(&v) = self.own.get(&id) {
            return v;
        }
        let v = own_print(self.ws, id);
        self.own.insert(id, v);
        v
    }

    fn tree(&mut self, id: FragmentId) -> u64 {
        if let Some(&v) = self.tree.get(&id) {
            return v;
        }
        let mut h = DefaultHasher::new();
        self.own(id).hash(&mut h);
        for c in self.ws.get(id).children.clone() {
            self.ws.get(c).dir_name.hash(&mut h);
            self.tree(c).hash(&mut h);
        }
        let v = h.finish();
        self.tree.insert(id, v);
        v
    }

    fn of(&mut self, id: FragmentId, record: &RecordType) -> u64 {
        if *record == RecordType::Fragment {
            self.tree(id)
        } else {
            self.own(id)
        }
    }
}

/// Compares the relations of `base` (the workspace at revision `rev`) with
/// `current` (TRC-010).
pub fn diff(base: &Workspace, current: &Workspace, revs: Option<&Revisions>, filter: &TraceFilter, rev: &str) -> TraceDiff {
    let bi = TraceIndex::new(base, None, filter.links);
    let ci = TraceIndex::new(current, revs, filter.links);
    let old = edges(base, &bi, filter);
    let new = edges(current, &ci, filter);
    let mut bp = Prints::new(base);
    let mut cp = Prints::new(current);
    let node_now = |urn: &str, fallback: TraceNode| -> (TraceNode, bool) {
        match current.by_urn(urn).first() {
            Some(&id) => (ci.node(id), false),
            None => (fallback, true),
        }
    };
    let mut d = TraceDiff { base: rev.to_string(), ..Default::default() };
    for (k, (from, to, file, line, suspect, record)) in &new {
        let edge = |target_changed| DiffEdge {
            from: ci.node(*from),
            to: ci.node(*to),
            rel: k.2.clone(),
            file: file.clone(),
            line: *line,
            target_changed,
            suspect: *suspect,
            gone: false,
        };
        if !old.contains_key(k) {
            d.added.push(edge(false));
            continue;
        }
        let changed = match base.by_urn(&k.1).first() {
            Some(&b) => bp.of(b, record) != cp.of(*to, record),
            None => true,
        };
        if changed || *suspect {
            d.check.push(edge(changed));
        }
    }
    for (k, (from, to, file, line, _, _)) in &old {
        if new.contains_key(k) {
            continue;
        }
        let (mut f, g1) = node_now(&k.0, bi.node(*from));
        let (mut t, g2) = node_now(&k.1, bi.node(*to));
        // Paths of the temporary base are useless for jumping.
        if g1 {
            f.dir = PathBuf::new();
        }
        if g2 {
            t.dir = PathBuf::new();
        }
        d.removed.push(DiffEdge { from: f, to: t, rel: k.2.clone(), file: file.clone(), line: *line, target_changed: false, suspect: false, gone: g1 || g2 });
    }
    d
}

/// Runs git in `dir`; stdout on success.
pub(crate) fn git(dir: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = crate::proc::local("git")
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(out.stdout)
}

/// Extracts a tar stream (as written by `git archive`) into `dest`. Only
/// regular files and directories; paths leaving `dest` are refused.
pub fn untar(data: &[u8], dest: &Path) -> Result<usize, String> {
    let mut pos = 0;
    let mut long_name: Option<String> = None;
    let mut files = 0;
    while pos + 512 <= data.len() {
        let hdr = &data[pos..pos + 512];
        if hdr.iter().all(|&b| b == 0) {
            break;
        }
        let field = |a: usize, b: usize| {
            let s = &hdr[a..b];
            let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
            String::from_utf8_lossy(&s[..end]).to_string()
        };
        let size = usize::from_str_radix(field(124, 136).trim(), 8).map_err(|_| "tar: invalid size".to_string())?;
        let kind = hdr[156];
        let body_start = pos + 512;
        let body_end = body_start + size;
        if body_end > data.len() {
            return Err("tar: truncated".into());
        }
        let body = &data[body_start..body_end];
        pos = body_start + size.div_ceil(512) * 512;
        let name = match long_name.take() {
            Some(n) => n,
            None => {
                let prefix = field(345, 500);
                let name = field(0, 100);
                if prefix.is_empty() { name } else { format!("{prefix}/{name}") }
            }
        };
        match kind {
            // pax extended header: records "<len> key=value\n".
            b'x' => {
                let text = String::from_utf8_lossy(body);
                for rec in text.split('\n') {
                    if let Some((_, kv)) = rec.split_once(' ') {
                        if let Some(p) = kv.strip_prefix("path=") {
                            long_name = Some(p.to_string());
                        }
                    }
                }
            }
            b'g' => {}
            b'0' | 0 | b'5' => {
                let rel = Path::new(&name);
                if rel.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
                    return Err(format!("tar: refused path {name}"));
                }
                let target = dest.join(rel);
                if kind == b'5' {
                    std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
                } else {
                    if let Some(p) = target.parent() {
                        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                    }
                    std::fs::write(&target, body).map_err(|e| e.to_string())?;
                    files += 1;
                }
            }
            // Symbolic links, devices …: not needed for relations.
            _ => {}
        }
    }
    Ok(files)
}

/// A temporary directory, deleted on drop.
pub(crate) struct TempDir(pub(crate) PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn temp_dir(name: &str) -> Result<TempDir, String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("vdd-{name}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(TempDir(dir))
}

/// Validates a revision argument (no options, no whitespace).
pub(crate) fn valid_rev(rev: &str) -> bool {
    !rev.is_empty() && !rev.starts_with('-') && !rev.contains(char::is_whitespace) && !rev.contains(':')
}

/// The usual base of a comparison: the remote's default branch
/// (`origin/HEAD`), else `main` or `master`.
pub fn default_base(dir: &Path) -> Option<String> {
    if let Ok(o) = git(dir, &["rev-parse", "--abbrev-ref", "origin/HEAD"]) {
        let s = String::from_utf8_lossy(&o).trim().to_string();
        if !s.is_empty() && s != "origin/HEAD" {
            return Some(s);
        }
    }
    ["main", "master", "origin/main", "origin/master"]
        .into_iter()
        .find(|b| git(dir, &["rev-parse", "--verify", "--quiet", &format!("{b}^{{commit}}")]).is_ok())
        .map(str::to_string)
}

/// Loads the WorkingDir roots of `current` at Git revision `rev` (external
/// roots are taken as they are) and compares the relations (TRC-010). An
/// empty `rev` means the default base ([`default_base`]).
pub fn diff_rev(current: &Workspace, revs: Option<&Revisions>, filter: &TraceFilter, rev: &str) -> Result<TraceDiff, String> {
    let fallback;
    let rev = if rev.is_empty() {
        let first = current.roots.iter().zip(&current.external_roots).find(|(_, e)| !**e).map(|(r, _)| r.clone());
        fallback = first.as_deref().and_then(default_base).ok_or("no default branch (main/master) – enter a revision")?;
        fallback.as_str()
    } else {
        rev
    };
    if !valid_rev(rev) {
        return Err(format!("invalid revision: {rev}"));
    }
    let tmp = temp_dir("trace-diff")?;
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut external: Vec<PathBuf> = Vec::new();
    let mut new_roots = Vec::new();
    for (i, root) in current.roots.iter().enumerate() {
        if current.external_roots.get(i).copied().unwrap_or(false) {
            external.push(root.clone());
            continue;
        }
        let prefix = String::from_utf8_lossy(&git(root, &["rev-parse", "--show-prefix"])?).trim().to_string();
        let prefix = prefix.trim_end_matches('/');
        // From a subdirectory git would restrict the archive to it again.
        let top = PathBuf::from(String::from_utf8_lossy(&git(root, &["rev-parse", "--show-toplevel"])?).trim());
        let tree = format!("{rev}:{prefix}");
        let dest = tmp.0.join(i.to_string());
        match git(&top, &["archive", "--format=tar", &tree]) {
            Ok(tar) => {
                untar(&tar, &dest)?;
                if dest.join("name.txt").is_file() {
                    roots.push(dest);
                    continue;
                }
                new_roots.push(current.get(current.root_fragments[i]).alias.clone());
            }
            Err(e) if e.contains("not a valid object name") || e.contains("does not exist") || e.contains("not a tree object") => {
                // Is the revision itself valid? Then the root is new.
                git(root, &["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")]).map_err(|_| format!("unknown revision: {rev}"))?;
                new_roots.push(current.get(current.root_fragments[i]).alias.clone());
            }
            Err(e) => return Err(e),
        }
    }
    let n = roots.len();
    roots.extend(external.iter().cloned());
    let mut base = Workspace::load(&roots);
    let base_roots: Vec<PathBuf> = base.roots[n..].to_vec();
    base.mark_external(|p| base_roots.iter().any(|r| p.starts_with(r)));
    let mut d = diff(&base, current, revs, filter, rev);
    d.new_roots = new_roots;
    Ok(d)
}
