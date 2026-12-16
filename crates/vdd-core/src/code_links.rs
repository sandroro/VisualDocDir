//! DocDir links in source code comments (TRC-006), e.g.
//! `// dd:urn:uuid:…?rel=implement` – the way DocDir links requirements to
//! their implementation. Only links in comments count; links in string
//! literals (test data) are no traceability.
//!
//! dd:urn:uuid:45809673-dc72-43b6-a0ba-791033bf8438?rel=implement

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::links::{extract, LinkOcc};

/// File extensions searched by default.
pub const DEFAULT_EXTENSIONS: &[&str] = &[
    "rs", "ts", "tsx", "js", "jsx", "mjs", "cjs", "py", "java", "kt", "c", "h", "cc", "cpp", "hpp", "cs", "go", "nix", "sh", "bash",
    "ps1", "jq", "xsl", "xslt", "lua", "rb", "swift", "scala", "sql", "vue",
];

/// Directories never searched (build output, dependencies, VCS, DocDir data).
const SKIP: &[&str] = &[".git", "node_modules", "target", "out", "out-test", "dist", "build", "result", ".vdd", ".direnv", "__pycache__", ".venv"];

/// Files larger than this are skipped (generated or minified code).
const MAX_SIZE: u64 = 2 * 1024 * 1024;

/// A DocDir link in a comment of a source file.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeLink {
    pub path: PathBuf,
    pub link: LinkOcc,
    /// The source line (trimmed), for lists.
    pub line_text: String,
}

/// A code location referencing a fragment, for backlinks (filled by the language server).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeRef {
    pub path: PathBuf,
    /// 0-based line.
    pub line: u32,
    pub rel: Option<String>,
    pub text: String,
}

/// Comment markers of common languages.
const MARKERS: &[&str] = &["//", "/*", "#", "--", "<!--", ";", "%", "\"\"\""];

/// Whether the link at byte `col` of `line` is inside a comment: a comment
/// marker before it on the line (outside a string), or a continuation line
/// of a block comment (`* …`).
pub fn in_comment(line: &str, col: usize) -> bool {
    let before = &line[..col.min(line.len())];
    let trimmed = before.trim_start();
    if trimmed.starts_with('*') {
        return true;
    }
    // Comment marker outside string quotes before the link.
    let mut quote: Option<char> = None;
    let mut chars = before.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match quote {
            Some(q) => {
                if c == '\\' {
                    chars.next();
                } else if c == q {
                    quote = None;
                }
            }
            None => {
                if c == '"' || c == '\'' || c == '`' {
                    // `"""` is a Python docstring – treated as comment.
                    if before[i..].starts_with("\"\"\"") {
                        return true;
                    }
                    quote = Some(c);
                } else if MARKERS.iter().any(|m| before[i..].starts_with(m)) {
                    return true;
                }
            }
        }
    }
    false
}

/// Links in comments of a source text.
pub fn code_links_in(path: &Path, text: &str) -> Vec<CodeLink> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let lines: Vec<&str> = text.split('\n').collect();
    extract(&name, text)
        .into_iter()
        .filter(|l| {
            let line = lines.get(l.start.line as usize).copied().unwrap_or("");
            let line_start: usize = lines[..l.start.line as usize].iter().map(|x| x.len() + 1).sum();
            in_comment(line, l.start.byte.saturating_sub(line_start))
        })
        .map(|l| CodeLink {
            line_text: lines.get(l.start.line as usize).map(|s| s.trim().to_string()).unwrap_or_default(),
            path: path.to_path_buf(),
            link: l,
        })
        .collect()
}

/// Whether `path` is a source file by its extension.
pub fn is_code_file(path: &Path, extensions: &[String]) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| extensions.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// Links in comments of all source files below `root` (submodules and
/// build output skipped).
pub fn scan(root: &Path, extensions: &[String]) -> Vec<CodeLink> {
    let mut out = Vec::new();
    scan_into(root, extensions, &mut out, 0);
    out
}

fn scan_into(dir: &Path, extensions: &[String], out: &mut Vec<CodeLink>, depth: usize) {
    if depth > 20 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            // Git submodules (a `.git` file) and nested repositories (a `.git`
            // directory) belong to other projects.
            if SKIP.contains(&name.as_str()) || name.starts_with("result") || p.join(".git").exists() {
                continue;
            }
            scan_into(&p, extensions, out, depth + 1);
        } else if ft.is_file() && is_code_file(&p, extensions) && e.metadata().is_ok_and(|m| m.len() <= MAX_SIZE) {
            if let Ok(text) = fs::read_to_string(&p) {
                if text.contains("urn:") {
                    out.extend(code_links_in(&p, &text));
                }
            }
        }
    }
}

/// Whether a URN is well-formed enough to report it as broken (`urn:uuid:` with a UUID).
pub fn reportable(urn: &str) -> bool {
    let Some(u) = urn.strip_prefix("urn:uuid:") else { return false };
    u.len() == 36 && u.chars().enumerate().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_hexdigit() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_only_in_comments() {
        let u = "urn:uuid:d71c1cff-667b-451d-b903-0548f1fe5ffd";
        let src = format!(
            "// dd:{u}?rel=implement\nlet s = \"dd:{u}\"; // dd:{u}\n# dd:{u}?rel=verify\n/*\n * dd:{u}\n */\nx = 'a#b dd:{u}'\n-- dd:{u}\n"
        );
        let found = code_links_in(Path::new("x.rs"), &src);
        let lines: Vec<u32> = found.iter().map(|l| l.link.start.line).collect();
        // Line 1: only the link after `//`, not the one in the string.
        assert_eq!(lines, vec![0, 1, 2, 4, 7]);
        assert_eq!(found[0].link.uri.rel(), Some("implement"));
        assert_eq!(found[0].line_text, format!("// dd:{u}?rel=implement"));
        assert!(found.iter().filter(|l| l.link.start.line == 1).count() == 1);
    }

    #[test]
    fn reportable_urns() {
        assert!(reportable("urn:uuid:d71c1cff-667b-451d-b903-0548f1fe5ffd"));
        assert!(!reportable("urn:uuid:…"));
        assert!(!reportable("urn:jira:issue:1"));
    }
}
