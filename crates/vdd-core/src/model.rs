//! In-memory model of a DocDir WorkingDir.

use std::path::PathBuf;

use serde::Serialize;

use crate::links::LinkOcc;

/// Index of a fragment in [`crate::Workspace::fragments`].
pub type FragmentId = usize;

/// The content of an item, determined like `do_content` in DocDir's
/// `default.xml.do`: the first existing file in [`CONTENT_FILES`] wins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Content {
    /// `text.md` – Pandoc Markdown.
    Markdown,
    /// `text.txt` – XHTML.
    Html,
    /// `text.csv` – table with optional caption.
    Csv,
    /// `text.row.csv` – one row of a split table.
    CsvRow,
    /// `text.item.md` – one list item.
    ListItem,
    /// `reference.txt` – inclusion of another fragment.
    Reference,
    /// `text.jira` – Jira markup.
    Jira,
    /// `object.<ext>` – image, diagram or PDF.
    Object { ext: String },
    /// Content is produced by custom redo rules (`redo.target`, `*.prebuild.do`).
    Generated,
    /// No content file found (an error in DocDir).
    Missing,
}

/// Content files in DocDir's priority order.
pub const CONTENT_FILES: &[&str] = &[
    "text.md",
    "text.txt",
    "text.csv",
    "text.row.csv",
    "text.item.md",
    "reference.txt",
    "text.jira",
];

/// Content kind of a file listed in [`CONTENT_FILES`].
pub fn content_of(file: &str) -> Option<Content> {
    Some(match file {
        "text.md" => Content::Markdown,
        "text.txt" => Content::Html,
        "text.csv" => Content::Csv,
        "text.row.csv" => Content::CsvRow,
        "text.item.md" => Content::ListItem,
        "reference.txt" => Content::Reference,
        "text.jira" => Content::Jira,
        _ => return None,
    })
}

/// Object source extensions in DocDir's priority order (see `default.do`).
pub const OBJECT_EXTS: &[&str] = &["plantuml", "ditaa", "dot", "pikchr", "svg", "jpeg", "png", "pdf"];

impl Content {
    /// Whether the content file is text that can contain links.
    pub fn is_text(&self) -> bool {
        matches!(
            self,
            Content::Markdown
                | Content::Html
                | Content::Csv
                | Content::CsvRow
                | Content::ListItem
                | Content::Reference
                | Content::Jira
        )
    }
}

/// An annotation directory (`@name` or `@@name`) of a fragment.
#[derive(Debug, Clone, Serialize)]
pub struct Annotation {
    pub dir_name: String,
    /// `@@…` annotates the item, `@…` the fragment.
    pub item_level: bool,
    pub dir: PathBuf,
    pub has_name_file: bool,
}

/// A problem found while reading a fragment.
#[derive(Debug, Clone, Serialize)]
pub struct LoadProblem {
    pub file: Option<String>,
    pub message: String,
}

/// One fragment (directory) of a WorkingDir with its item.
#[derive(Debug, Clone, Serialize)]
pub struct Fragment {
    pub id: FragmentId,
    /// Absolute directory path.
    pub dir: PathBuf,
    /// Path relative to the WorkingDir root, `/`-separated, `""` for the root.
    pub rel_path: String,
    pub dir_name: String,
    /// Index of the WorkingDir root this fragment belongs to.
    pub root: usize,
    pub parent: Option<FragmentId>,
    /// Subfragments in DocDir order (byte order of directory names).
    pub children: Vec<FragmentId>,

    /// URN from `name.txt` (first line, trimmed).
    pub urn: Option<String>,
    pub alias: String,
    /// Alias ends with `!` (unique within the article).
    pub alias_article_scope: bool,
    /// Alias was taken from `alias.txt`.
    pub alias_from_file: bool,

    pub content: Content,
    /// File the content was read from.
    pub content_file: Option<String>,
    /// Further content files that DocDir ignores because of priority.
    pub shadowed_content: Vec<String>,
    /// Text of the content file, for text content.
    #[serde(skip)]
    pub text: Option<String>,

    /// `type.txt`, e.g. `article`, `figure`, `li`.
    pub item_type: Option<String>,
    /// Lines of `class.list`, e.g. `prelim`, `wide`.
    pub classes: Vec<String>,
    /// Parsed `meta.yaml` / `meta.json`.
    pub meta: serde_yaml::Mapping,
    pub meta_file: Option<String>,

    /// Relations from `relations.list` / `relations.json`.
    pub relations: Vec<LinkOcc>,
    /// Links inside the content file.
    pub links: Vec<LinkOcc>,
    /// Target of a reference fragment (`reference.txt`).
    pub reference: Option<LinkOcc>,
    /// Implicit links via `shortName` (computed with the workspace index).
    pub implicit_links: Vec<LinkOcc>,

    pub annotations: Vec<Annotation>,
    /// Directory is produced by custom build rules; structural checks are relaxed.
    pub generated: bool,
    /// Defined in a `fragment.yaml` (expanded by DocDir with `tree2dir`),
    /// not as a directory; read only in the editor (STR-009).
    pub yaml_source: Option<PathBuf>,
    /// Directory is a symbolic link to an already built tree; not traversed.
    pub symlink: bool,
    pub problems: Vec<LoadProblem>,
}

impl Fragment {
    pub fn is_article(&self) -> bool {
        self.item_type.as_deref() == Some("article")
    }

    /// A string meta field such as `shortText` or `req:status`.
    pub fn meta_str(&self, key: &str) -> Option<&str> {
        self.meta
            .get(serde_yaml::Value::String(key.to_string()))
            .and_then(|v| v.as_str())
    }

    /// Values of a meta field that may be a scalar or a list (e.g. `view`).
    pub fn meta_list(&self, key: &str) -> Vec<String> {
        match self.meta.get(serde_yaml::Value::String(key.to_string())) {
            Some(serde_yaml::Value::Sequence(s)) => s
                .iter()
                .filter_map(scalar_to_string)
                .collect(),
            Some(v) => scalar_to_string(v).into_iter().collect(),
            None => Vec::new(),
        }
    }
}

fn scalar_to_string(v: &serde_yaml::Value) -> Option<String> {
    match v {
        serde_yaml::Value::String(s) => Some(s.clone()),
        serde_yaml::Value::Number(n) => Some(n.to_string()),
        serde_yaml::Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}
