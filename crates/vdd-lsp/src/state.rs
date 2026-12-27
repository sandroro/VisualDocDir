//! Transport-independent language server logic.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use lsp_types as lsp;
use lsp_types::Url;
use vdd_core::docdir::{self, DocdirSettings};
use vdd_core::links::LinkOcc;
use vdd_core::naming::{self, element_kind};
use vdd_core::{check, path_key, CheckOptions, FragmentId, LinkKind, LinkRef, MetaSchema, Revisions, Severity, Workspace};

/// Files of a fragment directory in which a link is expected on every line.
const LINK_FILES: &[&str] = &["relations.list", "relations.json", "reference.txt"];

/// Language server state: loaded workspace plus unsaved editor contents.
pub struct State {
    pub(crate) folders: Vec<PathBuf>,
    pub(crate) open: HashMap<PathBuf, String>,
    pub(crate) lang: String,
    pub(crate) external_urns: Vec<String>,
    /// Diagnostics last published per URI.
    pub(crate) published: HashMap<Url, Vec<lsp::Diagnostic>>,
    /// Meta schemas: builtin plus `*.meta.item.rnc` in the workspace folders.
    pub(crate) schema: MetaSchema,
    /// Further WorkingDirs loaded only to resolve links (REF-010).
    pub(crate) additional_roots: Vec<PathBuf>,
    /// Configured `fragment.full.xml` files; empty: search the folders.
    pub(crate) revision_files: Vec<PathBuf>,
    /// Revisions of the last DocDir build (REF-008).
    pub(crate) revisions: Revisions,
    /// Directories with templates shipped by the editor integration (SCH-005).
    pub template_dirs: Vec<PathBuf>,
    /// Personal configuration folders with `templates/` and `types/` (SCH-008).
    pub config_dirs: Vec<PathBuf>,
    /// Build settings that decide which DocDir is used (CHK-005).
    pub docdir: DocdirSettings,
    /// Errors and annotations of the last DocDir build (CHK-002).
    pub build_diagnostics: Vec<BuildDiagnostic>,
    /// DocDir links in source code comments (TRC-006).
    pub code: crate::code_req::CodeIndex,
    /// Structure operations as code actions and commands (PLT-003).
    pub structure_commands: bool,
    pub ws: Workspace,
}

/// A message of a DocDir build, assigned to a fragment (by URN) or a file.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildDiagnostic {
    pub urn: Option<String>,
    pub path: Option<PathBuf>,
    /// Zero-based line in `path`.
    pub line: Option<u32>,
    pub message: String,
    /// `crit`, `err`/`error`, `warning`, `notice`, `info`, …
    pub severity: String,
}

impl State {
    /// Creates the state for the given workspace folders. `lang` is the UI
    /// locale (e.g. `de`, `en`).
    pub fn new(folders: Vec<PathBuf>, lang: &str) -> State {
        let mut s = State {
            folders,
            open: HashMap::new(),
            lang: lang.to_string(),
            external_urns: Vec::new(),
            published: HashMap::new(),
            schema: MetaSchema::builtin(),
            additional_roots: Vec::new(),
            revision_files: Vec::new(),
            revisions: Revisions::default(),
            template_dirs: Vec::new(),
            config_dirs: Vec::new(),
            docdir: DocdirSettings::default(),
            build_diagnostics: Vec::new(),
            code: Default::default(),
            structure_commands: false,
            ws: Workspace::default(),
        };
        s.reload();
        s.rescan_code();
        s
    }

    /// The workspace folders.
    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    /// UI language (`de`, `en`, …).
    pub fn lang(&self) -> &str {
        &self.lang
    }

    pub(crate) fn de(&self) -> bool {
        self.lang.starts_with("de")
    }

    /// Re-reads all WorkingDirs (open documents take precedence over disk).
    pub fn reload(&mut self) {
        let mut roots: Vec<PathBuf> = self.folders.iter().flat_map(|f| Workspace::discover(f)).collect();
        roots.extend(self.additional_roots.iter().flat_map(|f| Workspace::discover(f)));
        // Imported WorkingDirs (.vdd/import/<alias>/workdir): links into them
        // resolve, they are shown read only and not checked (IMP-004).
        let imported: Vec<PathBuf> = self.folders.iter().flat_map(|f| vdd_core::import::find_imports(f)).filter_map(|i| i.workdir).collect();
        roots.extend(imported.iter().cloned());
        self.ws = Workspace::load_with_overlay(&roots, &self.open);

        // Submodules and additional roots are external: resolved, not checked.
        let mut external: Vec<String> = self.folders.iter().flat_map(|f| submodule_dirs(f)).map(|p| path_key(&p)).collect();
        external.extend(self.additional_roots.iter().map(|p| path_key(p)));
        external.extend(imported.iter().map(|p| path_key(p)));
        self.ws.mark_external(|root| {
            let r = path_key(root);
            external.iter().any(|e| r == *e || r.starts_with(&format!("{e}/")))
        });

        let mut schema_dirs = self.folders.clone();
        schema_dirs.extend(self.additional_roots.iter().cloned());
        self.schema = MetaSchema::with_project_schemas(&schema_dirs);

        let files = if self.revision_files.is_empty() {
            self.folders.iter().flat_map(|f| Revisions::discover(f)).collect()
        } else {
            self.revision_files.clone()
        };
        self.revisions = Revisions::load(&files);
    }

    pub fn set_external_urns(&mut self, urns: Vec<String>) {
        self.external_urns = urns;
    }

    /// Sets additional WorkingDir roots and revision files, then reloads.
    pub fn configure(&mut self, additional_roots: Vec<PathBuf>, revision_files: Vec<PathBuf>) {
        self.additional_roots = additional_roots;
        self.revision_files = revision_files;
        self.reload();
    }

    /// An editor buffer was opened or changed.
    pub fn open_document(&mut self, path: PathBuf, text: String) {
        self.open.insert(path.clone(), text.clone());
        if self.is_code_path(&path) {
            self.update_code_file(&path, Some(text));
            return;
        }
        if !self.ws.update_file(&path, Some(text)) {
            self.reload();
        }
    }

    /// Files changed on disk (`true`: modified, `false`: created/deleted).
    /// Modified files of known fragments are re-read individually; anything
    /// else reloads the workspace. Returns whether something was reloaded.
    pub fn files_changed(&mut self, changes: &[(PathBuf, bool)]) -> bool {
        // Source files only change the index of code links (TRC-006).
        let mut code_changed = false;
        for (p, _) in changes {
            if self.is_code_path(p) && !self.open.contains_key(p) {
                self.update_code_file(p, None);
                code_changed = true;
            }
        }
        let relevant: Vec<&(PathBuf, bool)> = changes.iter().filter(|(p, _)| !is_ignored_path(p) && !self.is_code_path(p)).collect();
        if relevant.is_empty() {
            return code_changed;
        }
        let incremental = relevant.iter().all(|(p, modified)| *modified && !p.extension().is_some_and(|e| e == "rnc"));
        if incremental {
            for (p, _) in relevant {
                if self.open.contains_key(p) {
                    continue; // the editor buffer is authoritative
                }
                if !self.ws.update_file(p, None) {
                    self.reload();
                    return true;
                }
            }
        } else {
            self.reload();
        }
        true
    }

    /// An editor buffer was closed; the disk content applies again.
    pub fn close_document(&mut self, path: &Path) {
        self.open.remove(path);
        if self.is_code_path(path) {
            self.update_code_file(path, None);
            return;
        }
        if !self.ws.update_file(path, None) {
            self.reload();
        }
    }

    /// Text of a file: open buffer or disk.
    pub(crate) fn file_text(&self, path: &Path) -> Option<String> {
        self.open
            .get(path)
            .cloned()
            .or_else(|| fs::read_to_string(path).ok())
    }

    pub(crate) fn check_options(&self) -> CheckOptions {
        CheckOptions {
            external_urns: self.external_urns.clone(),
            lang: self.lang.clone(),
            schema: Some(self.schema.clone()),
            revisions: (!self.revisions.is_empty()).then(|| self.revisions.clone()),
            docdir: self.docdir.clone(),
        }
    }

    /// Diagnostics for all files, plus empty lists for files whose
    /// diagnostics were published before and are now gone.
    pub fn diagnostics(&mut self) -> Vec<lsp::PublishDiagnosticsParams> {
        let mut by_file: HashMap<Url, Vec<lsp::Diagnostic>> = HashMap::new();
        for d in check(&self.ws, &self.check_options()) {
            let Some((path, range)) = self.diagnostic_location(&d) else { continue };
            let Ok(uri) = Url::from_file_path(&path) else { continue };
            by_file.entry(uri).or_default().push(lsp::Diagnostic {
                range,
                severity: Some(match d.severity {
                    Severity::Error => lsp::DiagnosticSeverity::ERROR,
                    Severity::Warning => lsp::DiagnosticSeverity::WARNING,
                    Severity::Info => lsp::DiagnosticSeverity::INFORMATION,
                }),
                code: Some(lsp::NumberOrString::String(d.code.to_string())),
                source: Some("docdir".into()),
                message: d.message,
                ..Default::default()
            });
        }
        // Messages of the last DocDir build at the causing fragment (CHK-002).
        for b in &self.build_diagnostics {
            let target = match (&b.urn, &b.path) {
                (Some(urn), _) => self.ws.by_urn(urn).first().and_then(|id| {
                    let f = self.ws.get(*id);
                    [f.content_file.as_deref(), Some("name.txt")].into_iter().flatten().map(|n| f.dir.join(n)).find(|p| p.is_file())
                }),
                (None, Some(p)) => Some(p.clone()),
                _ => None,
            };
            let Some(path) = target else { continue };
            let Ok(uri) = Url::from_file_path(&path) else { continue };
            let line = b.line.unwrap_or(0);
            by_file.entry(uri).or_default().push(lsp::Diagnostic {
                range: lsp::Range::new(pos(line, 0), pos(line + 1, 0)),
                severity: Some(match b.severity.as_str() {
                    "crit" | "err" | "error" | "alert" | "emerg" => lsp::DiagnosticSeverity::ERROR,
                    "warning" | "warn" => lsp::DiagnosticSeverity::WARNING,
                    _ => lsp::DiagnosticSeverity::INFORMATION,
                }),
                code: Some(lsp::NumberOrString::String("build".into())),
                source: Some("docdir-build".into()),
                message: b.message.clone(),
                ..Default::default()
            });
        }
        // Broken links in source code comments (TRC-006).
        self.code_diagnostics(&mut by_file);
        // Only send what changed: cleared files get an empty list.
        let mut out: Vec<lsp::PublishDiagnosticsParams> = self
            .published
            .keys()
            .filter(|u| !by_file.contains_key(*u))
            .map(|u| lsp::PublishDiagnosticsParams { uri: u.clone(), diagnostics: Vec::new(), version: None })
            .collect();
        out.extend(
            by_file
                .iter()
                .filter(|(uri, diags)| self.published.get(*uri) != Some(*diags))
                .map(|(uri, diags)| lsp::PublishDiagnosticsParams { uri: uri.clone(), diagnostics: diags.clone(), version: None }),
        );
        self.published = by_file;
        out
    }

    /// Diagnostics on a directory are attached to the fragment's main file.
    fn diagnostic_location(&self, d: &vdd_core::Diagnostic) -> Option<(PathBuf, lsp::Range)> {
        let range = d
            .range
            .map(|(s, e)| lsp::Range::new(pos(s.line, s.col_utf16), pos(e.line, e.col_utf16)))
            .unwrap_or_else(|| lsp::Range::new(pos(0, 0), pos(1, 0)));
        // Fragments of a fragment.yaml have no files of their own (STR-009).
        if let Some(yaml) = d.fragment.and_then(|id| self.ws.get(id).yaml_source.clone()) {
            if !d.path.exists() || d.path.is_dir() {
                return Some((yaml, lsp::Range::new(pos(0, 0), pos(1, 0))));
            }
        }
        if !d.path.is_dir() {
            return Some((d.path.clone(), range));
        }
        let f = self.ws.get(d.fragment?);
        let file = [f.content_file.as_deref(), Some("name.txt"), f.meta_file.as_deref()]
            .into_iter()
            .flatten()
            .map(|n| f.dir.join(n))
            .find(|p| p.is_file())?;
        Some((file, range))
    }

    /// The link occurrence at `position` in `path`, if any.
    pub fn link_at(&self, path: &Path, position: lsp::Position) -> Option<LinkRef> {
        let id = self.ws.fragment_of_file(path)?;
        let name = path.file_name()?.to_string_lossy();
        self.ws.outgoing(id).into_iter().find(|r| {
            let l = self.ws.link(*r);
            l.file == name
                && l.start.line == position.line
                && l.start.col_utf16 <= position.character
                && position.character <= l.end.col_utf16
        })
    }

    fn range_of(l: &LinkOcc) -> lsp::Range {
        lsp::Range::new(pos(l.start.line, l.start.col_utf16), pos(l.end.line, l.end.col_utf16))
    }

    /// Location of a fragment: its main file.
    pub fn fragment_location(&self, id: FragmentId) -> Option<lsp::Location> {
        let f = self.ws.get(id);
        let file = [f.content_file.as_deref(), Some("name.txt")]
            .into_iter()
            .flatten()
            .map(|n| f.dir.join(n))
            .find(|p| p.is_file())?;
        Some(lsp::Location::new(Url::from_file_path(file).ok()?, lsp::Range::default()))
    }

    /// Markdown description of a fragment (tooltip content, REF-002).
    pub fn describe(&self, id: FragmentId, from: Option<FragmentId>, rel: Option<&str>) -> String {
        let f = self.ws.get(id);
        let name = naming::qualified_name(&self.ws, id, from);
        let kind = element_kind(f).label(&self.lang);
        let mut s = format!("**{}**", escape_md(&name));
        if let Some(r) = rel {
            s.push_str(&format!(" · _{}_", escape_md(r)));
        }
        s.push_str(&format!("\n\n{kind} · `{}`", self.ws.alias_path(id)));
        let incoming = f.urn.as_deref().map(|u| self.ws.incoming(u).len()).unwrap_or(0);
        if incoming > 0 {
            s.push_str(&format!(
                " · {incoming} {}",
                if self.de() { "eingehende Links" } else { "incoming links" }
            ));
        }
        let snip = naming::snippet(f, 240);
        if !snip.is_empty() {
            s.push_str(&format!("\n\n> {}", escape_md(&snip)));
        }
        if let Some(u) = &f.urn {
            s.push_str(&format!("\n\n`{u}`"));
        }
        s
    }

    /// Revision state of a pinned link (REF-008).
    fn revision_note(&self, uri: &vdd_core::DdUri, pinned: &str) -> String {
        let short = &pinned[..pinned.len().min(12)];
        let de = self.de();
        let note = match self.revisions.get(&uri.urn, &uri.record) {
            None if de => format!("Revision `{short}…` (kein DocDir-Build mit Revisionen gefunden)"),
            None => format!("Revision `{short}…` (no DocDir build with revisions found)"),
            Some(cur) if cur == pinned && de => format!("✓ Revision `{short}…` ist aktuell"),
            Some(cur) if cur == pinned => format!("✓ Revision `{short}…` is current"),
            Some(cur) if de => format!("⚠ Revision `{short}…` veraltet, aktuell `{}…`", &cur[..12]),
            Some(cur) => format!("⚠ Revision `{short}…` outdated, current `{}…`", &cur[..12]),
        };
        format!("\n\n{note}")
    }

    /// Hover: description of the link target, or of the fragment on `name.txt`.
    pub fn hover(&self, path: &Path, position: lsp::Position) -> Option<lsp::Hover> {
        if self.is_code_path(path) {
            return self.code_hover(path, position);
        }
        if is_meta_file(path) {
            return self.meta_hover(path, position);
        }
        if let Some(r) = self.link_at(path, position) {
            let l = self.ws.link(r);
            let value = match self.ws.resolve(&l.uri) {
                Some(t) => {
                    let mut s = self.describe(t, Some(r.from), l.uri.rel());
                    if r.kind == LinkKind::Implicit {
                        s.push_str(if self.de() {
                            "\n\n_impliziter Link (shortName)_"
                        } else {
                            "\n\n_implicit link (shortName)_"
                        });
                    }
                    if let Some(pinned) = l.uri.rev() {
                        s.push_str(&self.revision_note(&l.uri, pinned));
                    }
                    s
                }
                None => format!(
                    "⚠ {} `{}`",
                    if self.de() { "Ziel nicht gefunden:" } else { "Target not found:" },
                    l.uri.urn
                ),
            };
            return Some(markdown_hover(value, Some(Self::range_of(l))));
        }
        if path.file_name()? == "name.txt" {
            let id = self.ws.fragment_of_file(path)?;
            return Some(markdown_hover(self.describe(id, Some(id), None), None));
        }
        None
    }

    /// Go to definition: the target fragment of the link under the cursor.
    pub fn definition(&self, path: &Path, position: lsp::Position) -> Option<lsp::Location> {
        if self.is_code_path(path) {
            return self.code_definition(path, position);
        }
        let r = self.link_at(path, position)?;
        let target = self.ws.resolve(&self.ws.link(r).uri)?;
        self.fragment_location(target)
    }

    /// References: incoming links of the link target under the cursor, or of
    /// the fragment the file belongs to (REF-006).
    pub fn references(&self, path: &Path, position: lsp::Position) -> Vec<lsp::Location> {
        let target = match self.link_at(path, position) {
            Some(r) => self.ws.resolve(&self.ws.link(r).uri),
            None => self.ws.fragment_of_file(path),
        };
        let Some(urn) = target.and_then(|t| self.ws.get(t).urn.clone()) else { return Vec::new() };
        let mut out: Vec<lsp::Location> = self
            .ws
            .incoming(&urn)
            .iter()
            .filter_map(|r| {
                let l = self.ws.link(*r);
                let file = self.ws.get(r.from).dir.join(&l.file);
                Some(lsp::Location::new(Url::from_file_path(file).ok()?, Self::range_of(l)))
            })
            .collect();
        // Implementations and tests referencing the fragment in comments (TRC-006).
        out.extend(self.code_locations(&urn));
        out
    }

    /// Completion of DocDir links by speaking name, alias or URN (REF-003).
    pub fn completion(&self, path: &Path, position: lsp::Position) -> Option<lsp::CompletionResponse> {
        if self.is_code_path(path) {
            return self.code_completion(path, position);
        }
        if is_meta_file(path) {
            return self.meta_completion(path, position);
        }
        let text = self.file_text(path)?;
        let line = text.split('\n').nth(position.line as usize).unwrap_or("");
        let cursor = utf16_to_byte(line, position.character);
        let before = &line[..cursor];
        let start = before
            .rfind(|c: char| c.is_whitespace() || "([<\"'".contains(c))
            .map(|i| i + before[i..].chars().next().map_or(1, char::len_utf8))
            .unwrap_or(0);
        let token = &before[start..];
        let file_name = path.file_name()?.to_string_lossy().into_owned();
        let link_file = LINK_FILES.contains(&file_name.as_str());
        let is_link_token = ["dd:", "dd/", "docdir:"].iter().any(|p| token.starts_with(p) || p.starts_with(token)) && !token.is_empty();
        if !(is_link_token || (link_file && token.is_empty())) {
            return None;
        }
        let from = self.ws.fragment_of_file(path);
        let range = lsp::Range::new(
            pos(position.line, utf16_len(&line[..start])),
            position,
        );
        let with_rel = file_name.starts_with("relations.");
        let items = self
            .ws
            .fragments
            .iter()
            .filter(|f| f.urn.is_some() && Some(f.id) != from)
            .map(|f| {
                let urn = f.urn.as_deref().unwrap_or_default();
                let name = naming::qualified_name(&self.ws, f.id, from);
                let alias_path = self.ws.alias_path(f.id);
                let (new_text, format) = if with_rel {
                    (format!("dd:{urn}?rel=${{1:refine}}"), lsp::InsertTextFormat::SNIPPET)
                } else {
                    (format!("dd:{urn}"), lsp::InsertTextFormat::PLAIN_TEXT)
                };
                lsp::CompletionItem {
                    label: name.clone(),
                    kind: Some(lsp::CompletionItemKind::REFERENCE),
                    detail: Some(format!("{} · {alias_path}", element_kind(f).label(&self.lang))),
                    documentation: Some(lsp::Documentation::MarkupContent(lsp::MarkupContent {
                        kind: lsp::MarkupKind::Markdown,
                        value: self.describe(f.id, from, None),
                    })),
                    filter_text: Some(format!("dd:{name} {alias_path} {urn}")),
                    sort_text: Some(alias_path),
                    insert_text_format: Some(format),
                    text_edit: Some(lsp::CompletionTextEdit::Edit(lsp::TextEdit { range, new_text })),
                    ..Default::default()
                }
            })
            .collect();
        Some(lsp::CompletionResponse::List(lsp::CompletionList { is_incomplete: false, items }))
    }

    /// Inlay hints showing the speaking name after every link (REF-001).
    pub fn inlay_hints(&self, path: &Path) -> Vec<lsp::InlayHint> {
        if self.is_code_path(path) {
            return self.code_inlay_hints(path);
        }
        let Some(id) = self.ws.fragment_of_file(path) else { return Vec::new() };
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else { return Vec::new() };
        self.ws
            .outgoing(id)
            .into_iter()
            .filter(|r| r.kind != LinkKind::Implicit && self.ws.link(*r).file == name)
            .map(|r| {
                let l = self.ws.link(r);
                let (label, tooltip) = match self.ws.resolve(&l.uri) {
                    Some(t) => (
                        format!("▸ {}", naming::qualified_name(&self.ws, t, Some(id))),
                        Some(lsp::InlayHintTooltip::MarkupContent(lsp::MarkupContent {
                            kind: lsp::MarkupKind::Markdown,
                            value: self.describe(t, Some(id), l.uri.rel()),
                        })),
                    ),
                    None => (if self.de() { "⚠ nicht gefunden" } else { "⚠ not found" }.to_string(), None),
                };
                lsp::InlayHint {
                    position: pos(l.end.line, l.end.col_utf16),
                    label: lsp::InlayHintLabel::String(label),
                    kind: None,
                    text_edits: None,
                    tooltip,
                    padding_left: Some(true),
                    padding_right: None,
                    data: None,
                }
            })
            .collect()
    }
}

/// Paths whose changes never affect DocDir documents.
fn is_ignored_path(p: &Path) -> bool {
    p.components().any(|c| {
        let s = c.as_os_str().to_string_lossy();
        s == ".git" || s == "node_modules" || s == "target"
    })
}

/// Directories of Git submodules declared in `<folder>/.gitmodules`.
fn submodule_dirs(folder: &Path) -> Vec<PathBuf> {
    let Ok(s) = fs::read_to_string(folder.join(".gitmodules")) else { return Vec::new() };
    s.lines()
        .filter_map(|l| l.trim().strip_prefix("path"))
        .filter_map(|r| r.trim_start().strip_prefix('='))
        .map(|p| folder.join(p.trim()))
        .collect()
}

/// `meta.yaml` / `meta.json` of a fragment.
pub(crate) fn is_meta_file(path: &Path) -> bool {
    matches!(path.file_name().and_then(|n| n.to_str()), Some("meta.yaml" | "meta.json"))
}

pub(crate) fn pos(line: u32, character: u32) -> lsp::Position {
    lsp::Position::new(line, character)
}

pub(crate) fn markdown_hover(value: String, range: Option<lsp::Range>) -> lsp::Hover {
    lsp::Hover {
        contents: lsp::HoverContents::Markup(lsp::MarkupContent { kind: lsp::MarkupKind::Markdown, value }),
        range,
    }
}

pub(crate) fn escape_md(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if "\\`*_[]<>#".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

pub(crate) fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

/// Byte offset in `line` for a UTF-16 column (clamped to the line).
pub(crate) fn utf16_to_byte(line: &str, col: u32) -> usize {
    let mut units = 0u32;
    for (i, c) in line.char_indices() {
        if units >= col {
            return i;
        }
        units += c.len_utf16() as u32;
    }
    line.len()
}

/// An article (document) of the workspace, for document pickers.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleInfo {
    pub urn: Option<String>,
    pub alias: String,
    pub name: String,
    pub dir: PathBuf,
    pub external: bool,
    /// Imported content (Jira, IMP-004): opened read only.
    pub imported: bool,
}

impl State {
    /// All articles in the workspace.
    pub fn articles(&self) -> Vec<ArticleInfo> {
        self.ws
            .fragments
            .iter()
            .filter(|f| f.is_article())
            .map(|f| ArticleInfo {
                urn: f.urn.clone(),
                alias: f.alias.clone(),
                name: naming::display_name(f),
                dir: f.dir.clone(),
                external: self.ws.is_external(f.id),
                imported: path_key(&f.dir).contains("/.vdd/import/"),
            })
            .collect()
    }

    /// Model of the article containing `path` (a fragment directory or file).
    pub fn document(&self, path: &Path) -> Option<vdd_core::document::DocumentModel> {
        let id = self.ws.fragment_by_dir(path).or_else(|| self.ws.fragment_of_file(path))?;
        let article = self.ws.article_of(id).unwrap_or(self.ws.root_fragments[self.ws.get(id).root]);
        let mut m = vdd_core::document::document_model(&self.ws, article, &self.lang);
        if !self.ws.is_external(article) {
            m.set_docdir(&docdir::usage(&m.dir, &m.alias, &self.docdir), self.de());
        }
        // Source code comments referencing the fragments (TRC-006).
        for f in &mut m.fragments {
            if let Some(urn) = &f.urn {
                f.code_refs = self.code_refs(urn);
            }
        }
        Some(m)
    }
}
