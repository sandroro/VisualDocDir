//! Structural checks mirroring those of DocDir.
//!
//! dd:urn:uuid:2120c62f-b431-43d7-968c-a157bd52dd86?rel=implement

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Serialize;

use crate::docdir::{self, DocdirSettings};
use crate::links::Pos;
use crate::revisions::Revisions;
use crate::schema::{FieldProblem, MetaSchema};
use crate::model::{Content, FragmentId};
use crate::objects::ObjectClass;
use crate::uri::RecordType;
use crate::workspace::{LinkKind, Workspace};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, Serialize)]
pub struct Diagnostic {
    pub severity: Severity,
    /// Stable identifier, e.g. `name-duplicate`.
    pub code: &'static str,
    pub message: String,
    pub fragment: Option<FragmentId>,
    /// File the diagnostic refers to (the fragment directory if no file).
    pub path: PathBuf,
    pub range: Option<(Pos, Pos)>,
}

/// Options for [`check`].
#[derive(Debug, Clone, Default)]
pub struct CheckOptions {
    /// URNs known to exist outside the workspace (e.g. other collections).
    pub external_urns: Vec<String>,
    /// Language of the messages (`de…` for German, otherwise English).
    pub lang: String,
    /// Meta data schema; meta fields are validated when set.
    pub schema: Option<MetaSchema>,
    /// Revisions of the last DocDir build; pinned links are compared when set.
    pub revisions: Option<Revisions>,
    /// Build settings that choose another DocDir than the `flake.lock` (CHK-005).
    pub docdir: DocdirSettings,
}

/// Picks the German or English message.
fn tr(de: bool, en: String, de_text: String) -> String {
    if de {
        de_text
    } else {
        en
    }
}

/// Runs all checks on the workspace.
pub fn check(ws: &Workspace, opts: &CheckOptions) -> Vec<Diagnostic> {
    let de = opts.lang.starts_with("de");
    let mut out = Vec::new();
    for f in &ws.fragments {
        let file_diag = |severity, code, message: String, file: Option<&str>| Diagnostic {
            severity,
            code,
            message,
            fragment: Some(f.id),
            path: file.map(|n| f.dir.join(n)).unwrap_or_else(|| f.dir.clone()),
            range: None,
        };

        for p in &f.problems {
            out.push(file_diag(Severity::Error, "load", p.message.clone(), p.file.as_deref()));
        }
        if f.symlink {
            continue;
        }

        // name.txt (`item` in default.xml.do: "name has to be a URN").
        match &f.urn {
            None if !f.generated => out.push(file_diag(
                Severity::Error,
                "name-missing",
                tr(de, "fragment has no name.txt".into(), "Fragment hat keine name.txt".into()),
                None,
            )),
            Some(u) if !u.starts_with("urn:") => out.push(file_diag(
                Severity::Error,
                "name-invalid",
                tr(de, format!("name has to be a URN, found '{u}'"), format!("Name muss eine URN sein, gefunden: '{u}'")),
                Some("name.txt"),
            )),
            _ => {}
        }

        // Content (`do_content`: "one of object, text or reference must be defined").
        if f.content == Content::Missing {
            out.push(file_diag(
                Severity::Error,
                "content-missing",
                tr(
                    de,
                    "no content: one of text.md, text.txt, text.csv, reference.txt, object.* … must exist".into(),
                    "kein Inhalt: eine der Dateien text.md, text.txt, text.csv, reference.txt, object.* … muss existieren".into(),
                ),
                None,
            ));
        }
        for s in &f.shadowed_content {
            out.push(file_diag(
                Severity::Warning,
                "content-shadowed",
                {
                    let used = f.content_file.as_deref().unwrap_or("?");
                    tr(
                        de,
                        format!("{s} is ignored by DocDir because {used} takes precedence"),
                        format!("{s} wird von DocDir ignoriert, da {used} Vorrang hat"),
                    )
                },
                Some(s),
            ));
        }

        // Alias (`do_alias`: "empty alias is not allowed").
        if f.alias.is_empty() {
            out.push(file_diag(Severity::Error, "alias-empty", tr(de, "empty alias is not allowed".into(), "leerer Alias ist nicht erlaubt".into()), None));
        }

        // Annotations must not carry a name.txt.
        for a in &f.annotations {
            if a.has_name_file {
                out.push(Diagnostic {
                    severity: Severity::Error,
                    code: "annotation-name",
                    message: tr(de, "name.txt is not allowed for annotation".into(), "name.txt ist in einer Annotation nicht erlaubt".into()),
                    fragment: Some(f.id),
                    path: a.dir.join("name.txt"),
                    range: None,
                });
            }
        }

        // Reference target record type.
        if let Some(r) = &f.reference {
            if !matches!(r.uri.record, RecordType::Fragment | RecordType::Subfragments) {
                out.push(Diagnostic {
                    severity: Severity::Error,
                    code: "reference-record",
                    message: tr(
                        de,
                        format!("a reference must point to /fragment or /subfragments, found /{}", r.uri.record.as_str()),
                        format!("eine Referenz muss auf /fragment oder /subfragments zeigen, gefunden: /{}", r.uri.record.as_str()),
                    ),
                    fragment: Some(f.id),
                    path: f.dir.join(&r.file),
                    range: Some((r.start, r.end)),
                });
            }
        }
    }

    check_unique_names(ws, de, &mut out);
    check_aliases(ws, de, &mut out);
    check_links(ws, opts, &mut out);
    if let Some(schema) = &opts.schema {
        check_meta(ws, schema, de, &mut out);
    }
    check_merge(ws, de, &mut out);
    check_refdefs(ws, de, &mut out);
    check_texts(ws, de, &mut out);
    check_suggestions(ws, de, &mut out);
    check_alias_style(ws, de, &mut out);
    check_registration(ws, de, &mut out);
    check_docdir(ws, &opts.docdir, de, &mut out);
    out.retain(|d| d.fragment.is_none_or(|f| !ws.is_external(f)));

    out.sort_by(|a, b| (&a.path, a.range.map(|r| r.0.byte)).cmp(&(&b.path, b.range.map(|r| r.0.byte))));
    out
}

/// Documents of a collection that its `flake.nix` does not list cannot be
/// built – typically copied in by hand (`document-unregistered`, STR-017).
fn check_registration(ws: &Workspace, de: bool, out: &mut Vec<Diagnostic>) {
    for f in ws.fragments.iter().filter(|f| f.is_article()) {
        // Nested articles are built with the enclosing document.
        if f.parent.and_then(|p| ws.article_of(p)).is_some() || ws.is_external(f.id) {
            continue;
        }
        let Some(r) = crate::ops::registration(&f.dir, &f.alias) else { continue };
        if r.registered {
            continue;
        }
        let flake = r.flake.display();
        out.push(Diagnostic {
            severity: Severity::Warning,
            code: "document-unregistered",
            message: tr(
                de,
                format!("document '{}' is not registered in the collection ({flake}) and cannot be built – quick fix, or register it when building", f.alias),
                format!("Dokument '{}' ist nicht in der Collection ({flake}) eingetragen und kann nicht gebaut werden – Schnellkorrektur, oder beim Bauen eintragen", f.alias),
            ),
            fragment: Some(f.id),
            path: f.dir.join("type.txt"),
            range: None,
        });
    }
}

/// Diagrams the DocDir of the document does not draw (`docdir-version`, CHK-005).
fn check_docdir(ws: &Workspace, settings: &DocdirSettings, de: bool, out: &mut Vec<Diagnostic>) {
    let mut usages: HashMap<FragmentId, docdir::Usage> = HashMap::new();
    for f in ws.fragments.iter().filter(|f| !ws.is_external(f.id)) {
        let Some(file) = f.content_file.as_deref() else { continue };
        let Some(o) = docdir::format_of(file).filter(|o| o.class == ObjectClass::Diagram) else { continue };
        let article = ws.get(ws.article_of(f.id).unwrap_or(f.id));
        let usage = usages.entry(article.id).or_insert_with(|| docdir::usage(&article.dir, &article.alias, settings));
        if let Some((severity, message)) = usage.problem(o, de) {
            out.push(Diagnostic { severity, code: "docdir-version", message, fragment: Some(f.id), path: f.dir.join(file), range: None });
        }
    }
}

/// Lines (0-based) of reference definitions that directly follow a
/// paragraph, list item or other text: Markdown (Pandoc) reads them as
/// continuation of that block, so the definition – and every link using
/// its label – does not resolve in DocDir.
pub fn refdef_continuations(text: &str) -> Vec<usize> {
    let is_def = |l: &str| {
        let t = l.trim_start_matches(' ');
        l.len() - t.len() <= 3 && t.starts_with('[') && !t.starts_with("[^") && t.find("]:").is_some_and(|i| i > 1 && !t[..i].contains(']'))
    };
    let mut out = Vec::new();
    let mut fence: Option<String> = None;
    // The previous line ends a block that a definition may follow directly.
    let mut closed = true;
    for (i, line) in text.split('\n').enumerate() {
        let l = line.trim_end_matches('\r');
        let t = l.trim_start();
        if let Some(f) = &fence {
            if t.starts_with(f.as_str()) && t.trim_start_matches(f.chars().next().unwrap_or('`')).trim().is_empty() {
                fence = None;
                closed = true;
            }
            continue;
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            let c = t.chars().next().unwrap_or('`');
            fence = Some(t.chars().take_while(|x| *x == c).collect());
            continue;
        }
        if l.trim().is_empty() {
            closed = true;
        } else if is_def(l) {
            if !closed {
                out.push(i);
            }
            closed = true;
        } else {
            // Headings end at the line end; everything else may continue.
            closed = t.starts_with('#');
        }
    }
    out
}

/// Names that deviate from the naming style of their document (STR-013).
fn check_alias_style(ws: &Workspace, de: bool, out: &mut Vec<Diagnostic>) {
    use crate::alias_style::{restyled_name, style_of, AliasStyle};
    for article in ws.fragments.iter().filter(|f| f.is_article()) {
        let Some(style) = style_of(ws, article.id) else { continue };
        for id in ws.walk(article.id) {
            let f = ws.get(id);
            let Some(parent) = f.parent else { continue };
            let taken: std::collections::HashSet<String> = ws.get(parent).children.iter().filter(|c| **c != id).map(|c| ws.get(*c).alias.clone()).collect();
            let Some(name) = restyled_name(ws, id, style, &taken) else { continue };
            let (en, de_style) = match style {
                AliasStyle::Short => ("DocDir short forms", "DocDir-Kurzformen"),
                AliasStyle::Words => ("full words", "ganze Wörter"),
            };
            out.push(Diagnostic {
                severity: Severity::Warning,
                code: "alias-style",
                message: tr(
                    de,
                    format!("name '{}' deviates from the naming style of the document ({en}); suggestion: '{name}'", f.dir_name),
                    format!("Name „{}“ weicht vom Namensstil des Dokuments ab ({de_style}); Vorschlag: „{name}“", f.dir_name),
                ),
                fragment: Some(id),
                path: f.dir.clone(),
                range: None,
            });
        }
    }
}

/// Reference definitions without a blank line before them (see [`refdef_continuations`]).
fn check_refdefs(ws: &Workspace, de: bool, out: &mut Vec<Diagnostic>) {
    for f in &ws.fragments {
        let (Some(text), Some(file)) = (&f.text, &f.content_file) else { continue };
        if !matches!(f.content, Content::Markdown) {
            continue;
        }
        let lines: Vec<&str> = text.split('\n').collect();
        for i in refdef_continuations(text) {
            let byte: usize = lines[..i].iter().map(|l| l.len() + 1).sum();
            let l = lines[i];
            let p = |b: usize, c: u32| Pos { line: i as u32, col_utf16: c, byte: b };
            out.push(Diagnostic {
                severity: Severity::Warning,
                code: "refdef-continues",
                message: tr(
                    de,
                    "reference definition directly after text: Markdown reads it as part of the paragraph and its links do not resolve – insert a blank line before it".into(),
                    "Referenzdefinition direkt nach Text: Markdown liest sie als Teil des Absatzes, ihre Links werden nicht aufgelöst – davor eine Leerzeile einfügen".into(),
                ),
                fragment: Some(f.id),
                path: f.dir.join(file),
                range: Some((p(byte, 0), p(byte + l.len(), l.encode_utf16().count() as u32))),
            });
        }
    }
}

/// Tables and Markdown DocDir refuses or reads differently (CHK-004, CHK-006).
fn check_texts(ws: &Workspace, de: bool, out: &mut Vec<Diagnostic>) {
    for f in &ws.fragments {
        let (Some(text), Some(file)) = (&f.text, &f.content_file) else { continue };
        for p in crate::text_check::problems(&f.content, text, de) {
            // Positions inside of `fragment.yaml` are not known.
            let (path, range) = match &f.yaml_source {
                Some(y) => (y.clone(), None),
                None => (f.dir.join(file), Some((position(text, p.start), position(text, p.end)))),
            };
            out.push(Diagnostic { severity: p.severity, code: p.code, message: p.message, fragment: Some(f.id), path, range });
        }
    }
}

/// Suggestions, and the hints of all checks without those switched off (CHK-007).
fn check_suggestions(ws: &Workspace, de: bool, out: &mut Vec<Diagnostic>) {
    let mut inspector = crate::inspect::Inspector::new(ws, de);
    out.retain(|d| d.severity != Severity::Info || d.fragment.is_none_or(|f| inspector.allows(f, d.code)));
    for f in &ws.fragments {
        for s in inspector.suggestions(f.id) {
            let file = if s.code == "requirement-incomplete" { f.meta_file.as_ref() } else { f.content_file.as_ref() };
            let (path, range) = match (&f.yaml_source, file) {
                (Some(y), _) => (y.clone(), None),
                (None, Some(n)) => (f.dir.join(n), s.range.zip(f.text.as_deref()).map(|((a, b), t)| (position(t, a), position(t, b)))),
                (None, None) => (f.dir.clone(), None),
            };
            out.push(Diagnostic { severity: Severity::Info, code: s.code, message: s.message, fragment: Some(f.id), path, range });
        }
    }
}

fn position(text: &str, byte: usize) -> Pos {
    let line = text[..byte].rfind('\n').map_or(0, |i| i + 1);
    Pos { line: text[..line].matches('\n').count() as u32, col_utf16: text[line..byte].encode_utf16().count() as u32, byte }
}

/// `check-uniqueID.xslt`: names must be globally unique.
fn check_unique_names(ws: &Workspace, de: bool, out: &mut Vec<Diagnostic>) {
    let mut seen: HashMap<&str, Vec<FragmentId>> = HashMap::new();
    for f in &ws.fragments {
        if let Some(u) = &f.urn {
            seen.entry(u.as_str()).or_default().push(f.id);
        }
    }
    for (urn, ids) in seen {
        if ids.len() < 2 {
            continue;
        }
        for &id in &ids {
            let others: Vec<&str> = ids.iter().filter(|o| **o != id).map(|o| ws.get(*o).rel_path.as_str()).collect();
            out.push(Diagnostic {
                severity: Severity::Error,
                code: "name-duplicate",
                message: tr(
                    de,
                    format!("name {urn} is not unique, also used by: {}", others.join(", ")),
                    format!("Name {urn} ist nicht eindeutig, ebenfalls verwendet von: {}", others.join(", ")),
                ),
                fragment: Some(id),
                path: ws.get(id).dir.join("name.txt"),
                range: None,
            });
        }
    }
}

/// `check-alias.xslt`:
/// - an alias with `!` must be unique among all items of its article,
/// - other aliases must be unique among their siblings,
/// - article aliases must be globally unique.
///
/// Plus a hint of VisualDocDir: `!` on a container without ID (`alias-scope-container`).
fn check_aliases(ws: &Workspace, de: bool, out: &mut Vec<Diagnostic>) {
    let diag = |id: FragmentId, code, message: String| Diagnostic {
        severity: Severity::Error,
        code,
        message,
        fragment: Some(id),
        path: ws.get(id).dir.clone(),
        range: None,
    };

    // Alias counts per article (an item counts for every enclosing article,
    // like `$article//dd:item` in XPath).
    let mut per_article: HashMap<(FragmentId, &str), usize> = HashMap::new();
    for f in &ws.fragments {
        let mut cur = Some(f.id);
        while let Some(c) = cur {
            if ws.get(c).is_article() {
                *per_article.entry((c, f.alias.as_str())).or_default() += 1;
            }
            cur = ws.get(c).parent;
        }
    }

    let mut articles: HashMap<&str, Vec<FragmentId>> = HashMap::new();
    for f in &ws.fragments {
        if f.is_article() {
            articles.entry(f.alias.as_str()).or_default().push(f.id);
        }

        // `!` on a container (subfragments, no ID): its links read like the
        // alias ("Req") instead of "§ 4" and the PDF prints it in the margin.
        if f.alias_article_scope && !f.children.is_empty() && !f.is_article() && crate::structure::numbered_alias(&f.alias).is_none() {
            out.push(Diagnostic {
                severity: Severity::Info,
                ..diag(f.id, "alias-scope-container", tr(
                    de,
                    format!("'{}!' is a section without ID: with '!' links to it are labelled '{}' instead of the section number; '!' is meant for IDs such as 'REQ-001!'", f.alias, f.alias),
                    format!("„{}!“ ist ein Abschnitt ohne ID: Mit „!“ heißen Links darauf „{}“ statt Abschnittsnummer; „!“ ist für IDs wie „REQ-001!“ gedacht", f.alias, f.alias),
                ))
            });
        }

        if f.alias_article_scope {
            if let Some(article) = ws.article_of(f.id) {
                let count = per_article.get(&(article, f.alias.as_str())).copied().unwrap_or(0);
                if count != 1 {
                    out.push(diag(
                        f.id,
                        "alias-article-duplicate",
                        {
                            let art = &ws.get(article).alias;
                            tr(
                                de,
                                format!("alias '{}' is not unique ({count} definitions) in the scope of its article '{art}'", f.alias),
                                format!("Alias '{}' ist im Artikel '{art}' nicht eindeutig ({count} Definitionen)", f.alias),
                            )
                        },
                    ));
                }
            }
        } else if let Some(p) = f.parent {
            let siblings = &ws.get(p).children;
            let pos = siblings.iter().position(|s| *s == f.id).unwrap_or(0);
            if siblings[..pos].iter().any(|s| ws.get(*s).alias == f.alias) {
                out.push(diag(f.id, "alias-sibling-duplicate", tr(
                        de,
                        format!("alias '{}' is not unique among its siblings", f.alias),
                        format!("Alias '{}' ist unter den Geschwistern nicht eindeutig", f.alias),
                    )));
            }
        }
    }
    for (alias, ids) in articles {
        if ids.len() > 1 {
            for id in ids {
                out.push(diag(id, "alias-article-global", tr(
                        de,
                        format!("article alias '{alias}' is not unique among all articles"),
                        format!("Artikel-Alias '{alias}' ist nicht unter allen Artikeln eindeutig"),
                    )));
            }
        }
    }
}

/// Links whose target is not part of the workspace.
fn check_links(ws: &Workspace, opts: &CheckOptions, out: &mut Vec<Diagnostic>) {
    for f in &ws.fragments {
        for r in ws.outgoing(f.id) {
            if r.kind == LinkKind::Implicit {
                continue; // always resolved by construction
            }
            let l = ws.link(r);
            let de = opts.lang.starts_with("de");
            if ws.resolve(&l.uri).is_some() || opts.external_urns.contains(&l.uri.urn) {
                // REF-008: pinned revision compared with the last DocDir build.
                if let (Some(revs), Some(pinned)) = (&opts.revisions, l.uri.rev()) {
                    if let Some(current) = revs.get(&l.uri.urn, &l.uri.record) {
                        if current != pinned {
                            out.push(Diagnostic {
                                severity: Severity::Warning,
                                code: "rev-outdated",
                                message: tr(
                                    de,
                                    format!("target changed since the pinned revision (current: {current})"),
                                    format!("Ziel wurde seit der angegebenen Revision geändert (aktuell: {current})"),
                                ),
                                fragment: Some(f.id),
                                path: f.dir.join(&l.file),
                                range: Some((l.start, l.end)),
                            });
                        }
                    }
                }
                continue;
            }
            let (code, what) = match (r.kind, de) {
                (LinkKind::Text, false) => ("link-unresolved", "link"),
                (LinkKind::Text, true) => ("link-unresolved", "Link"),
                (LinkKind::Relation, false) => ("relation-unresolved", "relation"),
                (LinkKind::Relation, true) => ("relation-unresolved", "Relation"),
                (LinkKind::Reference, false) => ("reference-unresolved", "reference"),
                (LinkKind::Reference, true) => ("reference-unresolved", "Referenz"),
                (LinkKind::Implicit, _) => unreachable!("skipped above"),
            };
            out.push(Diagnostic {
                severity: Severity::Warning,
                code,
                message: tr(
                    de,
                    format!("{what} target {} not found in workspace", l.uri.urn),
                    format!("Ziel von {what} {} nicht im Workspace gefunden", l.uri.urn),
                ),
                fragment: Some(f.id),
                path: f.dir.join(&l.file),
                range: Some((l.start, l.end)),
            });
        }
    }
}

/// Meta fields against the schemas, and namespace declarations
/// (`default.xml.attrs.do` in the fragment directory or an ancestor).
fn check_meta(ws: &Workspace, schema: &MetaSchema, de: bool, out: &mut Vec<Diagnostic>) {
    let mut declared_cache: HashMap<std::path::PathBuf, Vec<String>> = HashMap::new();
    for f in &ws.fragments {
        let Some(meta_file) = &f.meta_file else { continue };
        let path = f.dir.join(meta_file);
        let source = std::fs::read_to_string(&path).unwrap_or_default();
        for (k, v) in &f.meta {
            let Some(key) = k.as_str() else { continue };
            let range = key_range(&source, key);
            let mut push = |severity, code, message: String| {
                out.push(Diagnostic { severity, code, message, fragment: Some(f.id), path: path.clone(), range })
            };
            let raw = if v.is_sequence() || v.is_mapping() { None } else { raw_scalar(&source, range) };
            for p in schema.validate(key, v, raw.as_deref()) {
                match p {
                    FieldProblem::UnknownCoreField => push(
                        Severity::Error,
                        "meta-unknown-field",
                        tr(
                            de,
                            format!("'{key}' is not a DocDir meta field; use a namespace prefix and a schema"),
                            format!("'{key}' ist kein DocDir-Metadatenfeld; Namensraum-Präfix und Schema verwenden"),
                        ),
                    ),
                    FieldProblem::UnknownField => push(
                        Severity::Error,
                        "meta-unknown-field",
                        tr(de, format!("'{key}' is not defined in its schema"), format!("'{key}' ist im Schema nicht definiert")),
                    ),
                    FieldProblem::UnknownPrefix(p) => push(
                        Severity::Warning,
                        "meta-unknown-namespace",
                        tr(
                            de,
                            format!("no schema found for namespace '{p}' (*.meta.item.rnc)"),
                            format!("kein Schema für Namensraum '{p}' gefunden (*.meta.item.rnc)"),
                        ),
                    ),
                    FieldProblem::InvalidValue { value, allowed } => push(
                        Severity::Error,
                        "meta-invalid-value",
                        tr(
                            de,
                            format!("'{value}' is not allowed for {key}; allowed: {}", allowed.join(", ")),
                            format!("'{value}' ist für {key} nicht erlaubt; erlaubt: {}", allowed.join(", ")),
                        ),
                    ),
                    FieldProblem::PatternMismatch { value, pattern } => push(
                        Severity::Error,
                        "meta-invalid-value",
                        tr(
                            de,
                            format!("'{value}' does not match the pattern {pattern} of {key}"),
                            format!("'{value}' entspricht nicht dem Muster {pattern} von {key}"),
                        ),
                    ),
                    FieldProblem::NotMultiple => push(
                        Severity::Error,
                        "meta-not-multiple",
                        tr(de, format!("{key} allows only one value"), format!("{key} erlaubt nur einen Wert")),
                    ),
                }
            }
            if let Some((prefix, _)) = key.split_once(':') {
                if key.starts_with('@') || prefix == "dd" {
                    continue;
                }
                let declared = declared_prefixes(ws, f.id, &mut declared_cache);
                if !declared.iter().any(|d| d == prefix) {
                    push(
                        Severity::Error,
                        "meta-namespace-undeclared",
                        tr(
                            de,
                            format!("namespace prefix '{prefix}' is not declared (xmlns:{prefix} in default.xml.attrs.do)"),
                            format!("Namensraum-Präfix '{prefix}' ist nicht deklariert (xmlns:{prefix} in default.xml.attrs.do)"),
                        ),
                    );
                }
            }
        }
    }
}

/// Prefixes declared via `xmlns:<prefix>=` in `default.xml.attrs.do` or
/// `item.meta.xml.attrs.do` of the fragment or one of its ancestors.
fn declared_prefixes(ws: &Workspace, id: FragmentId, cache: &mut HashMap<std::path::PathBuf, Vec<String>>) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = Some(id);
    while let Some(c) = cur {
        let dir = ws.get(c).dir.clone();
        let own = cache.entry(dir.clone()).or_insert_with(|| {
            ["default.xml.attrs.do", "item.meta.xml.attrs.do", "default.meta.xml.attrs.do"]
                .iter()
                .filter_map(|n| std::fs::read_to_string(dir.join(n)).ok())
                .flat_map(|s| {
                    s.split("xmlns:")
                        .skip(1)
                        .filter_map(|r| r.split('=').next().map(|p| p.trim().to_string()))
                        .collect::<Vec<_>>()
                })
                .collect()
        });
        out.extend(own.iter().cloned());
        cur = ws.get(c).parent;
    }
    out
}

/// The scalar written after the key (`key: value # comment`), unquoted.
fn raw_scalar(source: &str, key_range: Option<(Pos, Pos)>) -> Option<String> {
    let (_, end) = key_range?;
    let rest = source[end.byte..].split('\n').next()?.trim_start();
    let rest = rest.strip_prefix(':')?.trim();
    if rest.is_empty() || rest.starts_with(['|', '>', '[', '{']) {
        return None;
    }
    let value = match rest.chars().next() {
        Some(q @ ('"' | '\'')) => rest[1..].split(q).next().unwrap_or(""),
        _ => rest.split(" #").next().unwrap_or(rest).trim().trim_end_matches(','),
    };
    Some(value.to_string())
}

/// Range of `key` at the start of a line in a YAML/JSON meta file.
fn key_range(source: &str, key: &str) -> Option<(Pos, Pos)> {
    let mut byte = 0;
    for (line, text) in source.split('\n').enumerate() {
        let trimmed = text.trim_start();
        let indent = text.len() - trimmed.len();
        for candidate in [key.to_string(), format!("\"{key}\"")] {
            if trimmed.starts_with(&candidate) && trimmed[candidate.len()..].trim_start().starts_with(':') {
                let col = text[..indent].encode_utf16().count() as u32;
                let len = candidate.encode_utf16().count() as u32;
                return Some((
                    Pos { line: line as u32, col_utf16: col, byte: byte + indent },
                    Pos { line: line as u32, col_utf16: col + len, byte: byte + indent + candidate.len() },
                ));
            }
        }
        byte += text.len() + 1;
    }
    None
}

/// COL-003: typical leftovers of a Git merge – conflict markers in content
/// files and sibling directories sharing a sort prefix (`20_A`, `20_B`).
fn check_merge(ws: &Workspace, de: bool, out: &mut Vec<Diagnostic>) {
    for f in &ws.fragments {
        if let (Some(text), Some(file)) = (&f.text, &f.content_file) {
            let mut byte = 0;
            for (line, l) in text.split('\n').enumerate() {
                if ["<<<<<<< ", ">>>>>>> "].iter().any(|m| l.starts_with(m)) || l == "=======" || l.starts_with("======= ") {
                    let p = |b: usize, c: u32| Pos { line: line as u32, col_utf16: c, byte: b };
                    out.push(Diagnostic {
                        severity: Severity::Error,
                        code: "merge-conflict",
                        message: tr(de, "unresolved merge conflict marker".into(), "nicht aufgelöster Merge-Konfliktmarker".into()),
                        fragment: Some(f.id),
                        path: f.dir.join(file),
                        range: Some((p(byte, 0), p(byte + l.len(), l.encode_utf16().count() as u32))),
                    });
                }
                byte += l.len() + 1;
            }
        }
        // Numbered IDs of different width sort wrongly (`SN-100!` before `SN-11!`).
        let mut widths: HashMap<String, Vec<(FragmentId, usize)>> = HashMap::new();
        for &c in &f.children {
            if let Some((stem, _, digits, _)) = crate::structure::numbered_alias(&ws.get(c).dir_name) {
                widths.entry(stem).or_default().push((c, digits));
            }
        }
        for (stem, ids) in widths {
            let min = ids.iter().map(|x| x.1).min().unwrap_or(0);
            for (id, digits) in ids.iter().filter(|x| x.1 > min) {
                out.push(Diagnostic {
                    severity: Severity::Warning,
                    code: "id-width-mixed",
                    message: tr(
                        de,
                        format!("ID '{}' has {digits} digits, others of '{stem}' fewer; it sorts out of order – widen the IDs of this level", ws.get(*id).alias),
                        format!("ID '{}' hat {digits} Stellen, andere IDs '{stem}' weniger; sie wird falsch einsortiert – IDs der Ebene erweitern", ws.get(*id).alias),
                    ),
                    fragment: Some(*id),
                    path: ws.get(*id).dir.clone(),
                    range: None,
                });
            }
        }
        let mut by_prefix: HashMap<&str, Vec<FragmentId>> = HashMap::new();
        for &c in &f.children {
            if let Some((prefix, _)) = ws.get(c).dir_name.split_once('_') {
                by_prefix.entry(prefix).or_default().push(c);
            }
        }
        for (prefix, ids) in by_prefix {
            if ids.len() < 2 {
                continue;
            }
            for &id in &ids {
                let others: Vec<&str> = ids.iter().filter(|o| **o != id).map(|o| ws.get(*o).dir_name.as_str()).collect();
                out.push(Diagnostic {
                    severity: Severity::Warning,
                    code: "sort-prefix-duplicate",
                    message: tr(
                        de,
                        format!("sort prefix '{prefix}_' is also used by {}; the order then depends on the alias", others.join(", ")),
                        format!("Sortierpräfix '{prefix}_' wird auch von {} verwendet; die Reihenfolge hängt dann vom Alias ab", others.join(", ")),
                    ),
                    fragment: Some(id),
                    path: ws.get(id).dir.clone(),
                    range: None,
                });
            }
        }
    }
}

#[cfg(test)]
mod refdef_tests {
    use super::refdef_continuations;

    #[test]
    fn definitions_need_a_blank_line_after_text() {
        // The case from the editor: definitions appended to a list.
        assert_eq!(refdef_continuations("1. a\n2. b\n[A]: dd:urn:uuid:1\n[B]: dd:urn:uuid:2\n"), vec![2]);
        assert_eq!(refdef_continuations("Text [][A].\n[A]: dd:urn:uuid:1\n"), vec![1]);
        // Fine: blank line, after headings, code blocks and other definitions.
        assert!(refdef_continuations("Text [][A].\n\n[A]: dd:x\n[B]: dd:y\n").is_empty());
        assert!(refdef_continuations("# Titel\n[A]: dd:x\n").is_empty());
        assert!(refdef_continuations("```\ncode\n```\n[A]: dd:x\n").is_empty());
        // Inside code blocks nothing is a definition; links and footnotes are no definitions.
        assert!(refdef_continuations("```\ntext\n[A]: dd:x\n```\n").is_empty());
        assert!(refdef_continuations("Text\n[Link](x) und mehr\nText\n[^1]: Fußnote\n").is_empty());
    }
}
