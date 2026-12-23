//! Export of a DocDir article to GitHub Markdown (DOC-002), e.g. to generate
//! the READMEs from the manuals `doc/VDDMan*`.
//!
//! DocDir itself renders PDF, HTML and lists, but no Markdown. The export
//! works on the WorkingDir like DocDir: heading levels follow the fragment
//! depth, links inside the article become anchors, links to other
//! documents become speaking names, `{include=…}` blocks are resolved.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use regex::{Captures, Regex};

use crate::document::{document_model, DocFragment, DocLink};
use crate::md_table::{cell_source, gfm_row};
use crate::model::{Content, FragmentId};
use crate::naming::ElementKind;
use crate::workspace::{LinkKind, Workspace};

/// Options of the export.
#[derive(Debug, Clone, Default)]
pub struct MdOptions {
    /// Directory of the output file; image paths are made relative to it.
    pub out_dir: Option<PathBuf>,
    /// Text of a leading HTML comment (e.g. "generated from …, do not edit").
    pub header: Option<String>,
}

/// GitHub's heading anchor: lower case, punctuation removed, spaces → `-`.
pub fn slug(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

/// Relative path from directory `from` to `to` with `/` separators.
fn relative(from: &Path, to: &Path) -> String {
    let a: Vec<Component> = from.components().collect();
    let b: Vec<Component> = to.components().collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<String> = vec!["..".to_string(); a.len() - common];
    parts.extend(b[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    parts.join("/")
}

struct Ctx<'a> {
    fragments: &'a [DocFragment],
    /// Anchor per fragment index (sections, and the article title).
    anchors: HashMap<usize, String>,
    by_urn: HashMap<&'a str, usize>,
    parents: Vec<Option<usize>>,
}

impl Ctx<'_> {
    /// Anchor of the fragment or of its nearest enclosing section.
    fn anchor_for(&self, mut i: usize) -> Option<&str> {
        loop {
            if let Some(a) = self.anchors.get(&i) {
                return Some(a);
            }
            i = self.parents[i]?;
        }
    }

    /// Markdown for a DocDir link with optional link text.
    fn link(&self, l: &DocLink, text: Option<&str>) -> String {
        let name = l.target_name.clone().unwrap_or_else(|| l.target_urn.clone());
        let shown = text.filter(|t| !t.trim().is_empty()).map(str::to_string).unwrap_or_else(|| match &l.target_label {
            Some(label) if l.target_kind == Some(ElementKind::Section) => format!("{label} {name}"),
            _ => name.clone(),
        });
        match self.by_urn.get(l.target_urn.as_str()).and_then(|i| self.anchor_for(*i)) {
            Some(anchor) => format!("[{shown}](#{anchor})"),
            None if text.is_some_and(|t| !t.trim().is_empty()) => shown,
            None => format!("*{shown}*"),
        }
    }
}

/// Exports `article` (and its subfragments) to Markdown.
pub fn export_markdown(ws: &Workspace, article: FragmentId, opts: &MdOptions) -> String {
    let lang = match ws.get(article).meta_str("language") {
        Some(l) if l.starts_with("de") => "de",
        _ => "en",
    };
    let model = document_model(ws, article, lang);
    let fragments = &model.fragments;

    // Parents by depth (document order).
    let mut parents = Vec::with_capacity(fragments.len());
    let mut stack: Vec<usize> = Vec::new();
    for (i, f) in fragments.iter().enumerate() {
        stack.truncate(f.depth as usize);
        parents.push(stack.last().copied());
        stack.push(i);
    }

    // Anchors of sections, unique like GitHub (`-1`, `-2` for duplicates).
    let mut used: HashMap<String, usize> = HashMap::new();
    let mut anchors = HashMap::new();
    for (i, f) in fragments.iter().enumerate() {
        // Sections get heading anchors; items with an article-unique alias
        // (`STR-001!`) get an explicit anchor named after the alias.
        let base = if i == 0 || f.kind == ElementKind::Section {
            Some(slug(&f.name))
        } else if is_id(f) {
            Some(slug(&f.alias))
        } else {
            None
        };
        if let Some(base) = base {
            let n = used.entry(base.clone()).or_insert(0);
            anchors.insert(i, if *n == 0 { base.clone() } else { format!("{base}-{n}") });
            *n += 1;
        }
    }
    let by_urn = fragments.iter().enumerate().filter_map(|(i, f)| Some((f.urn.as_deref()?, i))).collect();
    let ctx = Ctx { fragments, anchors, by_urn, parents };

    let mut blocks: Vec<String> = Vec::new();
    if let Some(h) = &opts.header {
        blocks.push(format!("<!-- {h} -->"));
    }
    for (i, f) in fragments.iter().enumerate() {
        let block = match &f.content {
            Content::Markdown | Content::ListItem => markdown(&ctx, i, f),
            Content::Html if f.item_type.as_deref() == Some("figure") => String::new(), // caption goes with the image
            Content::Html => f.source.clone().unwrap_or_default().lines().filter(|l| !l.contains("data-dd-placeholder")).collect::<Vec<_>>().join("\n"),
            Content::Csv => csv_table(f.source.as_deref().unwrap_or("")),
            Content::Object { ext } => object(&ctx, i, f, ext, opts),
            Content::Reference => f.links.first().map(|l| format!("> {}", ctx.link(l, None))).unwrap_or_default(),
            _ => String::new(),
        };
        let block = block.trim_matches('\n').to_string();
        if !block.trim().is_empty() {
            blocks.push(block);
        }
    }
    let mut out = blocks.join("\n\n");
    static BLANKS: OnceLock<Regex> = OnceLock::new();
    out = BLANKS.get_or_init(|| Regex::new(r"\n{3,}").unwrap()).replace_all(&out, "\n\n").into_owned();
    out.push('\n');
    out
}

/// Fragment with an article-unique alias such as a requirement ID.
fn is_id(f: &DocFragment) -> bool {
    f.rel_path.ends_with('!')
}

fn markdown(ctx: &Ctx, i: usize, f: &DocFragment) -> String {
    static INCLUDE: OnceLock<Regex> = OnceLock::new();
    static REFDEF: OnceLock<Regex> = OnceLock::new();
    static REFLINK: OnceLock<Regex> = OnceLock::new();
    static INLINE: OnceLock<Regex> = OnceLock::new();
    static HEADING: OnceLock<Regex> = OnceLock::new();
    let include = INCLUDE.get_or_init(|| Regex::new(r"(?m)^(```+|~~~+)\{include=([^}\s]+)[^}]*\}\n(?:.*\n)*?(?:```+|~~~+)$").unwrap());
    let refdef = REFDEF.get_or_init(|| Regex::new(r"(?m)^ {0,3}\[([^\]\n]+)\]:[ \t]*(\S+)[ \t]*\n?").unwrap());
    let reflink = REFLINK.get_or_init(|| Regex::new(r"\[([^\]\n]*)\]\[([^\]\n]*)\]").unwrap());
    let inline = INLINE.get_or_init(|| Regex::new(r"\[([^\]\n]*)\]\(((?:docdir:///|dd[:/])urn:[^)\s]+)\)").unwrap());
    let heading = HEADING.get_or_init(|| Regex::new(r"^#{1,6}[ \t]+(.*?)(?:[ \t]+\{[^}]*\})?[ \t]*$").unwrap());

    let mut text = f.source.clone().unwrap_or_default();

    // File inclusions `{include=…}` relative to the fragment directory.
    text = include
        .replace_all(&text, |c: &Captures| {
            let fence = &c[1];
            match std::fs::read_to_string(f.dir.join(&c[2])) {
                Ok(content) => format!("{fence}\n{}\n{fence}", content.trim_end_matches('\n')),
                Err(_) => c[0].to_string(),
            }
        })
        .into_owned();

    // DocDir reference definitions are resolved and removed; others stay.
    let links: Vec<&DocLink> = f.links.iter().filter(|l| l.kind == LinkKind::Text).collect();
    let by_label: HashMap<String, &DocLink> = links.iter().filter_map(|l| Some((l.label.as_ref()?.to_lowercase(), *l))).collect();
    text = refdef
        .replace_all(&text, |c: &Captures| if by_label.contains_key(&c[1].to_lowercase()) { String::new() } else { c[0].to_string() })
        .into_owned();
    text = reflink
        .replace_all(&text, |c: &Captures| {
            let (shown, label) = (&c[1], &c[2]);
            let key = if label.is_empty() { shown } else { label }.to_lowercase();
            match by_label.get(&key) {
                Some(l) => ctx.link(l, (!label.is_empty() || !shown.is_empty()).then_some(shown).filter(|s| !s.is_empty())),
                None => c[0].to_string(),
            }
        })
        .into_owned();
    text = inline
        .replace_all(&text, |c: &Captures| match links.iter().find(|l| l.raw == c[2]) {
            Some(l) => ctx.link(l, Some(&c[1])),
            None => c[1].to_string(),
        })
        .into_owned();

    // Placeholders are generated by DocDir; they have no Markdown equivalent.
    text = text.lines().filter(|l| !l.contains("data-dd-placeholder")).collect::<Vec<_>>().join("\n");
    text = gfm_tables(&text);

    // Heading level from the depth: article `#`, its sections `##`, …
    if let Some(first) = text.lines().next() {
        if let Some(c) = heading.captures(first) {
            let level = (f.depth as usize + 1).min(6);
            let title = c[1].to_string();
            let rest = text[first.len()..].to_string();
            text = format!("{} {title}{rest}", "#".repeat(level));
            return text;
        }
    }
    // IDs (e.g. requirements) are shown in front of the text, as DocDir
    // shows them in the margin.
    if is_id(f) {
        if let Some(anchor) = ctx.anchors.get(&i) {
            text = format!("<a id=\"{anchor}\"></a>**{}** {text}", f.alias);
        }
    }
    text
}

/// Pipe tables outside of code blocks as GitHub reads them.
fn gfm_tables(text: &str) -> String {
    let mut fence: Option<&str> = None;
    let mut out = Vec::new();
    for l in text.split('\n') {
        let t = l.trim_start();
        let mark = &t[..t.len() - t.trim_start_matches(if t.starts_with('~') { '~' } else { '`' }).len()];
        match fence {
            Some(f) if mark.starts_with(f) && t[mark.len()..].trim().is_empty() => fence = None,
            None if mark.len() >= 3 && !(mark.starts_with('`') && t[mark.len()..].contains('`')) => fence = Some(mark),
            None if t.starts_with('|') && l.len() - t.len() < 4 => {
                out.push(gfm_row(l));
                continue;
            }
            _ => {}
        }
        out.push(l.to_string());
    }
    out.join("\n")
}

fn csv_table(src: &str) -> String {
    let (header, rows, caption) = crate::table_check::parse_csv(src);
    if header.is_empty() {
        return String::new();
    }
    let line = |r: &[String]| gfm_row(&format!("| {} |", r.iter().map(|c| cell_source(c.trim())).collect::<Vec<_>>().join(" | ")));
    let mut out = format!("{}\n|{}|\n", line(&header), vec![" --- "; header.len()].join("|"));
    for r in &rows {
        out.push_str(&line(r));
        out.push('\n');
    }
    if let Some(caption) = caption {
        out.push_str(&format!("\n*{}*", caption.trim()));
    }
    out
}

fn object(ctx: &Ctx, i: usize, f: &DocFragment, ext: &str, opts: &MdOptions) -> String {
    // Caption from an enclosing figure.
    let figure = ctx.parents[i].map(|p| &ctx.fragments[p]).filter(|p| p.item_type.as_deref() == Some("figure"));
    let caption = figure.map(|p| p.name.clone()).unwrap_or_default();
    let label = figure
        .and_then(|p| p.number.as_ref())
        .map(|n| format!("{}: ", n.label(if ctx.fragments[0].meta.get("language").and_then(|v| v.as_str()).is_some_and(|l| l.starts_with("de")) { "de" } else { "en" })))
        .unwrap_or_default();
    let body = match ext {
        _ if crate::objects::is_diagram(ext) => {
            format!("```{ext}\n{}\n```", f.object_source.as_deref().unwrap_or("").trim_end())
        }
        _ => {
            let anim = animation(&f.dir);
            let path = anim.as_deref().or(f.object_path.as_deref()).unwrap_or(Path::new(""));
            let href = opts.out_dir.as_deref().map(|d| relative(d, path)).unwrap_or_else(|| path.to_string_lossy().replace('\\', "/"));
            format!("![{caption}]({href})")
        }
    };
    if caption.is_empty() {
        body
    } else {
        format!("{body}\n\n*{label}{caption}*")
    }
}

/// Animated version of an image (DOC-004): `animation.txt` next to the
/// `object.png` names a GIF by its path relative to the Git repository.
/// DocDir ignores the file and uses the still image; Markdown (README) shows
/// the animation. Paths leaving the repository are ignored.
fn animation(dir: &Path) -> Option<PathBuf> {
    let rel = std::fs::read_to_string(dir.join("animation.txt")).ok()?;
    let rel = rel.lines().next()?.trim();
    if rel.is_empty() || Path::new(rel).is_absolute() || rel.split(['/', '\\']).any(|p| p == "..") {
        return None;
    }
    let root = dir.ancestors().find(|a| a.join(".git").exists())?;
    let path = root.join(rel);
    path.is_file().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_slugs() {
        assert_eq!(slug("Struktur bearbeiten"), "struktur-bearbeiten");
        assert_eq!(slug("Links & Referenzen (LSP)"), "links--referenzen-lsp");
        assert_eq!(slug("Übersicht"), "übersicht");
    }

    #[test]
    fn relative_paths() {
        assert_eq!(relative(Path::new("/a/b/c"), Path::new("/a/d/e.png")), "../../d/e.png");
        assert_eq!(relative(Path::new("/a"), Path::new("/a/x.png")), "x.png");
    }

    #[test]
    fn animation_next_to_poster() {
        let root = std::env::temp_dir().join(format!("vdd-anim-{}", std::process::id()));
        let fig = root.join("doc/Fig/Img");
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(root.join("images")).unwrap();
        std::fs::create_dir_all(&fig).unwrap();
        std::fs::write(root.join("images/a.gif"), "GIF89a").unwrap();
        assert_eq!(animation(&fig), None);
        std::fs::write(fig.join("animation.txt"), "images/a.gif\n").unwrap();
        assert_eq!(animation(&fig), Some(root.join("images/a.gif")));
        for bad in ["../x.gif", "images/missing.gif", ""] {
            std::fs::write(fig.join("animation.txt"), bad).unwrap();
            assert_eq!(animation(&fig), None, "{bad}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn csv() {
        assert_eq!(csv_table("H1,H2\nD1,D2\n,\nCap,\n"), "| H1 | H2 |\n| --- | --- |\n| D1 | D2 |\n\n*Cap*");
        assert_eq!(csv_table("H1,H2\n\"a, b\",`c|d` | e\n"), "| H1 | H2 |\n| --- | --- |\n| a, b | `c\\|d` &#124; e |\n");
    }

    #[test]
    fn tables_for_github() {
        assert_eq!(gfm_tables("| `a|b` |\n```\n| `a|b` |\n```\n`a|b`\n| `c|d` |"), "| `a\\|b` |\n```\n| `a|b` |\n```\n`a|b`\n| `c\\|d` |");
    }
}
