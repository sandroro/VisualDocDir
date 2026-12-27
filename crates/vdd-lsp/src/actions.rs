//! Quick fixes for DocDir diagnostics (CHK-003).

use std::collections::HashMap;
use std::path::Path;

use lsp_types as lsp;
use lsp_types::Url;
use vdd_core::{new_urn, FragmentId};

use crate::meta::meta_key_of_line;
use crate::state::{pos, utf16_len, utf16_to_byte, State};

impl State {
    /// Code actions for the diagnostics the client sends along.
    pub fn code_actions(&self, path: &Path, diagnostics: &[lsp::Diagnostic]) -> Vec<lsp::CodeAction> {
        let mut out = Vec::new();
        let Some(id) = self.ws.fragment_of_file(path) else { return out };
        for d in diagnostics {
            let Some(lsp::NumberOrString::String(code)) = &d.code else { continue };
            match code.as_str() {
                "name-missing" => out.extend(self.fix_create_name(id, d)),
                "name-duplicate" => out.extend(self.fix_new_name(id, d)),
                "content-missing" => out.extend(self.fix_create_text(id, d)),
                "meta-invalid-value" => out.extend(self.fix_meta_value(path, d)),
                "meta-namespace-undeclared" => out.extend(self.fix_declare_namespace(id, d)),
                "rev-outdated" => out.extend(self.fix_revision(path, d)),
                "link-unresolved" | "relation-unresolved" | "reference-unresolved" => out.extend(self.fix_successor(path, d)),
                "alias-sibling-duplicate" | "alias-article-duplicate" => out.extend(self.fix_alias(id, d)),
                "alias-style" => out.extend(self.fix_alias_style(id, d)),
                "alias-scope-container" => out.extend(self.fix_drop_alias_scope(id, d)),
                "csv-columns" | "csv-caption" | "csv-separator" | "table-pipe" | "list-joined" | "table-joined" | "list-indent" | "html-unknown" => out.extend(self.fix_text(id, d, code)),
                "document-unregistered" => out.extend(self.fix_register_document(id, d)),
                c if vdd_core::inspect::RULES.contains(&c) => out.extend(self.fix_suggestion(id, d, c)),
                _ => {}
            }
        }
        out
    }

    /// Links a plain ID; hides the hint here or in the project (CHK-007).
    fn fix_suggestion(&self, id: FragmentId, d: &lsp::Diagnostic, code: &str) -> Vec<lsp::CodeAction> {
        use vdd_core::inspect::{plan_link_ids, plan_switch_off};
        let mut out = Vec::new();
        let mut add = |title: String, preferred: bool, plan: Result<vdd_core::structure::Plan, String>| {
            let Some(edit) = plan.ok().and_then(|p| self.plan_to_edit(&p).ok()) else { return };
            out.push(lsp::CodeAction { is_preferred: Some(preferred), ..quick_fix(title, d, edit) });
        };
        if let (true, Some(text)) = (code == "id-unlinked", self.ws.get(id).text.as_deref()) {
            let line = text.split('\n').take(d.range.start.line as usize).map(|l| l.len() + 1).sum::<usize>();
            let at = line + text.get(line..).map_or(0, |l| utf16_to_byte(l, d.range.start.character));
            add(self.t("Turn the ID into a link", "ID verlinken"), true, plan_link_ids(&self.ws, id, Some(at)));
        }
        add(self.t("Hide this hint here", "Hinweis hier ausblenden"), false, plan_switch_off(&self.ws, id, code, false));
        add(self.t("Switch the rule off for the project", "Regel im Projekt abschalten"), false, plan_switch_off(&self.ws, id, code, true));
        out
    }

    /// Repairs the known problem at the diagnostic, and all of the same kind
    /// in the file (CHK-004, CHK-006).
    fn fix_text(&self, id: FragmentId, d: &lsp::Diagnostic, code: &str) -> Vec<lsp::CodeAction> {
        let f = self.ws.get(id);
        let Some(file) = f.content_file.as_ref().map(|n| f.dir.join(n)) else { return Vec::new() };
        if f.generated || f.yaml_source.is_some() {
            return Vec::new();
        }
        let Some(old) = self.file_text(&file) else { return Vec::new() };
        let action = |title: String, new: Option<String>| Some(quick_fix(title, d, replace_all(&file, &old, &new?)?));
        if code.starts_with("csv-") || code == "table-pipe" {
            let new = vdd_core::text_check::repair_where(&f.content, &old, |p| p.code.starts_with("csv-") || p.code.starts_with("table-"));
            return action(self.t("Repair the tables of this file", "Tabellen in dieser Datei reparieren"), new).into_iter().collect();
        }
        let title = match code {
            "list-indent" => self.t("Indent the sub-items", "Unterpunkte einrücken"),
            "html-unknown" => self.t("Write it as text (&lt;)", "Als Text schreiben (&lt;)"),
            _ => self.t("Insert a blank line before it", "Leerzeile davor einfügen"),
        };
        let here = |byte: usize| {
            let line = old[..byte].rfind('\n').map_or(0, |i| i + 1);
            pos(old[..line].matches('\n').count() as u32, utf16_len(&old[line..byte]))
        };
        let same = |p: &vdd_core::text_check::TextProblem| p.code == code;
        let one = vdd_core::text_check::repair_where(&f.content, &old, |p| same(p) && here(p.start) == d.range.start);
        let all = vdd_core::text_check::repair_where(&f.content, &old, same);
        let more = one != all;
        let mut out: Vec<_> = action(title.clone(), one).into_iter().collect();
        if more {
            out.extend(action(format!("{title} – {}", self.t("everywhere in this file", "überall in dieser Datei")), all));
        }
        out
    }

    /// Registers a document copied into a collection in its `flake.nix` (STR-017).
    fn fix_register_document(&self, id: FragmentId, d: &lsp::Diagnostic) -> Option<lsp::CodeAction> {
        let article = self.ws.article_of(id)?;
        let plan = vdd_core::ops::plan_register_document(&self.ws, article).ok()?;
        Some(quick_fix(
            self.t("Register the document in the collection (flake.nix)", "Dokument in der Collection eintragen (flake.nix)"),
            d,
            self.plan_to_edit(&plan).ok()?,
        ))
    }

    fn t(&self, en: &str, de: &str) -> String {
        if self.de() { de } else { en }.to_string()
    }

    fn fix_create_name(&self, id: FragmentId, d: &lsp::Diagnostic) -> Option<lsp::CodeAction> {
        let file = self.ws.get(id).dir.join("name.txt");
        Some(quick_fix(
            self.t("Create name.txt with a new URN", "name.txt mit neuer URN anlegen"),
            d,
            create_file(&file, &format!("{}\n", new_urn()))?,
        ))
    }

    fn fix_new_name(&self, id: FragmentId, d: &lsp::Diagnostic) -> Option<lsp::CodeAction> {
        let f = self.ws.get(id);
        let file = f.dir.join("name.txt");
        let old = self.file_text(&file)?;
        let incoming = f.urn.as_deref().map(|u| self.ws.incoming(u).len()).unwrap_or(0);
        let mut title = self.t("Assign a new URN to this fragment", "Diesem Fragment eine neue URN geben");
        if incoming > 0 {
            title.push_str(&self.t(
                &format!(" (existing {incoming} links keep pointing to the old URN)"),
                &format!(" (bestehende {incoming} Links zeigen weiter auf die alte URN)"),
            ));
        }
        Some(quick_fix(title, d, replace_all(&file, &old, &format!("{}\n", new_urn()))?))
    }

    fn fix_create_text(&self, id: FragmentId, d: &lsp::Diagnostic) -> Option<lsp::CodeAction> {
        let f = self.ws.get(id);
        let file = f.dir.join("text.md");
        Some(quick_fix(
            self.t("Create text.md with a heading", "text.md mit Überschrift anlegen"),
            d,
            create_file(&file, &format!("# {}\n", f.alias))?,
        ))
    }

    /// One action per allowed value of the field.
    fn fix_meta_value(&self, path: &Path, d: &lsp::Diagnostic) -> Vec<lsp::CodeAction> {
        let Some(text) = self.file_text(path) else { return Vec::new() };
        let Some(line) = text.split('\n').nth(d.range.start.line as usize) else { return Vec::new() };
        let Some((key, value_start)) = meta_key_of_line(line) else { return Vec::new() };
        let Some(def) = self.schema.fields.get(key) else { return Vec::new() };
        let value_end = match line.find(" #") {
            Some(i) if i >= value_start => i,
            _ => line.trim_end().len(),
        };
        let range = lsp::Range::new(
            pos(d.range.start.line, utf16_len(&line[..value_start])),
            pos(d.range.start.line, utf16_len(&line[..value_end.max(value_start)])),
        );
        let Ok(uri) = Url::from_file_path(path) else { return Vec::new() };
        def.values
            .iter()
            .map(|v| {
                quick_fix(
                    self.t(&format!("Change to '{v}'"), &format!("In '{v}' ändern")),
                    d,
                    edit(uri.clone(), vec![lsp::TextEdit { range, new_text: v.clone() }]),
                )
            })
            .collect()
    }

    /// Sets `rev=` of the link to the target's current revision.
    fn fix_revision(&self, path: &Path, d: &lsp::Diagnostic) -> Option<lsp::CodeAction> {
        let r = self.link_at(path, d.range.start)?;
        let l = self.ws.link(r);
        let current = self.revisions.get(&l.uri.urn, &l.uri.record)?;
        let pinned = l.uri.rev()?;
        let new_text = l.raw.replace(&format!("rev={pinned}"), &format!("rev={current}"));
        let range = lsp::Range::new(d.range.start, d.range.end);
        Some(quick_fix(
            self.t("Update revision to the current state", "Revision auf aktuellen Stand setzen"),
            d,
            edit(Url::from_file_path(path).ok()?, vec![lsp::TextEdit { range, new_text }]),
        ))
    }

    /// Points a broken link to a successor from the lineage log (LIN-003).
    fn fix_successor(&self, path: &Path, d: &lsp::Diagnostic) -> Vec<lsp::CodeAction> {
        let Some(r) = self.link_at(path, d.range.start) else { return Vec::new() };
        let l = self.ws.link(r);
        let mut successors: Vec<String> = Vec::new();
        for log in self.lineage_logs() {
            for s in vdd_core::ops::lineage_successors(&log).remove(&l.uri.urn).unwrap_or_default() {
                if !successors.contains(&s) {
                    successors.push(s);
                }
            }
        }
        let Ok(uri) = Url::from_file_path(path) else { return Vec::new() };
        successors
            .iter()
            .filter_map(|s| {
                let target = *self.ws.by_urn(s).first()?;
                let name = vdd_core::naming::qualified_name(&self.ws, target, Some(r.from));
                let new_text = l.raw.replacen(&l.uri.urn, s, 1);
                Some(quick_fix(
                    self.t(&format!("Point to successor '{name}'"), &format!("Auf Nachfolger „{name}“ umhängen")),
                    d,
                    edit(uri.clone(), vec![lsp::TextEdit { range: d.range, new_text }]),
                ))
            })
            .collect()
    }

    /// Renames a fragment with a duplicate alias (CHK-003): `alias.txt` is
    /// edited, a directory is renamed by the client with `git mv`.
    fn fix_alias(&self, id: FragmentId, d: &lsp::Diagnostic) -> Option<lsp::CodeAction> {
        let f = self.ws.get(id);
        let article = self.ws.article_of(id).unwrap_or(f.root);
        let taken: std::collections::HashSet<String> = self.ws.walk(article).iter().map(|x| self.ws.get(*x).alias.to_lowercase()).collect();
        let alias = (2..).map(|i| format!("{}{i}", f.alias)).find(|a| !taken.contains(&a.to_lowercase()))?;
        let title = self.t(&format!("Rename to '{alias}'"), &format!("In „{alias}“ umbenennen"));
        if f.alias_from_file {
            let file = f.dir.join("alias.txt");
            let old = self.file_text(&file)?;
            return Some(quick_fix(title, d, replace_all(&file, &old, &format!("{alias}\n"))?));
        }
        let name = match f.dir_name.split_once('_') {
            Some((p, _)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => format!("{p}_{alias}"),
            _ => alias.clone(),
        };
        let name = if f.alias_article_scope { format!("{name}!") } else { name };
        Some(lsp::CodeAction {
            title: title.clone(),
            kind: Some(lsp::CodeActionKind::QUICKFIX),
            diagnostics: Some(vec![d.clone()]),
            command: Some(lsp::Command {
                title,
                command: "visualdocdir.renameFragment".into(),
                arguments: Some(vec![serde_json::json!(f.dir), serde_json::json!(f.dir.with_file_name(name))]),
            }),
            ..Default::default()
        })
    }

    /// Removes the `!` of a container (`alias-scope-container`): from
    /// `alias.txt`, else from the directory name (rename with `git mv`).
    /// Offered only when the alias stays unique among the siblings.
    fn fix_drop_alias_scope(&self, id: FragmentId, d: &lsp::Diagnostic) -> Option<lsp::CodeAction> {
        let f = self.ws.get(id);
        if self.ws.get(f.parent?).children.iter().any(|c| *c != id && self.ws.get(*c).alias == f.alias) {
            return None;
        }
        let title = self.t("Remove '!' (section number as link label)", "„!“ entfernen (Abschnittsnummer als Link-Beschriftung)");
        if f.alias_from_file {
            let file = f.dir.join("alias.txt");
            let old = self.file_text(&file)?;
            return Some(quick_fix(title, d, replace_all(&file, &old, &format!("{}\n", f.alias))?));
        }
        let name = f.dir_name.strip_suffix('!')?;
        Some(lsp::CodeAction {
            title: title.clone(),
            kind: Some(lsp::CodeActionKind::QUICKFIX),
            diagnostics: Some(vec![d.clone()]),
            is_preferred: Some(true),
            command: Some(lsp::Command {
                title,
                command: "visualdocdir.renameFragment".into(),
                arguments: Some(vec![serde_json::json!(f.dir), serde_json::json!(f.dir.with_file_name(name))]),
            }),
            ..Default::default()
        })
    }

    /// Renames a fragment to the naming style of its document (STR-013), with `git mv`.
    fn fix_alias_style(&self, id: FragmentId, d: &lsp::Diagnostic) -> Option<lsp::CodeAction> {
        let f = self.ws.get(id);
        let style = vdd_core::alias_style::style_of(&self.ws, self.ws.article_of(id)?)?;
        let taken: std::collections::HashSet<String> =
            self.ws.get(f.parent?).children.iter().filter(|c| **c != id).map(|c| self.ws.get(*c).alias.clone()).collect();
        let name = vdd_core::alias_style::restyled_name(&self.ws, id, style, &taken)?;
        let title = self.t(&format!("Rename to '{name}'"), &format!("In „{name}“ umbenennen"));
        Some(lsp::CodeAction {
            title: title.clone(),
            kind: Some(lsp::CodeActionKind::QUICKFIX),
            diagnostics: Some(vec![d.clone()]),
            command: Some(lsp::Command {
                title,
                command: "visualdocdir.renameFragment".into(),
                arguments: Some(vec![serde_json::json!(f.dir), serde_json::json!(f.dir.with_file_name(name))]),
            }),
            ..Default::default()
        })
    }

    /// Adds `echo 'xmlns:<p>="<uri>"'` to the article's `default.xml.attrs.do`.
    fn fix_declare_namespace(&self, id: FragmentId, d: &lsp::Diagnostic) -> Option<lsp::CodeAction> {
        let prefix = d.message.split('\'').nth(1)?;
        let uri = self.schema.namespaces.get(prefix)?;
        let article = self.ws.article_of(id).unwrap_or(self.ws.get(id).root);
        let file = self.ws.get(article).dir.join("default.xml.attrs.do");
        let line = format!("echo 'xmlns:{prefix}=\"{uri}\"'\n");
        let title = self.t(
            &format!("Declare namespace '{prefix}' in the document"),
            &format!("Namensraum '{prefix}' im Dokument deklarieren"),
        );
        let change = match self.file_text(&file) {
            Some(old) => {
                let lines = old.split('\n').count() as u32;
                let last = old.split('\n').next_back().unwrap_or("");
                let prefix_nl = if old.is_empty() || old.ends_with('\n') { "" } else { "\n" };
                edit(
                    Url::from_file_path(&file).ok()?,
                    vec![lsp::TextEdit {
                        range: lsp::Range::new(pos(lines - 1, utf16_len(last)), pos(lines - 1, utf16_len(last))),
                        new_text: format!("{prefix_nl}{line}"),
                    }],
                )
            }
            None => create_file(&file, &line)?,
        };
        Some(quick_fix(title, d, change))
    }
}

fn quick_fix(title: String, d: &lsp::Diagnostic, edit: lsp::WorkspaceEdit) -> lsp::CodeAction {
    lsp::CodeAction {
        title,
        kind: Some(lsp::CodeActionKind::QUICKFIX),
        diagnostics: Some(vec![d.clone()]),
        edit: Some(edit),
        is_preferred: Some(true),
        ..Default::default()
    }
}

fn edit(uri: Url, edits: Vec<lsp::TextEdit>) -> lsp::WorkspaceEdit {
    lsp::WorkspaceEdit { changes: Some(HashMap::from([(uri, edits)])), ..Default::default() }
}

/// Creates `file` with `content`.
fn create_file(file: &Path, content: &str) -> Option<lsp::WorkspaceEdit> {
    let uri = Url::from_file_path(file).ok()?;
    Some(lsp::WorkspaceEdit {
        document_changes: Some(lsp::DocumentChanges::Operations(vec![
            lsp::DocumentChangeOperation::Op(lsp::ResourceOp::Create(lsp::CreateFile {
                uri: uri.clone(),
                options: Some(lsp::CreateFileOptions { overwrite: Some(false), ignore_if_exists: Some(true) }),
                annotation_id: None,
            })),
            lsp::DocumentChangeOperation::Edit(lsp::TextDocumentEdit {
                text_document: lsp::OptionalVersionedTextDocumentIdentifier { uri, version: None },
                edits: vec![lsp::OneOf::Left(lsp::TextEdit {
                    range: lsp::Range::default(),
                    new_text: content.to_string(),
                })],
            }),
        ])),
        ..Default::default()
    })
}

/// Replaces the whole content `old` of `file` by `new`.
fn replace_all(file: &Path, old: &str, new: &str) -> Option<lsp::WorkspaceEdit> {
    let lines = old.split('\n').count() as u32;
    let last = old.split('\n').next_back().unwrap_or("");
    let range = lsp::Range::new(pos(0, 0), pos(lines - 1, utf16_len(last)));
    Some(edit(Url::from_file_path(file).ok()?, vec![lsp::TextEdit { range, new_text: new.to_string() }]))
}
