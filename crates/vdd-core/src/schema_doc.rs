//! Documentation of the shipped meta schemas as DocDir articles (SCH-007):
//! one article per schema (`doc/VDDSchema<Prefix>`), generated from the RNC
//! files so that schema and documentation cannot diverge. The URNs of
//! existing fragments are kept when the articles are regenerated.

use std::fs;
use std::path::{Path, PathBuf};

use crate::schema::{BuiltinSchema, MetaSchema, BUILTIN_SCHEMAS};

/// Descriptions of the DocDir schema fields (the vendored RNC files have no
/// documentation comments and must stay unchanged).
const DOCDIR_DOCS: &[(&str, &str)] = &[
    ("glo:abbr", "Abkürzung; erscheint im Abkürzungsverzeichnis, sobald sie im Dokument verwendet wird."),
    ("glo:term", "Begriff bzw. ausgeschriebene Form der Abkürzung."),
    ("glo:desc", "Erklärung des Begriffs für das Glossar."),
    ("kdm:project", "Projekt, zu dem das Dokument gehört."),
    ("kdm:author", "Verfasser des Dokuments."),
    ("kdm:date", "Ausgabedatum."),
    ("kdm:issue", "Ausgabestand im Format `xx.xx`, z. B. `01.00`."),
    ("kdm:number", "Dokumentnummer."),
    ("kdm:approvalNr", "Freigabenummer."),
    ("kdm:signature", "Unterschriftenfeld mit Tätigkeit, Rolle, Organisation und Name."),
    ("bib:type", "Art der Quelle wie in BibTeX (article, book, manual, …)."),
    ("bib:address", "Ort bzw. Anschrift des Verlags oder der Institution."),
    ("bib:author", "Autorinnen und Autoren."),
    ("bib:date", "Erscheinungsdatum."),
    ("bib:edition", "Auflage."),
    ("bib:institution", "Herausgebende Institution."),
    ("bib:journal", "Zeitschrift (bei Artikeln)."),
    ("bib:note", "Anmerkung."),
    ("bib:number", "Nummer bzw. Heft."),
    ("bib:organization", "Herausgebende Organisation (z. B. bei Handbüchern)."),
    ("bib:pages", "Seitenangabe."),
    ("bib:publisher", "Verlag."),
    ("bib:school", "Hochschule (bei Abschlussarbeiten)."),
    ("bib:series", "Reihe."),
    ("bib:volume", "Band."),
];

/// Example element per schema: prefix, text, `meta.yaml`.
const EXAMPLES: &[(&str, &str, &str)] = &[
    (
        "req",
        "Das System muss bei einem Hindernis im Fahrweg innerhalb von 200 ms eine Notbremsung einleiten.",
        "type: requirement\nshortText: Notbremsung einleiten\nreq:status: approved\nreq:priority: must\nreq:verification: test\nreq:category: functional\nreq:release: \"1.0\"\nreq:rationale: Ein Fahrer reagiert erst nach etwa einer Sekunde.\n",
    ),
    (
        "tc",
        "Das Fahrzeug fährt mit 50 km/h auf ein Hindernis zu. Erwartet: Die Bremsung beginnt nach höchstens 200 ms.",
        "type: testcase\nshortText: Bremsung bei 50 km/h\ntc:status: approved\ntc:level: system\ntc:automation: automated\ntc:result: passed\n",
    ),
    (
        "glo",
        "Eintrag für das Glossar und das Abkürzungsverzeichnis.",
        "shortText: Notbremsassistent\nglo:abbr: NBA\nglo:term: Notbremsassistent\nglo:desc: Leitet bei einem Hindernis selbsttätig eine Bremsung ein.\n",
    ),
    (
        "bib",
        "Quelle, auf die der Text verweist.",
        "shortText: The TeXbook\nbib:type: book\nbib:author: Donald E. Knuth\nbib:publisher: Addison-Wesley\nbib:date: \"1984\"\n",
    ),
    (
        "kdm",
        "Angaben zum Dokument, üblicherweise an der Dokumentwurzel.",
        "shortText: Dokumentkopf\nkdm:project: Notbremsassistent\nkdm:author: Systems Engineering\nkdm:date: \"2026-12-22\"\nkdm:issue: \"01.00\"\nkdm:number: NBA-SPEC-001\n",
    ),
];

/// Layouts of the meta data in PDF and HTML (DOC-007, `tools/docdir`):
/// directory, title, class.
const LAYOUTS: &[(&str, &str, &str)] =
    &[("20_Karte", "Karte", "vdd-card"), ("30_Tabelle", "Tabelle", "vdd-table"), ("40_Kompakt", "Kompakt", "vdd-compact")];

/// Section with the example element in every layout.
fn example_section(prefix: &str) -> Vec<(String, String)> {
    let Some((_, text, meta)) = EXAMPLES.iter().find(|e| e.0 == prefix) else { return Vec::new() };
    let mut files = vec![
        ("25_Beispiel/text.md".to_string(), "# Beispiel\n".to_string()),
        (
            "25_Beispiel/10_Text/text.md".to_string(),
            format!(
                "Ein Element mit dieser `meta.yaml`:\n\n```\n{meta}```\n\n\
                 So sieht es in den Vorlagen für PDF und HTML aus; die Klasse in `class.list` des Elements wählt die Vorlage.\n"
            ),
        ),
    ];
    for (dir, title, class) in LAYOUTS {
        files.push((format!("25_Beispiel/{dir}/text.md"), format!("# {title} (`{class}`)\n")));
        files.push((format!("25_Beispiel/{dir}/10_Element/text.md"), format!("{text}\n")));
        files.push((format!("25_Beispiel/{dir}/10_Element/meta.yaml"), meta.to_string()));
        files.push((format!("25_Beispiel/{dir}/10_Element/class.list"), format!("{class}\n")));
    }
    files
}

/// Directory name (= alias) of the article for a schema.
pub fn article_alias(s: &BuiltinSchema) -> String {
    let mut p = s.prefix.chars();
    let cap: String = p.next().map(|c| c.to_ascii_uppercase().to_string() + p.as_str()).unwrap_or_default();
    format!("VDDSchema{cap}")
}

fn escape_cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

/// Files of the article for `s` (relative paths, without `name.txt`).
pub fn schema_article(s: &BuiltinSchema) -> Vec<(String, String)> {
    let mut schema = MetaSchema::default();
    schema.add_rnc(s.source, s.file);
    let ns = schema.namespaces.get(s.prefix).cloned().unwrap_or_default();
    let origin = if s.from_docdir {
        "Das Schema stammt unverändert aus DocDir und wird von VisualDocDir mitgeliefert."
    } else {
        "Das Schema ist Teil von VisualDocDir."
    };
    let mut rows = String::from("| Feld | Werte | Mehrfach | Beschreibung |\n| --- | --- | --- | --- |\n");
    for f in schema.fields.values().filter(|f| f.key.starts_with(&format!("{}:", s.prefix))) {
        let values = if !f.values.is_empty() {
            f.values.iter().map(|v| format!("`{v}`")).collect::<Vec<_>>().join(", ")
        } else if let Some(p) = &f.pattern {
            format!("Muster `{p}`")
        } else if f.complex {
            "strukturiert".to_string()
        } else {
            "Text".to_string()
        };
        let doc = f
            .doc
            .clone()
            .or_else(|| DOCDIR_DOCS.iter().find(|d| d.0 == f.key).map(|d| d.1.to_string()))
            .unwrap_or_else(|| "–".to_string());
        rows.push_str(&format!(
            "| `{}` | {} | {} | {} |\n",
            f.key,
            escape_cell(&values),
            if f.multiple { "ja" } else { "nein" },
            escape_cell(&doc)
        ));
    }
    let overview = format!(
        "{origin}\nPräfix `{p}`, Namensraum `{ns}`, Datei `{file}`.\n\n\
         Einbinden in ein Dokument (Schnellkorrektur in `meta.yaml` oder von Hand):\n\n\
         - in `default.xml.attrs.do` der Dokumentwurzel: `echo 'xmlns:{p}=\"{ns}\"'`\n\
         - im Nix-Build des Dokuments: `schemas = [ ./{file} ];`\n\n\
         Im visuellen Editor bietet das Metadaten-Formular (⋯ → Metadaten…) die Felder mit ihren Werten an.\n",
        p = s.prefix,
        file = s.file,
    );
    let mut files = vec![
        ("type.txt".into(), "article\n".into()),
        ("meta.yaml".into(), "language: de_DE\nclassification: public\n".into()),
        ("text.md".into(), format!("# Metadaten-Schema `{}`: {}\n", s.prefix, s.title.0)),
        ("10_Ueberblick/text.md".into(), overview),
        ("20_Felder/text.md".into(), "# Felder\n".into()),
        ("20_Felder/10_Tbl/text.md".into(), rows),
        // LF on every platform (NFR-004), even if Git checked the schema out with CRLF.
        ("30_Quelle/text.md".into(), format!("# Quelltext\n\n```\n{}\n```\n", s.source.replace("\r\n", "\n").trim_end())),
        ("default.xml.attrs.do".into(), format!("echo 'xmlns:{}=\"{ns}\"'\n", s.prefix)),
    ];
    files.extend(example_section(s.prefix));
    files
}

/// All directories of the article that need a `name.txt`.
fn fragment_dirs(files: &[(String, String)]) -> Vec<String> {
    let mut dirs = vec![String::new()];
    for (rel, _) in files {
        let mut acc = String::new();
        for part in rel.split('/').rev().skip(1).collect::<Vec<_>>().into_iter().rev() {
            acc = if acc.is_empty() { part.to_string() } else { format!("{acc}/{part}") };
            if !dirs.contains(&acc) {
                dirs.push(acc.clone());
            }
        }
    }
    dirs
}

/// Writes the schema articles below `out` (e.g. `doc`); existing `name.txt`
/// files are kept. Returns the files that changed.
pub fn write_schema_docs(out: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut changed = Vec::new();
    for s in BUILTIN_SCHEMAS {
        let root = out.join(article_alias(s));
        let files = schema_article(s);
        for d in fragment_dirs(&files) {
            let name = root.join(&d).join("name.txt");
            if !name.is_file() {
                fs::create_dir_all(name.parent().unwrap())?;
                fs::write(&name, format!("{}\n", crate::new_urn()))?;
                changed.push(name);
            }
        }
        for (rel, text) in files {
            let p = root.join(&rel);
            if fs::read_to_string(&p).ok().as_deref() != Some(text.as_str()) {
                fs::create_dir_all(p.parent().unwrap())?;
                fs::write(&p, text)?;
                changed.push(p);
            }
        }
    }
    Ok(changed)
}

/// Files whose content differs from the schemas (for tests and `vdd check`).
pub fn outdated_schema_docs(out: &Path) -> Vec<PathBuf> {
    let mut stale = Vec::new();
    for s in BUILTIN_SCHEMAS {
        let root = out.join(article_alias(s));
        for (rel, text) in schema_article(s) {
            let p = root.join(&rel);
            if fs::read_to_string(&p).ok().as_deref() != Some(text.as_str()) {
                stale.push(p);
            }
        }
    }
    stale
}
