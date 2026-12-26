//! Comparison of documents between two Git states (COL-004): which elements
//! are new, deleted, changed, renamed or moved.
//!
//! Elements are matched by URN, so renamed or moved directories stay the same
//! element. A state is a commit, read with `git archive` into a temporary
//! directory, or the working tree, read in place; nothing is ever checked
//! out. In the working tree only files count that Git knows or would add:
//! ignored build output is in no commit and would show up as new.
//!
//! The output formats are in [`crate::doc_diff_report`].
//!
//! dd:urn:uuid:6e55f345-6317-4223-acd1-3498618469a7?rel=implement

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::links::LinkOcc;
use crate::model::{Content, Fragment, FragmentId};
use crate::naming::{display_name, element_kind, ElementKind};
use crate::trace_diff::{git, temp_dir, untar, valid_rev, TempDir};
use crate::workspace::{Workspace, SKIP_DIRS};

// ------------------------------------------------------------------ result

/// A state as the user names it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Point {
    /// Files on disk, also what is not committed; only as newer state.
    Worktree,
    /// Commit, branch or tag.
    Rev(String),
    /// Local day (`YYYY-MM-DD` or `DD.MM.YYYY`): the last commit of the
    /// current branch before it begins (older state) or when it ends (newer).
    Day(String),
}

/// What is compared.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Range {
    pub from: Point,
    pub to: Point,
    /// Only the changes since the common base of both (`X...Y`).
    #[serde(default)]
    pub merge_base: bool,
}

impl Range {
    /// Parses `X`, `X..Y` and `X...Y`; an empty side is `HEAD`, as in Git.
    pub fn parse(s: &str) -> Range {
        let side = |x: &str| Point::Rev(if x.is_empty() { "HEAD".to_string() } else { x.to_string() });
        let (sides, merge_base) = match s.split_once("...") {
            Some(x) => (Some(x), true),
            None => (s.split_once(".."), false),
        };
        match sides {
            Some((a, b)) => Range { from: side(a), to: side(b), merge_base },
            None => Range { from: Point::Rev(s.to_string()), to: Point::Worktree, merge_base: false },
        }
    }

    /// From the beginning of `since` to the end of `until`, or up to now.
    pub fn days(since: &str, until: Option<&str>) -> Range {
        Range { from: Point::Day(since.to_string()), to: until.map_or(Point::Worktree, |u| Point::Day(u.to_string())), merge_base: false }
    }
}

/// A resolved state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StateInfo {
    /// As given: a revision or a day.
    pub spec: String,
    pub worktree: bool,
    /// Full hash; none for the working tree and before the first commit.
    pub commit: Option<String>,
    pub short: Option<String>,
    /// Commit date with time zone (ISO 8601).
    pub date: Option<String>,
    pub subject: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Change {
    New,
    Deleted,
    /// Other parent or other order among its siblings. A new sort prefix
    /// alone is no move.
    Moved,
    /// Other alias.
    Renamed,
    Text,
    /// Picture or diagram.
    Object,
    Meta,
    Relations,
    Comments,
    /// Further files of the element (build rules, attachments).
    Files,
}

impl Change {
    pub const ALL: [Change; 10] = [
        Change::New,
        Change::Deleted,
        Change::Moved,
        Change::Renamed,
        Change::Text,
        Change::Object,
        Change::Meta,
        Change::Relations,
        Change::Comments,
        Change::Files,
    ];
}

/// Content of an element in one state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Body {
    pub file: String,
    /// None for binary content (pictures).
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaChange {
    /// Key of the meta data, or `type.txt`, `class.list`.
    pub key: String,
    pub old: Option<String>,
    pub new: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationChange {
    pub added: bool,
    pub rel: String,
    pub urn: String,
    /// Speaking name of the target, if it is known.
    pub name: Option<String>,
    /// Pinned revision of the target.
    pub rev: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentChange {
    /// Directory name (`@Note…`).
    pub name: String,
    pub old: Option<String>,
    pub new: Option<String>,
}

/// Element a lineage entry connects with (LIN).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Relative {
    pub op: String,
    pub urn: String,
    pub name: Option<String>,
}

/// Position of an element in one state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    /// Directory relative to the repository.
    pub path: String,
    pub alias_path: String,
    pub name: String,
    /// Name of the parent element; none for a document.
    pub parent: Option<String>,
    /// Absolute directory, in the working tree only.
    pub dir: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Element {
    pub urn: Option<String>,
    pub kind: ElementKind,
    /// Alias with article scope (`COL-004`), shown in front of the name.
    pub id: Option<String>,
    pub name: String,
    /// Depth in the document, 0 for the document itself.
    pub depth: usize,
    /// Kinds of change in the order of [`Change::ALL`].
    pub changes: Vec<Change>,
    pub old: Option<Place>,
    pub new: Option<Place>,
    /// Contents, if they differ or exist in one state only.
    pub old_body: Option<Body>,
    pub new_body: Option<Body>,
    pub meta: Vec<MetaChange>,
    pub relations: Vec<RelationChange>,
    pub comments: Vec<CommentChange>,
    pub files: Vec<String>,
    /// Elements this one was split from or that were merged into it.
    pub predecessors: Vec<Relative>,
    /// Elements that took over a deleted one.
    pub successors: Vec<Relative>,
}

/// A document with its changed elements, in document order; deleted elements
/// stand at their old position.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub alias: String,
    pub name: String,
    pub elements: Vec<Element>,
}

/// Content that is not in Git and could not be compared.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotCompared {
    /// Frames of imported documents (their content comes with the build).
    pub imported: Vec<String>,
    /// Elements whose content is generated by build rules; the rules are
    /// compared as further files.
    pub generated: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocDiff {
    pub from: StateInfo,
    pub to: StateInfo,
    /// The older state has commits the newer one lacks (branches diverged).
    pub diverged: bool,
    /// Elements per kind of change; an element can count several times.
    pub counts: BTreeMap<Change, usize>,
    /// Documents with changes.
    pub documents: Vec<Document>,
    pub not_compared: NotCompared,
}

impl DocDiff {
    pub fn is_empty(&self) -> bool {
        self.documents.is_empty()
    }
}

#[derive(Debug, Clone, Default)]
pub struct DiffOptions {
    /// Leaves out comments (annotations).
    pub no_comments: bool,
    /// Unsaved contents of files in the working tree.
    pub overlay: HashMap<PathBuf, String>,
}

// ------------------------------------------------------------------ states

/// One line of git output.
fn line(dir: &Path, args: &[&str]) -> Result<String, String> {
    git(dir, args).map(|o| String::from_utf8_lossy(&o).trim_end_matches(['\n', '\r']).to_string())
}

fn is_shallow(top: &Path) -> bool {
    line(top, &["rev-parse", "--is-shallow-repository"]).is_ok_and(|s| s == "true")
}

const SHALLOW: &str = "this is a shallow clone (git clone --depth); fetch the history with: git fetch --unshallow";

fn commit_info(top: &Path, spec: &str, commit: &str) -> Result<StateInfo, String> {
    let s = line(top, &["log", "-1", "--no-show-signature", "--format=%H%x1f%h%x1f%cI%x1f%s", commit, "--"])?;
    let mut it = s.split('\x1f').map(str::to_string);
    Ok(StateInfo { spec: spec.to_string(), worktree: false, commit: it.next(), short: it.next(), date: it.next(), subject: it.next() })
}

fn resolve_rev(top: &Path, rev: &str) -> Result<StateInfo, String> {
    if !valid_rev(rev) {
        return Err(format!("invalid revision: {rev}"));
    }
    match line(top, &["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")]) {
        Ok(c) => commit_info(top, rev, &c),
        Err(_) if is_shallow(top) => Err(format!("unknown revision: {rev} – {SHALLOW}")),
        Err(_) => Err(format!("unknown revision: {rev}")),
    }
}

/// `YYYY-MM-DD` or `DD.MM.YYYY` as year, month, day.
fn parse_day(s: &str) -> Option<(u32, u32, u32)> {
    let nums = |sep: char, len: [usize; 3]| -> Option<Vec<u32>> {
        let parts: Vec<&str> = s.trim().split(sep).collect();
        let ok = parts.len() == 3 && parts.iter().zip(len).all(|(p, l)| !p.is_empty() && p.len() <= l && p.bytes().all(|b| b.is_ascii_digit()));
        ok.then(|| parts.iter().map(|p| p.parse().unwrap_or(0)).collect())
    };
    let (y, m, d) = match nums('-', [4, 2, 2]) {
        Some(v) => (v[0], v[1], v[2]),
        None => nums('.', [2, 2, 4]).map(|v| (v[2], v[1], v[0]))?,
    };
    (y >= 1970 && (1..=12).contains(&m) && (1..=days_in(y, m)).contains(&d)).then_some((y, m, d))
}

fn days_in(y: u32, m: u32) -> u32 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The last commit of the current branch (main line) up to the end of a
/// day, or of the day before; local time. None: the history starts later.
fn commit_at(top: &Path, day: &str, before: bool) -> Result<Option<StateInfo>, String> {
    let (mut y, mut m, mut d) = parse_day(day).ok_or_else(|| format!("invalid date: {day} (YYYY-MM-DD or DD.MM.YYYY)"))?;
    if before {
        if d > 1 {
            d -= 1;
        } else {
            (y, m) = if m > 1 { (y, m - 1) } else { (y - 1, 12) };
            d = days_in(y, m);
        }
    }
    let until = format!("--before={y:04}-{m:02}-{d:02}T23:59:59");
    let c = line(top, &["rev-list", "-1", "--first-parent", &until, "HEAD", "--"])?;
    if !c.is_empty() {
        return commit_info(top, day.trim(), &c).map(Some);
    }
    if is_shallow(top) {
        return Err(format!("no commit before {day} – {SHALLOW}"));
    }
    Ok(None)
}

fn resolve_point(top: &Path, point: &Point, older: bool) -> Result<StateInfo, String> {
    match point {
        Point::Worktree if older => Err("the working tree can only be the newer state".into()),
        Point::Worktree => Ok(StateInfo { worktree: true, ..Default::default() }),
        Point::Rev(r) => resolve_rev(top, r),
        Point::Day(d) => match commit_at(top, d, older)? {
            Some(c) => Ok(c),
            // Before the first commit there was nothing: everything is new.
            None if older => Ok(StateInfo { spec: d.trim().to_string(), ..Default::default() }),
            None => Err(format!("no commit up to {d}")),
        },
    }
}

/// Both states, and whether the older one has commits the newer one lacks.
fn resolve(top: &Path, range: &Range) -> Result<(StateInfo, StateInfo, bool), String> {
    let mut a = resolve_point(top, &range.from, true)?;
    let b = resolve_point(top, &range.to, false)?;
    let Some(from) = a.commit.clone() else { return Ok((a, b, false)) };
    let to = b.commit.as_deref().unwrap_or("HEAD");
    let diverged = git(top, &["merge-base", "--is-ancestor", &from, to]).is_err();
    if range.merge_base {
        let base = line(top, &["merge-base", &from, to]).map_err(|_| {
            let hint = if is_shallow(top) { format!(" – {SHALLOW}") } else { String::new() };
            format!("no common base of {} and {}{hint}", a.spec, if b.worktree { "HEAD" } else { &b.spec })
        })?;
        a = commit_info(top, &a.spec, &base)?;
    }
    Ok((a, b, diverged))
}

/// One of the two states with the files Git knows in it.
struct State {
    info: StateInfo,
    /// Directory → file names, relative to the repository (`""` is the top).
    dirs: BTreeMap<String, BTreeSet<String>>,
    /// Where the files are: the repository or a temporary directory.
    base: PathBuf,
    _tmp: Option<TempDir>,
}

fn parent_of(p: &str) -> Option<&str> {
    if p.is_empty() {
        return None;
    }
    Some(p.rsplit_once('/').map_or("", |x| x.0))
}

fn below(p: &str, dir: &str) -> bool {
    dir.is_empty() || p == dir || p.strip_prefix(dir).is_some_and(|r| r.starts_with('/'))
}

impl State {
    fn new(top: &Path, info: StateInfo) -> Result<State, String> {
        let list = |args: &[&str]| -> Result<Vec<String>, String> {
            Ok(git(top, args)?.split(|b| *b == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf8_lossy(s).into_owned()).collect())
        };
        let files = if info.worktree {
            let gone: HashSet<String> = list(&["ls-files", "-z", "--deleted"])?.into_iter().collect();
            let mut all = list(&["ls-files", "-z", "--cached", "--others", "--exclude-standard"])?;
            all.retain(|f| !gone.contains(f));
            all
        } else if let Some(c) = &info.commit {
            list(&["ls-tree", "-r", "-z", "--name-only", "--full-tree", c])?
        } else {
            Vec::new()
        };
        let mut dirs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for f in files {
            let (d, n) = f.rsplit_once('/').unwrap_or(("", &f));
            dirs.entry(d.to_string()).or_default().insert(n.to_string());
        }
        Ok(State { info, dirs, base: top.to_path_buf(), _tmp: None })
    }

    fn has(&self, dir: &str, file: &str) -> bool {
        self.dirs.get(dir).is_some_and(|f| f.contains(file))
    }

    fn is_fragment(&self, dir: &str) -> bool {
        self.has(dir, "name.txt")
    }

    /// Outermost fragment of the document `dir` belongs to.
    fn root_of(&self, dir: &str) -> String {
        let mut cur = dir;
        while let Some(p) = parent_of(cur).filter(|p| self.is_fragment(p)) {
            cur = p;
        }
        cur.to_string()
    }

    /// Whether `Workspace::discover` would pass over `dir` (starting at `start`).
    fn skipped(&self, dir: &str, start: &str) -> bool {
        let mut cur = dir;
        loop {
            if ["template.json", crate::config::TYPE_FILE, crate::import::IMPORT_FILE].iter().any(|f| self.has(cur, f)) {
                return true;
            }
            if cur == start {
                return false;
            }
            let name = cur.rsplit('/').next().unwrap_or(cur);
            if name.starts_with(['.', '@']) || SKIP_DIRS.contains(&name) {
                return true;
            }
            match parent_of(cur) {
                Some(p) => cur = p,
                None => return false,
            }
        }
    }

    /// Documents below `dir`.
    fn documents(&self, dir: &str) -> Vec<String> {
        self.dirs
            .keys()
            .filter(|d| below(d, dir) && self.is_fragment(d) && !parent_of(d).is_some_and(|p| self.is_fragment(p)))
            .filter(|d| !self.skipped(d, dir))
            .cloned()
            .collect()
    }

    fn read(&self, top: &Path, path: &str) -> Option<String> {
        if self.info.worktree {
            return std::fs::read_to_string(top.join(path)).ok();
        }
        let c = self.info.commit.as_deref()?;
        git(top, &["show", &format!("{c}:{path}")]).ok().map(|o| String::from_utf8_lossy(&o).into_owned())
    }

    fn urn_at(&self, top: &Path, dir: &str) -> Option<String> {
        if !self.is_fragment(dir) {
            return None;
        }
        let file = if dir.is_empty() { "name.txt".to_string() } else { format!("{dir}/name.txt") };
        self.read(top, &file).and_then(|s| s.lines().next().map(|l| l.trim().to_string())).filter(|u| !u.is_empty())
    }

    /// Directory of the fragment `urn`, wherever it is in this state.
    fn find(&self, top: &Path, urn: &str) -> Option<String> {
        if self.info.worktree {
            return self.dirs.keys().find(|d| self.urn_at(top, d).as_deref() == Some(urn)).cloned();
        }
        let c = self.info.commit.as_deref()?;
        let out = git(top, &["grep", "-l", "-z", "-F", "-e", urn, c, "--", "*name.txt"]).ok()?;
        out.split(|b| *b == 0)
            .filter_map(|s| String::from_utf8_lossy(s).split_once(':').map(|x| x.1.to_string()))
            .filter_map(|f| f.strip_suffix("name.txt").map(|d| d.trim_end_matches('/').to_string()))
            .find(|d| self.is_fragment(d))
    }

    /// Loads the documents `roots`; commits are extracted first.
    fn load(&mut self, top: &Path, roots: &BTreeSet<String>, overlay: &HashMap<PathBuf, String>) -> Result<Workspace, String> {
        if let (Some(c), false) = (&self.info.commit, roots.is_empty()) {
            let tmp = temp_dir("doc-diff")?;
            // In portions: Windows limits the length of a command line.
            for part in roots.iter().collect::<Vec<_>>().chunks(50) {
                let mut args = vec!["--literal-pathspecs", "archive", "--format=tar", c.as_str(), "--"];
                args.extend(part.iter().map(|r| if r.is_empty() { "." } else { r.as_str() }));
                untar(&git(top, &args)?, &tmp.0)?;
            }
            self.base = tmp.0.clone();
            self._tmp = Some(tmp);
        }
        let paths: Vec<PathBuf> = roots.iter().map(|r| if r.is_empty() { self.base.clone() } else { self.base.join(r) }).collect();
        Ok(if self.info.worktree { Workspace::load_with_overlay(&paths, overlay) } else { Workspace::load(&paths) })
    }
}

/// A loaded state.
struct Side {
    state: State,
    ws: Workspace,
    /// Directory of each fragment, relative to the repository.
    rel: Vec<String>,
    /// Fragments that are part of the state (not ignored by Git).
    known: Vec<bool>,
}

impl Side {
    fn new(mut state: State, top: &Path, roots: &BTreeSet<String>, overlay: &HashMap<PathBuf, String>) -> Result<Side, String> {
        let ws = state.load(top, roots, overlay)?;
        let roots: Vec<&String> = roots.iter().collect();
        let rel: Vec<String> = ws
            .fragments
            .iter()
            .map(|f| match (roots[f.root].as_str(), f.rel_path.as_str()) {
                (r, "") => r.to_string(),
                ("", p) => p.to_string(),
                (r, p) => format!("{r}/{p}"),
            })
            .collect();
        let mut known = vec![false; ws.fragments.len()];
        // Children come after their parent.
        for f in ws.fragments.iter().rev() {
            // Fragments of a fragment.yaml have no directory of their own.
            let virtual_part = f.yaml_source.as_ref().is_some_and(|y| y.parent() != Some(f.dir.as_path()));
            known[f.id] = virtual_part || state.dirs.contains_key(&rel[f.id]) || f.children.iter().any(|c| known[*c]);
        }
        Ok(Side { state, ws, rel, known })
    }

    fn children(&self, id: FragmentId) -> impl Iterator<Item = FragmentId> + '_ {
        self.ws.get(id).children.iter().copied().filter(|c| self.known[*c])
    }

    fn id_at(&self, dir: &str) -> Option<FragmentId> {
        self.rel.iter().position(|r| r == dir)
    }

    fn place(&self, id: FragmentId) -> Place {
        let f = self.ws.get(id);
        Place {
            path: self.rel[id].clone(),
            alias_path: self.ws.alias_path(id),
            name: display_name(f),
            parent: f.parent.map(|p| label(self.ws.get(p))),
            dir: self.state.info.worktree.then(|| f.dir.clone()),
        }
    }

    fn files(&self, id: FragmentId) -> impl Iterator<Item = &String> + '_ {
        self.state.dirs.get(&self.rel[id]).into_iter().flatten()
    }
}

fn article_id(f: &Fragment) -> Option<String> {
    f.alias_article_scope.then(|| f.alias.clone())
}

fn label(f: &Fragment) -> String {
    let name = display_name(f);
    match article_id(f).filter(|id| *id != name) {
        Some(id) => format!("{id} {name}"),
        None => name,
    }
}

// -------------------------------------------------------------- comparison

fn lf(s: &str) -> String {
    s.replace("\r\n", "\n")
}

/// File contents for comparison: line ends do not count in text.
fn content_bytes(path: &Path) -> Option<Vec<u8>> {
    let b = std::fs::read(path).ok()?;
    Some(match std::str::from_utf8(&b) {
        Ok(s) if s.contains('\r') => lf(s).into_bytes(),
        _ => b,
    })
}

fn yaml_text(v: &serde_yaml::Value) -> String {
    use serde_yaml::Value as Y;
    match v {
        Y::String(s) => s.clone(),
        Y::Sequence(s) if s.iter().all(|x| !matches!(x, Y::Mapping(_) | Y::Sequence(_))) => s.iter().map(yaml_text).collect::<Vec<_>>().join(", "),
        _ => serde_yaml::to_string(v).unwrap_or_default().trim_end().to_string(),
    }
}

/// Files the comparison shows by meaning, not as further files.
const OWN_FILES: [&str; 9] =
    ["name.txt", "alias.txt", "type.txt", "class.list", "meta.yaml", "meta.json", "relations.list", "relations.json", "fragment.yaml"];

struct Comparison<'a> {
    old: &'a Side,
    new: &'a Side,
    /// Old → new and new → old.
    to_new: HashMap<FragmentId, FragmentId>,
    to_old: HashMap<FragmentId, FragmentId>,
    /// Elements in another order than before among the same siblings.
    reordered: HashSet<FragmentId>,
    old_scope: Option<HashSet<FragmentId>>,
    new_scope: Option<HashSet<FragmentId>>,
    lineage: Lineage,
    context: Option<&'a Workspace>,
    opts: &'a DiffOptions,
}

/// Longest increasing subsequence; returns the indices that are part of it.
fn increasing(seq: &[usize]) -> HashSet<usize> {
    let mut tails: Vec<usize> = Vec::new();
    let mut prev: Vec<Option<usize>> = vec![None; seq.len()];
    for i in 0..seq.len() {
        let at = tails.partition_point(|t| seq[*t] < seq[i]);
        prev[i] = at.checked_sub(1).map(|p| tails[p]);
        if at == tails.len() {
            tails.push(i);
        } else {
            tails[at] = i;
        }
    }
    let mut out = HashSet::new();
    let mut cur = tails.last().copied();
    while let Some(i) = cur {
        out.insert(i);
        cur = prev[i];
    }
    out
}

/// Pairs the elements of both states: by URN, without one by directory.
fn pair(old: &Side, new: &Side) -> HashMap<FragmentId, FragmentId> {
    let key = |s: &Side, f: &Fragment| f.urn.clone().unwrap_or_else(|| format!("dir:{}", s.rel[f.id]));
    let mut by_key: HashMap<String, Vec<FragmentId>> = HashMap::new();
    for f in old.ws.fragments.iter().filter(|f| old.known[f.id]) {
        by_key.entry(key(old, f)).or_default().push(f.id);
    }
    let mut out = HashMap::new();
    // A URN used twice (an error) is paired by directory first, then in order.
    for same_dir in [true, false] {
        let done: HashSet<FragmentId> = out.values().copied().collect();
        for f in new.ws.fragments.iter().filter(|f| new.known[f.id] && !done.contains(&f.id)) {
            let Some(c) = by_key.get_mut(&key(new, f)) else { continue };
            if let Some(i) = c.iter().position(|o| !same_dir || old.rel[*o] == new.rel[f.id]) {
                out.insert(c.remove(i), f.id);
            }
        }
    }
    out
}

impl Comparison<'_> {
    fn in_scope(&self, o: Option<FragmentId>, n: Option<FragmentId>) -> bool {
        let hit = |s: &Option<HashSet<FragmentId>>, id: Option<FragmentId>| id.is_some_and(|i| s.as_ref().is_none_or(|s| s.contains(&i)));
        hit(&self.old_scope, o) || hit(&self.new_scope, n)
    }

    /// The new children of a pair with the deleted ones at their old place.
    fn children(&self, o: Option<FragmentId>, n: Option<FragmentId>) -> Vec<(Option<FragmentId>, Option<FragmentId>)> {
        let mut out: Vec<(Option<FragmentId>, Option<FragmentId>)> =
            n.map(|n| self.new.children(n).map(|c| (self.to_old.get(&c).copied(), Some(c))).collect()).unwrap_or_default();
        let mut at = 0;
        for c in o.map(|o| self.old.children(o).collect::<Vec<_>>()).unwrap_or_default() {
            if self.to_new.contains_key(&c) {
                if let Some(i) = out.iter().position(|x| x.0 == Some(c)) {
                    at = i + 1;
                }
            } else {
                out.insert(at, (Some(c), None));
                at += 1;
            }
        }
        out
    }

    fn collect(&self, o: Option<FragmentId>, n: Option<FragmentId>, depth: usize, out: &mut Vec<Element>) {
        if self.in_scope(o, n) {
            if let Some(e) = self.element(o, n, depth) {
                out.push(e);
            }
        }
        for (co, cn) in self.children(o, n) {
            self.collect(co, cn, depth + 1, out);
        }
    }

    fn name_of(&self, urn: &str) -> Option<String> {
        [Some(&self.new.ws), Some(&self.old.ws), self.context]
            .into_iter()
            .flatten()
            .find_map(|ws| ws.by_urn(urn).first().map(|&id| label(ws.get(id))))
    }

    fn body(&self, side: &Side, id: FragmentId) -> Option<(Body, Option<Vec<u8>>)> {
        let f = side.ws.get(id);
        let file = f.content_file.clone()?;
        if let Some(t) = &f.text {
            return Some((Body { file, text: Some(lf(t)) }, None));
        }
        let bytes = content_bytes(&f.dir.join(&file));
        let source = matches!(&f.content, Content::Object { ext } if crate::objects::is_diagram(ext));
        let text = bytes.as_ref().filter(|_| source).and_then(|b| String::from_utf8(b.clone()).ok());
        Some((Body { file, text }, bytes))
    }

    fn element(&self, o: Option<FragmentId>, n: Option<FragmentId>, depth: usize) -> Option<Element> {
        let of = o.map(|i| self.old.ws.get(i));
        let nf = n.map(|i| self.new.ws.get(i));
        let f = nf.or(of)?;
        let mut changes = BTreeSet::new();
        match (o, n) {
            (None, _) => _ = changes.insert(Change::New),
            (_, None) => _ = changes.insert(Change::Deleted),
            (Some(o), Some(n)) => {
                let (a, b) = (self.old.ws.get(o), self.new.ws.get(n));
                let parent_moved = match (a.parent, b.parent) {
                    (Some(p), Some(q)) => self.to_new.get(&p) != Some(&q),
                    (None, None) => parent_of(&self.old.rel[o]) != parent_of(&self.new.rel[n]),
                    _ => true,
                };
                if parent_moved || self.reordered.contains(&n) {
                    changes.insert(Change::Moved);
                }
                if (&a.alias, a.alias_article_scope) != (&b.alias, b.alias_article_scope) {
                    changes.insert(Change::Renamed);
                }
            }
        }
        let paired = o.is_some() && n.is_some();

        let ob = o.and_then(|i| self.body(self.old, i));
        let nb = n.and_then(|i| self.body(self.new, i));
        let same_body = ob == nb;
        if paired && !same_body {
            let object = [of, nf].into_iter().flatten().any(|f| matches!(f.content, Content::Object { .. }));
            changes.insert(if object { Change::Object } else { Change::Text });
        }

        let meta = meta_changes(of, nf);
        let relations = self.relations(of, nf);
        let comments = if self.opts.no_comments { Vec::new() } else { self.comments(o, n) };
        let files = self.further_files(o, n);
        if paired {
            let mut add = |c, some: bool| if some { _ = changes.insert(c) };
            add(Change::Meta, !meta.is_empty());
            add(Change::Relations, !relations.is_empty());
            add(Change::Files, !files.is_empty());
        }
        // Also of a new element: comments are read apart from the content.
        if !comments.is_empty() {
            changes.insert(Change::Comments);
        }
        if changes.is_empty() {
            return None;
        }

        let urn = f.urn.clone();
        let relatives = |list: Vec<(String, String)>| list.into_iter().map(|(op, urn)| Relative { op, name: self.name_of(&urn), urn }).collect();
        let exists = |s: &Side, u: &str| s.ws.by_urn(u).iter().any(|i| s.known[*i]);
        let (mut predecessors, mut successors) = (Vec::new(), Vec::new());
        if let Some(u) = &urn {
            if n.is_none() {
                successors = relatives(self.lineage.successors(u, &|x| exists(self.new, x)));
            } else {
                // A new element comes from any old one, an existing one only
                // took over what is gone now.
                predecessors = relatives(self.lineage.predecessors(u, &|x| exists(self.old, x) && (o.is_none() || !exists(self.new, x))));
            }
        }
        Some(Element {
            urn,
            kind: element_kind(f),
            id: article_id(f),
            name: display_name(f),
            depth,
            changes: changes.into_iter().collect(),
            old: o.map(|i| self.old.place(i)),
            new: n.map(|i| self.new.place(i)),
            old_body: ob.map(|b| b.0).filter(|_| !same_body),
            new_body: nb.map(|b| b.0).filter(|_| !same_body),
            meta,
            relations,
            comments,
            files,
            predecessors,
            successors,
        })
    }

    fn relations(&self, of: Option<&Fragment>, nf: Option<&Fragment>) -> Vec<RelationChange> {
        type Key = (String, String, Vec<(String, String)>);
        // The spelling (`dd:`, `docdir:///`) and the order do not count.
        let key = |l: &LinkOcc| -> Key {
            let mut q = l.uri.query.clone();
            q.sort();
            (l.uri.urn.clone(), format!("{:?}", l.uri.record), q)
        };
        let set = |f: Option<&Fragment>| -> BTreeSet<Key> { f.map(|f| f.relations.iter().map(key).collect()).unwrap_or_default() };
        let (a, b) = (set(of), set(nf));
        let entry = |added: bool, k: &Key| {
            let q = |name: &str| k.2.iter().find(|x| x.0 == name).map(|x| x.1.clone());
            RelationChange { added, rel: q("rel").unwrap_or_default(), urn: k.0.clone(), name: self.name_of(&k.0), rev: q("rev") }
        };
        a.difference(&b).map(|k| entry(false, k)).chain(b.difference(&a).map(|k| entry(true, k))).collect()
    }

    /// Comments with their text and any other file, by directory name.
    fn comments(&self, o: Option<FragmentId>, n: Option<FragmentId>) -> Vec<CommentChange> {
        type Files = BTreeMap<String, Vec<u8>>;
        let read = |side: &Side, id: Option<FragmentId>| -> BTreeMap<String, Files> {
            let Some(id) = id else { return BTreeMap::new() };
            let f = side.ws.get(id);
            let mut out = BTreeMap::new();
            for a in &f.annotations {
                let base = if side.rel[id].is_empty() { a.dir_name.clone() } else { format!("{}/{}", side.rel[id], a.dir_name) };
                let mut files = Files::new();
                for (d, names) in side.state.dirs.range(base.clone()..).take_while(|(d, _)| d.starts_with(&base)).filter(|(d, _)| below(d, &base)) {
                    for n in names {
                        let rel = format!("{d}/{n}");
                        files.insert(rel[base.len() + 1..].to_string(), content_bytes(&side.state.base.join(&rel)).unwrap_or_default());
                    }
                }
                if !files.is_empty() {
                    out.insert(a.dir_name.clone(), files);
                }
            }
            out
        };
        let (a, b) = (read(self.old, o), read(self.new, n));
        let text = |f: Option<&Files>| f.map(|f| f.get("text.md").map(|t| String::from_utf8_lossy(t).into_owned()).unwrap_or_default());
        let names: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
        names
            .into_iter()
            .filter(|k| a.get(*k) != b.get(*k))
            .map(|k| CommentChange { name: k.clone(), old: text(a.get(k)), new: text(b.get(k)) })
            .collect()
    }

    fn further_files(&self, o: Option<FragmentId>, n: Option<FragmentId>) -> Vec<String> {
        let read = |side: &Side, id: Option<FragmentId>| -> BTreeMap<String, Option<Vec<u8>>> {
            let Some(id) = id else { return BTreeMap::new() };
            let f = side.ws.get(id);
            side.files(id)
                .filter(|n| !OWN_FILES.contains(&n.as_str()) && f.content_file.as_ref() != Some(n))
                .map(|n| (n.clone(), content_bytes(&f.dir.join(n))))
                .collect()
        };
        let (a, b) = (read(self.old, o), read(self.new, n));
        let names: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
        // The content file of the other state is shown as content.
        let content: Vec<&String> = [o.map(|i| self.old.ws.get(i)), n.map(|i| self.new.ws.get(i))].into_iter().flatten().filter_map(|f| f.content_file.as_ref()).collect();
        names.into_iter().filter(|k| a.get(*k) != b.get(*k) && !content.contains(k)).cloned().collect()
    }
}

fn meta_changes(of: Option<&Fragment>, nf: Option<&Fragment>) -> Vec<MetaChange> {
    let mut out = Vec::new();
    let mut add = |key: &str, old: Option<String>, new: Option<String>| {
        if old != new {
            out.push(MetaChange { key: key.to_string(), old, new });
        }
    };
    let line = |f: Option<&Fragment>, get: &dyn Fn(&Fragment) -> Option<String>| f.and_then(get);
    add("type.txt", line(of, &|f| f.item_type.clone()), line(nf, &|f| f.item_type.clone()));
    let classes = |f: &Fragment| (!f.classes.is_empty()).then(|| f.classes.join(", "));
    add("class.list", line(of, &classes), line(nf, &classes));
    // Meta data that cannot be read is no empty meta data: show the file.
    let broken = |f: Option<&Fragment>| f.is_some_and(|f| f.meta_file.is_some() && f.problems.iter().any(|p| p.file == f.meta_file));
    if broken(of) || broken(nf) {
        let raw = |f: &Fragment| f.meta_file.as_ref().and_then(|m| std::fs::read_to_string(f.dir.join(m)).ok()).map(|s| lf(&s));
        add("meta.yaml", line(of, &raw), line(nf, &raw));
        return out;
    }
    let keys = |f: Option<&Fragment>| -> Vec<serde_yaml::Value> { f.map(|f| f.meta.keys().cloned().collect()).unwrap_or_default() };
    let mut all = keys(nf);
    for k in keys(of) {
        if !all.contains(&k) {
            all.push(k);
        }
    }
    for k in all {
        let (a, b) = (of.and_then(|f| f.meta.get(&k)), nf.and_then(|f| f.meta.get(&k)));
        if a != b {
            out.push(MetaChange { key: yaml_text(&k), old: a.map(yaml_text), new: b.map(yaml_text) });
        }
    }
    out
}

// ----------------------------------------------------------------- lineage

/// Entries of `.vdd/lineage.jsonl` (LIN-001): operation, from, to.
#[derive(Default)]
struct Lineage(Vec<(String, String, String)>);

impl Lineage {
    fn parse(log: &str) -> Lineage {
        let mut out = Vec::new();
        for l in log.lines() {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(l) else { continue };
            let list = |k: &str| -> Vec<&str> { v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default() };
            let op = v["op"].as_str().unwrap_or_default();
            for from in list("urns").into_iter().chain(v["urn"].as_str()) {
                for to in list("successors").into_iter().filter(|t| *t != from) {
                    out.push((op.to_string(), from.to_string(), to.to_string()));
                }
            }
        }
        Lineage(out)
    }

    /// Follows the entries from `urn` until `there` accepts an element.
    fn walk(&self, urn: &str, forward: bool, there: &dyn Fn(&str) -> bool) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        let mut seen = HashSet::from([urn.to_string()]);
        let mut todo = vec![urn.to_string()];
        while let Some(u) = todo.pop() {
            for (op, from, to) in &self.0 {
                let (a, b) = if forward { (from, to) } else { (to, from) };
                // Successors of a deletion are only new targets of its links.
                if *a != u || (!forward && op == "delete") || !seen.insert(b.clone()) {
                    continue;
                }
                if there(b) {
                    out.push((op.clone(), b.clone()));
                } else {
                    todo.push(b.clone());
                }
            }
        }
        out
    }

    fn successors(&self, urn: &str, there: &dyn Fn(&str) -> bool) -> Vec<(String, String)> {
        self.walk(urn, true, there)
    }

    fn predecessors(&self, urn: &str, there: &dyn Fn(&str) -> bool) -> Vec<(String, String)> {
        self.walk(urn, false, there)
    }
}

// ------------------------------------------------------------------- entry

/// The repository of `path` and the path inside it; `path` need not exist
/// (any more). The repository is spelled as in `path`: Git resolves links and
/// short names (`RUNNER~1`), and unsaved contents would not be found then.
fn locate(path: &Path) -> Result<(PathBuf, String), String> {
    let mut dir = std::path::absolute(path).map_err(|e| e.to_string())?;
    let mut rest: Vec<String> = Vec::new();
    while !dir.is_dir() {
        let Some(name) = dir.file_name().map(|n| n.to_string_lossy().into_owned()) else { break };
        rest.insert(0, name);
        dir.pop();
    }
    let no_repo = |_| format!("not in a Git repository: {}", path.display());
    let top = PathBuf::from(line(&dir, &["rev-parse", "--show-toplevel"]).map_err(no_repo)?);
    let prefix = line(&dir, &["rev-parse", "--show-prefix"]).map_err(no_repo)?;
    let depth = prefix.split('/').filter(|p| !p.is_empty()).count();
    let spelled = dir.ancestors().nth(depth).filter(|a| same_dir(a, &top)).map(Path::to_path_buf);
    let mut parts: Vec<&str> = prefix.split('/').filter(|p| !p.is_empty()).collect();
    parts.extend(rest.iter().map(String::as_str));
    Ok((spelled.unwrap_or(top), parts.join("/")))
}

fn same_dir(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// Compares the documents, or a section of one, at `paths` (COL-004).
/// `context` names targets of relations in other documents.
pub fn diff(paths: &[PathBuf], range: &Range, context: Option<&Workspace>, opts: &DiffOptions) -> Result<DocDiff, String> {
    let mut top: Option<PathBuf> = None;
    let mut targets = Vec::new();
    for p in paths {
        let (t, rel) = locate(p)?;
        if !same_dir(top.get_or_insert_with(|| t.clone()), &t) {
            return Err("the documents are in different Git repositories".into());
        }
        targets.push(rel);
    }
    let top = top.ok_or("no documents given")?;
    let (from, to, diverged) = resolve(&top, range)?;
    let old = State::new(&top, from)?;
    let new = State::new(&top, to)?;

    // Documents to load, and the sections if only parts are compared.
    let mut roots = [BTreeSet::new(), BTreeSet::new()];
    let mut sections = [BTreeSet::new(), BTreeSet::new()];
    let mut not_compared = NotCompared::default();
    for (t, path) in targets.iter().zip(paths) {
        // The element is followed by its URN; the newer state counts first.
        let urn = new.urn_at(&top, t).or_else(|| old.urn_at(&top, t));
        let mut found = false;
        for (i, s) in [&old, &new].into_iter().enumerate() {
            let at = match &urn {
                Some(u) if s.urn_at(&top, t).as_deref() == Some(u) => Some(t.clone()),
                Some(u) => s.find(&top, u),
                None => {
                    for d in s.documents(t) {
                        found = true;
                        sections[i].insert(d.clone());
                        roots[i].insert(d);
                    }
                    continue;
                }
            };
            if let Some(d) = at {
                found = true;
                roots[i].insert(s.root_of(&d));
                sections[i].insert(d);
            }
        }
        if !found {
            return Err(format!("no DocDir document in either state: {}", path.display()));
        }
        let frames = new.dirs.keys().filter(|d| below(d, t) && new.has(d, crate::import::IMPORT_FILE));
        not_compared.imported.extend(frames.cloned());
    }
    let lineage = new.read(&top, ".vdd/lineage.jsonl").map(|l| Lineage::parse(&l)).unwrap_or_default();
    let [old_roots, new_roots] = &roots;
    let (old, new) = (Side::new(old, &top, old_roots, &opts.overlay)?, Side::new(new, &top, new_roots, &opts.overlay)?);

    let scope = |side: &Side, i: usize| -> Option<HashSet<FragmentId>> {
        if sections[i] == roots[i] {
            // An empty side must not hide that the other one is a section.
            return (sections[1 - i] != roots[1 - i]).then(|| side.ws.fragments.iter().map(|f| f.id).collect());
        }
        Some(sections[i].iter().filter_map(|d| side.id_at(d)).flat_map(|id| side.ws.walk(id)).collect())
    };
    let to_new = pair(&old, &new);
    let to_old: HashMap<FragmentId, FragmentId> = to_new.iter().map(|(a, b)| (*b, *a)).collect();
    let mut reordered = HashSet::new();
    for (o, n) in &to_new {
        let order: Vec<FragmentId> = old.children(*o).filter_map(|c| to_new.get(&c).copied()).collect();
        let kept: Vec<(usize, FragmentId)> = new.children(*n).filter_map(|c| order.iter().position(|x| *x == c).map(|i| (i, c))).collect();
        let stay = increasing(&kept.iter().map(|k| k.0).collect::<Vec<_>>());
        reordered.extend(kept.iter().enumerate().filter(|(i, _)| !stay.contains(i)).map(|(_, k)| k.1));
    }
    let (old_scope, new_scope) = (scope(&old, 0), scope(&new, 1));
    let cmp = Comparison { old: &old, new: &new, to_new, to_old, reordered, old_scope, new_scope, lineage, context, opts };

    let mut documents = Vec::new();
    let mut add = |o: Option<FragmentId>, n: Option<FragmentId>, f: &Fragment| {
        let mut elements = Vec::new();
        cmp.collect(o, n, 0, &mut elements);
        if !elements.is_empty() {
            documents.push(Document { alias: f.alias.clone(), name: display_name(f), elements });
        }
    };
    for &n in new.ws.root_fragments.iter().filter(|n| new.known[**n]) {
        add(cmp.to_old.get(&n).copied(), Some(n), new.ws.get(n));
    }
    for &o in old.ws.root_fragments.iter().filter(|o| !cmp.to_new.contains_key(o)) {
        add(Some(o), None, old.ws.get(o));
    }
    let mut counts = BTreeMap::new();
    for c in documents.iter().flat_map(|d| &d.elements).flat_map(|e| &e.changes) {
        *counts.entry(*c).or_insert(0) += 1;
    }
    for f in new.ws.fragments.iter().filter(|f| new.known[f.id] && f.content == Content::Generated && cmp.in_scope(None, Some(f.id))) {
        not_compared.generated.push(new.ws.alias_path(f.id));
    }
    Ok(DocDiff { from: old.state.info.clone(), to: new.state.info.clone(), diverged, counts, documents, not_compared })
}

// ------------------------------------------------- choices for the editor

/// A tag, branch or commit to choose as state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ref {
    pub name: String,
    /// Commit date with time zone (ISO 8601).
    pub date: String,
    pub subject: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Refs {
    /// Newest first.
    pub tags: Vec<Ref>,
    /// Local and remote branches, last changed first.
    pub branches: Vec<Ref>,
    /// Commits of the current branch, newest first; `name` is the short hash.
    pub commits: Vec<Ref>,
}

/// States of the repository `dir` belongs to.
pub fn refs(dir: &Path) -> Result<Refs, String> {
    let (top, _) = locate(dir)?;
    let parse = |out: String| -> Vec<Ref> {
        let mut list = Vec::new();
        for l in out.lines() {
            let mut it = l.split('\x1f').map(str::to_string);
            if let (Some(name), Some(date), Some(subject)) = (it.next(), it.next(), it.next()) {
                list.push(Ref { name, date, subject });
            }
        }
        list
    };
    // `*` is the commit an annotated tag points to.
    let tag = "--format=%(refname:short)%1f%(if)%(*committerdate)%(then)%(*committerdate:iso-strict)%(else)%(committerdate:iso-strict)%(end)%1f%(if)%(*subject)%(then)%(*subject)%(else)%(subject)%(end)";
    let branch = "--format=%(if)%(symref)%(then)%(else)%(refname:short)%1f%(committerdate:iso-strict)%1f%(subject)%(end)";
    Ok(Refs {
        tags: parse(line(&top, &["for-each-ref", "--sort=-creatordate", tag, "refs/tags"])?),
        branches: parse(line(&top, &["for-each-ref", "--sort=-committerdate", branch, "refs/heads", "refs/remotes"])?),
        // Fails before the first commit: there is nothing to choose then.
        commits: parse(line(&top, &["log", "-n", "300", "--no-show-signature", "--format=%h%x1f%cI%x1f%s", "HEAD", "--"]).unwrap_or_default()),
    })
}

/// Picture or diagram of an element in a compared state (`commit`, or the
/// working tree); `path` as in [`Place::path`] with the file name.
pub fn object_at(dir: &Path, commit: Option<&str>, path: &str) -> Result<Vec<u8>, String> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let inside = !path.contains('\\') && !path.contains(':') && path.split('/').all(|c| !c.is_empty() && c != "." && c != "..");
    if !inside || !name.starts_with("object.") {
        return Err(format!("not an object file: {path}"));
    }
    let (top, _) = locate(dir)?;
    match commit {
        Some(c) if c.len() >= 7 && c.bytes().all(|b| b.is_ascii_hexdigit()) => git(&top, &["show", &format!("{c}:{path}")]),
        Some(c) => Err(format!("invalid revision: {c}")),
        None => std::fs::read(top.join(path)).map_err(|e| format!("{path}: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        let rev = |s: &str| Point::Rev(s.into());
        assert_eq!(Range::parse("v26.1.1"), Range { from: rev("v26.1.1"), to: Point::Worktree, merge_base: false });
        assert_eq!(Range::parse("a..b"), Range { from: rev("a"), to: rev("b"), merge_base: false });
        assert_eq!(Range::parse("a.."), Range { from: rev("a"), to: rev("HEAD"), merge_base: false });
        assert_eq!(Range::parse("main...topic"), Range { from: rev("main"), to: rev("topic"), merge_base: true });
    }

    #[test]
    fn days() {
        assert_eq!(parse_day("2026-12-01"), Some((2026, 12, 1)));
        assert_eq!(parse_day("01.12.2026"), Some((2026, 12, 1)));
        assert_eq!(parse_day("29.2.2024"), Some((2024, 2, 29)));
        for bad in ["29.02.2026", "2026-13-01", "31.04.2026", "yesterday", "", "1.2", "2026-12-01 10:00"] {
            assert_eq!(parse_day(bad), None, "{bad}");
        }
    }

    #[test]
    fn moved_elements_are_few() {
        // One element to the front moves one, not all others.
        assert_eq!(increasing(&[3, 0, 1, 2]), HashSet::from([1, 2, 3]));
        assert_eq!(increasing(&[]), HashSet::new());
    }
}
