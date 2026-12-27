//! Host of the visual editor outside an IDE (PLT-004): answers the messages
//! of the web editor (`editors/web/src/types.ts`, `EditorMessage`) like the
//! VS Code panel does (`editorPanel.ts`) – on top of the language server's
//! state, without LSP transport. Shells (browser app window, later Tauri)
//! only forward the messages.
//!
//! dd:urn:uuid:2179e76e-00bf-4db4-96ab-1f591ef033c3?rel=implement
//! dd:urn:uuid:3ab2b1a6-e2a7-421a-97b0-f5e2bdc8b848?rel=implement

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use vdd_core::proc_log;
use vdd_core::path_key;
use vdd_core::structure::{apply, Plan};
use vdd_lsp::State;

use crate::docdir::{self, Jobs};
use crate::importer::{self, ImportSource};
use crate::secrets::SecretStore;
use crate::{buildlog, git};
use crate::settings::Settings;

/// Requests the editor may send to the server – the same list as the VS Code
/// panel (`RPC_METHODS` in editorPanel.ts).
pub const RPC_METHODS: &[&str] = &[
    "vdd/planRestyle",
    "vdd/planRegisterDocument",
    "vdd/planWidened",
    "vdd/traceGraph",
    "vdd/traceMatrix",
    "vdd/traceCoverage",
    "vdd/traceImpact",
    "vdd/traceFacets",
    "vdd/planConfirmRelation",
    "vdd/tracePlantuml",
    "vdd/planGraphDiagram",
    "vdd/planAddRelation",
    "vdd/planEditRelation",
    "vdd/traceDiff",
    "vdd/problems",
    "vdd/docDiff",
    "vdd/gitRefs",
    "vdd/diffObject",
    "vdd/planInsert",
    "vdd/planMove",
    "vdd/planWidenIds",
    "vdd/deleteImpact",
    "vdd/planDelete",
    "vdd/planCopy",
    "vdd/planSplit",
    "vdd/mergeImpact",
    "vdd/planMerge",
    "vdd/metaForm",
    "vdd/planMeta",
    "vdd/planRelations",
    "vdd/planAnnotation",
    "vdd/planRepairText",
    "vdd/planSuggestion",
    "vdd/planSplitTable",
    "vdd/planJoinTable",
    "vdd/planSplitList",
    "vdd/planJoinList",
    "vdd/templates",
    "vdd/planFromTemplate",
    "vdd/planSaveTemplate",
    "vdd/newFragmentForm",
    "vdd/planSaveType",
    "vdd/swapImpact",
    "vdd/planSwapIds",
    "vdd/promoteInfo",
    "vdd/planPromote",
    "vdd/planDeclareSchema",
    "vdd/relationTypes",
    "vdd/lineageOf",
    "vdd/searchFragments",
    "vdd/imports",
];

/// Requests that do not need the files re-read first.
const READ_ONLY: &[&str] = &["vdd/searchFragments", "vdd/relationTypes", "vdd/lineageOf", "vdd/traceFacets", "vdd/planWidened", "vdd/metaForm", "vdd/gitRefs", "vdd/diffObject"];

/// Structure operations kept for undo (EDT-013).
const UNDO_DEPTH: usize = 50;

/// State before a plan was executed, sufficient to restore it (EDT-013).
/// Short note on the programs run so far (PLT-011): CSS class and text. The
/// most important wins, so that a network access is not covered by later ones.
pub fn programs_note(s: &proc_log::Summary, de: bool) -> (&'static str, String) {
    if s.network > 0 {
        ("net", format!("{}× {}", s.network, if de { "Netz" } else { "network" }))
    } else if s.possible > 0 {
        ("net", if de { "Netz möglich" } else { "network possible" }.into())
    } else if s.refused > 0 {
        ("local", format!("{}, {}× {}", if de { "nur lokal" } else { "local only" }, s.refused, if de { "abgelehnt" } else { "refused" }))
    } else {
        ("local", if de { "nur lokal" } else { "local only" }.into())
    }
}

#[derive(Debug, Default)]
pub struct Undo {
    /// Previous content of files the plan changes or deletes.
    files: Vec<(PathBuf, Vec<u8>)>,
    /// Files and outermost directories the plan creates.
    created: Vec<PathBuf>,
    renames: Vec<(PathBuf, PathBuf)>,
}

fn read_tree(dir: &Path, into: &mut Vec<(PathBuf, Vec<u8>)>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            read_tree(&p, into);
        } else if let Ok(b) = fs::read(&p) {
            into.push((p, b));
        }
    }
}

/// Records everything needed to undo `plan`; call before executing it.
pub fn snapshot(plan: &Plan) -> Undo {
    let mut u = Undo { renames: plan.renames.clone(), ..Default::default() };
    let mut seen: Vec<String> = Vec::new();
    let mut read = |p: &Path, u: &mut Undo| {
        let k = path_key(p);
        if seen.contains(&k) {
            return;
        }
        seen.push(k);
        if let Ok(b) = fs::read(p) {
            u.files.push((p.to_path_buf(), b));
        }
    };
    for e in &plan.edits {
        read(&e.path, &mut u);
    }
    if let Some(l) = &plan.lineage_file {
        read(l, &mut u);
    }
    for d in &plan.deletes {
        if d.is_dir() {
            read_tree(d, &mut u.files);
        } else {
            read(d, &mut u);
        }
    }
    let mut created: Vec<PathBuf> = Vec::new();
    for c in &plan.creates {
        if c.path.exists() {
            read(&c.path, &mut u);
            continue;
        }
        // Outermost new directory of the file (or the file itself).
        let mut top = c.path.clone();
        let mut dir = c.path.parent().map(Path::to_path_buf);
        while let Some(d) = dir {
            if d.exists() {
                break;
            }
            top = d.clone();
            dir = d.parent().map(Path::to_path_buf);
        }
        if !created.iter().any(|x| path_key(x) == path_key(&top)) {
            created.push(top);
        }
    }
    if let Some(l) = plan.lineage_file.as_ref().filter(|l| !l.exists()) {
        created.push(l.clone());
    }
    u.created = created;
    u
}

/// Restores the state recorded by [`snapshot`].
pub fn undo(u: &Undo) -> std::io::Result<()> {
    for (from, to) in u.renames.iter().rev() {
        if !vdd_core::structure::git_mv(to, from) {
            fs::rename(to, from)?;
        }
    }
    for c in &u.created {
        if c.is_dir() {
            fs::remove_dir_all(c)?;
        } else if c.exists() {
            fs::remove_file(c)?;
        }
    }
    for (p, content) in &u.files {
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(p, content)?;
    }
    Ok(())
}

/// One editor window: the document it shows and its undo stack.
#[derive(Debug)]
pub struct Session {
    /// Root directory of the document (article).
    pub doc: PathBuf,
    /// Fragment to show after loading.
    pub focus: Option<PathBuf>,
    undo: Vec<Undo>,
    /// Last build state (`Job::seq`) the window has been told about.
    seen_build: u64,
    /// State of the program log the window shows.
    seen_programs: u64,
}

impl Session {
    pub fn new(doc: PathBuf, focus: Option<PathBuf>) -> Session {
        Session { doc, focus, undo: Vec::new(), seen_build: 0, seen_programs: 0 }
    }
}

/// Opens files and URLs with the operating system (replaced in tests).
pub type Opener = Box<dyn Fn(&str) + Send>;

/// The application state: language server state, settings, open windows.
pub struct Host {
    pub state: State,
    pub settings: Settings,
    pub sessions: HashMap<String, Session>,
    pub open_external: Opener,
    /// DocDir builds by document (run in the background, PLT-006).
    pub jobs: Jobs,
    /// URL prefix under which the shell serves build output (`/docdir/<token>`).
    pub view_base: String,
    /// Build directories served under `view_base/<index>/`.
    views: Vec<PathBuf>,
    /// Passwords and tokens of imports (IMP-003).
    pub secrets: SecretStore,
    /// Linux network isolation of the app in the offline mode (ENV-007);
    /// `None` if not attempted.
    pub isolation: Option<vdd_core::proc::Isolation>,
    next_session: u64,
}

/// URL under which the shell serves a workspace file (images in the editor).
pub fn file_url(p: &Path) -> String {
    format!("/file?path={}", crate::server::url_encode(&p.to_string_lossy()))
}

/// URL of the editor page of a document, optionally at a fragment.
pub fn edit_url(doc: &Path, focus: Option<&Path>) -> String {
    let mut u = format!("/edit?doc={}", crate::server::url_encode(&doc.to_string_lossy()));
    if let Some(f) = focus {
        u.push_str(&format!("&focus={}", crate::server::url_encode(&f.to_string_lossy())));
    }
    u
}

/// Directory name proposed for a title: words in CamelCase, umlauts
/// transcribed, at most 24 characters (as `aliasFromTitle` in the extension).
pub fn alias_from_title(title: &str) -> String {
    let mut out = String::new();
    for word in title.split(|c: char| !c.is_alphanumeric()) {
        let w: String = word
            .chars()
            .map(|c| match c {
                'ä' => "ae".to_string(),
                'ö' => "oe".to_string(),
                'ü' => "ue".to_string(),
                'Ä' => "Ae".to_string(),
                'Ö' => "Oe".to_string(),
                'Ü' => "Ue".to_string(),
                'ß' => "ss".to_string(),
                c if c.is_ascii_alphanumeric() => c.to_string(),
                _ => String::new(),
            })
            .collect();
        let Some(first) = w.chars().next() else { continue };
        let cap = format!("{}{}", first.to_ascii_uppercase(), &w[first.len_utf8()..]);
        if !out.is_empty() && out.len() + cap.len() > 24 {
            break;
        }
        out.push_str(&cap);
    }
    out.truncate(24);
    if out.is_empty() {
        "Dokument".into()
    } else {
        out
    }
}

fn response(id: &Value, r: Result<Value, String>) -> Value {
    match r {
        Ok(v) => json!({ "type": "response", "id": id, "result": v }),
        Err(e) => json!({ "type": "response", "id": id, "error": e }),
    }
}

impl Host {
    pub fn new(folders: Vec<PathBuf>, settings: Settings, template_dirs: Vec<PathBuf>) -> Host {
        let mut state = State::new(folders, &settings.lang());
        state.template_dirs = template_dirs;
        state.config_dirs = settings.config_dirs.clone();
        state.docdir = settings.build.docdir();
        let settings_dir = settings.path().parent().map(Path::to_path_buf).unwrap_or_default();
        let settings_dir = settings_dir.as_path();
        Host {
            state,
            settings,
            sessions: HashMap::new(),
            open_external: Box::new(crate::os::open),
            jobs: Jobs::default(),
            view_base: "/docdir".into(),
            views: Vec::new(),
            secrets: SecretStore::new(settings_dir),
            isolation: None,
            next_session: 1,
        }
    }

    /// Opens another folder (collection or repository).
    pub fn open_folder(&mut self, folder: PathBuf) {
        let templates = std::mem::take(&mut self.state.template_dirs);
        self.state = State::new(vec![folder.clone()], &self.settings.lang());
        self.state.template_dirs = templates;
        self.state.config_dirs = self.settings.config_dirs.clone();
        self.state.docdir = self.settings.build.docdir();
        self.sessions.clear();
        self.settings.add_recent(&folder);
        let _ = self.settings.save();
    }

    /// New document from a template below `parent` (STR-008, SCH-005,
    /// PLT-006); returns the new article's directory. A parent outside the
    /// open folder becomes the open folder.
    pub fn new_document(&mut self, template: &Path, parent: &Path, title: &str, alias: &str) -> Result<PathBuf, String> {
        let de = self.settings.lang().starts_with("de");
        if !parent.is_dir() {
            return Err(if de { format!("Ordner nicht gefunden: {}", parent.display()) } else { format!("folder not found: {}", parent.display()) });
        }
        let title = title.trim();
        if title.is_empty() {
            return Err(if de { "Bitte einen Titel angeben.".into() } else { "Please enter a title.".into() });
        }
        let alias = if alias.trim().is_empty() { alias_from_title(title) } else { alias.trim().to_string() };
        let params = json!({ "template": template, "parent": parent, "alias": alias, "title": title });
        let plan = match vdd_lsp::dispatch(&self.state, "vdd/planFromTemplate", params) {
            Some(Ok(v)) => serde_json::from_value::<Plan>(v).map_err(|e| e.to_string())?,
            Some(Err((_, e))) => return Err(e),
            None => return Err("vdd/planFromTemplate".into()),
        };
        let dir = plan.focus.clone().unwrap_or_else(|| parent.join(&alias));
        apply(&plan).map_err(|e| e.to_string())?;
        if self.inside(parent) {
            self.state.reload();
        } else {
            // The collection (flake.nix) or the chosen folder becomes the open folder.
            let root = parent.ancestors().find(|a| a.join("flake.nix").is_file()).unwrap_or(parent).to_path_buf();
            self.open_folder(root);
        }
        Ok(dir)
    }

    /// New collection `<base>/<name as alias>` with a `flake.nix` maintained
    /// by VisualDocDir (STR-008, PLT-006); it becomes the open folder.
    pub fn new_collection(&mut self, base: &Path, name: &str) -> Result<PathBuf, String> {
        let de = self.settings.lang().starts_with("de");
        if !base.is_dir() {
            return Err(if de { format!("Ordner nicht gefunden: {}", base.display()) } else { format!("folder not found: {}", base.display()) });
        }
        let name = name.trim();
        if name.is_empty() {
            return Err(if de { "Bitte einen Namen angeben.".into() } else { "Please enter a name.".into() });
        }
        let dir = base.join(alias_from_title(name));
        let plan = match vdd_lsp::dispatch(&self.state, "vdd/planNewCollection", json!({ "dir": dir, "name": name })) {
            Some(Ok(v)) => serde_json::from_value::<Plan>(v).map_err(|e| e.to_string())?,
            Some(Err((_, e))) => return Err(e),
            None => return Err("vdd/planNewCollection".into()),
        };
        apply(&plan).map_err(|e| e.to_string())?;
        self.open_folder(dir.clone());
        Ok(dir)
    }

    /// Collections (`flake.nix` maintained by VisualDocDir) in the open folders.
    pub fn collections(&self) -> Vec<PathBuf> {
        fn walk(d: &Path, depth: u32, out: &mut Vec<PathBuf>) {
            if fs::read_to_string(d.join("flake.nix")).is_ok_and(|t| t.contains("# vdd:documents:end")) {
                out.push(d.to_path_buf());
            }
            if depth == 0 {
                return;
            }
            let Ok(entries) = fs::read_dir(d) else { return };
            for e in entries.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if e.path().is_dir() && !n.starts_with('.') && !["node_modules", "target", "external"].contains(&n.as_str()) {
                    walk(&e.path(), depth - 1, out);
                }
            }
        }
        let mut out = Vec::new();
        for f in self.state.folders() {
            walk(f, 3, &mut out);
        }
        out.sort();
        out.dedup();
        out
    }

    /// Sets up an import (IMP-001, IMP-002, PLT-006) or updates its
    /// connection: the frame in the collection (if new), the connection in
    /// the settings and given credentials in the secret store.
    pub fn setup_import(&mut self, form: &HashMap<String, String>) -> Result<String, String> {
        let de = self.settings.lang().starts_with("de");
        let f = |k: &str| form.get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let kind = f("kind").unwrap_or_else(|| "jira".into());
        let jira = kind == "jira";
        let src = ImportSource {
            name: f("name").unwrap_or_default(),
            kind: kind.clone(),
            url: if jira { f("url").map(|u| u.trim_end_matches('/').to_string()) } else { None },
            jql: if jira { f("jql") } else { None },
            auth: if jira { f("auth").unwrap_or_else(|| "password".into()) } else { "none".into() },
            user: if jira && f("auth").as_deref() == Some("password") || !jira && f("dataserver").is_some() { f("user") } else { None },
            ca_file: if jira { f("caFile") } else { None },
            client_cert: if jira { f("clientCert") } else { None },
            client_key: if jira { f("clientKey") } else { None },
            proxy: if jira { f("proxy") } else { None },
            no_proxy: if jira { f("noProxy") } else { None },
            remote: if jira { None } else { f("remote") },
            dataserver: if jira { None } else { f("dataserver") },
            licenseserver: if jira { None } else { f("licenseserver") },
            modules: if jira { None } else { f("modules").map(|m| m.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()) },
        };
        let problems = importer::validate_source(&src);
        if !problems.is_empty() {
            return Err(format!("{}: {}", if de { "Import unvollständig" } else { "Import incomplete" }, problems.join("; ")));
        }
        let exists = self.state.imports().iter().any(|fr| fr.info.alias == src.name);
        if !exists {
            let root = PathBuf::from(f("root").unwrap_or_default());
            if !self.collections().iter().any(|c| path_key(c) == path_key(&root)) {
                return Err(if de { "Importe gehören zu einer Collection – bitte zuerst eine anlegen.".into() } else { "Imports belong to a collection – please create one first.".into() });
            }
            let storage = f("storage").unwrap_or_else(|| "branch".into());
            let repo_url = (storage == "branch").then(|| git::remote_url(&root)).flatten();
            let params = json!({
                "root": root, "kind": kind, "alias": src.name, "title": f("title").unwrap_or_else(|| src.name.clone()),
                "storage": storage, "module": if jira { Value::Null } else { json!(f("module").unwrap_or_default()) }, "repoUrl": repo_url,
            });
            let plan = match vdd_lsp::dispatch(&self.state, "vdd/planImport", params) {
                Some(Ok(v)) => serde_json::from_value::<Plan>(v).map_err(|e| e.to_string())?,
                Some(Err((_, e))) => return Err(e),
                None => return Err("vdd/planImport".into()),
            };
            apply(&plan).map_err(|e| e.to_string())?;
            self.state.reload();
        }
        // Credentials only into the secret store (IMP-003).
        if let Some(s) = form.get("secret").filter(|s| !s.is_empty()) {
            self.secrets.set(&importer::secret_key(&src.name), s)?;
        }
        if let Some(s) = form.get("keyPassphrase").filter(|s| !s.is_empty()) {
            self.secrets.set(&importer::pass_key(&src.name), s)?;
        }
        let name = src.name.clone();
        self.settings.imports.retain(|s| s.name != name);
        self.settings.imports.push(src);
        self.settings.save().map_err(|e| e.to_string())?;
        Ok(match (exists, de) {
            (false, true) => format!("Import {name} eingerichtet."),
            (false, false) => format!("Import {name} set up."),
            (true, true) => format!("Verbindung von {name} gespeichert."),
            (true, false) => format!("Connection of {name} saved."),
        })
    }

    /// Deletes the stored credentials of an import.
    pub fn forget_import_secrets(&self, name: &str) {
        self.secrets.delete(&importer::secret_key(name));
        self.secrets.delete(&importer::pass_key(name));
    }

    /// Starts an import in the background (IMP-001).
    pub fn start_import(&mut self, alias: &str) -> Result<(), String> {
        let de = self.settings.lang().starts_with("de");
        let frame = self.state.imports().into_iter().find(|f| f.info.alias == alias).ok_or_else(|| format!("{alias}?"))?;
        let Some(src) = self.settings.imports.iter().find(|s| s.name == alias).cloned() else {
            return Err(if de { format!("Für {alias} ist noch keine Verbindung eingerichtet.") } else { format!("{alias} has no connection yet.") });
        };
        let secrets = importer::Secrets { secret: self.secrets.get(&importer::secret_key(alias)), key_passphrase: self.secrets.get(&importer::pass_key(alias)) };
        if importer::needs_secret(&src) && secrets.secret.is_none() {
            return Err(if de { format!("Für {alias} fehlen Passwort oder Token.") } else { format!("Password or token of {alias} missing.") });
        }
        importer::start(&self.jobs, &self.settings.build, src, frame, secrets, de);
        Ok(())
    }

    /// Reloads the documents after finished imports (new content to show).
    pub fn apply_finished_imports(&mut self) {
        let mut reload = false;
        for (k, j) in self.jobs.lock().unwrap().iter_mut() {
            if k.starts_with("import:") && !j.running() && !j.applied {
                j.applied = true;
                reload |= j.state == "finished";
            }
        }
        if reload {
            self.state.reload();
        }
    }

    /// A new editor window for the document containing `path`.
    pub fn new_session(&mut self, path: &Path, focus: Option<PathBuf>) -> Option<String> {
        let doc = self.state.document(path)?.dir;
        let id = format!("s{}-{:x}", self.next_session, crate::server::random_u64());
        self.next_session += 1;
        self.sessions.insert(id.clone(), Session::new(doc, focus));
        Some(id)
    }

    /// Whether `p` lies inside the workspace (folders or loaded WorkingDirs):
    /// the editor must not write or read anything else.
    pub fn inside(&self, p: &Path) -> bool {
        let k = path_key(p);
        if k.split('/').any(|c| c == "..") {
            return false;
        }
        let roots = self.state.folders().iter().chain(self.state.ws.roots.iter());
        roots.map(|r| path_key(r)).any(|r| k == r || k.starts_with(&format!("{r}/")))
    }

    /// The document model with URLs for images.
    fn model(&self, doc: &Path) -> Option<Value> {
        let m = self.state.document(doc)?;
        let mut v = serde_json::to_value(m).ok()?;
        if let Some(frags) = v.get_mut("fragments").and_then(Value::as_array_mut) {
            for f in frags {
                if let Some(p) = f.get("objectPath").and_then(Value::as_str).map(PathBuf::from) {
                    f["objectUri"] = json!(file_url(&p));
                }
            }
        }
        Some(v)
    }

    fn git_status(&self, doc: &Path, model: &Value) -> Value {
        let dirs: Vec<PathBuf> = model
            .get("fragments")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|f| f.get("dir").and_then(Value::as_str).map(PathBuf::from)).collect())
            .unwrap_or_default();
        json!({ "type": "gitStatus", "status": git::fragment_status(doc, &dirs) })
    }

    /// Handles one message of the editor in window `sid`; returns the
    /// messages for the editor (responses, model updates) and for the shell
    /// (`navigate`).
    pub fn handle(&mut self, sid: &str, msg: &Value) -> Vec<Value> {
        let Some(doc) = self.sessions.get(sid).map(|s| s.doc.clone()) else {
            return vec![json!({ "type": "navigate", "url": "/" })];
        };
        let id = msg.get("id").cloned().unwrap_or(Value::Null);
        let de = self.settings.lang().starts_with("de");
        let t = |en: &str, german: &str| if de { german.to_string() } else { en.to_string() };
        let mut out = Vec::new();
        match msg.get("type").and_then(Value::as_str).unwrap_or("") {
            "ready" => {
                let Some(model) = self.model(&doc) else {
                    return vec![json!({ "type": "navigate", "url": "/" })];
                };
                out.push(json!({ "type": "load", "model": model, "lang": self.settings.lang(), "keybindings": self.settings.keybindings(), "layout": self.settings.layout, "compare": self.settings.compare }));
                if let Some(f) = self.sessions.get_mut(sid).and_then(|s| s.focus.take()) {
                    out.push(json!({ "type": "focus", "dir": f }));
                }
                out.push(self.git_status(&doc, &model));
                out.push(self.build_output(&doc));
                // Messages of the last build stay visible; no toast for it again.
                if let Some(job) = self.jobs.lock().unwrap().get(&path_key(&doc)) {
                    if !job.running() {
                        out.push(json!({ "type": "buildMessages", "messages": buildlog::by_urn(&job.diagnostics) }));
                    }
                    if let Some(s) = self.sessions.get_mut(sid) {
                        s.seen_build = job.seq;
                    }
                }
            }
            // Asked regularly by the page: news of builds (PLT-006).
            "poll" => {
                out.extend(self.build_news(sid, &doc));
                // Programs started since (PLT-011), for the note in the bar.
                let programs = proc_log::summary();
                if let Some(s) = self.sessions.get_mut(sid).filter(|s| s.seen_programs != programs.version) {
                    s.seen_programs = programs.version;
                    let (class, text) = programs_note(&programs, de);
                    out.push(json!({ "type": "programs", "last": programs.last, "class": class, "text": text }));
                }
            }
            "refresh" => {
                // The window got the focus: files may have changed outside (Git, other editors).
                self.state.reload();
                if let Some(model) = self.model(&doc) {
                    out.push(self.git_status(&doc, &model));
                    out.push(json!({ "type": "update", "model": model }));
                }
            }
            "save" => {
                let (Some(dir), Some(file), Some(text)) = (msg["dir"].as_str(), msg["file"].as_str(), msg["text"].as_str()) else {
                    return out;
                };
                let path = Path::new(dir).join(file);
                if !self.inside(&path) || file.contains(['/', '\\']) {
                    return out;
                }
                // DocDir runs on Linux: always UTF-8 with LF (NFR-004).
                if fs::write(&path, text.replace("\r\n", "\n")).is_ok() {
                    self.state.files_changed(&[(path, true)]);
                }
                if let Some(model) = self.model(&doc) {
                    out.push(self.git_status(&doc, &model));
                }
            }
            "rpc" => {
                let method = msg["method"].as_str().unwrap_or("");
                let r = if !RPC_METHODS.contains(&method) {
                    Err(format!("unknown method {method}"))
                } else {
                    // Plans must be computed on the current files.
                    if !READ_ONLY.contains(&method) {
                        self.state.reload();
                    }
                    match vdd_lsp::dispatch(&self.state, method, msg["params"].clone()) {
                        Some(Ok(v)) => Ok(v),
                        Some(Err((_, e))) => Err(e),
                        None => Err(format!("unknown method {method}")),
                    }
                };
                out.push(response(&id, r));
            }
            "execute" => {
                let r = self.execute(sid, &doc, &msg["plan"], &t);
                let ok = r.is_ok();
                let focus = msg["plan"].get("focus").cloned().unwrap_or(Value::Null);
                out.push(response(&id, r.map(|_| json!(true))));
                if ok {
                    if let Some(model) = self.model(&doc) {
                        out.insert(0, json!({ "type": "update", "model": model, "focus": focus }));
                        out.push(self.git_status(&doc, &model));
                    }
                }
            }
            "undo" => {
                let last = self.sessions.get_mut(sid).and_then(|s| s.undo.pop());
                let r = match last {
                    None => Ok(json!(false)),
                    Some(u) => undo(&u).map(|_| json!(true)).map_err(|e| e.to_string()),
                };
                self.state.reload();
                out.push(response(&id, r));
                if let Some(model) = self.model(&doc) {
                    out.insert(0, json!({ "type": "update", "model": model }));
                    out.push(self.git_status(&doc, &model));
                }
            }
            // Areas around the text (EDT-024): one layout for all documents.
            "layout" => {
                if msg["layout"].is_object() {
                    self.settings.layout = msg["layout"].clone();
                    if let Err(e) = self.settings.save() {
                        eprintln!("settings.json: {e}");
                    }
                }
            }
            "compareView" => {
                if msg["view"].is_object() {
                    self.settings.compare = msg["view"].clone();
                    if let Err(e) = self.settings.save() {
                        eprintln!("settings.json: {e}");
                    }
                }
            }
            "history" => {
                let dir = PathBuf::from(msg["dir"].as_str().unwrap_or(""));
                let r = if self.inside(&dir) { Ok(json!(git::history(&dir))) } else { Ok(json!([])) };
                out.push(response(&id, r));
            }
            // Handled by the page itself (file input, download); answered here only as fallback.
            "pickImage" => out.push(response(&id, Ok(Value::Null))),
            "saveHtml" => out.push(response(&id, Ok(json!(false)))),
            "build" => {
                let stage = msg["stage"].as_str().unwrap_or("html");
                if docdir::STAGES.contains(&stage) {
                    self.start_build(&doc, stage, None);
                    out.extend(self.build_news(sid, &doc));
                }
            }
            "showDocDir" => {
                // The real DocDir rendering in its own window (EDT-015).
                let urn = msg["urn"].as_str().map(str::to_string);
                match self.view_url(&doc, urn.as_deref()) {
                    Some(url) => out.push(json!({ "type": "navigate", "url": url, "newWindow": true })),
                    None => {
                        // No HTML build yet: build it and show it afterwards.
                        self.start_build(&doc, "html", Some(urn));
                        out.extend(self.build_news(sid, &doc));
                    }
                }
            }
            "openFragment" => {
                let dir = PathBuf::from(msg["dir"].as_str().unwrap_or(""));
                if let Some(m) = self.state.document(&dir) {
                    out.push(json!({ "type": "navigate", "url": edit_url(&m.dir, Some(&dir)), "newWindow": path_key(&m.dir) != path_key(&doc) }));
                }
            }
            "openUrn" => {
                let urn = msg["urn"].as_str().unwrap_or("");
                if let Some(&f) = self.state.ws.by_urn(urn).first() {
                    let dir = self.state.ws.get(f).dir.clone();
                    if let Some(m) = self.state.document(&dir) {
                        out.push(json!({ "type": "navigate", "url": edit_url(&m.dir, Some(&dir)), "newWindow": path_key(&m.dir) != path_key(&doc) }));
                    }
                }
            }
            "openFile" => {
                let path = Path::new(msg["dir"].as_str().unwrap_or("")).join(msg["file"].as_str().unwrap_or(""));
                if self.inside(&path) && path.is_file() {
                    // Text files in the own source editor (PLT-007), others with their application.
                    if crate::source::is_text(&path) {
                        let line = msg["line"].as_u64().map(|l| l as u32);
                        out.push(json!({ "type": "navigate", "url": crate::source::source_url(&path, line), "newWindow": true }));
                    } else {
                        (self.open_external)(&path.to_string_lossy());
                    }
                }
            }
            "openOrigin" => {
                let url = msg["url"].as_str().unwrap_or("");
                let lower = url.to_ascii_lowercase();
                if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("doors://") {
                    if vdd_core::proc::offline() {
                        // Not opened (ENV-006): the editor shows the address instead.
                        out.push(json!({ "type": "offlineLink", "url": url }));
                    } else {
                        (self.open_external)(url);
                    }
                }
            }
            "customizeKeys" => {
                let _ = self.settings.save();
                (self.open_external)(&self.settings.path().to_string_lossy());
            }
            _ => {}
        }
        out
    }

    fn alias_of(&self, doc: &Path) -> String {
        let alias = self.state.document(doc).map(|m| m.alias).unwrap_or_default();
        docdir::build_alias(doc, &alias)
    }

    /// Starts a DocDir build of `doc` unless one is running.
    pub fn start_build(&mut self, doc: &Path, stage: &str, open_view: Option<Option<String>>) {
        let de = self.settings.lang().starts_with("de");
        let alias = self.alias_of(doc);
        docdir::start(&self.jobs, &self.settings.build, doc, &alias, stage, de, open_view);
    }

    /// URL of a file of a build directory (DocDir view, rendered objects).
    fn served(&mut self, dir: &Path, file: &Path) -> Option<String> {
        let rel = file.strip_prefix(dir).ok()?;
        let n = match self.views.iter().position(|v| path_key(v) == path_key(dir)) {
            Some(n) => n,
            None => {
                self.views.push(dir.to_path_buf());
                self.views.len() - 1
            }
        };
        let rel: Vec<String> = rel.components().map(|c| crate::server::url_encode(&c.as_os_str().to_string_lossy())).collect();
        Some(format!("{}/{n}/{}", self.view_base, rel.join("/")))
    }

    /// Build directory with index `n` (for the shell).
    pub fn view_dir(&self, n: usize) -> Option<&Path> {
        self.views.get(n).map(PathBuf::as_path)
    }

    /// URL of the DocDir HTML export of `doc`, at fragment `urn`.
    pub fn view_url(&mut self, doc: &Path, urn: Option<&str>) -> Option<String> {
        let (dir, file) = docdir::html_build(doc, &self.alias_of(doc))?;
        let url = self.served(&dir, &file)?;
        Some(match urn {
            Some(u) => format!("{url}#{u}"),
            None => url,
        })
    }

    /// Rendered objects of the last HTML build by URN (EDT-008).
    fn build_output(&mut self, doc: &Path) -> Value {
        let Some((dir, file)) = docdir::html_build(doc, &self.alias_of(doc)) else {
            return json!({ "type": "buildOutput", "available": false, "time": null, "objects": {} });
        };
        let (_, objects) = buildlog::index_html(&file);
        let objects: serde_json::Map<String, Value> = objects.iter().filter_map(|(u, p)| Some((u.clone(), json!(self.served(&dir, p)?)))).collect();
        let time = docdir::build_time(&dir, &file);
        // Objects changed since, also outside of the editor.
        let changed = |p: &PathBuf| std::fs::metadata(p).ok().as_ref().and_then(docdir::modified_ms) > time;
        let outdated: Vec<String> = match (time, self.state.document(doc)) {
            (Some(_), Some(m)) => m.fragments.iter().filter(|f| f.object_path.as_ref().is_some_and(changed)).filter_map(|f| f.urn.clone()).collect(),
            _ => Vec::new(),
        };
        json!({ "type": "buildOutput", "available": true, "time": time, "objects": objects, "outdated": outdated })
    }

    /// Messages for window `sid` about a build of `doc` it has not seen yet.
    fn build_news(&mut self, sid: &str, doc: &Path) -> Vec<Value> {
        let key = path_key(doc);
        let seen = self.sessions.get(sid).map(|s| s.seen_build).unwrap_or(0);
        let (seq, state, what, stage, msgs, apply, open_view) = {
            let mut jobs = self.jobs.lock().unwrap();
            let Some(job) = jobs.get_mut(&key) else { return Vec::new() };
            if job.seq <= seen {
                return Vec::new();
            }
            let apply = !job.running() && !job.applied;
            if apply {
                job.applied = true;
            }
            let open_view = if job.state == "finished" { job.open_view.take() } else { None };
            (job.seq, job.state, job.what.clone(), job.stage.clone(), (!job.running()).then(|| job.diagnostics.clone()), apply, open_view)
        };
        if let Some(s) = self.sessions.get_mut(sid) {
            s.seen_build = seq;
        }
        let mut out = vec![json!({ "type": "buildState", "state": state, "what": what })];
        if let Some(d) = msgs {
            if apply {
                // Messages at the elements also for checks (CHK-002); new revisions after `full` (REF-008).
                self.state.build_diagnostics = d.clone();
                if stage == "full" {
                    self.state.reload();
                }
            }
            out.push(json!({ "type": "buildMessages", "messages": buildlog::by_urn(&d) }));
        }
        if state == "finished" {
            out.push(self.build_output(doc));
            if let Some(urn) = open_view {
                if let Some(url) = self.view_url(doc, urn.as_deref()) {
                    out.push(json!({ "type": "navigate", "url": url, "newWindow": true }));
                }
            }
        }
        out
    }

    /// Executes a plan of the server with undo record (EDT-013).
    fn execute(&mut self, sid: &str, doc: &Path, plan: &Value, t: &dyn Fn(&str, &str) -> String) -> Result<(), String> {
        let plan: Plan = serde_json::from_value(plan.clone()).map_err(|e| e.to_string())?;
        // Imported content is replaced by the next import (IMP-004).
        if self.state.document(doc).and_then(|m| m.fragments.first().map(|f| f.imported)).unwrap_or(false) {
            return Err(t("Imported content is read only; it is replaced by the next import.", "Importierte Inhalte sind schreibgeschützt; der nächste Import ersetzt sie."));
        }
        let paths = plan
            .edits
            .iter()
            .map(|e| &e.path)
            .chain(plan.renames.iter().flat_map(|(a, b)| [a, b]))
            .chain(plan.creates.iter().map(|c| &c.path))
            .chain(plan.deletes.iter())
            .chain(plan.lineage_file.iter());
        for p in paths {
            if !self.inside(p) {
                return Err(t(&format!("Outside the workspace: {}", p.display()), &format!("Außerhalb des Arbeitsbereichs: {}", p.display())));
            }
        }
        let before = snapshot(&plan);
        apply(&plan).map_err(|e| e.to_string())?;
        if let Some(s) = self.sessions.get_mut(sid) {
            s.undo.push(before);
            if s.undo.len() > UNDO_DEPTH {
                s.undo.remove(0);
            }
        }
        self.state.reload();
        Ok(())
    }
}
