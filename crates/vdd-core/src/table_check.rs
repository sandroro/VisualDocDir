//! Known traps of tables: things that look right in the source but that
//! DocDir reads differently or refuses (CHK-004). The one place for them:
//! `check`, quick fixes and the visual editor take problems and repair here.
//!
//! dd:urn:uuid:8000bc4e-87a1-4255-8862-a7871eb6b65e?rel=implement

use serde::Serialize;

use crate::check::Severity;
use crate::md_table;
use crate::model::Content;
use crate::ops::csv_line;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableProblem {
    pub code: &'static str,
    pub severity: Severity,
    pub message: String,
    /// Bytes of the affected record or row.
    pub start: usize,
    pub end: usize,
    /// Replacements that solve it without changing what the author meant.
    #[serde(skip)]
    fix: Vec<(usize, usize, String)>,
}

/// One record of a CSV text; quoted cells may span lines.
struct Record {
    cells: Vec<String>,
    start: usize,
    end: usize,
    /// A quote is still open at the end of the text.
    open: bool,
}

/// Records as DocDir reads them (crate `csv`): empty lines are skipped, a
/// quote counts only at the start of a cell; `lenient` also after spaces.
fn records(text: &str, separator: char, lenient: bool) -> Vec<Record> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some(&(start, first)) = chars.peek() {
        if matches!(first, '\n' | '\r') || (start == 0 && first == '\u{feff}') {
            chars.next();
            continue;
        }
        let mut r = Record { cells: vec![String::new()], start, end: text.len(), open: false };
        let mut fresh = true;
        while let Some((i, c)) = chars.next() {
            let cell = r.cells.last_mut().unwrap();
            if r.open {
                match c {
                    '"' if chars.peek().is_some_and(|n| n.1 == '"') => {
                        cell.push('"');
                        chars.next();
                    }
                    '"' => r.open = false,
                    c => cell.push(c),
                }
            } else if c == '"' && fresh {
                cell.clear();
                r.open = true;
                fresh = false;
            } else if c == separator {
                r.cells.push(String::new());
                fresh = true;
            } else if matches!(c, '\n' | '\r') {
                r.end = i;
                break;
            } else {
                fresh = fresh && lenient && c == ' ';
                cell.push(c);
            }
        }
        out.push(r);
    }
    out
}

fn blank(r: &Record) -> bool {
    r.cells.iter().all(|c| c.trim().is_empty())
}

/// Whether an empty line precedes the last record.
fn gap(text: &str, last: &Record) -> bool {
    let before = &text[..last.start];
    before.trim_end_matches(['\n', '\r']).len() < before.len() && before.replace('\r', "").ends_with("\n\n")
}

/// Records of the table itself, and whether the last one is the caption: it
/// follows a row of empty cells (DocDir) or, not for DocDir, an empty line.
fn split(text: &str, all: &[Record]) -> (usize, bool) {
    let n = all.len();
    if n > 2 && blank(&all[n - 2]) {
        return (n - 2, true);
    }
    let last_alone = n > 2 && all[n - 1].cells[1..].iter().all(|c| c.trim().is_empty()) && gap(text, &all[n - 1]);
    (if last_alone { n - 1 } else { n }, last_alone)
}

/// Header, rows and caption of a `text.csv`, also of one with problems.
pub(crate) fn parse_csv(text: &str) -> crate::ops::Table {
    let mut all = records(text, ',', true);
    let (rows, captioned) = split(text, &all);
    let caption = if captioned { all.pop().map(|r| r.cells[0].clone()).filter(|c| !c.trim().is_empty()) } else { None };
    all.truncate(rows);
    let mut rows = all.into_iter().map(|r| r.cells);
    (rows.next().unwrap_or_default(), rows.collect(), caption)
}

/// Known problems of the tables in `text`, a content file of kind `content`.
pub fn problems(content: &Content, text: &str, de: bool) -> Vec<TableProblem> {
    match content {
        Content::Csv => csv(text, de),
        Content::CsvRow => csv_row(text, de),
        Content::Markdown => markdown(text, de),
        _ => Vec::new(),
    }
}

/// `text` with everything repaired that has one obvious solution.
pub fn repair(content: &Content, text: &str) -> Option<String> {
    let mut fixes: Vec<_> = problems(content, text, false).into_iter().flat_map(|p| p.fix).collect();
    if fixes.is_empty() {
        return None;
    }
    fixes.sort();
    let mut out = text.to_string();
    for (start, end, new) in fixes.into_iter().rev() {
        out.replace_range(start..end, &new);
    }
    Some(out)
}

fn problem(code: &'static str, severity: Severity, r: &Record, message: String) -> TableProblem {
    TableProblem { code, severity, message, start: r.start, end: r.end, fix: Vec::new() }
}

fn tr(de: bool, en: &str, de_text: &str) -> String {
    if de { de_text } else { en }.to_string()
}

fn open_quote(all: &[Record], de: bool) -> Option<TableProblem> {
    let r = all.last().filter(|r| r.open)?;
    Some(problem(
        "csv-quote",
        Severity::Error,
        r,
        tr(de, "a quote \" is never closed: DocDir takes the rest of the file as one cell", "ein Anführungszeichen \" wird nicht geschlossen: DocDir liest den Rest der Datei als eine Zelle"),
    ))
}

fn csv(text: &str, de: bool) -> Vec<TableProblem> {
    let all = records(text, ',', false);
    let Some(first) = all.first() else { return Vec::new() };
    if let Some(p) = open_quote(&all, de) {
        return vec![p];
    }
    let width = first.cells.len();

    // German Excel separates with semicolons.
    let other = records(text, ';', false);
    let n = other[0].cells.len();
    let uneven = all.iter().any(|r| r.cells.len() != width);
    if (width == 1 || uneven) && n > 1 && other.len() > 1 && other.iter().all(|r| r.cells.len() == n && !r.open) {
        let mut p = problem(
            "csv-separator",
            Severity::Warning,
            first,
            tr(de, "cells are separated by semicolons: DocDir only knows commas and does not split them", "Zellen sind mit Semikolon getrennt: DocDir kennt nur Kommas und trennt sie nicht"),
        );
        p.fix = other.iter().map(|r| (r.start, r.end, csv_line(&r.cells))).collect();
        return vec![p];
    }

    let mut out = Vec::new();
    let (rows, captioned) = split(text, &all);
    // The row of empty cells has to be exactly that.
    let marker = (rows + 1 < all.len()).then(|| &all[rows]);
    if captioned && !marker.is_some_and(|m| m.cells.iter().all(String::is_empty)) {
        let last = &all[all.len() - 1];
        let mut p = problem(
            "csv-caption",
            Severity::Warning,
            last,
            tr(
                de,
                "DocDir recognizes a caption only after a row of empty cells (commas only); this one becomes a row of the table",
                "DocDir erkennt eine Beschriftung nur nach einer Zeile aus leeren Zellen (nur Kommas); diese wird zur Tabellenzeile",
            ),
        );
        let empty = if width == 1 { "\"\"".to_string() } else { ",".repeat(width - 1) };
        p.fix.push(match marker {
            Some(m) => (m.start, m.end, empty),
            // The empty line in front of the caption.
            None => (last.start, last.start, format!("{empty}\n")),
        });
        if last.cells.len() < width {
            // One hint and one repair for both.
            p.severity = Severity::Error;
            p.fix.push((last.end, last.end, ",".repeat(width - last.cells.len())));
        }
        out.push(p);
    }
    let padded = !out.is_empty() && all[all.len() - 1].cells.len() < width;

    // A header that differs from all rows is the culprit itself.
    let body = &all[1..rows];
    if body.len() > 1 && body[0].cells.len() != width && body.iter().all(|r| r.cells.len() == body[0].cells.len()) {
        out.push(problem(
            "csv-columns",
            Severity::Error,
            first,
            if de {
                format!("die Kopfzeile hat {width} Zellen, die Zeilen haben {}: der DocDir-Build bricht ab", body[0].cells.len())
            } else {
                format!("the header has {width} cells, the rows have {}: the DocDir build fails", body[0].cells.len())
            },
        ));
        return out;
    }
    let lenient = records(text, ',', true);
    for (i, r) in all.iter().enumerate().skip(1).filter(|(_, r)| r.cells.len() != width) {
        // Part of the caption problem above (its row and its marker).
        if (padded && i + 1 == all.len()) || (captioned && marker.is_some_and(|m| m.start == r.start) && !out.is_empty() && out[0].code == "csv-caption") {
            continue;
        }
        let n = r.cells.len();
        let mut p = problem(
            "csv-columns",
            Severity::Error,
            r,
            if de {
                format!("{n} statt {width} Zellen: der DocDir-Build bricht ab. Zellen mit Komma brauchen Anführungszeichen")
            } else {
                format!("{n} cell{} instead of {width}: the DocDir build fails. Cells with a comma need quotes", if n == 1 { "" } else { "s" })
            },
        );
        if let Some(l) = lenient.get(i).filter(|l| lenient.len() == all.len() && l.cells.len() == width) {
            // Only a space in front of the quote.
            p.fix.push((r.start, r.end, csv_line(&l.cells)));
        } else if n < width {
            p.fix.push((r.end, r.end, ",".repeat(width - n)));
        } else if r.cells[width..].iter().all(|c| c.trim().is_empty()) {
            p.fix.push((r.start, r.end, csv_line(&r.cells[..width])));
        }
        out.push(p);
    }
    out
}

fn csv_row(text: &str, de: bool) -> Vec<TableProblem> {
    let all = records(text, ',', false);
    if let Some(p) = open_quote(&all, de) {
        return vec![p];
    }
    all.get(1)
        .map(|r| {
            let en = "text.row.csv holds one row; with more lines DocDir takes the first as header and drops it";
            problem("csv-row-lines", Severity::Error, r, tr(de, en, "text.row.csv enthält eine Zeile; bei mehreren hält DocDir die erste für die Kopfzeile und lässt sie weg"))
        })
        .into_iter()
        .collect()
}

fn markdown(text: &str, de: bool) -> Vec<TableProblem> {
    let mut out = Vec::new();
    let mut fence: Option<&str> = None;
    // Columns of the table the line is in.
    let mut width: Option<usize> = None;
    let mut start = 0;
    let mut previous: [&str; 2] = ["", ""];
    let lines: Vec<&str> = text.split('\n').collect();
    let mut row = |start: usize, l: &str, width: usize| {
        let cells = md_table::pandoc_cells(l);
        let escaped = md_table::escaped_pipes(l);
        let meant = md_table::row_cells(l).len();
        let whole = Record { cells: Vec::new(), start, end: start + l.trim_end().len(), open: false };
        // `| C:\| b |` is fine: a backslash at the end of the cell.
        if !escaped.is_empty() && (cells != width || meant == width) {
            let mut p = problem(
                "table-pipe",
                Severity::Warning,
                &whole,
                tr(de, "\\| does not protect the | in DocDir: it splits the cell. Write &#124; instead", "\\| schützt das | in DocDir nicht: Es teilt die Zelle. Stattdessen &#124; schreiben"),
            );
            p.fix = escaped.into_iter().map(|i| (start + i, start + i + 2, "&#124;".into())).collect();
            out.push(p);
        } else if cells > width {
            out.push(problem(
                "table-columns",
                Severity::Warning,
                &whole,
                if de {
                    format!("{cells} Zellen bei {width} Spalten: DocDir lässt die überzähligen weg")
                } else {
                    format!("{cells} cells in {width} columns: DocDir drops the surplus ones")
                },
            ));
        }
    };
    for l in lines {
        let t = l.trim();
        let mark = &t[..t.len() - t.trim_start_matches(if t.starts_with('~') { '~' } else { '`' }).len()];
        if let Some(f) = fence {
            if mark.starts_with(f) && mark.len() == t.len() {
                fence = None;
            }
        } else if mark.len() >= 3 && !(mark.starts_with('`') && t[mark.len()..].contains('`')) {
            fence = Some(mark);
            width = None;
        } else if t.is_empty() {
            width = None;
        } else if let Some(w) = width {
            if t.contains('|') {
                row(start, l, w);
            } else {
                width = None;
            }
        } else if previous[0].trim().is_empty() && previous[1].contains('|') && md_table::is_delimiter(t) {
            // The line above is the header if a blank line precedes it.
            let w = md_table::pandoc_cells(t);
            row(start - previous[1].len() - 1, previous[1], w);
            width = Some(w);
        }
        previous = if fence.is_some() { ["x", "x"] } else { [previous[1], l] };
        start += l.len() + 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(content: Content, text: &str) -> Vec<&'static str> {
        problems(&content, text, true).iter().map(|p| p.code).collect()
    }

    /// Outcome of each case checked with DocDir's `csv2json`.
    #[test]
    fn csv_traps_are_found_and_repaired() {
        for (text, code, repaired) in [
            // The build fails.
            ("A,B\n1\n2,3\n", "csv-columns", Some("A,B\n1,\n2,3\n")),
            ("A,B\n1,2,,\n2,3\n", "csv-columns", Some("A,B\n1,2\n2,3\n")),
            ("A,B\n \"x, y\",2\n2,3\n", "csv-columns", Some("A,B\n\"x, y\",2\n2,3\n")),
            ("A,B\n1,2,3\n2,3\n", "csv-columns", None),
            ("A\n1,2\n3,4\n", "csv-columns", None),
            ("A,B\n1,2\n,\nCap\n", "csv-columns", Some("A,B\n1,2\n,\nCap,\n")),
            ("A,B\n\"x,1\n2,3\n", "csv-quote", None),
            // It succeeds, but not as meant.
            ("A,B\n1,2\n\nCap,\n", "csv-caption", Some("A,B\n1,2\n\n,\nCap,\n")),
            ("A,B\n1,2\n ,\nCap,\n", "csv-caption", Some("A,B\n1,2\n,\nCap,\n")),
            ("A\n1\n\nCap\n", "csv-caption", Some("A\n1\n\n\"\"\nCap\n")),
            ("A;B\n1,5;2\n", "csv-separator", Some("A,B\n\"1,5\",2\n")),
        ] {
            assert_eq!(codes(Content::Csv, text), [code], "{text}");
            assert_eq!(repair(&Content::Csv, text).as_deref(), repaired, "{text}");
            if let Some(r) = repaired {
                assert!(codes(Content::Csv, r).is_empty(), "{r}");
            }
        }
        // One hint, although the build fails for two reasons.
        for (text, repaired) in [("A,B\n1,2\n\nCap\n", "A,B\n1,2\n\n,\nCap,\n"), ("A,B\n1,2\n \nCap\n", "A,B\n1,2\n,\nCap,\n")] {
            let p = problems(&Content::Csv, text, false);
            assert_eq!((p.len(), p[0].code, p[0].severity), (1, "csv-caption", Severity::Error), "{text}");
            assert_eq!(repair(&Content::Csv, text).unwrap(), repaired);
        }
        for ok in ["", "A,B\n1,2\n,\nCap,\n", "A,B\r\n1,2\r\n", "\u{feff}A,B\n1,2\n", "A,B\n\"a\nb\",2\n", "A,B\n,\n3,4\n5,6\n", "A,B\n\n1,2\n", "A;B\n", "A,B\nx;y,2\n", "A\n1\n\"\"\nCap\n"] {
            assert!(codes(Content::Csv, ok).is_empty(), "{ok}");
        }
        assert_eq!(codes(Content::CsvRow, "1,2\n3,4\n"), ["csv-row-lines"]);
        assert!(codes(Content::CsvRow, "1,2\n").is_empty());
    }

    #[test]
    fn tables_are_read_completely() {
        // An empty row is no caption unless it is the last but one.
        let (h, rows, cap) = parse_csv("A,B\n,\n3,4\n5,6\n");
        assert_eq!((h.len(), rows.len(), cap), (2, 3, None));
        let (_, rows, cap) = parse_csv("A,B\n\"a\nb\",2\n\nCap\n");
        assert_eq!((rows[0][0].as_str(), rows.len(), cap.as_deref()), ("a\nb", 1, Some("Cap")));
    }

    /// Outcome of each case checked with DocDir's Pandoc.
    #[test]
    fn markdown_traps_are_found_and_repaired() {
        let table = |row: &str| format!("Text\n\n| A | B |\n| --- | --- |\n{row}\n");
        let t = table(r"| a\|b | `c\|d` |");
        assert_eq!(codes(Content::Markdown, &t), ["table-pipe"]);
        assert_eq!(repair(&Content::Markdown, &t).unwrap(), table(r"| a&#124;b | `c\|d` |"));
        assert_eq!(codes(Content::Markdown, "A | B\\|C\n--- | ---\n1 | 2\n"), ["table-pipe"]);
        assert_eq!(codes(Content::Markdown, &table("| 1 | 2 | 3 |")), ["table-columns"]);
        assert_eq!(repair(&Content::Markdown, &table("| 1 | 2 | 3 |")), None);
        for ok in [
            table("| `a|b` | c |\n| 1 |\n| a &#124; b | |"),
            table(r"| C:\| b |"),
            // No table for DocDir: code block, directly after text, below the table.
            "```\n| A |\n| --- |\n| a\\|b |\n```\n".into(),
            "Text\n| A |\n| --- |\n| a\\|b |\n".into(),
            table("| 1 | 2 |\n\na\\|b | c | d"),
        ] {
            assert!(codes(Content::Markdown, &ok).is_empty(), "{ok}");
        }
    }
}
