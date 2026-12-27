//! Loading WorkingDirs and querying the fragment index.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use serde::Serialize;

use crate::links::{self, LinkOcc};
use crate::model::{content_of, Annotation, Content, Fragment, FragmentId, LoadProblem, CONTENT_FILES};
use crate::objects::OBJECT_TYPES;
use crate::uri::DdUri;

/// A fragment read from disk together with its subfragments.
struct Node {
    fragment: Fragment,
    children: Vec<Node>,
}

/// Directories never searched for WorkingDirs.
pub(crate) const SKIP_DIRS: &[&str] = &[".git", "node_modules", "target", "result", ".direnv"];

/// Where a link occurs in its source fragment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LinkKind {
    /// Link in the content file.
    Text,
    /// Entry of `relations.list` / `relations.json`.
    Relation,
    /// Target of `reference.txt`.
    Reference,
    /// Implicit link via `shortName`.
    Implicit,
}

/// Reference to one link occurrence in the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LinkRef {
    pub from: FragmentId,
    pub kind: LinkKind,
    /// Index in `links` / `relations`; 0 for references.
    pub index: usize,
}

/// A set of WorkingDirs (e.g. the documents of a collection) with an index.
#[derive(Debug, Default)]
pub struct Workspace {
    /// Root directories of the loaded WorkingDirs.
    pub roots: Vec<PathBuf>,
    /// Root fragment of each WorkingDir (same order as `roots`).
    pub root_fragments: Vec<FragmentId>,
    pub fragments: Vec<Fragment>,
    /// Roots that are only loaded to resolve links (submodules, other
    /// repositories); they are not checked (same order as `roots`).
    pub external_roots: Vec<bool>,
    by_urn: HashMap<String, Vec<FragmentId>>,
    by_dir: HashMap<String, FragmentId>,
    incoming: HashMap<String, Vec<LinkRef>>,
    /// Unsaved editor contents, keyed by [`path_key`]; preferred over disk.
    overlay: HashMap<String, String>,
}

/// Normalized key for a path: `/`-separated, without trailing separator and,
/// on Windows, case-insensitive (lower-cased), as the file system is.
pub fn path_key(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let s = s.strip_prefix("//?/").unwrap_or(&s).trim_end_matches('/').to_string();
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s
    }
}

impl Workspace {
    /// Finds WorkingDir roots below `path`: directories containing `name.txt`
    /// whose parent does not contain one. `path` itself may be a root.
    pub fn discover(path: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        discover_into(path, &mut out);
        out
    }

    /// Loads the given WorkingDir roots.
    pub fn load<P: AsRef<Path>>(roots: &[P]) -> Workspace {
        Workspace::load_with_overlay(roots, &HashMap::new())
    }

    /// Loads the given WorkingDir roots, reading files from `overlay`
    /// (path → content) where present instead of from disk.
    pub fn load_with_overlay<P: AsRef<Path>>(roots: &[P], overlay: &HashMap<PathBuf, String>) -> Workspace {
        let mut ws = Workspace {
            overlay: overlay.iter().map(|(p, c)| (path_key(p), c.clone())).collect(),
            ..Workspace::default()
        };
        for (i, root) in roots.iter().enumerate() {
            let root = root.as_ref().to_path_buf();
            let id = ws.load_fragment(&root, String::new(), None, i);
            ws.roots.push(root);
            ws.root_fragments.push(id);
            ws.external_roots.push(false);
        }
        ws.build_index();
        ws
    }

    /// Discovers and loads all WorkingDirs below `path`.
    pub fn open(path: &Path) -> Workspace {
        Workspace::load(&Workspace::discover(path))
    }

    pub fn get(&self, id: FragmentId) -> &Fragment {
        &self.fragments[id]
    }

    /// All fragments carrying the given URN (more than one is an error).
    pub fn by_urn(&self, urn: &str) -> &[FragmentId] {
        self.by_urn.get(urn).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Whether the fragment belongs to an external root.
    pub fn is_external(&self, id: FragmentId) -> bool {
        self.external_roots.get(self.fragments[id].root).copied().unwrap_or(false)
    }

    /// Marks the roots for which `pred` returns true as external.
    pub fn mark_external(&mut self, pred: impl Fn(&Path) -> bool) {
        for (i, r) in self.roots.iter().enumerate() {
            self.external_roots[i] = pred(r);
        }
    }

    /// The fragment whose directory is `dir`.
    pub fn fragment_by_dir(&self, dir: &Path) -> Option<FragmentId> {
        self.by_dir.get(&path_key(dir)).copied()
    }

    /// The fragment a file belongs to (the fragment of its directory).
    pub fn fragment_of_file(&self, file: &Path) -> Option<FragmentId> {
        self.fragment_by_dir(file.parent()?)
    }

    /// Resolves a link to its target fragment, if present in the workspace.
    pub fn resolve(&self, uri: &DdUri) -> Option<FragmentId> {
        self.by_urn(&uri.urn).first().copied()
    }

    /// All links in the workspace that point to `urn`.
    pub fn incoming(&self, urn: &str) -> &[LinkRef] {
        self.incoming.get(urn).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The link occurrence a [`LinkRef`] refers to.
    pub fn link(&self, r: LinkRef) -> &LinkOcc {
        let f = &self.fragments[r.from];
        match r.kind {
            LinkKind::Text => &f.links[r.index],
            LinkKind::Relation => &f.relations[r.index],
            LinkKind::Reference => f.reference.as_ref().expect("reference link"),
            LinkKind::Implicit => &f.implicit_links[r.index],
        }
    }

    /// All outgoing links of a fragment.
    pub fn outgoing(&self, id: FragmentId) -> Vec<LinkRef> {
        let f = &self.fragments[id];
        let mut out: Vec<LinkRef> = (0..f.links.len())
            .map(|index| LinkRef { from: id, kind: LinkKind::Text, index })
            .collect();
        out.extend((0..f.relations.len()).map(|index| LinkRef { from: id, kind: LinkKind::Relation, index }));
        if f.reference.is_some() {
            out.push(LinkRef { from: id, kind: LinkKind::Reference, index: 0 });
        }
        out.extend((0..f.implicit_links.len()).map(|index| LinkRef { from: id, kind: LinkKind::Implicit, index }));
        out
    }

    /// The nearest article containing the fragment (the fragment itself if it is one).
    pub fn article_of(&self, id: FragmentId) -> Option<FragmentId> {
        let mut cur = Some(id);
        while let Some(c) = cur {
            if self.fragments[c].is_article() {
                return Some(c);
            }
            cur = self.fragments[c].parent;
        }
        None
    }

    /// Aliases from the enclosing article down to the fragment, `/`-separated.
    pub fn alias_path(&self, id: FragmentId) -> String {
        let stop = self.article_of(id);
        let mut parts = Vec::new();
        let mut cur = Some(id);
        while let Some(c) = cur {
            parts.push(self.fragments[c].alias.as_str());
            if Some(c) == stop {
                break;
            }
            cur = self.fragments[c].parent;
        }
        parts.reverse();
        parts.join("/")
    }

    /// Depth-first iteration in document order starting at `id`.
    pub fn walk(&self, id: FragmentId) -> Vec<FragmentId> {
        let mut out = Vec::new();
        let mut stack = vec![id];
        while let Some(c) = stack.pop() {
            out.push(c);
            stack.extend(self.fragments[c].children.iter().rev());
        }
        out
    }

    fn build_index(&mut self) {
        self.by_urn.clear();
        self.by_dir.clear();
        self.incoming.clear();
        for f in &self.fragments {
            self.by_dir.insert(path_key(&f.dir), f.id);
            if let Some(urn) = &f.urn {
                self.by_urn.entry(urn.clone()).or_default().push(f.id);
            }
        }
        // Implicit links: the first item (document order) defining a shortName wins.
        let mut short_names: HashMap<String, String> = HashMap::new();
        for f in &self.fragments {
            if let (Some(s), Some(urn)) = (f.meta_str("shortName"), &f.urn) {
                short_names.entry(s.to_string()).or_insert_with(|| urn.clone());
            }
        }
        for i in 0..self.fragments.len() {
            let l = crate::implicit::implicit_links(&self.fragments[i], &short_names);
            self.fragments[i].implicit_links = l;
        }
        let refs: Vec<LinkRef> = (0..self.fragments.len()).flat_map(|id| self.outgoing(id)).collect();
        for r in refs {
            let urn = self.link(r).uri.urn.clone();
            self.incoming.entry(urn).or_default().push(r);
        }
    }

    fn load_fragment(&mut self, dir: &Path, rel_path: String, parent: Option<FragmentId>, root: usize) -> FragmentId {
        let tree = self.read_tree(dir, rel_path, root);
        self.insert_tree(tree, parent)
    }

    /// Reads a fragment directory and all subfragments; siblings are read in
    /// parallel (file access dominates, especially on Windows).
    fn read_tree(&self, dir: &Path, rel_path: String, root: usize) -> Node {
        let (mut fragment, subs) = self.read_fragment(dir, rel_path.clone(), None, root, 0);
        // YAML fragments (STR-009): the tree is defined in fragment.yaml.
        let yaml = dir.join("fragment.yaml");
        if fragment.urn.is_none() && yaml.is_file() {
            if let Some(v) = fs::read_to_string(&yaml).ok().and_then(|s| serde_yaml::from_str::<serde_yaml::Value>(&s).ok()) {
                let children = yaml_fragment(&mut fragment, &v, &yaml);
                return Node { fragment, children };
            }
        }
        let children = subs
            .par_iter()
            .map(|sub| {
                let sub_rel = if rel_path.is_empty() { sub.clone() } else { format!("{rel_path}/{sub}") };
                self.read_tree(&dir.join(sub), sub_rel, root)
            })
            .collect();
        Node { fragment, children }
    }

    /// Appends a read tree in document order, assigning ids and parents.
    fn insert_tree(&mut self, node: Node, parent: Option<FragmentId>) -> FragmentId {
        let id = self.fragments.len();
        let mut f = node.fragment;
        f.id = id;
        f.parent = parent;
        self.fragments.push(f);
        for child in node.children {
            let c = self.insert_tree(child, Some(id));
            self.fragments[id].children.push(c);
        }
        id
    }

    /// Updates the content of one file (`Some`: unsaved editor content,
    /// `None`: use the disk again) and re-reads its fragment.
    ///
    /// Returns `false` if the change cannot be applied incrementally (file
    /// outside the workspace, or the set of subfragments changed); the caller
    /// should then reload the whole workspace.
    pub fn update_file(&mut self, file: &Path, content: Option<String>) -> bool {
        let key = path_key(file);
        match content {
            Some(c) => self.overlay.insert(key, c),
            None => self.overlay.remove(&key),
        };
        match self.fragment_of_file(file) {
            Some(id) => self.reload_fragment(id),
            None => false,
        }
    }

    /// Re-reads the files of one fragment, keeping its subfragments.
    /// Returns `false` if the subfragment directories changed.
    pub fn reload_fragment(&mut self, id: FragmentId) -> bool {
        let old = &self.fragments[id];
        let (dir, rel, parent, root) = (old.dir.clone(), old.rel_path.clone(), old.parent, old.root);
        let (mut fresh, subs) = self.read_fragment(&dir, rel, parent, root, id);
        let current: Vec<&str> = self.fragments[id].children.iter().map(|c| self.fragments[*c].dir_name.as_str()).collect();
        if subs.iter().map(String::as_str).ne(current.iter().copied()) {
            return false;
        }
        fresh.children = std::mem::take(&mut self.fragments[id].children);
        self.fragments[id] = fresh;
        self.build_index();
        true
    }

    /// Reads the files of one fragment directory. Returns the fragment
    /// (without children) and the names of its subfragment directories in
    /// DocDir order.
    fn read_fragment(&self, dir: &Path, rel_path: String, parent: Option<FragmentId>, root: usize, id: FragmentId) -> (Fragment, Vec<String>) {
        let dir_name = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let symlink = fs::symlink_metadata(dir).map(|m| m.file_type().is_symlink()).unwrap_or(false);

        let mut files = BTreeSet::new();
        let mut subdirs = BTreeSet::new();
        let mut problems = Vec::new();
        if !symlink {
            match fs::read_dir(dir) {
                Ok(entries) => {
                    for e in entries.flatten() {
                        let name = e.file_name().to_string_lossy().into_owned();
                        // file_type() comes with the directory listing; only
                        // symbolic links need an extra lookup.
                        let is_dir = match e.file_type() {
                            Ok(ft) if ft.is_symlink() => e.path().is_dir(),
                            Ok(ft) => ft.is_dir(),
                            Err(_) => false,
                        };
                        if is_dir {
                            subdirs.insert(name);
                        } else {
                            files.insert(name);
                        }
                    }
                }
                Err(e) => problems.push(LoadProblem { file: None, message: format!("cannot read directory: {e}") }),
            }
        }

        let overlay = &self.overlay;
        let read = |name: &str, problems: &mut Vec<LoadProblem>| -> Option<String> {
            if !files.contains(name) {
                return None;
            }
            if let Some(c) = overlay.get(&path_key(&dir.join(name))) {
                return Some(c.clone());
            }
            match fs::read_to_string(dir.join(name)) {
                Ok(s) => Some(s),
                Err(e) => {
                    problems.push(LoadProblem { file: Some(name.into()), message: format!("cannot read: {e}") });
                    None
                }
            }
        };

        // name.txt: first line, like `getName` in DocDir.
        let urn = read("name.txt", &mut problems).map(|s| s.lines().next().unwrap_or("").trim().to_string());

        // Alias, like `do_alias` in DocDir.
        let (raw_alias, alias_from_file) = match read("alias.txt", &mut problems) {
            Some(a) => (a.trim().to_string(), true),
            None => {
                let a = match dir_name.split_once('_') {
                    Some((_, rest)) => rest.to_string(),
                    None => dir_name.clone(),
                };
                (a, false)
            }
        };
        let alias_article_scope = raw_alias.ends_with('!');
        let alias = raw_alias.strip_suffix('!').unwrap_or(&raw_alias).to_string();

        // Content, like `do_content` in DocDir.
        let mut present: Vec<String> = CONTENT_FILES.iter().filter(|f| files.contains(**f)).map(|f| f.to_string()).collect();
        let object = OBJECT_TYPES
            .iter()
            .map(|o| format!("object.{}", o.ext))
            .find(|f| files.contains(f.as_str()));
        if let Some(o) = &object {
            present.push(o.clone());
        }
        let generated = files.contains("redo.target") || files.iter().any(|f| f.ends_with(".prebuild.do"));
        let (content, content_file) = match present.first() {
            Some(f) if f.starts_with("object.") => {
                (Content::Object { ext: f.trim_start_matches("object.").to_string() }, Some(f.clone()))
            }
            Some(f) => (content_of(f).expect("known content file"), Some(f.clone())),
            None if generated => (Content::Generated, None),
            None => (Content::Missing, None),
        };
        let shadowed_content = present.iter().skip(1).cloned().collect();
        let text = match (&content, &content_file) {
            (c, Some(f)) if c.is_text() => read(f, &mut problems),
            _ => None,
        };

        let item_type = read("type.txt", &mut problems).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let classes = read("class.list", &mut problems)
            .map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
            .unwrap_or_default();

        let (meta, meta_file) = ["meta.yaml", "meta.json"]
            .iter()
            .find_map(|f| read(f, &mut problems).map(|s| (f.to_string(), s)))
            .map(|(f, s)| match serde_yaml::from_str::<serde_yaml::Value>(&s) {
                Ok(serde_yaml::Value::Mapping(m)) => (m, Some(f)),
                Ok(serde_yaml::Value::Null) => (Default::default(), Some(f)),
                Ok(_) => {
                    problems.push(LoadProblem { file: Some(f.clone()), message: "meta data must be a mapping".into() });
                    (Default::default(), Some(f))
                }
                Err(e) => {
                    problems.push(LoadProblem { file: Some(f.clone()), message: format!("invalid YAML: {e}") });
                    (Default::default(), Some(f))
                }
            })
            .unwrap_or_default();

        let relations = ["relations.list", "relations.json"]
            .iter()
            .find_map(|f| read(f, &mut problems).map(|s| links::extract(f, &s)))
            .unwrap_or_default();

        let (links, reference) = match (&content, &text, &content_file) {
            (Content::Reference, Some(t), Some(f)) => {
                let mut l = links::extract(f, t);
                if l.is_empty() {
                    problems.push(LoadProblem { file: Some(f.clone()), message: "no DocDir link found".into() });
                }
                (Vec::new(), if l.is_empty() { None } else { Some(l.remove(0)) })
            }
            (_, Some(t), Some(f)) => (links::extract(f, t), None),
            _ => (Vec::new(), None),
        };

        let annotations = subdirs
            .iter()
            .filter(|d| d.starts_with('@'))
            .map(|d| Annotation {
                dir_name: d.clone(),
                item_level: d.starts_with("@@"),
                dir: dir.join(d),
                has_name_file: dir.join(d).join("name.txt").is_file(),
            })
            .collect();

        // Subfragments, like the `subfragments` target in DocDir: `*/` glob
        // (no hidden dirs), without annotations and `.docdir.ignore` dirs.
        let subfragments = subdirs
            .iter()
            .filter(|s| !s.starts_with('@') && !s.starts_with('.'))
            .filter(|s| !dir.join(s).join(".docdir.ignore").exists())
            .cloned()
            .collect();

        let fragment = Fragment {
            id,
            dir: dir.to_path_buf(),
            rel_path: rel_path.clone(),
            dir_name,
            root,
            parent,
            children: Vec::new(),
            urn,
            alias,
            alias_article_scope,
            alias_from_file,
            content,
            content_file,
            shadowed_content,
            text,
            item_type,
            classes,
            meta,
            meta_file,
            relations,
            links,
            reference,
            implicit_links: Vec::new(),
            annotations,
            generated,
            yaml_source: None,
            symlink,
            problems,
        };
        (fragment, subfragments)
    }
}

/// Fills `f` from a node of a `fragment.yaml` (keys like DocDir's
/// `fragment.schema.json`: name, alias, content files, meta, relations,
/// subfragments) and returns the subfragments as virtual fragments.
fn yaml_fragment(f: &mut Fragment, v: &serde_yaml::Value, source: &Path) -> Vec<Node> {
    use serde_yaml::Value as Y;
    let get = |k: &str| v.get(k);
    let s = |k: &str| get(k).and_then(|x| x.as_str()).map(str::to_string);
    f.yaml_source = Some(source.to_path_buf());
    f.generated = true;
    if let Some(urn) = s("name") {
        f.urn = Some(urn.trim().to_string());
    }
    if let Some(a) = s("alias") {
        f.alias_article_scope = a.ends_with('!');
        f.alias = a.trim_end_matches('!').to_string();
        f.alias_from_file = true;
    }
    if let Some(t) = s("type") {
        f.item_type = Some(t);
    }
    if let Some(file) = CONTENT_FILES.iter().find(|c| get(c).is_some()) {
        let text = s(file).unwrap_or_default();
        f.content = content_of(file).unwrap_or(Content::Missing);
        f.content_file = Some(file.to_string());
        f.links = links::extract(file, &text);
        f.text = Some(text);
    }
    if let Some(Y::Mapping(m)) = get("meta") {
        f.meta = m.clone();
    }
    if let Some(Y::Sequence(r)) = get("relations") {
        let list: Vec<&str> = r.iter().filter_map(|x| x.as_str()).collect();
        f.relations = links::extract("relations.list", &list.join("
"));
    }
    let Some(Y::Sequence(subs)) = get("subfragments") else { return Vec::new() };
    subs.iter()
        .enumerate()
        .map(|(i, sub)| {
            let alias = sub.get("alias").and_then(|x| x.as_str()).map(str::to_string).unwrap_or_else(|| format!("{}", i + 1));
            let dir = f.dir.join(&alias);
            let rel = if f.rel_path.is_empty() { alias.clone() } else { format!("{}/{alias}", f.rel_path) };
            let mut child = Fragment {
                id: 0,
                dir,
                rel_path: rel,
                dir_name: alias.clone(),
                root: f.root,
                parent: None,
                children: Vec::new(),
                urn: None,
                alias: alias.trim_end_matches('!').to_string(),
                alias_article_scope: alias.ends_with('!'),
                alias_from_file: false,
                content: Content::Missing,
                content_file: None,
                shadowed_content: Vec::new(),
                text: None,
                item_type: None,
                classes: Vec::new(),
                meta: Default::default(),
                meta_file: None,
                relations: Vec::new(),
                links: Vec::new(),
                reference: None,
                implicit_links: Vec::new(),
                annotations: Vec::new(),
                generated: true,
                yaml_source: None,
                symlink: false,
                problems: Vec::new(),
            };
            let children = yaml_fragment(&mut child, sub, source);
            Node { fragment: child, children }
        })
        .collect()
}

fn discover_into(path: &Path, out: &mut Vec<PathBuf>) {
    // Document templates (SCH-005) and fragment types (SCH-009) are not
    // documents of the workspace.
    if path.join("template.json").is_file() || path.join(crate::config::TYPE_FILE).is_file() {
        return;
    }
    // Import frames (IMP-005) are filled by the build; the imported
    // WorkingDir in .vdd/import is shown instead.
    if path.join(crate::import::IMPORT_FILE).is_file() {
        return;
    }
    if path.join("name.txt").is_file() {
        out.push(path.to_path_buf());
        return;
    }
    let Ok(entries) = fs::read_dir(path) else { return };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            !n.starts_with('.') && !n.starts_with('@') && !SKIP_DIRS.contains(&n.as_str())
        })
        .map(|e| e.path())
        .collect();
    dirs.sort();
    for d in dirs {
        discover_into(&d, out);
    }
}
