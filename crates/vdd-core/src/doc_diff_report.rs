//! Text and Markdown output of a document comparison (COL-004); the JSON
//! output is [`crate::doc_diff::DocDiff`] itself.
//!
//! dd:urn:uuid:6e55f345-6317-4223-acd1-3498618469a7?rel=implement

use std::fmt::Write;

use crate::doc_diff::{Body, Change, DocDiff, Element, Relative, StateInfo};

impl Change {
    pub fn label(self, lang: &str) -> &'static str {
        let (en, de) = match self {
            Change::New => ("new", "neu"),
            Change::Deleted => ("deleted", "gelöscht"),
            Change::Moved => ("moved", "verschoben"),
            Change::Renamed => ("renamed", "umbenannt"),
            Change::Text => ("text", "Text"),
            Change::Object => ("picture or diagram", "Bild oder Diagramm"),
            Change::Meta => ("meta", "Meta"),
            Change::Relations => ("relations", "Relationen"),
            Change::Comments => ("comments", "Kommentare"),
            Change::Files => ("files", "Dateien"),
        };
        if lang.starts_with("de") { de } else { en }
    }
}

/// Lines of a diff: `' '` in both, `'-'` old, `'+'` new.
pub fn line_diff<'a>(old: &'a str, new: &'a str) -> Vec<(char, &'a str)> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (x, y) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let mut out: Vec<(char, &str)> = a[..head].iter().map(|l| (' ', *l)).collect();
    let (n, m) = (x.len(), y.len());
    if n * m > 4_000_000 {
        // Too large for the table below: one block.
        out.extend(x.iter().map(|l| ('-', *l)));
        out.extend(y.iter().map(|l| ('+', *l)));
    } else {
        // Longest common subsequence.
        let mut lcs = vec![0u32; (n + 1) * (m + 1)];
        let at = |i: usize, j: usize| i * (m + 1) + j;
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                lcs[at(i, j)] = if x[i] == y[j] { lcs[at(i + 1, j + 1)] + 1 } else { lcs[at(i + 1, j)].max(lcs[at(i, j + 1)]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n || j < m {
            if i < n && j < m && x[i] == y[j] {
                out.push((' ', x[i]));
                i += 1;
                j += 1;
            } else if i < n && (j == m || lcs[at(i + 1, j)] >= lcs[at(i, j + 1)]) {
                out.push(('-', x[i]));
                i += 1;
            } else {
                out.push(('+', y[j]));
                j += 1;
            }
        }
    }
    out.extend(a[a.len() - tail..].iter().map(|l| (' ', *l)));
    out
}

/// The changed lines with `context` lines around them; `…` marks gaps.
fn hunks(old: &str, new: &str, context: usize) -> Vec<String> {
    let d = line_diff(old, new);
    let near = |i: usize| d[i.saturating_sub(context)..d.len().min(i + context + 1)].iter().any(|l| l.0 != ' ');
    let mut out: Vec<String> = Vec::new();
    let mut last = None;
    for (i, (sign, text)) in d.iter().enumerate().filter(|(i, _)| near(*i)) {
        if context > 0 && last.map_or(i > 0, |l: usize| l + 1 < i) {
            out.push("…".into());
        }
        out.push(format!("{sign} {text}").trim_end().to_string());
        last = Some(i);
    }
    if context > 0 && last.is_some_and(|l| l + 1 < d.len()) {
        out.push("…".into());
    }
    out
}

struct Lang<'a>(&'a str);

impl Lang<'_> {
    fn t<'s>(&self, en: &'s str, de: &'s str) -> &'s str {
        if self.0.starts_with("de") { de } else { en }
    }

    fn state(&self, s: &StateInfo) -> String {
        if s.worktree {
            return self.t("working tree", "Arbeitsstand").into();
        }
        let Some(short) = &s.short else {
            return format!("{} ({})", s.spec, self.t("before the first commit", "vor dem ersten Commit"));
        };
        let date = s.date.as_deref().map(|d| d.get(..10).unwrap_or(d)).unwrap_or_default();
        let spec = if s.commit.as_deref().is_some_and(|c| c.starts_with(&s.spec)) { String::new() } else { format!("{} = ", s.spec) };
        format!("{spec}{short}, {date}, {}", s.subject.as_deref().unwrap_or_default())
    }

    fn counts(&self, d: &DocDiff) -> String {
        if d.is_empty() {
            return self.t("no changes", "keine Änderungen").into();
        }
        d.counts.iter().map(|(c, n)| format!("{} {n}", c.label(self.0))).collect::<Vec<_>>().join(", ")
    }

    fn kinds(&self, e: &Element) -> String {
        e.changes.iter().map(|c| c.label(self.0)).collect::<Vec<_>>().join(", ")
    }

    /// Lines about position, name and lineage.
    fn notes(&self, e: &Element) -> Vec<String> {
        let mut out = Vec::new();
        if let (Some(a), Some(b)) = (&e.old, &e.new) {
            if e.changes.contains(&Change::Moved) {
                let place = |p: &Option<String>| p.clone().unwrap_or_else(|| self.t("own document", "eigenes Dokument").into());
                let (x, y) = (place(&a.parent), place(&b.parent));
                out.push(if a.parent != b.parent {
                    format!("{}: {x} → {y}", self.t("moved", "verschoben"))
                } else if a.alias_path != b.alias_path && a.path.rsplit_once('/').map(|p| p.0) != b.path.rsplit_once('/').map(|p| p.0) {
                    format!("{}: {} → {}", self.t("moved", "verschoben"), a.path, b.path)
                } else {
                    format!("{}: {y}", self.t("other position in", "andere Position in"))
                });
            }
            if e.changes.contains(&Change::Renamed) {
                let last = |p: &str| p.rsplit('/').next().unwrap_or(p).to_string();
                out.push(format!("{}: {} → {}", self.t("renamed", "umbenannt"), last(&a.path), last(&b.path)));
            }
        }
        let names = |l: &[Relative]| l.iter().map(|r| r.name.clone().unwrap_or_else(|| r.urn.clone())).collect::<Vec<_>>().join(", ");
        if !e.predecessors.is_empty() {
            out.push(format!("{}: {}", self.t("comes from", "hervorgegangen aus"), names(&e.predecessors)));
        }
        if !e.successors.is_empty() {
            out.push(format!("{}: {}", self.t("continues in", "geht auf in"), names(&e.successors)));
        }
        out
    }

    /// Lines about meta data, relations and further files.
    fn details(&self, e: &Element) -> Vec<String> {
        let mut out = Vec::new();
        let none = "–".to_string();
        // Meta data of new and deleted elements says nothing about a change.
        if e.old.is_some() && e.new.is_some() {
            for m in &e.meta {
                let v = |x: &Option<String>| x.clone().unwrap_or_else(|| none.clone()).replace('\n', " ⏎ ");
                out.push(format!("{}: {} → {}", m.key, v(&m.old), v(&m.new)));
            }
        }
        for r in &e.relations {
            let rev = r.rev.as_deref().map(|v| format!(" (rev {})", v.get(..8).unwrap_or(v))).unwrap_or_default();
            out.push(format!("{} {}: {}{rev}", if r.added { '+' } else { '−' }, r.rel, r.name.as_ref().unwrap_or(&r.urn)));
        }
        for f in &e.files {
            out.push(format!("{}: {f}", self.t("file", "Datei")));
        }
        out
    }

    /// Content without a text form.
    fn binary(&self, e: &Element) -> Option<String> {
        let file = |b: &Option<Body>| b.as_ref().map(|b| b.file.clone()).unwrap_or_else(|| "–".into());
        let shown = |b: &Option<Body>| b.as_ref().is_none_or(|b| b.text.is_some());
        if shown(&e.old_body) && shown(&e.new_body) {
            return None;
        }
        let (a, b) = (file(&e.old_body), file(&e.new_body));
        Some(if a == b { format!("{a}: {}", self.t("other content", "anderer Inhalt")) } else { format!("{a} → {b}") })
    }

    fn not_compared(&self, d: &DocDiff) -> Vec<String> {
        let mut out = Vec::new();
        if !d.not_compared.imported.is_empty() {
            out.push(format!("{}: {}", self.t("not compared, imported by the build", "nicht verglichen, vom Build importiert"), d.not_compared.imported.join(", ")));
        }
        if !d.not_compared.generated.is_empty() {
            out.push(format!("{}: {}", self.t("not compared, generated by the build", "nicht verglichen, vom Build generiert"), d.not_compared.generated.join(", ")));
        }
        out
    }
}

fn sign(e: &Element) -> char {
    match e.changes.first() {
        Some(Change::New) => '+',
        Some(Change::Deleted) => '−',
        Some(Change::Moved | Change::Renamed) if e.changes.iter().all(|c| matches!(c, Change::Moved | Change::Renamed)) => '↷',
        _ => '±',
    }
}

/// Name with ID; an element named only by its alias (`Txt`) says where it is.
fn title(e: &Element) -> String {
    if let Some(id) = &e.id {
        return if *id == e.name { id.clone() } else { format!("{id} {}", e.name) };
    }
    let place = e.new.as_ref().or(e.old.as_ref());
    match place.filter(|p| p.alias_path.rsplit('/').next() == Some(&e.name)).and_then(|p| p.parent.as_ref()) {
        Some(parent) => format!("{parent} › {}", e.name),
        None => e.name.clone(),
    }
}

/// Old and new text; empty where there is none.
fn texts(a: &Option<Body>, b: &Option<Body>) -> (String, String) {
    let t = |b: &Option<Body>| b.as_ref().and_then(|b| b.text.clone()).unwrap_or_default();
    (t(a), t(b))
}

/// Plain text for the terminal; `summary` leaves out the contents.
pub fn text(d: &DocDiff, lang: &str, summary: bool) -> String {
    let l = Lang(lang);
    let mut o = String::new();
    let _ = writeln!(o, "{} → {}", l.state(&d.from), l.state(&d.to));
    let _ = writeln!(o, "{}", l.counts(d));
    for doc in &d.documents {
        let _ = writeln!(o, "\n{}", if doc.name == doc.alias { doc.name.clone() } else { format!("{} ({})", doc.name, doc.alias) });
        for e in &doc.elements {
            let _ = writeln!(o, "  {} {}  [{}]", sign(e), title(e), l.kinds(e));
            if summary {
                continue;
            }
            for n in l.notes(e) {
                let _ = writeln!(o, "      {n}");
            }
            let (a, b) = texts(&e.old_body, &e.new_body);
            for h in hunks(&a, &b, 0).iter().filter(|h| h.len() > 1) {
                let _ = writeln!(o, "      {h}");
            }
            for n in l.binary(e).into_iter().chain(l.details(e)) {
                let _ = writeln!(o, "      {n}");
            }
            for c in &e.comments {
                let _ = writeln!(o, "      {}:", c.name);
                for h in hunks(c.old.as_deref().unwrap_or(""), c.new.as_deref().unwrap_or(""), 0).iter().filter(|h| h.len() > 1) {
                    let _ = writeln!(o, "        {h}");
                }
            }
        }
    }
    let notes = l.not_compared(d);
    if !notes.is_empty() {
        let _ = writeln!(o, "\n{}", notes.join("\n"));
    }
    o
}

/// Text of the document inside Markdown.
fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        if "\\`*_[]<>|#".contains(c) {
            o.push('\\');
        }
        o.push(c);
    }
    o
}

/// A diff as code block, with a fence longer than any in the text.
fn diff_block(o: &mut String, old: &str, new: &str) {
    let h = hunks(old, new, 2);
    if h.is_empty() {
        return;
    }
    let mut ticks = 3;
    for l in &h {
        let mut run = 0;
        for c in l.chars() {
            run = if c == '`' { run + 1 } else { 0 };
            ticks = ticks.max(run + 1);
        }
    }
    let fence = "`".repeat(ticks);
    let _ = writeln!(o, "\n{fence}diff\n{}\n{fence}", h.join("\n"));
}

/// GitHub Markdown, e.g. for a review or a delivery note.
pub fn markdown(d: &DocDiff, lang: &str, summary: bool) -> String {
    let l = Lang(lang);
    let mut o = format!("# {}\n\n", l.t("Changes of the documentation", "Änderungen der Dokumentation"));
    let _ = writeln!(o, "| | |\n| --- | --- |");
    let _ = writeln!(o, "| {} | {} |", l.t("From", "Von"), escape(&l.state(&d.from)));
    let _ = writeln!(o, "| {} | {} |", l.t("To", "Bis"), escape(&l.state(&d.to)));
    let _ = writeln!(o, "| {} | {} |", l.t("Changes", "Änderungen"), l.counts(d));
    for doc in &d.documents {
        let _ = writeln!(o, "\n## {}\n", escape(&doc.name));
        let _ = writeln!(o, "| | {} | {} |\n| --- | --- | --- |", l.t("Element", "Element"), l.t("Change", "Änderung"));
        for e in &doc.elements {
            let _ = writeln!(o, "| {} | {} | {} |", sign(e), escape(&title(e)), l.kinds(e));
        }
        if summary {
            continue;
        }
        for e in &doc.elements {
            let _ = writeln!(o, "\n### {} {} ({})", sign(e), escape(&title(e)), l.kinds(e));
            let notes: Vec<String> = l.notes(e).into_iter().chain(l.binary(e)).chain(l.details(e)).collect();
            if !notes.is_empty() {
                o.push('\n');
            }
            for n in notes {
                let _ = writeln!(o, "- {}", escape(&n));
            }
            let (a, b) = texts(&e.old_body, &e.new_body);
            diff_block(&mut o, &a, &b);
            for c in &e.comments {
                let _ = writeln!(o, "\n{} {}", l.t("Comment", "Kommentar"), escape(&c.name));
                diff_block(&mut o, c.old.as_deref().unwrap_or(""), c.new.as_deref().unwrap_or(""));
            }
        }
    }
    let notes = l.not_compared(d);
    if !notes.is_empty() {
        let _ = writeln!(o, "\n{}", notes.iter().map(|n| format!("- {}", escape(n))).collect::<Vec<_>>().join("\n"));
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        let s = |a, b| line_diff(a, b).iter().map(|(c, l)| format!("{c}{l}")).collect::<Vec<_>>().join("|");
        assert_eq!(s("a\nb\nc", "a\nx\nc"), " a|-b|+x| c");
        assert_eq!(s("", "a"), "+a");
        assert_eq!(s("a\na", "a"), " a|-a");
        assert_eq!(hunks("1\n2\n3\n4\n5\n6", "1\n2\n3\n4\n5\nx", 2), ["…", "  4", "  5", "- 6", "+ x"]);
        assert_eq!(hunks("a\nb", "a\nc", 0), ["- b", "+ c"]);
    }

    #[test]
    fn fences_are_longer_than_the_text() {
        let mut o = String::new();
        diff_block(&mut o, "", "```\ncode\n```");
        assert!(o.starts_with("\n````diff\n"), "{o}");
    }
}
