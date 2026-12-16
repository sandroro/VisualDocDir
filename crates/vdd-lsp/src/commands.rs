//! Structure operations as LSP code actions and `workspace/executeCommand`
//! for editors without the visual editor (Vim/Neovim, PLT-003).
//!
//! The server only plans (as everywhere): a command computes the plan,
//! converts it into a `WorkspaceEdit` and asks the client to apply it with
//! `workspace/applyEdit`. After the client answered, the server re-reads the
//! WorkingDirs and opens the focused fragment (`window/showDocument`).
//!
//! dd:urn:uuid:4745bde1-6f9e-4248-9d46-a3791c3a2cc5?rel=implement

use std::path::{Path, PathBuf};

use lsp_types as lsp;
use lsp_types::Url;
use serde::Deserialize;
use vdd_core::structure::{NewContent, Placement, Plan, Resolution};
use vdd_core::{Content, FragmentId};

use crate::state::{utf16_len, State};
use crate::structure_ops::{DeleteParams, DirParams, InsertParams, LinkResolution, MoveParams};
use crate::ops_req::{MergeParams, SplitParams};
use crate::swap_req::{SwapParams, SwapPlanParams};

/// Commands announced in `executeCommandProvider`.
pub const COMMANDS: &[&str] = &[
    "vdd.insertSection",
    "vdd.insertSubsection",
    "vdd.insertTyped",
    "vdd.moveUp",
    "vdd.moveDown",
    "vdd.indent",
    "vdd.outdent",
    "vdd.delete",
    "vdd.merge",
    "vdd.split",
    "vdd.widenIds",
    "vdd.swapIds",
];

/// Argument of every command (first element of `arguments`).
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CommandArgs {
    /// Any file of the fragment, or its directory.
    pub uri: Option<Url>,
    /// Title of a new section.
    pub title: Option<String>,
    /// Zero-based line of `text.md` where `vdd.split` splits.
    pub line: Option<u32>,
    /// Links into a deleted subtree: `remove` (keep the text) or `break`.
    pub links: Option<String>,
    /// Fragment type of `vdd.insertTyped` (SCH-009); a longer text is the
    /// type name followed by the title (`Anforderung Neustart`).
    #[serde(rename = "type")]
    pub type_name: Option<String>,
    /// `vdd.swapIds`: swap with the previous (`up`, default) or next (`down`) ID.
    pub direction: Option<String>,
    /// `vdd.swapIds`: `replace` or `keep` the plain-text mentions; without
    /// it the command answers with the preview (STR-016).
    pub mentions: Option<String>,
}

/// What the client can do with a `WorkspaceEdit` (from `initialize`).
#[derive(Debug, Clone, Default)]
pub struct ClientEdits {
    pub apply_edit: bool,
    pub document_changes: bool,
    pub create: bool,
    pub rename: bool,
    pub delete: bool,
    pub show_document: bool,
}

impl ClientEdits {
    pub fn from_capabilities(c: &lsp::ClientCapabilities) -> ClientEdits {
        let ws = c.workspace.as_ref();
        let we = ws.and_then(|w| w.workspace_edit.as_ref());
        let ops = we.and_then(|e| e.resource_operations.clone()).unwrap_or_default();
        ClientEdits {
            apply_edit: ws.and_then(|w| w.apply_edit).unwrap_or(false),
            document_changes: we.and_then(|e| e.document_changes).unwrap_or(false),
            create: ops.contains(&lsp::ResourceOperationKind::Create),
            rename: ops.contains(&lsp::ResourceOperationKind::Rename),
            delete: ops.contains(&lsp::ResourceOperationKind::Delete),
            show_document: c.window.as_ref().and_then(|w| w.show_document.as_ref()).map(|s| s.support).unwrap_or(false),
        }
    }

    /// Whether structure commands can work at all. Resource operations exist
    /// only in `documentChanges`, so announcing them implies that support
    /// (Neovim announces `resourceOperations` without `documentChanges`).
    pub fn usable(&self) -> bool {
        self.apply_edit && self.create && self.rename && self.delete
    }
}

impl State {
    fn tr(&self, en: &str, de: &str) -> String {
        if self.de() { de } else { en }.to_string()
    }

    /// Fragment of a file or directory URI; refuses imported and external documents.
    fn command_fragment(&self, uri: Option<&Url>) -> Result<FragmentId, String> {
        let path = uri
            .and_then(|u| u.to_file_path().ok())
            .ok_or_else(|| self.tr("the command needs the file of a fragment (uri)", "der Befehl braucht die Datei eines Fragments (uri)"))?;
        let id = self
            .ws
            .fragment_by_dir(&path)
            .or_else(|| self.ws.fragment_of_file(&path))
            .ok_or_else(|| format!("{}: {}", self.tr("not part of a fragment", "gehört zu keinem Fragment"), path.display()))?;
        if self.ws.is_external(id) {
            return Err(self.tr(
                "imported and external documents are read-only",
                "importierte und externe Dokumente sind schreibgeschützt",
            ));
        }
        Ok(id)
    }

    fn sibling(&self, id: FragmentId, delta: i32) -> Option<FragmentId> {
        let parent = self.ws.get(id).parent?;
        let sib = &self.ws.get(parent).children;
        let pos = sib.iter().position(|c| *c == id)? as i32 + delta;
        if pos < 0 {
            return None;
        }
        sib.get(pos as usize).copied()
    }

    fn dir(&self, id: FragmentId) -> PathBuf {
        self.ws.get(id).dir.clone()
    }

    /// Plans a command (PLT-003); errors are messages for the user.
    pub fn plan_command(&self, command: &str, a: &CommandArgs) -> Result<Plan, String> {
        let id = self.command_fragment(a.uri.as_ref())?;
        let dir = self.dir(id);
        let none = |en: &str, de: &str| Err(self.tr(en, de));
        match command {
            "vdd.insertSection" | "vdd.insertSubsection" => {
                let title = a.title.as_deref().map(str::trim).unwrap_or_default();
                if title.is_empty() {
                    return none("a new section needs a title", "ein neuer Abschnitt braucht einen Titel");
                }
                let placement = if command == "vdd.insertSection" { Placement::After } else { Placement::LastChild };
                if placement == Placement::After && self.ws.get(id).parent.is_none() {
                    return none(
                        "the document itself has no siblings – insert a subsection",
                        "das Dokument selbst hat keine Geschwister – einen Unterabschnitt einfügen",
                    );
                }
                self.plan_insert(&InsertParams {
                    dir,
                    placement,
                    content: NewContent::Section { title: title.into() },
                    alias: None,
                    meta: None,
                    fragment_type: None,
                })
            }
            "vdd.insertTyped" => {
                let text = a.type_name.as_deref().map(str::trim).unwrap_or_default();
                let types = self.fragment_types(&dir);
                // Exact name, else the longest type name the text starts with.
                let found = types.iter().find(|t| t.name == text).map(|t| (t, a.title.clone().unwrap_or_default())).or_else(|| {
                    types
                        .iter()
                        .filter(|t| text.strip_prefix(t.name.as_str()).is_some_and(|r| r.starts_with(' ')))
                        .max_by_key(|t| t.name.len())
                        .map(|t| (t, text[t.name.len()..].trim().to_string()))
                });
                let Some((ty, title)) = found else {
                    let names: Vec<&str> = types.iter().map(|t| t.name.as_str()).collect();
                    return Err(format!("{} '{text}' ({})", self.tr("unknown fragment type", "unbekannter Fragmenttyp"), names.join(", ")));
                };
                let title = title.trim().to_string();
                let content = if ty.kind == "section" {
                    if title.is_empty() {
                        return none("a new section needs a title", "ein neuer Abschnitt braucht einen Titel");
                    }
                    NewContent::Section { title: title.clone() }
                } else {
                    NewContent::Text { markdown: String::new(), relations: Vec::new() }
                };
                let placement = if self.ws.get(id).parent.is_none() { Placement::LastChild } else { Placement::After };
                let mut meta = ty.meta.clone();
                if ty.kind != "section" && !title.is_empty() {
                    meta.insert("shortText".into(), serde_json::Value::String(title));
                }
                let ty_dir = ty.dir.clone();
                self.plan_insert_with(&dir, placement, &content, None, Some(&meta), Some(&ty_dir))
            }
            "vdd.moveUp" | "vdd.moveDown" => {
                let up = command == "vdd.moveUp";
                let Some(other) = self.sibling(id, if up { -1 } else { 1 }) else {
                    return if up {
                        none("there is no previous fragment on this level", "auf dieser Ebene gibt es kein vorheriges Fragment")
                    } else {
                        none("there is no following fragment on this level", "auf dieser Ebene gibt es kein folgendes Fragment")
                    };
                };
                let placement = if up { Placement::Before } else { Placement::After };
                self.plan_move(&MoveParams { dir, anchor: self.dir(other), placement })
            }
            "vdd.indent" => {
                let Some(prev) = self.sibling(id, -1) else {
                    return none(
                        "only a fragment with a previous sibling can be indented",
                        "nur ein Fragment mit vorherigem Geschwister lässt sich einrücken",
                    );
                };
                self.plan_move(&MoveParams { dir, anchor: self.dir(prev), placement: Placement::LastChild })
            }
            "vdd.outdent" => {
                let parent = self.ws.get(id).parent.filter(|p| self.ws.get(*p).parent.is_some());
                let Some(parent) = parent else {
                    return none("the fragment is already on the top level", "das Fragment steht bereits auf der obersten Ebene");
                };
                self.plan_move(&MoveParams { dir, anchor: self.dir(parent), placement: Placement::After })
            }
            "vdd.delete" => {
                let impact = self.delete_impact(&DirParams { dir: dir.clone() })?;
                let resolution = match a.links.as_deref() {
                    _ if impact.links.is_empty() => Resolution::Break,
                    Some("remove") => Resolution::Remove,
                    Some("break") => Resolution::Break,
                    _ => {
                        return Err(if self.de() {
                            format!(
                                "{} Links zeigen in den gelöschten Teil – „remove“ entfernt sie (Linktext bleibt), „break“ lässt sie unaufgelöst",
                                impact.links.len()
                            )
                        } else {
                            format!(
                                "{} links point into the deleted part – 'remove' removes them (the text stays), 'break' leaves them unresolved",
                                impact.links.len()
                            )
                        })
                    }
                };
                let resolutions = impact
                    .links
                    .iter()
                    .map(|l| LinkResolution { id: l.id.clone(), resolution: resolution.clone() })
                    .collect();
                self.plan_delete(&DeleteParams { dir, resolutions })
            }
            "vdd.merge" => self.plan_merge(&MergeParams { dir, resolutions: None }),
            "vdd.split" => {
                let (first, second) = self.split_parts(id, a.line)?;
                self.plan_split(&SplitParams { dir, first, second, relate: false })
            }
            "vdd.widenIds" => self.plan_widen_ids(&DirParams { dir }),
            "vdd.swapIds" => {
                let up = a.direction.as_deref() != Some("down");
                let Some(other) = self.sibling(id, if up { -1 } else { 1 }) else {
                    return none("there is no neighbouring ID to swap with", "es gibt keine benachbarte ID zum Tauschen");
                };
                let other = self.dir(other);
                let impact = self.swap_impact(&SwapParams { dir: dir.clone(), other: other.clone() })?;
                let mentions = match a.mentions.as_deref() {
                    Some("replace") => impact.mentions.into_iter().map(|m| m.mention).collect(),
                    Some("keep") => Vec::new(),
                    _ => return Err(self.swap_preview(&impact)),
                };
                self.plan_swap_ids(&SwapPlanParams { dir, other, mentions })
            }
            _ => Err(format!("{}: {command}", self.tr("unknown command", "unbekannter Befehl"))),
        }
    }

    /// The preview of a swap as a message (STR-016): Vim shows it, then the
    /// user decides with `replace` or `keep`.
    fn swap_preview(&self, i: &crate::swap_req::SwapImpactView) -> String {
        let mut s = if self.de() {
            format!(
                "{} ↔ {}: {} Links bleiben gültig und zeigen danach die getauschte ID; {} Erwähnungen im Klartext",
                i.id_a,
                i.id_b,
                i.links.len(),
                i.mentions.len()
            )
        } else {
            format!("{} ↔ {}: {} links stay valid and show the swapped ID; {} plain-text mentions", i.id_a, i.id_b, i.links.len(), i.mentions.len())
        };
        for m in i.mentions.iter().take(10) {
            let file = m.mention.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let place = m.alias_path.clone().unwrap_or_else(|| m.place.clone());
            s.push_str(&format!("\n  {place} ({file}:{}): {} → {}  {}", m.mention.line, m.mention.old, m.mention.new, m.mention.text.trim()));
        }
        if i.mentions.len() > 10 {
            s.push_str(&format!("\n  … {}", i.mentions.len() - 10));
        }
        s.push_str(&self.tr(
            "\n'replace' changes the mentions too, 'keep' leaves them; documents not loaded here are not checked.",
            "\n„replace“ ändert die Erwähnungen mit, „keep“ lässt sie; nicht geladene Dokumente werden nicht geprüft.",
        ));
        s
    }

    /// Text of the Markdown file before and from `line`.
    fn split_parts(&self, id: FragmentId, line: Option<u32>) -> Result<(String, String), String> {
        let f = self.ws.get(id);
        let file = match (&f.content, &f.content_file) {
            (Content::Markdown, Some(file)) => f.dir.join(file),
            _ => return Err(self.tr("only Markdown texts can be split", "nur Markdown-Texte lassen sich teilen")),
        };
        let text = self.file_text(&file).unwrap_or_default();
        let lines: Vec<&str> = text.split('\n').collect();
        let at = line.unwrap_or(0) as usize;
        let first = lines[..at.min(lines.len())].join("\n");
        let second = lines[at.min(lines.len())..].join("\n");
        if first.trim().is_empty() || second.trim().is_empty() {
            return Err(self.tr(
                "place the cursor in text.md on the line where the second part begins",
                "die Schreibmarke in text.md auf die Zeile setzen, mit der der zweite Teil beginnt",
            ));
        }
        Ok((first, second))
    }

    /// Structure operations offered at a position (refactor code actions).
    /// Only commands that need no further input; the others are commands of
    /// the editor configuration (`:VddSection`, …).
    pub fn structure_actions(&self, path: &Path, line: u32) -> Vec<lsp::CodeActionOrCommand> {
        let Ok(uri) = Url::from_file_path(path) else { return Vec::new() };
        let Ok(id) = self.command_fragment(Some(&uri)) else { return Vec::new() };
        let f = self.ws.get(id);
        let has_parent = f.parent.is_some();
        let grandparent = f.parent.map(|p| self.ws.get(p).parent.is_some()).unwrap_or(false);
        let prev = self.sibling(id, -1).is_some();
        let next = self.sibling(id, 1).is_some();
        let name = f.alias.clone();
        let mut out = Vec::new();
        let mut add = |kind: &'static str, title: String, command: &str, args: serde_json::Value| {
            out.push(lsp::CodeActionOrCommand::CodeAction(lsp::CodeAction {
                title: title.clone(),
                kind: Some(lsp::CodeActionKind::new(kind)),
                command: Some(lsp::Command { title, command: command.into(), arguments: Some(vec![args]) }),
                ..Default::default()
            }));
        };
        let args = serde_json::json!({ "uri": uri });
        // Numbered IDs (DocDir sorts by name): swap instead of move (STR-016).
        let swap_with = |delta: i32| self.sibling(id, delta).filter(|o| vdd_core::swap::check_swap(&self.ws, id, *o).is_ok());
        let (swap_prev, swap_next) = (swap_with(-1), swap_with(1));
        for (other, dir) in [(swap_prev, "up"), (swap_next, "down")] {
            if let Some(o) = other {
                let on = self.ws.get(o).alias.clone();
                add(
                    "refactor.move",
                    self.tr(&format!("Swap IDs of '{name}' and '{on}' (preview)"), &format!("IDs von „{name}“ und „{on}“ tauschen (Vorschau)")),
                    "vdd.swapIds",
                    serde_json::json!({ "uri": uri, "direction": dir }),
                );
            }
        }
        if prev && swap_prev.is_none() {
            add("refactor.move", self.tr(&format!("Move '{name}' up"), &format!("„{name}“ nach oben verschieben")), "vdd.moveUp", args.clone());
        }
        if next && swap_next.is_none() {
            add("refactor.move", self.tr(&format!("Move '{name}' down"), &format!("„{name}“ nach unten verschieben")), "vdd.moveDown", args.clone());
        }
        if prev {
            add("refactor.move", self.tr(&format!("Indent '{name}'"), &format!("„{name}“ einrücken")), "vdd.indent", args.clone());
        }
        if grandparent {
            add("refactor.move", self.tr(&format!("Outdent '{name}'"), &format!("„{name}“ ausrücken")), "vdd.outdent", args.clone());
        }
        // Fragment types that need no title (SCH-009); sections: `:VddNew Typ Titel`.
        if has_parent {
            for t in self.fragment_types(&f.dir).iter().filter(|t| t.kind != "section") {
                add(
                    "refactor",
                    self.tr(&format!("New '{}' after '{name}'", t.name), &format!("Neu nach „{name}“: {}", t.name)),
                    "vdd.insertTyped",
                    serde_json::json!({ "uri": uri, "type": t.name }),
                );
            }
        }
        let is_text = matches!(f.content, Content::Markdown) && f.content_file.as_deref().map(|c| f.dir.join(c)) == Some(path.to_path_buf());
        if is_text && self.split_parts(id, Some(line)).is_ok() {
            add(
                "refactor.extract",
                self.tr(&format!("Split '{name}' at line {}", line + 1), &format!("„{name}“ ab Zeile {} teilen", line + 1)),
                "vdd.split",
                serde_json::json!({ "uri": uri, "line": line }),
            );
        }
        if next {
            add(
                "refactor.inline",
                self.tr(&format!("Merge '{name}' with the following fragment"), &format!("„{name}“ mit dem folgenden Fragment zusammenführen")),
                "vdd.merge",
                args.clone(),
            );
        }
        if has_parent {
            let impact = self.delete_impact(&DirParams { dir: f.dir.clone() }).map(|i| i.links.len()).unwrap_or(0);
            if impact == 0 {
                add("refactor", self.tr(&format!("Delete '{name}'"), &format!("„{name}“ löschen")), "vdd.delete", args.clone());
            } else {
                add(
                    "refactor",
                    self.tr(
                        &format!("Delete '{name}' and remove {impact} links to it (link text stays)"),
                        &format!("„{name}“ löschen und {impact} Links darauf entfernen (Linktext bleibt)"),
                    ),
                    "vdd.delete",
                    serde_json::json!({ "uri": uri, "links": "remove" }),
                );
                add(
                    "refactor",
                    self.tr(
                        &format!("Delete '{name}', {impact} links to it stay unresolved"),
                        &format!("„{name}“ löschen, {impact} Links darauf bleiben unaufgelöst"),
                    ),
                    "vdd.delete",
                    serde_json::json!({ "uri": uri, "links": "break" }),
                );
            }
        }
        out
    }

    /// A plan as `WorkspaceEdit` in the order edits, renames, creates,
    /// deletes, lineage (as the editor hosts execute plans).
    pub fn plan_to_edit(&self, plan: &Plan) -> Result<lsp::WorkspaceEdit, String> {
        use lsp::{DocumentChangeOperation as Op, ResourceOp};
        let url = |p: &Path| Url::from_file_path(p).map_err(|_| format!("invalid path: {}", p.display()));
        let text_edit = |uri: Url, edits: Vec<lsp::TextEdit>| {
            Op::Edit(lsp::TextDocumentEdit {
                text_document: lsp::OptionalVersionedTextDocumentIdentifier { uri, version: None },
                edits: edits.into_iter().map(lsp::OneOf::Left).collect(),
            })
        };
        let mut ops: Vec<Op> = Vec::new();
        // Edits of one file go into one TextDocumentEdit (positions of the original text).
        let mut i = 0;
        while i < plan.edits.len() {
            let path = &plan.edits[i].path;
            let mut edits = Vec::new();
            while i < plan.edits.len() && &plan.edits[i].path == path {
                let e = &plan.edits[i];
                edits.push(lsp::TextEdit {
                    range: lsp::Range::new(
                        lsp::Position::new(e.start.line, e.start.col_utf16),
                        lsp::Position::new(e.end.line, e.end.col_utf16),
                    ),
                    new_text: e.new_text.clone(),
                });
                i += 1;
            }
            ops.push(text_edit(url(path)?, edits));
        }
        for (from, to) in &plan.renames {
            ops.push(Op::Op(ResourceOp::Rename(lsp::RenameFile {
                old_uri: url(from)?,
                new_uri: url(to)?,
                options: None,
                annotation_id: None,
            })));
        }
        for c in &plan.creates {
            let Some(text) = &c.text else {
                return Err(self.tr(
                    "binary files cannot be created through the language server",
                    "Binärdateien lassen sich über den Language Server nicht anlegen",
                ));
            };
            let uri = url(&c.path)?;
            ops.push(Op::Op(ResourceOp::Create(lsp::CreateFile { uri: uri.clone(), options: None, annotation_id: None })));
            if !text.is_empty() {
                ops.push(text_edit(uri, vec![lsp::TextEdit { range: whole_empty_file(), new_text: text.clone() }]));
            }
        }
        for d in &plan.deletes {
            ops.push(Op::Op(ResourceOp::Delete(lsp::DeleteFile {
                uri: url(d)?,
                options: Some(lsp::DeleteFileOptions {
                    recursive: Some(true),
                    ignore_if_not_exists: Some(true),
                    annotation_id: None,
                }),
            })));
        }
        if let (Some(file), false) = (&plan.lineage_file, plan.lineage.is_empty()) {
            let uri = url(file)?;
            let mut lines = plan.lineage.join("\n");
            lines.push('\n');
            let end = match std::fs::read_to_string(file) {
                Ok(old) => {
                    if !old.is_empty() && !old.ends_with('\n') {
                        lines.insert(0, '\n');
                    }
                    let last = old.rsplit('\n').next().unwrap_or("");
                    lsp::Position::new(old.split('\n').count() as u32 - 1, utf16_len(last))
                }
                Err(_) => {
                    ops.push(Op::Op(ResourceOp::Create(lsp::CreateFile { uri: uri.clone(), options: None, annotation_id: None })));
                    lsp::Position::new(0, 0)
                }
            };
            // Up to the line after the end: Neovim then drops its own final empty line.
            let range = lsp::Range::new(end, lsp::Position::new(end.line + 1, 0));
            ops.push(text_edit(uri, vec![lsp::TextEdit { range, new_text: lines }]));
        }
        Ok(lsp::WorkspaceEdit { document_changes: Some(lsp::DocumentChanges::Operations(ops)), ..Default::default() })
    }

    /// File to open after a command: the content file of the focused fragment.
    pub fn focus_file(&self, dir: &Path) -> PathBuf {
        for name in ["text.md", "text.txt", "text.csv", "meta.yaml", "name.txt"] {
            let p = dir.join(name);
            if p.is_file() {
                return p;
            }
        }
        dir.join("name.txt")
    }
}

/// Range of a new, empty file for inserting its text. It reaches the line
/// after the end (clients clamp it): Neovim keeps an empty last line for an
/// insertion at 0:0 and would write the text with one newline too many.
fn whole_empty_file() -> lsp::Range {
    lsp::Range::new(lsp::Position::new(0, 0), lsp::Position::new(1, 0))
}
