//! Turns a table, image or diagram inside a Markdown text into a fragment of
//! its own with caption (STR-018). The text before it stays in the fragment
//! and keeps its URN; the object and the text after it become the first
//! subfragments. DocDir renders subfragments right after the text of their
//! parent, so the order stays – also in sections (their subfragments belong
//! to the section) and on levels with numbered IDs, where a new sibling would
//! be sorted to the end. A text that consists only of the object becomes the
//! object itself.
//!
//! dd:urn:uuid:117c68c7-47e2-4cce-9940-0bfcae738f29?rel=implement

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::{Captures, Regex};
use serde::{Deserialize, Serialize};

use crate::model::FragmentId;
use crate::ops::{self, csv_line, split_defs, uses, with_defs};
use crate::objects::{by_language, OBJECT_TYPES};
use crate::structure::{
    self as st, check_alias, html_escape, lf_text, meta_yaml, object_name, prefix_of, sibling_aliases, text_file, today, unique_alias, CreateFile,
    Impact, LinkId, Plan, PlanResult, PrefixChoice, Resolution,
};
use crate::workspace::{LinkKind, Workspace};

/// Text of a fragment that keeps only its subfragments. An empty text would
/// drop them in DocDir (`text.item.xslt` adds its placeholder only to content).
const CONTAINER: &str = "<div data-dd-placeholder=\"subfragments\"></div>\n";

/// Markdown before the object, the object's block and the Markdown after it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Parts {
    pub before: String,
    pub object: String,
    pub after: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ObjectKind {
    Table,
    Image,
    Diagram,
}

/// How a table is stored: `text.csv` or as Markdown in `text.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TableFormat {
    Csv,
    Markdown,
}

/// What an operation cannot carry over; shown before it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Loss {
    /// Column alignment (`:---:`), CSV has none.
    Alignment,
    /// Footnotes in cells: CSV has no place for their text.
    Footnotes,
    /// Pandoc attributes (`{width=50%}`, `{#id}`).
    Attributes,
    /// Title of an image besides its alternative text.
    Title,
}

/// What a promotion creates, for the dialog.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Promotion {
    pub kind: ObjectKind,
    /// Content file of the object, e.g. `object.png` (tables: see `formats`).
    pub file: String,
    /// Caption found at the object.
    pub caption: String,
    /// Possible formats of a table, the suggested one first.
    pub formats: Vec<TableFormat>,
    /// Lost when a table is stored as CSV.
    pub csv_losses: Vec<Loss>,
    /// Lost in any case.
    pub losses: Vec<Loss>,
    /// The fragment itself becomes the object (it holds nothing else).
    pub in_place: bool,
    /// The text before the object is empty: the fragment only groups.
    pub container: bool,
    /// Text after the object becomes a further fragment.
    pub rest: bool,
    /// Links to the fragment that may have meant the part moving away.
    #[serde(skip)]
    pub links: Vec<Impact>,
}

/// Choices of the dialog.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    pub caption: String,
    /// Name (alias) of the object; default: from the caption.
    pub alias: Option<String>,
    /// Format of a table; default: the suggested one.
    pub format: Option<TableFormat>,
}

/// What to do with a link to the original fragment.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum LinkChoice {
    /// Leave it on the original fragment, the parent of the new ones (default).
    Keep,
    /// Point it to the new table or figure.
    Object,
    /// Point it to the text after the object.
    Rest,
    /// Point it to another fragment.
    Update { urn: String },
    /// Remove the link; its text stays.
    Remove,
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("valid regex"))
}

// ---------------------------------------------------------------- analysis

struct Object {
    kind: ObjectKind,
    caption: String,
    losses: Vec<Loss>,
    body: Body,
}

enum Body {
    Table {
        /// Table with its caption removed, as Markdown.
        markdown: String,
        csv: Option<Vec<Vec<String>>>,
        csv_losses: Vec<Loss>,
    },
    Image {
        ext: String,
        data: Vec<u8>,
        /// Local file the image comes from.
        file: Option<PathBuf>,
    },
    Diagram { ext: String, source: String },
}

/// The parts without reference definitions, the object and all definitions.
struct Analysis {
    before: String,
    after: String,
    object: Object,
    defs: Vec<(String, String)>,
}

fn analyse(dir: &Path, old: &str, p: &Parts) -> PlanResult<Analysis> {
    let (mut before, d1) = split_defs(&p.before);
    let (object, d2) = split_defs(&p.object);
    let (mut after, d3) = split_defs(&p.after);
    let (_, d0) = split_defs(old);
    let defs = ops::merge_defs(&[&d0, &d1, &d2, &d3])?;
    let object = object.trim_matches('\n').to_string();
    let found = if let Some(d) = diagram(dir, &object)? {
        d
    } else if let Some(i) = image(dir, &object, &defs, true)? {
        i
    } else if is_table(&object) {
        table(&object, &mut before, &mut after, &defs)
    } else {
        return Err("there is no table, image or diagram at the cursor".into());
    };
    Ok(Analysis { before: before.trim_end().into(), after: after.trim().into(), object: found, defs })
}

// ................................................................. diagrams

/// Value of `key=…` in a Pandoc attribute block.
fn attribute(info: &str, key: &str) -> Option<String> {
    let at = info.find(&format!("{key}="))? + key.len() + 1;
    let rest = &info[at..];
    Some(match rest.strip_prefix('"') {
        Some(q) => q[..q.find('"')?].to_string(),
        None => rest.split([' ', '\t', '}']).next()?.to_string(),
    })
}

fn diagram(dir: &Path, block: &str) -> PlanResult<Option<Object>> {
    static OPEN: OnceLock<Regex> = OnceLock::new();
    static LANG: OnceLock<Regex> = OnceLock::new();
    let mut lines = block.lines();
    let first = lines.next().unwrap_or("");
    let Some(open) = re(&OPEN, r"^ {0,3}(`{3,}|~{3,})(.*)$").captures(first) else { return Ok(None) };
    let info = open[2].trim();
    // The languages of all formats: a new one is converted without changes here.
    let pattern = || {
        let all: Vec<&str> = OBJECT_TYPES.iter().flat_map(|o| o.languages).copied().collect();
        Regex::new(&format!(r"(?i)(?:^|[\s{{.=])({})(?:$|[\s}}])", all.join("|"))).expect("valid regex")
    };
    let Some(format) = LANG.get_or_init(pattern).captures(info).and_then(|c| by_language(&c[1])) else { return Ok(None) };
    let mut body: Vec<&str> = lines.collect();
    if body.last().is_some_and(|l| l.trim().starts_with(&open[1])) {
        body.pop();
    }
    let mut source = body.join("\n");
    // DocDir's code include appends the file to the block.
    if let Some(file) = attribute(info, "include") {
        let path = dir.join(&file);
        if !source.is_empty() {
            source.push('\n');
        }
        source.push_str(&fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?);
    }
    if source.trim().is_empty() {
        return Err("the diagram is empty".into());
    }
    if let Some(e) = format.envelope.as_ref().filter(|e| !source.lines().any(|l| l.trim_start().starts_with(e.marker))) {
        source = format!("{}\n{}\n{}", e.start, source.trim_end(), e.end);
    }
    let caption = attribute(info, "caption").unwrap_or_default();
    // The language and what is carried over; anything else gets lost.
    static KNOWN: OnceLock<Regex> = OnceLock::new();
    let other = re(&KNOWN, r#"(?:include|caption)=(?:"[^"]*"|[^\s}]*)"#).replace_all(info, "").to_string();
    let other = LANG.get().expect("set above").replace(&other, "").replace(['{', '}', '.', '=', ' ', '\t'], "");
    let losses = if other.is_empty() { Vec::new() } else { vec![Loss::Attributes] };
    Ok(Some(Object { kind: ObjectKind::Diagram, caption, losses, body: Body::Diagram { ext: format.ext.into(), source } }))
}

// ................................................................... images

/// Plain text of a caption for `figcaption` (DocDir reads it as XHTML).
fn plain(s: &str) -> String {
    static LINK: OnceLock<Regex> = OnceLock::new();
    static MARK: OnceLock<Regex> = OnceLock::new();
    static ESC: OnceLock<Regex> = OnceLock::new();
    let s = re(&LINK, r"\[([^\]]*)\](?:\([^)]*\)|\[[^\]]*\])").replace_all(s, "$1");
    let s = re(&MARK, r"(?:\*\*|__)(\S(?:.*?\S)?)(?:\*\*|__)|\*(\S(?:.*?\S)?)\*|`([^`]+)`").replace_all(&s, "$1$2$3");
    let s = re(&ESC, r"\\([[:punct:]])").replace_all(&s, "$1");
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `%20` and the like in an address.
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(v) => {
                out.push(v);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

fn has_scheme(target: &str) -> bool {
    static SCHEME: OnceLock<Regex> = OnceLock::new();
    re(&SCHEME, r"^(?:[A-Za-z][A-Za-z0-9+.-]+:|//|dd/)").is_match(target)
}

/// Without `load`, only checks that the picture exists.
fn image(dir: &Path, block: &str, defs: &[(String, String)], load: bool) -> PlanResult<Option<Object>> {
    static IMAGE: OnceLock<Regex> = OnceLock::new();
    static INLINE: OnceLock<Regex> = OnceLock::new();
    let pattern = r"(?s)^!\[((?:[^\]\\]|\\.|\[[^\]]*\](?:\([^)]*\)|\[[^\]]*\])?)*)\](?:\((.*?)\)|\[([^\]]*)\])?\s*(\{[^}]*\})?$";
    let Some(c) = re(&IMAGE, pattern).captures(block.trim()) else {
        return Ok(None);
    };
    let alt = c.get(1).map_or("", |m| m.as_str());
    let address = match (c.get(2), c.get(3)) {
        (Some(inline), _) => inline.as_str().trim().to_string(),
        (None, label) => {
            let label = label.map(|l| l.as_str()).filter(|l| !l.is_empty()).unwrap_or(alt);
            defs.iter().find(|(l, _)| l.eq_ignore_ascii_case(label)).map(|(_, u)| u.clone()).ok_or("the address of the image is missing")?
        }
    };
    let parts = re(&INLINE, r#"(?s)^(?:<([^>]*)>|(\S+))(?:\s+["'(](.*)["')])?$"#).captures(&address).ok_or("the address of the image is missing")?;
    let target = parts.get(1).or(parts.get(2)).map_or("", |m| m.as_str());
    let title = parts.get(3).map_or("", |m| m.as_str());
    let (ext, data, file) = if let Some(uri) = target.strip_prefix("data:") {
        let (kind, data) = uri.split_once(";base64,").ok_or("only base64 images can be converted")?;
        let ext = kind.strip_prefix("image/").unwrap_or(kind).trim_end_matches("+xml").to_string();
        (ext, crate::b64::decode(data).map_err(|_| "only base64 images can be converted")?, None)
    } else if has_scheme(target) {
        return Err("only images stored with the document can be converted; save the image locally first".into());
    } else {
        let path = dir.join(target);
        let path = if path.is_file() { path } else { dir.join(percent_decode(target)) };
        if !load && !path.is_file() {
            return Err(format!("cannot read {}", path.display()));
        }
        let data = if load { fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))? } else { Vec::new() };
        (path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default(), data, Some(path))
    };
    // DocDir draws diagram sources; as image only finished pictures count.
    object_name(&ext)?;
    let mut losses = Vec::new();
    if c.get(4).is_some() {
        losses.push(Loss::Attributes);
    }
    if !title.is_empty() && !alt.trim().is_empty() && plain(title) != plain(alt) {
        losses.push(Loss::Title);
    }
    let caption = plain(if alt.trim().is_empty() { title } else { alt });
    Ok(Some(Object { kind: ObjectKind::Image, caption, losses, body: Body::Image { ext, data, file } }))
}

// ................................................................... tables

fn is_table(block: &str) -> bool {
    static PIPE: OnceLock<Regex> = OnceLock::new();
    static GRID: OnceLock<Regex> = OnceLock::new();
    static DASHES: OnceLock<Regex> = OnceLock::new();
    let lines: Vec<&str> = block.lines().collect();
    if lines.len() < 2 || block.trim_start().starts_with('<') {
        return false;
    }
    lines.iter().any(|l| l.contains('-') && l.contains('|') && re(&PIPE, r"^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$").is_match(l))
        || lines.iter().any(|l| re(&GRID, r"^\s*\+[-=:+]+\+\s*$").is_match(l))
        // Simple and multiline tables: at least two groups of dashes.
        || lines.iter().any(|l| re(&DASHES, r"^\s*-{2,}(\s+-{2,})+\s*$").is_match(l))
}

/// Caption of a Pandoc table (`Table: …`, `: …`), if `block` is one.
fn table_caption(block: &str) -> Option<String> {
    static CAPTION: OnceLock<Regex> = OnceLock::new();
    let c = re(&CAPTION, r"(?s)^\s*(?:[Tt]able)?:\s+(\S.*)$").captures(block)?;
    Some(c[1].split_whitespace().collect::<Vec<_>>().join(" "))
}

/// The first or last block (paragraph) of a text and the rest.
fn edge_block(text: &str, first: bool) -> (String, String) {
    let lines: Vec<&str> = text.trim_matches('\n').lines().collect();
    let blank = |l: &&str| l.trim().is_empty();
    if first {
        let end = lines.iter().position(blank).unwrap_or(lines.len());
        (lines[..end].join("\n"), lines[end..].join("\n"))
    } else {
        let start = lines.iter().rposition(blank).map_or(0, |i| i + 1);
        (lines[start..].join("\n"), lines[..start].join("\n"))
    }
}

fn table(block: &str, before: &mut String, after: &mut String, defs: &[(String, String)]) -> Object {
    static ALIGN: OnceLock<Regex> = OnceLock::new();
    static ATTRS: OnceLock<Regex> = OnceLock::new();
    // The caption stands in the block, or in the paragraph after or before it.
    let lines: Vec<&str> = block.lines().collect();
    let mut caption = None;
    let mut rows = lines.as_slice();
    if let Some(i) = lines.iter().rposition(|l| table_caption(l).is_some() && !l.contains('|')) {
        if i + 1 == lines.len() || !is_table(&lines[..i].join("\n")) {
            let (table, cap) = if i == 0 { (&lines[1..], &lines[..1]) } else { (&lines[..i], &lines[i..]) };
            if is_table(&table.join("\n")) {
                caption = table_caption(&cap.join("\n"));
                rows = table;
            }
        } else {
            caption = table_caption(&lines[i..].join("\n"));
            rows = &lines[..i];
        }
    }
    if caption.is_none() {
        let (next, rest) = edge_block(after, true);
        if let Some(c) = table_caption(&next) {
            caption = Some(c);
            *after = rest;
        }
    }
    if caption.is_none() {
        let (prev, rest) = edge_block(before, false);
        // Pandoc gives a caption between two tables to the first one.
        if let Some(c) = table_caption(&prev).filter(|_| !is_table(&edge_block(&rest, false).0)) {
            caption = Some(c);
            *before = rest;
        }
    }
    let mut losses = Vec::new();
    let mut caption = caption.unwrap_or_default();
    if let Some(m) = re(&ATTRS, r"\s*\{[#.][^}]*\}$").find(&caption) {
        caption.truncate(m.start());
        losses.push(Loss::Attributes);
    }
    let markdown = rows.join("\n");
    let mut csv_losses = Vec::new();
    let cells = ops::parse_md_table(&markdown).and_then(|(header, body, _)| {
        let n = header.len();
        // Pandoc drops cells beyond the header: as CSV they would show up.
        if body.iter().any(|r| r.len() > n) {
            return None;
        }
        let mut all = vec![header];
        // Pandoc fills short rows.
        all.extend(body.into_iter().map(|mut r| {
            r.resize(n, String::new());
            r
        }));
        // DocDir takes a row of empty cells as the start of the caption and
        // a single row as content without header.
        let clear = all.len() > 1 && all.iter().all(|r| r.iter().any(|c| !c.is_empty()));
        clear.then_some(all)
    });
    let csv = cells.map(|all| {
        if rows.iter().any(|l| l.contains(':') && re(&ALIGN, r"^\s*\|?[\s:|-]*:[\s:|-]*$").is_match(l)) {
            csv_losses.push(Loss::Alignment);
        }
        if all.iter().flatten().any(|c| c.contains("[^") || c.contains("^[")) {
            csv_losses.push(Loss::Footnotes);
        }
        all.into_iter().map(|r| r.iter().map(|c| csv_cell(&inline_refs(c, defs))).collect()).collect()
    });
    Object { kind: ObjectKind::Table, caption, losses, body: Body::Table { markdown, csv, csv_losses } }
}

/// Reference links as inline links: a CSV file has no definitions.
fn inline_refs(s: &str, defs: &[(String, String)]) -> String {
    static REF: OnceLock<Regex> = OnceLock::new();
    re(&REF, r"\[([^\]\[]*)\]\[([^\]\[]*)\]")
        .replace_all(s, |c: &Captures| {
            let label = if c[2].is_empty() { &c[1] } else { &c[2] };
            match defs.iter().find(|(l, _)| l.eq_ignore_ascii_case(label)) {
                Some((_, url)) => format!("[{}]({url})", &c[1]),
                None => c[0].to_string(),
            }
        })
        .into_owned()
}

/// DocDir reads CSV cells as Markdown *blocks*, cells of a pipe table only
/// hold inline text: a leading list, heading or quote marker is escaped.
fn csv_cell(s: &str) -> String {
    static BLOCK: OnceLock<Regex> = OnceLock::new();
    static NUMBER: OnceLock<Regex> = OnceLock::new();
    if re(&BLOCK, r"^(?:[-+*](?:\s|$)|#{1,6}\s|>|:\s|(?:-\s*){3,}$|(?:\*\s*){3,}$|(?:_\s*){3,}$)").is_match(s) {
        return format!("\\{s}");
    }
    re(&NUMBER, r"^(\d+|[A-Za-z])([.)])(\s|$)").replace(s, r"$1\$2$3").into_owned()
}

// -------------------------------------------------------------- suggestion

/// The first table, image or diagram within the text of `id` that can become
/// a fragment of its own, as bytes and kind (CHK-007). A table alone in its
/// text is one already; texts that place their subfragments cannot change.
pub(crate) fn first_inline(ws: &Workspace, id: FragmentId) -> Option<(usize, usize, ObjectKind)> {
    let f = ws.get(id);
    let text = f.text.as_deref()?;
    if !matches!(f.content, crate::model::Content::Markdown) || text.contains("data-dd-placeholder=\"subfragments\"") {
        return None;
    }
    let blocks = top_blocks(text);
    let defs = split_defs(text).1;
    let kind = |b: &str| {
        if matches!(diagram(&f.dir, b), Ok(Some(_))) {
            Some(ObjectKind::Diagram)
        } else if b.starts_with("```") || b.starts_with("~~~") {
            None // other code
        } else if matches!(image(&f.dir, b, &defs, false), Ok(Some(_))) {
            Some(ObjectKind::Image)
        } else {
            is_table(b).then_some(ObjectKind::Table)
        }
    };
    let (start, end, found) = blocks.iter().find_map(|&(a, b)| Some((a, b, kind(&text[a..b])?)))?;
    let other = |&(a, b): &(usize, usize)| a != start && table_caption(&text[a..b]).is_none() && !split_defs(&text[a..b]).0.trim().is_empty();
    (found != ObjectKind::Table || blocks.iter().any(other)).then_some((start, end, found))
}

/// Blocks of a Markdown text that start at the margin, as bytes. Fenced code
/// is one block; what belongs to a list or is indented code is left out.
fn top_blocks(text: &str) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut fence: Option<String> = None;
    let mut open = false;
    let mut at = 0;
    for line in text.split('\n') {
        let start = at;
        at += line.len() + 1;
        let end = start + line.trim_end().len();
        let marks: String = line.trim_start().chars().take_while(|c| matches!(c, '`' | '~')).collect();
        if let Some(f) = &fence {
            if open {
                out.last_mut().expect("an open block").1 = end;
            }
            if marks.starts_with(f.as_str()) {
                fence = None;
                open = false;
            }
            continue;
        }
        let fenced = marks.len() >= 3 && !line.trim_start()[marks.len()..].contains('`');
        if line.trim().is_empty() {
            open = false;
        } else if (!open || fenced) && !line.starts_with([' ', '\t']) {
            out.push((start, end));
            open = true;
        } else if open {
            out.last_mut().expect("an open block").1 = end;
        }
        if fenced {
            fence = Some(marks);
        }
    }
    out
}

// ------------------------------------------------------------------ planning

/// Checks the fragment; returns the path and text of its `text.md`.
fn source(ws: &Workspace, id: FragmentId) -> PlanResult<(PathBuf, String)> {
    let f = ws.get(id);
    if f.yaml_source.is_some() || f.generated {
        return Err("generated texts cannot be converted".into());
    }
    let path = ops::markdown_file(ws, id).ok_or("only objects in Markdown texts can be converted")?;
    let old = ops::read(&path)?;
    Ok((path, old))
}

/// What a promotion creates and which links point to the fragment.
pub fn promotion(ws: &Workspace, id: FragmentId, parts: &Parts) -> PlanResult<Promotion> {
    let (_, old) = source(ws, id)?;
    let a = analyse(&ws.get(id).dir, &old, parts)?;
    let (in_place, container) = shape(ws, id, &a)?;
    let (file, formats, csv_losses) = match &a.object.body {
        Body::Table { csv, csv_losses, .. } => {
            let formats = match csv {
                None => vec![TableFormat::Markdown],
                Some(_) if csv_losses.is_empty() => vec![TableFormat::Csv, TableFormat::Markdown],
                Some(_) => vec![TableFormat::Markdown, TableFormat::Csv],
            };
            (String::new(), formats, csv_losses.clone())
        }
        Body::Image { ext, .. } | Body::Diagram { ext, .. } => (object_name(ext)?, Vec::new(), Vec::new()),
    };
    Ok(Promotion {
        kind: a.object.kind,
        file,
        caption: a.object.caption,
        formats,
        csv_losses,
        losses: a.object.losses,
        in_place,
        container,
        rest: !a.after.is_empty(),
        links: if in_place { Vec::new() } else { affected_links(ws, id) },
    })
}

/// Whether the fragment becomes the object itself or only groups.
fn shape(ws: &Workspace, id: FragmentId, a: &Analysis) -> PlanResult<(bool, bool)> {
    let f = ws.get(id);
    if a.before.contains("data-dd-placeholder=\"subfragments\"") || a.after.contains("data-dd-placeholder=\"subfragments\"") {
        return Err("the text places its subfragments itself (placeholder); the order would change".into());
    }
    let empty = a.before.trim().is_empty();
    let in_place = empty && a.after.is_empty() && f.children.is_empty() && f.item_type.is_none() && f.parent.is_some();
    Ok((in_place, empty && !in_place))
}

/// Links to the fragment itself (not to its subfragments, which stay). Links
/// in its own text move along; read-only sources cannot be changed.
fn affected_links(ws: &Workspace, id: FragmentId) -> Vec<Impact> {
    let f = ws.get(id);
    let own = f.content_file.as_ref().map(|c| f.dir.join(c));
    let subtree: HashSet<FragmentId> = ws.walk(id).into_iter().collect();
    let Some(urn) = &f.urn else { return Vec::new() };
    let mut out: Vec<Impact> = ws
        .incoming(urn)
        .iter()
        .filter(|r| r.kind != LinkKind::Implicit && !ws.is_external(r.from) && ws.get(r.from).yaml_source.is_none())
        .map(|r| {
            let l = ws.link(*r);
            let path = ws.get(r.from).dir.join(&l.file);
            Impact { id: LinkId { path, byte: l.start.byte }, kind: r.kind, from: r.from, to: id, rel: l.uri.rel().map(str::to_string) }
        })
        .filter(|i| Some(&i.id.path) != own.as_ref())
        .collect();
    // Links from outside first: those are the ones easily overlooked.
    out.sort_by(|a, b| (subtree.contains(&a.from), &a.id.path, a.id.byte).cmp(&(subtree.contains(&b.from), &b.id.path, b.id.byte)));
    out
}

/// Names for new first subfragments, sorted before the existing ones. Other
/// than for siblings the level's scheme does not matter: `10_Tbl` sorts
/// before `STR-001!`. Without room the numbered prefixes are renumbered.
fn front_names(ws: &Workspace, id: FragmentId, aliases: &[String], plan: &mut Plan) -> PlanResult<Vec<String>> {
    let siblings = &ws.get(id).children;
    let k = aliases.len() as u64;
    let named = |n: u64, width: usize, i: usize| format!("{n:0width$}_{}", aliases[i]);
    let Some(first) = siblings.first().map(|s| ws.get(*s)) else {
        return Ok((0..aliases.len()).map(|i| named((i as u64 + 1) * 10, 2, i)).collect());
    };
    let names: Option<Vec<String>> = match prefix_of(&first.dir_name) {
        Some((n, width)) if n > k => Some((0..aliases.len()).map(|i| named((i as u64 + 1) * n / (k + 1), width, i)).collect()),
        Some(_) => None,
        None => Some((0..aliases.len()).map(|i| named((i as u64 + 1) * 10, 2, i)).collect()),
    };
    if let Some(names) = names.filter(|n| n.last() < Some(&first.dir_name)) {
        return Ok(names);
    }
    let prefixed = siblings.iter().filter(|s| prefix_of(&ws.get(**s).dir_name).is_some()).count() as u64;
    let width = ((prefixed + k) * 10).to_string().len().max(2);
    let names: Vec<String> = (0..aliases.len()).map(|i| named((i as u64 + 1) * 10, width, i)).collect();
    let mut order = names.clone();
    let mut n = k;
    for s in siblings {
        let f = ws.get(*s);
        let new = match prefix_of(&f.dir_name) {
            Some(_) => {
                n += 1;
                format!("{:0width$}_{}", n * 10, f.dir_name.split_once('_').map_or("", |x| x.1))
            }
            None => f.dir_name.clone(),
        };
        if new != f.dir_name {
            plan.renames.push((f.dir.clone(), f.dir.with_file_name(&new)));
        }
        order.push(new);
    }
    if !order.windows(2).all(|w| w[0] < w[1]) {
        return Err("there is no free sort prefix before the subfragments".into());
    }
    let level = ws.get(id).dir.clone();
    plan.prefix_choice = Some(PrefixChoice { gap: None, widened: level.join(&names[0]), renames: plan.renames.clone(), level });
    Ok(names)
}

/// Relative paths of a text that moves one directory down (`img.png`,
/// `include=./x`), as far as they name existing files.
fn rebase(text: &str, dir: &Path) -> String {
    static PATHS: OnceLock<Regex> = OnceLock::new();
    re(&PATHS, r#"(\]\(<?|include="?)([^\s"'<>(){}#?]+)"#)
        .replace_all(text, |c: &Captures| {
            let target = &c[2];
            if has_scheme(target) || target.starts_with('/') || !(dir.join(target).exists() || dir.join(percent_decode(target)).exists()) {
                return c[0].to_string();
            }
            format!("{}../{}", &c[1], target.trim_start_matches("./"))
        })
        .into_owned()
}

fn new_file(plan: &mut Plan, dir: &Path) -> String {
    let urn = crate::new_urn();
    plan.creates.push(text_file(dir.join("name.txt"), format!("{urn}\n")));
    plan.creates.push(text_file(dir.join("meta.yaml"), meta_yaml(&[])));
    urn
}

/// Whether the image file can go: it lies in the fragment itself and no
/// text of the workspace uses it any more.
fn unused_image(ws: &Workspace, id: FragmentId, file: &Path, a: &Analysis) -> bool {
    let Some(name) = file.file_name().map(|n| n.to_string_lossy().into_owned()) else { return false };
    let own_dir = file.parent().and_then(|p| p.canonicalize().ok()) == ws.get(id).dir.canonicalize().ok();
    let names = |t: &str| t.contains(&name) || percent_decode(t).contains(&name);
    own_dir && !names(&a.before) && !names(&a.after) && !ws.fragments.iter().any(|f| f.id != id && f.text.as_deref().is_some_and(names))
}

/// Writes the object into `dir` (new, or the fragment itself in place).
fn write_object(plan: &mut Plan, dir: &Path, a: &Analysis, o: &Options, base: &Path, in_place: bool) -> PlanResult<()> {
    let caption = o.caption.split_whitespace().collect::<Vec<_>>().join(" ");
    let object = match &a.object.body {
        Body::Table { markdown, csv, csv_losses } => {
            let format = o.format.unwrap_or(if csv.is_some() && csv_losses.is_empty() { TableFormat::Csv } else { TableFormat::Markdown });
            if format == TableFormat::Markdown {
                let mut text = if in_place { markdown.clone() } else { rebase(markdown, base) };
                if !caption.is_empty() {
                    text.push_str(&format!("\n\nTable: {caption}"));
                }
                plan.creates.push(text_file(dir.join("text.md"), with_defs(&text, &a.defs)));
                return Ok(());
            }
            let rows = csv.as_ref().ok_or("this table cannot be stored as CSV")?;
            let mut text: String = rows.iter().map(|r| csv_line(r) + "\n").collect();
            if !in_place {
                text = rebase(&text, base);
            }
            if !caption.is_empty() {
                // DocDir: a row of empty fields, then the caption, both as wide as the header.
                let mut cells = vec![String::new(); rows[0].len()];
                // One column: `""`, as DocDir skips blank lines.
                text.push_str(&if cells.len() == 1 { "\"\"\n".to_string() } else { csv_line(&cells) + "\n" });
                cells[0] = inline_refs(&caption, &a.defs);
                text.push_str(&format!("{}\n", csv_line(&cells)));
            }
            plan.creates.push(text_file(dir.join("text.csv"), lf_text(&text)));
            return Ok(());
        }
        Body::Image { ext, data, .. } => (object_name(ext)?, None, Some(data.clone())),
        Body::Diagram { ext, source } => (object_name(ext)?, Some(lf_text(source)), None),
    };
    let (name, text, data) = object;
    let mut target = dir.to_path_buf();
    if !caption.is_empty() {
        // DocDir figure: caption in the figure, the picture as its subfragment.
        plan.creates.push(text_file(dir.join("type.txt"), "figure\n".into()));
        plan.creates.push(text_file(dir.join("text.txt"), format!("<figcaption>{}</figcaption>\n", html_escape(&caption))));
        target = dir.join("Img");
        new_file(plan, &target);
    }
    plan.creates.push(CreateFile { path: target.join(name), text, data });
    Ok(())
}

/// Plans the promotion (STR-018). `links` holds the choices for the links of
/// [`promotion`]; links without a choice stay on the original fragment.
pub fn plan_promote(
    ws: &Workspace,
    id: FragmentId,
    parts: &Parts,
    options: &Options,
    links: &[(LinkId, LinkChoice)],
    lineage: Option<PathBuf>,
) -> PlanResult<Plan> {
    let f = ws.get(id);
    let (path, old) = source(ws, id)?;
    let a = analyse(&f.dir, &old, parts)?;
    let (in_place, container) = shape(ws, id, &a)?;
    let urn = f.urn.clone().ok_or("the fragment has no URN")?;
    let mut plan = Plan::default();
    let mut successors = vec![urn.clone()];

    if in_place {
        write_object(&mut plan, &f.dir, &a, options, &f.dir, true)?;
        if !plan.creates.iter().any(|c| c.path == path) {
            plan.deletes.push(path);
        }
        plan.focus = Some(f.dir.clone());
    } else {
        let style = crate::alias_style::style_for(ws, id);
        let mut taken = sibling_aliases(ws, &f.children);
        let alias = match options.alias.as_deref().map(|x| x.trim().trim_end_matches('!')).filter(|x| !x.is_empty()) {
            Some(own) => {
                check_alias(own)?;
                if taken.contains(own) {
                    return Err(format!("the name '{own}' is already used on this level"));
                }
                own.to_string()
            }
            None => {
                let fallback = match a.object.kind {
                    ObjectKind::Table => "Tabelle",
                    ObjectKind::Image => "Bild",
                    ObjectKind::Diagram => "Diagramm",
                };
                let caption = plain(&options.caption);
                unique_alias(&crate::alias_style::alias_in_style(if caption.is_empty() { fallback } else { &caption }, style), &taken)
            }
        };
        taken.insert(alias.clone());
        let mut aliases = vec![alias];
        if !a.after.is_empty() {
            let title = plain(a.after.lines().next().unwrap_or("").trim_start_matches(['#', '-', '*', '>', '|', ' ']));
            aliases.push(unique_alias(&crate::alias_style::alias_in_style(&title, style), &taken));
        }
        let names = front_names(ws, id, &aliases, &mut plan)?;

        let dir = f.dir.join(&names[0]);
        let object_urn = new_file(&mut plan, &dir);
        write_object(&mut plan, &dir, &a, options, &f.dir, false)?;
        successors.push(object_urn.clone());
        let mut rest_urn = None;
        if let Some(name) = names.get(1) {
            let dir = f.dir.join(name);
            let u = new_file(&mut plan, &dir);
            plan.creates.push(text_file(dir.join("text.md"), with_defs(&rebase(&a.after, &f.dir), &a.defs)));
            successors.push(u.clone());
            rest_urn = Some(u);
        }

        // Definitions nobody uses stay where they are.
        let stays: Vec<(String, String)> =
            a.defs.iter().filter(|(l, _)| uses(&a.before, l) || !(uses(&parts.object, l) || uses(&a.after, l))).cloned().collect();
        let mut text = if container { CONTAINER.to_string() } else { lf_text(&a.before) };
        if !stays.is_empty() {
            text.push('\n');
            text.push_str(&stays.iter().map(|(l, u)| format!("[{l}]: {u}\n")).collect::<String>());
        }

        let resolutions: Vec<(LinkId, Resolution)> = links
            .iter()
            .filter_map(|(link, choice)| {
                let to = |urn: &String| Resolution::Update { urn: urn.clone() };
                let r = match choice {
                    LinkChoice::Keep => return None,
                    LinkChoice::Object => to(&object_urn),
                    LinkChoice::Rest => match &rest_urn {
                        Some(u) => to(u),
                        None => return Some(Err("there is no text after the object".to_string())),
                    },
                    LinkChoice::Update { urn: u } if *u == urn => return None,
                    LinkChoice::Update { urn: u } => to(u),
                    LinkChoice::Remove => Resolution::Remove,
                };
                Some(Ok((link.clone(), r)))
            })
            .collect::<PlanResult<_>>()?;
        // Only the links offered: own text and read-only sources are left alone.
        let offered: HashSet<(PathBuf, usize)> = affected_links(ws, id).into_iter().map(|i| (i.id.path, i.id.byte)).collect();
        if resolutions.iter().any(|(l, _)| !offered.contains(&(l.path.clone(), l.byte))) {
            return Err("the links have changed; please run the operation again".into());
        }
        let r = st::resolve_links(ws, &resolutions, true)?;
        plan.edits = r.edits;
        plan.deletes = r.deletes;
        plan.edits.push(ops::replace_file(&path, &old, text));
        plan.focus = Some(dir);
    }
    if let Body::Image { file: Some(file), .. } = &a.object.body {
        if unused_image(ws, id, file, &a) && !plan.creates.iter().any(|c| crate::path_key(&c.path) == crate::path_key(file)) {
            plan.deletes.push(file.clone());
        }
    }
    ops::log(
        &mut plan,
        lineage,
        serde_json::json!({ "op": "promote", "date": today(), "urn": urn, "alias": ws.alias_path(id), "successors": successors }),
    );
    Ok(plan)
}
