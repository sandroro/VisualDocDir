//! Evaluation of DocDir builds for the standalone app (CHK-002, EDT-008,
//! EDT-015) – the Rust port of `editors/vscode/src/buildlog.ts`: errors of
//! the build log and build annotations are assigned to fragments (by URN)
//! or files; rendered objects and anchors of the HTML export are indexed.
//!
//! dd:urn:uuid:3ab2b1a6-e2a7-421a-97b0-f5e2bdc8b848?rel=implement

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use vdd_lsp::state::BuildDiagnostic;

fn diag(urn: Option<String>, path: Option<PathBuf>, line: Option<u32>, message: String, severity: &str) -> BuildDiagnostic {
    BuildDiagnostic { urn, path, line, message, severity: severity.into() }
}

/// Strips the `drv-name> ` prefix Nix puts in front of builder output.
fn body(line: &str) -> &str {
    if let Some(i) = line.find('>') {
        let name = &line[..i];
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || "_.+-".contains(c)) {
            let rest = &line[i + 1..];
            return rest.strip_prefix(' ').unwrap_or(rest);
        }
    }
    line
}

/// Searches `root` for a file with this name (schemas etc.).
fn find_file(root: &Path, name: &str, depth: u32) -> Option<PathBuf> {
    const SKIP: &[&str] = &[".git", "node_modules", "target", ".vdd", "external", "out"];
    let mut entries: Vec<_> = fs::read_dir(root).ok()?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    if let Some(e) = entries.iter().find(|e| e.path().is_file() && e.file_name().to_string_lossy() == name) {
        return Some(e.path());
    }
    if depth == 0 {
        return None;
    }
    entries
        .iter()
        .filter(|e| e.path().is_dir() && !SKIP.contains(&e.file_name().to_string_lossy().as_ref()))
        .find_map(|e| find_file(&e.path(), name, depth - 1))
}

/// `>>> Error:  urn:uuid:… ./path:` → the URN.
fn error_urn(text: &str) -> Option<&str> {
    let rest = text.strip_prefix(">>> Error:")?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let rest = rest.trim_start();
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let urn = &rest[..end];
    let id = urn.strip_prefix("urn:uuid:")?;
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return None;
    }
    // At most the path follows.
    (rest[end..].split_whitespace().count() <= 1).then_some(urn)
}

/// `>>>   cmd: …` → value of `key`.
fn block_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(">>>")?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    rest.trim_start().strip_prefix(key)?.strip_prefix(':').map(str::trim_start)
}

/// `/nix/store/<hash>-<file>:<line>:<col>: error: <message>`.
fn store_error(text: &str) -> Option<(&str, u32, &str)> {
    let mut from = 0;
    while let Some(i) = text[from..].find("/nix/store/") {
        let start = from + i + "/nix/store/".len();
        from = start;
        let hash = text.get(start..start + 32)?;
        if !hash.chars().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()) || text.get(start + 32..start + 33) != Some("-") {
            continue;
        }
        let rest = &text[start + 33..];
        let name_end = rest.find(|c: char| c == ':' || c.is_whitespace()).unwrap_or(rest.len());
        let (name, rest) = rest.split_at(name_end);
        let Some(rest) = rest.strip_prefix(':') else { continue };
        let digits = |s: &str| s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        let n = digits(rest);
        let Ok(line) = rest[..n].parse::<u32>() else { continue };
        let Some(rest) = rest[n..].strip_prefix(':') else { continue };
        let c = digits(rest);
        if c == 0 {
            continue;
        }
        let Some(msg) = rest[c..].strip_prefix(": error: ") else { continue };
        if !name.is_empty() {
            return Some((name, line, msg));
        }
    }
    None
}

/// Errors in a DocDir build log: `>>> Error:  urn:uuid:…` blocks of the
/// redo build (with the tool output around them as message), one per
/// fragment; `/nix/store/<hash>-<file>:<line>:<col>: error: …` for files
/// such as schemas, mapped to the file of the same name below `root`.
pub fn parse_build_log(log: &str, root: &Path) -> Vec<BuildDiagnostic> {
    let lines: Vec<&str> = log.lines().collect();
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for (i, line) in lines.iter().enumerate() {
        let text = body(line);
        if let Some(urn) = error_urn(text) {
            let (mut cmd, mut exit) = ("", "");
            for l in lines.iter().take((i + 4).min(lines.len())).skip(i + 1) {
                let b = body(l);
                if let Some(c) = block_value(b, "cmd") {
                    cmd = c;
                }
                if let Some(x) = block_value(b, "exit") {
                    exit = x;
                }
            }
            if !seen.insert(urn.to_string()) {
                continue;
            }
            // The tool output around the blocks names the actual problem.
            let mut near: Vec<&str> = Vec::new();
            for l in lines.iter().take((i + 40).min(lines.len())).skip(i + 1) {
                let b = body(l).trim();
                if b.starts_with(">>> Error:") && !b.contains(urn) {
                    break;
                }
                if !b.is_empty() && !b.starts_with(">>>") && !b.starts_with("redo ") && b != "^" {
                    near.push(b);
                }
            }
            for l in lines[i.saturating_sub(6)..i].iter().rev() {
                let b = body(l).trim();
                if b.is_empty() || b.starts_with(">>>") || b.starts_with("redo ") || b == "^" {
                    continue;
                }
                near.push(b);
                break;
            }
            let telling = |b: &&&str| {
                let l = b.to_ascii_lowercase();
                ["error", "fail", "invalid", "not found"].iter().any(|w| l.contains(w))
            };
            let detail = near.iter().find(telling).or(near.first()).copied().unwrap_or("");
            let what = if detail.is_empty() { cmd } else { detail };
            let exit = if exit.is_empty() { String::new() } else { format!(" (exit {exit})") };
            out.push(diag(Some(urn.to_string()), None, None, format!("DocDir: {what}{exit}"), "err"));
            continue;
        }
        if let Some((name, line, msg)) = store_error(text) {
            if !seen.insert(format!("{name}:{line}")) {
                continue;
            }
            if let Some(local) = find_file(root, name, 4) {
                out.push(diag(None, Some(local), Some(line.saturating_sub(1)), format!("DocDir: {msg} ({name}:{line})"), "err"));
            }
        }
    }
    out
}

/// Cells of a CSV text (RFC 4180, quoted fields may span lines).
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' && chars.peek() == Some(&'"') {
                cell.push('"');
                chars.next();
            } else if c == '"' {
                quoted = false;
            } else {
                cell.push(c);
            }
        } else if c == '"' {
            quoted = true;
        } else if c == ',' {
            row.push(std::mem::take(&mut cell));
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut cell));
            rows.push(std::mem::take(&mut row));
        } else {
            cell.push(c);
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows.retain(|r| r.iter().any(|c| !c.is_empty()));
    rows
}

/// Build annotations (`log-annotations` stage, `out.csv`) as diagnostics.
pub fn parse_annotations(csv: &str) -> Vec<BuildDiagnostic> {
    let rows = parse_csv(csv.trim_start_matches('\u{feff}'));
    let Some((head, rows)) = rows.split_first() else { return Vec::new() };
    let col = |n: &str| head.iter().position(|h| h == n);
    let (Some(urn), Some(text)) = (col("item/name"), col("text")) else { return Vec::new() };
    let (sev, alias, fac) = (col("logseverity"), col("alias"), col("logfacility"));
    fn get(r: &[String], i: Option<usize>) -> &str {
        i.and_then(|i| r.get(i)).map(String::as_str).unwrap_or("")
    }
    rows.iter()
        .filter(|r| get(r, Some(urn)).starts_with("urn:"))
        .map(|r| {
            let severity = match get(r, sev) {
                "" => "info",
                s => s,
            };
            let fac = match get(r, fac) {
                "" => String::new(),
                f => format!(" ({f})"),
            };
            let alias = match get(r, alias) {
                "" => String::new(),
                a => format!(" [{a}]"),
            };
            diag(Some(get(r, Some(urn)).to_string()), None, None, format!("DocDir{fac}: {}{alias}", get(r, Some(text)).trim()), severity)
        })
        .collect()
}

/// Messages by fragment URN for the editor (`buildMessages`).
pub fn by_urn(items: &[BuildDiagnostic]) -> BTreeMap<String, Vec<serde_json::Value>> {
    let mut out: BTreeMap<String, Vec<serde_json::Value>> = BTreeMap::new();
    for d in items {
        if let Some(u) = &d.urn {
            out.entry(u.clone()).or_default().push(serde_json::json!({ "message": d.message, "severity": d.severity }));
        }
    }
    out
}

/// Anchors and rendered objects (images, diagrams) of an HTML export by
/// fragment URN: an image belongs to the fragment whose anchor
/// (`id="urn:…"`) precedes it.
pub fn index_html(html_file: &Path) -> (Vec<String>, BTreeMap<String, PathBuf>) {
    let Ok(html) = fs::read_to_string(html_file) else { return (Vec::new(), BTreeMap::new()) };
    let dir = html_file.parent().unwrap_or(Path::new("."));
    let mut anchors = Vec::new();
    let mut objects = BTreeMap::new();
    let mut current: Option<String> = None;
    let mut i = 0;
    while i < html.len() {
        let next_id = html[i..].find("id=\"urn:uuid:").map(|p| p + i);
        let next_img = html[i..].find("<img").map(|p| p + i);
        match (next_id, next_img) {
            (Some(a), b) if b.is_none_or(|b| a < b) => {
                let start = a + "id=\"".len();
                let end = html[start..].find('"').map(|e| e + start).unwrap_or(html.len());
                let urn = &html[start..end];
                if urn["urn:uuid:".len()..].chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
                    anchors.push(urn.to_string());
                    current = Some(urn.to_string());
                }
                i = end;
            }
            (_, Some(b)) => {
                let tag_end = html[b..].find('>').map(|e| e + b).unwrap_or(html.len());
                let tag = &html[b..tag_end];
                if let (Some(cur), Some(s)) = (&current, tag.find(" src=\"").or_else(|| tag.find("\tsrc=\"")).or_else(|| tag.find("\nsrc=\""))) {
                    let start = s + " src=\"".len();
                    let src = tag[start..].split('"').next().unwrap_or("");
                    let lower = src.to_ascii_lowercase();
                    if !src.is_empty() && !lower.starts_with("http:") && !lower.starts_with("https:") && !lower.starts_with("data:") {
                        let file = dir.join(crate::server::url_decode(src));
                        if file.is_file() && !objects.contains_key(cur) {
                            objects.insert(cur.clone(), file);
                        }
                    }
                }
                i = tag_end.max(b + 4);
            }
            _ => break,
        }
    }
    (anchors, objects)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_of_the_log() {
        let log = "error: /nix/store/0123456789abcdefghijklmnopqrstuv-req.meta.item.rnc:3:7: error: bad element\nvddreq-html> converting\nvddreq-html> pandoc: invalid table\nvddreq-html> >>> Error:  urn:uuid:0000aaaa-0000-4000-8000-000000000001 ./10_Intr:\nvddreq-html> >>>   cmd: pandoc x\nvddreq-html> >>>   exit: 1\n";
        let d = parse_build_log(log, Path::new("."));
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(d[0].urn.as_deref(), Some("urn:uuid:0000aaaa-0000-4000-8000-000000000001"));
        assert_eq!(d[0].message, "DocDir: pandoc: invalid table (exit 1)");
        assert_eq!(store_error("x /nix/store/0123456789abcdefghijklmnopqrstuv-req.meta.item.rnc:3:7: error: bad"), Some(("req.meta.item.rnc", 3, "bad")));
    }

    #[test]
    fn annotations_and_csv() {
        let csv = "\u{feff}item/name,logseverity,logfacility,text,alias\n\"urn:uuid:1\",warning,check,\"zu \"\"lang\"\"\",REQ-001\nx,info,,y,\n";
        let d = parse_annotations(csv);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].message, "DocDir (check): zu \"lang\" [REQ-001]");
        assert_eq!(d[0].severity, "warning");
        assert_eq!(by_urn(&d)["urn:uuid:1"].len(), 1);
    }
}
