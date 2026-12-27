//! Serializable snapshot of an article for the visual editor (EDT-001).

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use serde::Serialize;

use crate::links::Pos;
use crate::model::{Content, FragmentId};
use crate::naming::{self, element_kind, ElementKind};
use crate::objects::ObjectClass;
use crate::numbering::{number_article, Number};
use crate::workspace::{LinkKind, Workspace};

/// A link inside a fragment, with its resolved target.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocLink {
    pub kind: LinkKind,
    pub file: String,
    pub start: Pos,
    pub end: Pos,
    pub raw: String,
    /// Reference definition label (`[Label]: dd:…`) or implicit link text.
    pub label: Option<String>,
    pub rel: Option<String>,
    pub target_urn: String,
    pub resolved: bool,
    /// Speaking name, qualified with the document alias when in another article.
    pub target_name: Option<String>,
    /// DocDir label of the target, e.g. `§ 3.2`, `[DD] § 1` or `Abbildung 2`.
    pub target_label: Option<String>,
    pub target_kind: Option<ElementKind>,
}

/// A link pointing to a fragment ("who references this?").
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocIncoming {
    pub kind: LinkKind,
    pub rel: Option<String>,
    pub from_urn: Option<String>,
    /// Speaking name of the source, qualified when in another document.
    pub from_name: String,
    pub from_alias_path: String,
    pub from_dir: PathBuf,
    /// File and line of the link in the source fragment.
    pub file: String,
    pub line: u32,
    pub same_article: bool,
    /// Kind, meta data type and document of the source (filters, REF-012).
    pub from_kind: String,
    pub from_type: Option<String>,
    pub from_document: Option<String>,
    pub from_views: Vec<String>,
}

/// One fragment of the article in document order.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocFragment {
    pub urn: Option<String>,
    pub dir: PathBuf,
    pub rel_path: String,
    /// Depth below the article (article = 0).
    pub depth: u32,
    pub alias: String,
    pub alias_path: String,
    pub kind: ElementKind,
    pub name: String,
    pub number: Option<Number>,
    pub content: Content,
    pub content_file: Option<String>,
    /// Text of the content file (text content only).
    pub source: Option<String>,
    /// Absolute path of the object file (images, diagrams).
    pub object_path: Option<PathBuf>,
    /// Source text of diagram objects ([`crate::objects`]).
    pub object_source: Option<String>,
    pub item_type: Option<String>,
    pub classes: Vec<String>,
    pub meta: serde_yaml::Mapping,
    pub links: Vec<DocLink>,
    /// Number of links pointing to this fragment.
    pub incoming: usize,
    /// Sources of the links pointing to this fragment.
    pub incoming_links: Vec<DocIncoming>,
    pub generated: bool,
    /// Views the fragment belongs to (`view` in `meta.yaml`); empty = all (EDT-014).
    pub views: Vec<String>,
    /// Annotations (`@…`, `@@…`) shown as comments (EDT-011).
    pub annotations: Vec<DocAnnotation>,
    /// Included content of a reference fragment (REF-007).
    pub reference: Option<DocReference>,
    /// Expected content of DocDir placeholders in this fragment (EDT-010).
    pub placeholders: Vec<DocPlaceholder>,
    /// `fragment.yaml` the fragment is defined in (STR-009).
    pub yaml_source: Option<PathBuf>,
    /// Relations per type, incoming and outgoing (TRC-007).
    pub relation_counts: Vec<crate::trace::RelationCount>,
    /// Source code comments linking to this fragment (TRC-006); filled by the language server.
    pub code_refs: Vec<crate::code_links::CodeRef>,
    /// Source of imported content (`@origin`/`@@origin` with `origin:url`,
    /// e.g. the Jira issue, IMP-004).
    pub origin: Option<String>,
    /// Tables and Markdown DocDir refuses or reads differently (CHK-004, CHK-006).
    pub text_problems: Vec<crate::text_check::TextProblem>,
    /// Whether `ops::plan_repair_text` can repair some of them.
    pub text_repair: bool,
    /// Hints of these and further rules, without those switched off (CHK-007).
    pub suggestions: Vec<crate::inspect::Suggestion>,
    /// The DocDir of the document may not draw this diagram (CHK-005);
    /// filled by the language server.
    pub docdir_problem: Option<DocdirProblem>,
    /// Part of an imported WorkingDir (`.vdd/import/…`), shown read only (IMP-004).
    pub imported: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DocdirProblem {
    pub severity: crate::Severity,
    pub message: String,
}

/// An annotation directory with its text.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocAnnotation {
    pub dir_name: String,
    pub dir: PathBuf,
    /// `@@…`: annotates the item instead of the fragment.
    pub item_level: bool,
    pub file: Option<String>,
    pub text: String,
    /// `log:severity` of build annotations (`warning`, `err`, `crit`, …).
    pub severity: Option<String>,
    /// `author` and `date` (day or UTC time) of `meta.yaml`; missing in older comments.
    pub author: Option<String>,
    pub date: Option<String>,
}

/// Target of a reference fragment with the included text.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocReference {
    pub target_urn: String,
    pub resolved: bool,
    pub target_name: Option<String>,
    pub target_dir: Option<PathBuf>,
    pub target_file: Option<String>,
    /// Content of the target (text content only).
    pub text: Option<String>,
    pub view: Option<String>,
}

/// A `data-dd-placeholder` with the content DocDir is expected to generate.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocPlaceholder {
    pub kind: String,
    /// Expected rows; empty if not predictable without a build.
    pub rows: Vec<Vec<String>>,
}

/// `@origin` annotations name the source of imported content (DocDir importers).
fn is_origin(a: &crate::model::Annotation) -> bool {
    a.dir_name.trim_start_matches('@') == "origin"
}

/// `origin:url` of an origin annotation (`meta.json`).
fn origin_url(a: &crate::model::Annotation) -> Option<String> {
    let text = std::fs::read_to_string(a.dir.join("meta.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v.get("origin:url").and_then(|u| u.as_str()).map(str::to_string)
}

/// Content of the first text file in an annotation directory.
fn annotation(a: &crate::model::Annotation) -> DocAnnotation {
    let file = ["text.md", "text.txt"].into_iter().find(|f| a.dir.join(f).is_file());
    let text = file.and_then(|f| std::fs::read_to_string(a.dir.join(f)).ok()).unwrap_or_default();
    let meta = ["meta.yaml", "meta.json"]
        .iter()
        .find_map(|m| std::fs::read_to_string(a.dir.join(m)).ok())
        .and_then(|s| serde_yaml::from_str::<serde_yaml::Mapping>(&s).ok())
        .unwrap_or_default();
    let field = |k: &str| meta.get(k).and_then(|v| v.as_str()).map(str::to_string);
    DocAnnotation {
        dir_name: a.dir_name.clone(),
        dir: a.dir.clone(),
        item_level: a.item_level,
        file: file.map(str::to_string),
        text,
        severity: field("log:severity"),
        author: field("author"),
        date: field("date"),
    }
}

/// Placeholders of a text and their expected rows.
fn placeholders(ws: &Workspace, article: FragmentId, id: FragmentId, text: &str, article_text: &str) -> Vec<DocPlaceholder> {
    use std::sync::OnceLock;
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    static ATTR: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r#"<[a-z]+\s[^>]*data-dd-placeholder="([a-z-]+)"[^>]*>"#).unwrap());
    let attr = ATTR.get_or_init(|| regex::Regex::new(r#"data-dd-relation-type="([^"]*)""#).unwrap());
    let in_article: Vec<FragmentId> = ws.walk(article);
    let meta = |f: FragmentId, k: &str| ws.get(f).meta_str(k).map(str::to_string);
    let mut out = Vec::new();
    for c in re.captures_iter(text) {
        let kind = c[1].to_string();
        let rows: Vec<Vec<String>> = match kind.as_str() {
            // Abbreviations used in the document (glo:abbr in any loaded document).
            "abbreviation-rows" => {
                let mut rows: Vec<Vec<String>> = (0..ws.fragments.len())
                    .filter_map(|f| Some((meta(f, "glo:abbr")?, meta(f, "glo:term").unwrap_or_default())))
                    .filter(|(a, _)| word_in(article_text, a))
                    .map(|(a, t)| vec![a, t])
                    .collect();
                rows.sort();
                rows.dedup();
                rows
            }
            "glossary" | "definitions" => {
                let mut rows: Vec<Vec<String>> = (0..ws.fragments.len())
                    .filter_map(|f| Some((meta(f, "glo:term")?, meta(f, "glo:desc").unwrap_or_default())))
                    .filter(|(t, _)| kind == "definitions" || word_in(article_text, t))
                    .map(|(t, d)| vec![t, d])
                    .collect();
                rows.sort();
                rows.dedup();
                rows
            }
            // Documents linked from this article (`apply` = applicable).
            "applicable-docs" | "referenced-docs" => {
                let mut docs: Vec<Vec<String>> = Vec::new();
                for &f in &in_article {
                    for r in ws.outgoing(f) {
                        let l = ws.link(r);
                        let Some(t) = ws.resolve(&l.uri) else { continue };
                        let Some(ta) = ws.article_of(t) else { continue };
                        if ta == article {
                            continue;
                        }
                        let apply = l.uri.rel() == Some("apply");
                        if apply == (kind == "applicable-docs") {
                            let row = vec![ws.get(ta).alias.clone(), naming::display_name(ws.get(ta))];
                            if !docs.contains(&row) {
                                docs.push(row);
                            }
                        }
                    }
                }
                docs.sort();
                docs
            }
            // Relations of the given type inside the article.
            "relation-rows" => {
                let rel = attr.captures(&c[0]).map(|a| a[1].to_string());
                let mut rows = Vec::new();
                for &f in &in_article {
                    for r in ws.outgoing(f).into_iter().filter(|r| r.kind == LinkKind::Relation) {
                        let l = ws.link(r);
                        if rel.as_deref().is_some_and(|x| !x.is_empty() && l.uri.rel() != Some(x)) {
                            continue;
                        }
                        let Some(t) = ws.resolve(&l.uri) else { continue };
                        rows.push(vec![naming::display_name(ws.get(f)), naming::qualified_name(ws, t, Some(f))]);
                    }
                }
                rows
            }
            "subfragments" => ws.get(id).children.iter().map(|c| vec![naming::display_name(ws.get(*c))]).collect(),
            _ => Vec::new(),
        };
        out.push(DocPlaceholder { kind, rows });
    }
    out
}

/// Whether `word` occurs in `text` as a whole word.
fn word_in(text: &str, word: &str) -> bool {
    !word.is_empty()
        && text.match_indices(word).any(|(i, _)| {
            let before = text[..i].chars().next_back();
            let after = text[i + word.len()..].chars().next();
            !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
        })
}

/// The article and all its fragments.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentModel {
    pub urn: Option<String>,
    pub alias: String,
    pub name: String,
    pub dir: PathBuf,
    pub fragments: Vec<DocFragment>,
    /// The document lies in a collection whose `flake.nix` does not list it:
    /// it cannot be built until it is registered (STR-017).
    pub unregistered: bool,
    /// Object formats the editor offers (NFR-010).
    pub object_types: &'static [crate::objects::ObjectType],
    /// Diagram formats the DocDir of the document does not draw: extension →
    /// reason (CHK-005); set by the language server, which knows the settings.
    pub docdir_lacks: BTreeMap<&'static str, String>,
}

impl DocumentModel {
    /// Adds what the DocDir of the document does not draw (CHK-005).
    pub fn set_docdir(&mut self, usage: &crate::docdir::Usage, de: bool) {
        self.docdir_lacks = self
            .object_types
            .iter()
            .filter(|o| o.class == ObjectClass::Diagram)
            .filter_map(|o| Some((o.ext, usage.lacks(o, de)?)))
            .collect();
        for f in self.fragments.iter_mut().filter(|f| !f.imported) {
            let format = f.content_file.as_deref().and_then(crate::docdir::format_of).filter(|o| o.class == ObjectClass::Diagram);
            f.docdir_problem = format.and_then(|o| usage.problem(o, de)).map(|(severity, message)| DocdirProblem { severity, message });
        }
    }
}

/// Builds the model of `article` with labels in language `lang`.
pub fn document_model(ws: &Workspace, article: FragmentId, lang: &str) -> DocumentModel {
    let trace = crate::trace::TraceIndex::new(ws, None, false);
    let mut numbers: HashMap<FragmentId, HashMap<FragmentId, Number>> = HashMap::new();
    let mut number_of = |id: FragmentId| -> Option<Number> {
        let a = ws.article_of(id)?;
        numbers.entry(a).or_insert_with(|| number_article(ws, a)).get(&id).cloned()
    };

    // Text of the article, to predict which abbreviations it uses.
    let article_text: String = ws
        .walk(article)
        .iter()
        .filter_map(|f| ws.get(*f).text.as_deref())
        .collect::<Vec<_>>()
        .join("\n");

    let mut inspector = crate::inspect::Inspector::new(ws, lang.starts_with("de"));
    let mut fragments = Vec::new();
    let mut stack = vec![(article, 0u32)];
    while let Some((id, depth)) = stack.pop() {
        let f = ws.get(id);
        // Nested articles are separate documents.
        for &c in f.children.iter().rev() {
            if !ws.get(c).is_article() {
                stack.push((c, depth + 1));
            }
        }
        let links = ws
            .outgoing(id)
            .into_iter()
            .map(|r| {
                let l = ws.link(r);
                let target = ws.resolve(&l.uri);
                let target_label = target.and_then(|t| {
                    let n = number_of(t)?.label(lang);
                    let ta = ws.article_of(t);
                    if ta == Some(article) || n.is_empty() {
                        Some(n).filter(|s| !s.is_empty())
                    } else {
                        Some(format!("[{}] {n}", ws.get(ta?).alias))
                    }
                });
                DocLink {
                    kind: r.kind,
                    file: l.file.clone(),
                    start: l.start,
                    end: l.end,
                    raw: l.raw.clone(),
                    label: l.label.clone(),
                    rel: l.uri.rel().map(str::to_string),
                    target_urn: l.uri.urn.clone(),
                    resolved: target.is_some(),
                    target_name: target.map(|t| naming::qualified_name(ws, t, Some(id))),
                    target_label,
                    target_kind: target.map(|t| element_kind(ws.get(t))),
                }
            })
            .collect();
        let object_path = match (&f.content, &f.content_file) {
            (Content::Object { .. }, Some(file)) => Some(f.dir.join(file)),
            _ => None,
        };
        let object_source = match &f.content {
            Content::Object { ext } if crate::objects::is_diagram(ext) => {
                object_path.as_ref().and_then(|p| std::fs::read_to_string(p).ok())
            }
            _ => None,
        };
        let mut text_problems = f.text.as_deref().map(|t| crate::text_check::problems(&f.content, t, lang.starts_with("de"))).unwrap_or_default();
        let mut suggestions = inspector.suggestions(id);
        for p in text_problems.iter().filter(|p| p.severity == crate::check::Severity::Info && inspector.allows(id, p.code)) {
            suggestions.push(crate::inspect::Suggestion { code: p.code, message: p.message.clone(), range: Some((p.start, p.end)), fix: false });
        }
        text_problems.retain(|p| p.severity != crate::check::Severity::Info);
        fragments.push(DocFragment {
            urn: f.urn.clone(),
            dir: f.dir.clone(),
            rel_path: f.rel_path.clone(),
            depth,
            alias: f.alias.clone(),
            alias_path: ws.alias_path(id),
            kind: element_kind(f),
            name: naming::display_name(f),
            number: number_of(id),
            content: f.content.clone(),
            content_file: f.content_file.clone(),
            source: f.text.clone(),
            object_path,
            object_source,
            item_type: f.item_type.clone(),
            classes: f.classes.clone(),
            meta: f.meta.clone(),
            links,
            incoming: f.urn.as_deref().map(|u| ws.incoming(u).len()).unwrap_or(0),
            incoming_links: f
                .urn
                .as_deref()
                .map(|u| ws.incoming(u))
                .unwrap_or(&[])
                .iter()
                .map(|r| {
                    let l = ws.link(*r);
                    let src = ws.get(r.from);
                    DocIncoming {
                        kind: r.kind,
                        rel: l.uri.rel().map(str::to_string),
                        from_urn: src.urn.clone(),
                        from_name: naming::qualified_name(ws, r.from, Some(id)),
                        from_alias_path: ws.alias_path(r.from),
                        from_dir: src.dir.clone(),
                        file: l.file.clone(),
                        line: l.start.line,
                        same_article: ws.article_of(r.from) == Some(article),
                        from_kind: crate::trace::kind_name(ws, r.from),
                        from_type: src.meta_str("type").map(str::to_string),
                        from_document: ws.article_of(r.from).map(|a| ws.get(a).alias.clone()),
                        from_views: src.meta_list("view"),
                    }
                })
                .collect(),
            text_problems,
            suggestions,
            docdir_problem: None,
            text_repair: !f.generated && f.yaml_source.is_none() && f.text.as_deref().is_some_and(|t| crate::text_check::repair(&f.content, t).is_some()),
            generated: f.generated,
            views: f.meta_list("view"),
            annotations: f.annotations.iter().filter(|a| !is_origin(a)).map(annotation).collect(),
            origin: f.annotations.iter().filter(|a| is_origin(a)).find_map(origin_url),
            imported: crate::workspace::path_key(&f.dir).contains("/.vdd/import/"),
            reference: f.reference.as_ref().map(|l| {
                let t = ws.resolve(&l.uri);
                let tf = t.map(|t| ws.get(t));
                DocReference {
                    target_urn: l.uri.urn.clone(),
                    resolved: t.is_some(),
                    target_name: t.map(|t| naming::qualified_name(ws, t, Some(id))),
                    target_dir: tf.map(|x| x.dir.clone()),
                    target_file: tf.and_then(|x| x.content_file.clone()),
                    text: tf.and_then(|x| x.text.clone()),
                    view: l.uri.view().map(str::to_string),
                }
            }),
            yaml_source: f.yaml_source.clone(),
            relation_counts: trace.counts(id),
            code_refs: Vec::new(),
            placeholders: f
                .text
                .as_deref()
                .filter(|t| t.contains("data-dd-placeholder"))
                .map(|t| placeholders(ws, article, id, t, &article_text))
                .unwrap_or_default(),
        });
    }
    let a = ws.get(article);
    DocumentModel {
        urn: a.urn.clone(),
        alias: a.alias.clone(),
        name: naming::display_name(a),
        dir: a.dir.clone(),
        fragments,
        unregistered: !ws.is_external(article) && a.parent.and_then(|p| ws.article_of(p)).is_none() && crate::ops::registration(&a.dir, &a.alias).is_some_and(|r| !r.registered),
        object_types: crate::objects::OBJECT_TYPES,
        docdir_lacks: BTreeMap::new(),
    }
}
