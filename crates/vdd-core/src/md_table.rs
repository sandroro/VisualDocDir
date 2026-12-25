//! Rows of Markdown pipe tables, read and written as DocDir (Pandoc,
//! `markdown_strict+pipe_tables`) understands them: code spans keep their `|`,
//! `\|` does not protect one, `&#124;` does. The web editor does the same in
//! `editors/web/src/tables.ts`; keep both and their tests in step.
//!
//! dd:urn:uuid:aec9b422-6e89-4083-9189-fa0c2f41bd88?rel=implement

enum Part<'a> {
    /// Code span with its backticks.
    Code(&'a str),
    /// Run of backticks nothing closes.
    Open(&'a str),
    /// Backslash and the character after it.
    Escape(&'a str),
    Text(&'a str),
}

fn run(s: &str) -> usize {
    s.bytes().take_while(|b| *b == b'`').count()
}

fn parts(s: &str) -> Vec<Part<'_>> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let (part, len) = match c {
            '`' => {
                let n = run(rest);
                // The span ends at a run of the same length.
                let mut at = n;
                loop {
                    match rest[at..].find('`') {
                        None => break (Part::Open(&rest[..n]), n),
                        Some(i) => {
                            let m = run(&rest[at + i..]);
                            at += i + m;
                            if m == n {
                                break (Part::Code(&rest[..at]), at);
                            }
                        }
                    }
                }
            }
            '\\' => {
                let len = 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
                (Part::Escape(&rest[..len]), len)
            }
            _ => {
                let len = rest.find(['`', '\\']).unwrap_or(rest.len());
                (Part::Text(&rest[..len]), len)
            }
        };
        out.push(part);
        rest = &rest[len..];
    }
    out
}

/// Cells of a row, with a plain `|` for `&#124;`. `\|` is read as `|` too:
/// earlier versions wrote it, and writing the row again repairs it.
pub fn row_cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let mut out = vec![String::new()];
    for p in parts(line.strip_prefix('|').unwrap_or(line)) {
        match p {
            Part::Text(t) => {
                for (i, cell) in t.split('|').enumerate() {
                    if i > 0 {
                        out.push(String::new());
                    }
                    out.last_mut().unwrap().push_str(&cell.replace("&#124;", "|"));
                }
            }
            Part::Escape("\\|") => out.last_mut().unwrap().push('|'),
            Part::Code(t) | Part::Open(t) | Part::Escape(t) => out.last_mut().unwrap().push_str(t),
        }
    }
    // The `|` at the end of the row opens no cell.
    if out.len() > 1 && out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out.into_iter().map(|c| c.trim().to_string()).collect()
}

/// Offsets of `\|` outside of code spans.
pub(crate) fn escaped_pipes(line: &str) -> Vec<usize> {
    let mut at = 0;
    let mut out = Vec::new();
    for p in parts(line) {
        let (Part::Code(t) | Part::Open(t) | Part::Escape(t) | Part::Text(t)) = p;
        if matches!(p, Part::Escape("\\|")) {
            out.push(at);
        }
        at += t.len();
    }
    out
}

/// Number of cells for Pandoc, where `\|` splits.
pub(crate) fn pandoc_cells(line: &str) -> usize {
    // The `|` of a trailing `\|` ends the row.
    let split = escaped_pipes(line);
    let last = split.last().is_some_and(|i| line[i + 2..].trim().is_empty());
    row_cells(line).len() + split.len() - usize::from(last)
}

/// Whether the line is the one below the header (`| --- | :-: |`).
pub(crate) fn is_delimiter(line: &str) -> bool {
    line.contains('|') && row_cells(line).iter().all(|c| c.contains('-') && c.trim_matches(':').chars().all(|x| x == '-'))
}

/// Source of a cell whose content is `s`.
pub fn cell_source(s: &str) -> String {
    let s = s.replace('\n', " ");
    parts(&s)
        .into_iter()
        .map(|p| match p {
            Part::Code(t) => t.to_string(),
            // Would form a code span with a later cell.
            Part::Open(t) => "\\`".repeat(t.len()),
            Part::Escape(t) | Part::Text(t) => t.replace('|', "&#124;"),
        })
        .collect()
}

/// A row for GitHub and VS Code, which want `\|` in code spans as well.
pub fn gfm_row(line: &str) -> String {
    parts(line)
        .into_iter()
        .map(|p| match p {
            Part::Code(t) => t.replace('|', "\\|"),
            Part::Open(t) | Part::Escape(t) | Part::Text(t) => t.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checked with DocDir's Pandoc 3.11; same cases in `tables.test.ts`.
    #[test]
    fn cells_as_pandoc_reads_them() {
        for (line, cells) in [
            ("| `c|d` | e |", vec!["`c|d`", "e"]),
            ("| ``a`|b`` | c |", vec!["``a`|b``", "c"]),
            ("| a ` b | c ` d | e |", vec!["a ` b | c ` d", "e"]),
            (r"| \`a|b` | c |", vec![r"\`a", "b`", "c"]),
            (r"| a\\|b | c |", vec![r"a\\", "b", "c"]),
            (r"| `a\`|b` | c |", vec![r"`a\`", "b`", "c"]),
            ("| ` | a |", vec!["`", "a"]),
            ("| a &#124; b | `&#124;` |", vec!["a | b", "`&#124;`"]),
            ("|| b |", vec!["", "b"]),
            ("| a | |", vec!["a", ""]),
            // Not as Pandoc: repairs rows of earlier versions.
            (r"| c\|d | e |", vec!["c|d", "e"]),
        ] {
            assert_eq!(row_cells(line), cells, "{line}");
        }
    }

    #[test]
    fn written_cells_are_read_back() {
        for (cell, source) in [("a|b", "a&#124;b"), ("`a|b` | c", "`a|b` &#124; c"), ("a ` b", r"a \` b"), (r"a\|b", r"a\&#124;b"), ("ä|ö\\", r"ä&#124;ö\")] {
            assert_eq!(cell_source(cell), source);
            let read = row_cells(&format!("| {source} | x |"));
            assert_eq!(read.len(), 2, "{source}");
            assert_eq!(cell_source(&read[0]), source);
        }
        assert_eq!(gfm_row("| `a|b` | c |"), r"| `a\|b` | c |");
    }
}
