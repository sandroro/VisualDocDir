//! Suggestions: what is valid but could be better (CHK-007), like the
//! inspections of an IDE. Fixed rules, evaluated locally; every hint
//! (`Severity::Info`) can be switched off for the project or for one
//! fragment in `.vdd/config.json`:
//!
//! ```json
//! {"checks": {"off": ["caption-missing"], "ignore": {"id-unlinked": ["urn:uuid:…"]}, "maxWords": 600}}
//! ```
//!
//! dd:urn:uuid:e3d14d19-01c0-4bda-8252-8c56e573eb3b?rel=implement

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::config::{repo_root, CONFIG_DIR, CONFIG_FILE};
use crate::model::{Content, Fragment, FragmentId};
use crate::naming::{self, element_kind, ElementKind};
use crate::promote::ObjectKind;
use crate::structure::{edit, text_file, Plan, PlanResult};
use crate::workspace::Workspace;

/// Rules that can be switched off. Errors and warnings cannot.
pub const RULES: &[&str] = &["caption-missing", "id-unlinked", "requirement-incomplete", "object-inline", "text-long", "list-continues", "list-number"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub code: &'static str,
    pub message: String,
    /// Bytes in the content file, if the hint has a place there.
    pub range: Option<(usize, usize)>,
    /// Whether the editor offers a solution: [`plan_link_ids`], converting
    /// the object (STR-018) or splitting the text (STR-007).
    pub fix: bool,
}

// ---------------------------------------------------------------- switches

/// More words than this are suggested to be split: well over a page. In the
/// documents of DocDir and VisualDocDir about one text in a hundred has more.
const MAX_WORDS: usize = 600;

/// The rules in `.vdd/config.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Checks {
    off: BTreeSet<String>,
    ignore: BTreeMap<String, BTreeSet<String>>,
    max_words: usize,
}

impl Default for Checks {
    fn default() -> Self {
        Checks { off: BTreeSet::new(), ignore: BTreeMap::new(), max_words: MAX_WORDS }
    }
}

/// The switches of the repositories in question, read once each.
#[derive(Debug, Default)]
pub struct Switches {
    /// By directory of the WorkingDir.
    roots: HashMap<PathBuf, Checks>,
}

impl Switches {
    pub fn allows(&mut self, ws: &Workspace, id: FragmentId, code: &str) -> bool {
        let checks = self.checks(ws, id);
        let ignored = |urn: &String| checks.ignore.get(code).is_some_and(|i| i.contains(urn));
        !checks.off.contains(code) && !ws.get(id).urn.as_ref().is_some_and(ignored)
    }

    fn checks(&mut self, ws: &Workspace, id: FragmentId) -> &Checks {
        let mut top = id;
        while let Some(p) = ws.get(top).parent {
            top = p;
        }
        self.roots.entry(ws.get(top).dir.clone()).or_insert_with_key(|dir| {
            repo_root(dir)
                .and_then(|r| fs::read_to_string(r.join(CONFIG_DIR).join(CONFIG_FILE)).ok())
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|v| serde_json::from_value(v.get("checks")?.clone()).ok())
                .unwrap_or_default()
        })
    }
}

/// Switches the rule `code` off: for the fragment `id`, or for the project.
pub fn plan_switch_off(ws: &Workspace, id: FragmentId, code: &str, project: bool) -> PlanResult<Plan> {
    if !RULES.contains(&code) {
        return Err(format!("this rule cannot be switched off: {code}"));
    }
    let f = ws.get(id);
    let repo = repo_root(&f.dir).ok_or("the document is not in a Git repository")?;
    let path = repo.join(CONFIG_DIR).join(CONFIG_FILE);
    let mut config: serde_json::Value = match fs::read_to_string(&path) {
        Ok(t) => serde_json::from_str(&t).map_err(|_| format!("not valid JSON: {}", path.display()))?,
        Err(_) => serde_json::json!({}),
    };
    let invalid = || format!("not valid JSON: {}", path.display());
    let checks = config.as_object_mut().ok_or_else(invalid)?.entry("checks").or_insert_with(|| serde_json::json!({}));
    let checks = checks.as_object_mut().ok_or_else(invalid)?;
    let (list, value) = if project {
        (checks.entry("off"), code)
    } else {
        let ignore = checks.entry("ignore").or_insert_with(|| serde_json::json!({}));
        (ignore.as_object_mut().ok_or_else(invalid)?.entry(code), f.urn.as_deref().ok_or("the fragment has no name.txt")?)
    };
    let list = list.or_insert_with(|| serde_json::json!([])).as_array_mut().ok_or_else(invalid)?;
    if !list.iter().any(|v| v == value) {
        list.push(value.into());
    }
    let mut plan = Plan::default();
    plan.creates.push(text_file(path, serde_json::to_string_pretty(&config).map_err(|e| e.to_string())? + "\n"));
    plan.focus = Some(f.dir.clone());
    Ok(plan)
}

// ------------------------------------------------------------------- rules

/// What the rules need to know about the whole workspace.
pub struct Inspector<'a> {
    ws: &'a Workspace,
    de: bool,
    /// Numbered IDs (`STR-001`) and the fragments with this name.
    ids: HashMap<&'a str, Vec<FragmentId>>,
    /// Articles whose requirements have a status.
    status: HashSet<FragmentId>,
    switches: Switches,
}

impl<'a> Inspector<'a> {
    pub fn new(ws: &'a Workspace, de: bool) -> Self {
        let mut ids: HashMap<&str, Vec<FragmentId>> = HashMap::new();
        let mut status = HashSet::new();
        for f in &ws.fragments {
            if f.urn.is_some() && id_regex().find(&f.alias).is_some_and(|m| m.len() == f.alias.len()) {
                ids.entry(&f.alias).or_default().push(f.id);
            }
            if is_requirement(f) && has_status(f) {
                status.extend(ws.article_of(f.id));
            }
        }
        Inspector { ws, de, ids, status, switches: Switches::default() }
    }

    pub fn allows(&mut self, id: FragmentId, code: &str) -> bool {
        self.switches.allows(self.ws, id, code)
    }

    /// Suggestions for a fragment, without those switched off.
    pub fn suggestions(&mut self, id: FragmentId) -> Vec<Suggestion> {
        let f = self.ws.get(id);
        if f.generated || f.symlink || self.ws.is_external(id) {
            return Vec::new();
        }
        let mut out: Vec<Suggestion> = self.caption(f).into_iter().chain(self.requirement(f)).collect();
        out.extend(self.unlinked(f).into_iter().map(|(start, end, target)| {
            let id = &self.ws.get(target).alias;
            Suggestion {
                code: "id-unlinked",
                message: self.tr(
                    format!("{id} is plain text: as a link it leads to “{}” and is checked", naming::display_name(self.ws.get(target))),
                    format!("{id} ist nur Text: Als Link führt es zu „{}“ und wird geprüft", naming::display_name(self.ws.get(target))),
                ),
                range: Some((start, end)),
                fix: f.yaml_source.is_none(),
            }
        }));
        out.extend(self.inline(f));
        let max = self.switches.checks(self.ws, id).max_words;
        out.extend(self.long(f, max));
        out.retain(|s| self.switches.allows(self.ws, id, s.code));
        out
    }

    fn tr(&self, en: String, de: String) -> String {
        if self.de { de } else { en }
    }

    /// Figures, tables, images and diagrams of their own without caption.
    /// Tables within a text are left out: there, many are mere layout.
    fn caption(&self, f: &Fragment) -> Option<Suggestion> {
        let text = f.text.as_deref().unwrap_or("");
        let captioned = |t: Option<String>| t.is_some_and(|t| !t.is_empty());
        let kind = element_kind(f);
        let missing = match (kind, &f.content) {
            (ElementKind::Figure, Content::Html) => !captioned(naming::html_caption(text)),
            (ElementKind::Table, Content::Html) => !captioned(naming::html_caption(text)),
            (ElementKind::Table, Content::Csv) => !captioned(naming::csv_caption(text)),
            (ElementKind::Image | ElementKind::Diagram, _) => {
                let mut parent = f.parent;
                loop {
                    let Some(p) = parent.map(|p| self.ws.get(p)) else { break true };
                    if element_kind(p) == ElementKind::Figure {
                        break false; // the hint is at the figure
                    }
                    parent = p.parent;
                }
            }
            _ => false,
        };
        missing.then(|| Suggestion {
            code: "caption-missing",
            message: if kind == ElementKind::Figure {
                self.tr("figure without caption".into(), "Abbildung ohne Beschriftung".into())
            } else {
                self.tr(
                    format!("{} without caption: DocDir gives it no number", kind.label("en").to_lowercase()),
                    format!("{} ohne Beschriftung: DocDir vergibt dafür keine Nummer", kind.label("de")),
                )
            },
            range: None,
            fix: false,
        })
    }

    /// First table, image or diagram within a text.
    fn inline(&self, f: &Fragment) -> Option<Suggestion> {
        let (start, end, kind) = crate::promote::first_inline(self.ws, f.id)?;
        let (en, de) = match kind {
            ObjectKind::Table => ("table", "Tabelle"),
            ObjectKind::Image => ("image", "Bild"),
            ObjectKind::Diagram => ("diagram", "Diagramm"),
        };
        Some(Suggestion {
            code: "object-inline",
            message: self.tr(
                format!("{en} within the text: as an element of its own it can have a caption, a number and links"),
                format!("{de} im Fließtext: Als eigenes Element sind Beschriftung, Nummer und Links darauf möglich"),
            ),
            range: Some((start, end)),
            fix: f.yaml_source.is_none(),
        })
    }

    fn long(&self, f: &Fragment, max: usize) -> Option<Suggestion> {
        let (Content::Markdown, Some(text)) = (&f.content, &f.text) else { return None };
        // Every word has at least one byte and a space.
        let words = if text.len() / 2 > max { crate::markdown_check::words(text) } else { 0 };
        (words > max).then(|| Suggestion {
            code: "text-long",
            message: self.tr(
                format!("long text ({words} words, more than {max}): in parts it can be linked and reviewed more precisely"),
                format!("Langer Text ({words} Wörter, mehr als {max}): In Teilen lässt er sich genauer verlinken und prüfen"),
            ),
            range: None,
            fix: f.yaml_source.is_none(),
        })
    }

    /// Requirements without title, or without status where others have one.
    fn requirement(&self, f: &Fragment) -> Option<Suggestion> {
        if !is_requirement(f) {
            return None;
        }
        let titled = f.meta_str("shortText").is_some_and(|s| !s.trim().is_empty())
            || matches!(f.content, Content::Markdown) && f.text.as_deref().and_then(naming::markdown_heading).is_some_and(|h| !h.is_empty());
        let status = has_status(f) || !self.ws.article_of(f.id).is_some_and(|a| self.status.contains(&a));
        let (en, de) = match (titled, status) {
            (true, true) => return None,
            (false, true) => ("short text (shortText)", "Kurztext (shortText)"),
            (true, false) => ("status", "Status"),
            (false, false) => ("short text (shortText) and status", "Kurztext (shortText) und Status"),
        };
        Some(Suggestion {
            code: "requirement-incomplete",
            message: self.tr(format!("requirement without {en}"), format!("Anforderung ohne {de}")),
            range: None,
            fix: false,
        })
    }

    /// First mention of every ID the text does not link: bytes and target.
    fn unlinked(&self, f: &Fragment) -> Vec<(usize, usize, FragmentId)> {
        let (Content::Markdown, Some(text)) = (&f.content, &f.text) else { return Vec::new() };
        if self.ids.is_empty() || !id_regex().is_match(text) {
            return Vec::new();
        }
        let plain = crate::markdown_check::plain(text);
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for m in id_regex().find_iter(&plain) {
            let before = plain[..m.start()].chars().next_back();
            let mut after = plain[m.end()..].chars();
            let (a, b) = (after.next(), after.next());
            let part = |c: char| c.is_alphanumeric() || c == '_';
            if before.is_some_and(|c| part(c) || "-/#.@:=&".contains(c)) || a.is_some_and(part) || matches!(a, Some('-' | '.')) && b.is_some_and(part) {
                continue; // part of a longer word, a file name or an address
            }
            let Some(target) = self.target(f, m.as_str()) else { continue };
            let t = self.ws.get(target);
            if seen.insert(target) && !f.links.iter().any(|l| Some(&l.uri.urn) == t.urn.as_ref()) {
                out.push((m.start(), m.end(), target));
            }
        }
        out
    }

    /// The one fragment `id` can mean, preferably in the same document;
    /// none for the fragment itself and what it is part of.
    fn target(&self, f: &Fragment, id: &str) -> Option<FragmentId> {
        let all = self.ids.get(id)?;
        let article = self.ws.article_of(f.id);
        let own: Vec<_> = all.iter().filter(|t| self.ws.article_of(**t) == article).collect();
        let target = match (&own[..], &all[..]) {
            ([one], _) => **one,
            ([], [one]) => *one,
            _ => return None,
        };
        let mut up = Some(f.id);
        while let Some(u) = up {
            if u == target {
                return None;
            }
            up = self.ws.get(u).parent;
        }
        Some(target)
    }
}

fn is_requirement(f: &Fragment) -> bool {
    f.meta_str("type") == Some("requirement")
}

/// A status of any schema: `req:status`, `foo:status`.
fn has_status(f: &Fragment) -> bool {
    f.meta.iter().any(|(k, v)| k.as_str().is_some_and(|k| k.ends_with(":status")) && !v.is_null())
}

fn id_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[A-Z][A-Za-z0-9]*(?:[-_][A-Za-z][A-Za-z0-9]*)*-[0-9]+").expect("valid regex"))
}

/// Turns the plain IDs of a fragment into links (`[STR-001][STR-001]`, so the
/// text stays); only the one at byte `at`, if given.
pub fn plan_link_ids(ws: &Workspace, id: FragmentId, at: Option<usize>) -> PlanResult<Plan> {
    let f = ws.get(id);
    if f.generated || f.yaml_source.is_some() || ws.is_external(id) {
        return Err("the text is generated or comes from fragment.yaml".into());
    }
    let (Some(text), Some(file)) = (&f.text, &f.content_file) else { return Err("the fragment has no content".into()) };
    let mut found = Inspector::new(ws, false).unlinked(f);
    found.retain(|m| at.is_none_or(|a| a == m.0));
    if found.is_empty() {
        return Err("nothing to repair".into());
    }
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut new = text.clone();
    let mut definitions = String::new();
    for (start, end, target) in found.iter().rev() {
        let t = ws.get(*target);
        let (name, urn) = (&t.alias, t.urn.as_deref().unwrap_or_default());
        // A label of this name may already lead elsewhere.
        if text.to_lowercase().contains(&format!("[{}]:", name.to_lowercase())) {
            new.replace_range(start..end, &format!("[{name}](dd:{urn})"));
        } else {
            new.replace_range(start..end, &format!("[{name}][{name}]"));
            definitions.insert_str(0, &format!("[{name}]: dd:{urn}{nl}"));
        }
    }
    if !definitions.is_empty() {
        let last = text.trim_end().lines().next_back().unwrap_or("");
        let after_definition = last.starts_with('[') && last.contains("]: ") && !last.starts_with("[^");
        new.truncate(new.trim_end().len());
        new.push_str(nl);
        if !after_definition {
            new.push_str(nl);
        }
        new.push_str(&definitions);
    }
    let mut plan = Plan::default();
    plan.edits.push(edit(&f.dir.join(file), text, 0, text.len(), new));
    plan.focus = Some(f.dir.clone());
    Ok(plan)
}
