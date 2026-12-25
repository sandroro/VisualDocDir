//! The object formats of VisualDocDir are those of DocDir, and they are
//! listed in one place only (NFR-010).
//!
//! dd:urn:uuid:c01a8a19-c23e-4f34-a1a0-9a7496544c4f?rel=verify

use std::fs;
use std::path::{Path, PathBuf};

use vdd_core::objects::{ObjectClass, OBJECT_TYPES};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Extensions the `object` rule of DocDir's `default.do` reads, in its order:
/// the loop `for ext in plantuml …; do` (since 1.2.0), else each `"$2.dot"`.
fn docdir_formats(script: &str) -> Vec<String> {
    let list = regex::Regex::new(r"(?m)^\s*for ext in ([a-z0-9 ]+); do\r?$").unwrap();
    if let Some(c) = list.captures(script) {
        return c[1].split_whitespace().map(String::from).collect();
    }
    let re = regex::Regex::new(r#"\$\{?2\}?\.([A-Za-z0-9]+)"#).unwrap();
    let mut out: Vec<String> = Vec::new();
    for c in re.captures_iter(script) {
        if !out.contains(&c[1].to_string()) {
            out.push(c[1].to_string());
        }
    }
    out
}

/// Fails when a new version of DocDir (submodule, NFR-009) brings a format
/// that has no entry in `objects.rs`, or drops one.
#[test]
fn all_object_formats_of_docdir_are_known() {
    let path = repo().join("external/DocDir/pkgs/compile-workdir/lib/redo/default.do");
    let Ok(script) = fs::read_to_string(&path) else {
        // Every CI job that runs the tests checks out the submodule.
        assert!(std::env::var_os("CI").is_none(), "{} is missing: check out the submodule or adapt the path", path.display());
        eprintln!("skipped: submodule external/DocDir not checked out");
        return;
    };
    let ours: Vec<&str> = OBJECT_TYPES.iter().map(|o| o.ext).collect();
    assert_eq!(
        docdir_formats(&script),
        ours,
        "DocDir (left) and vdd_core::objects::OBJECT_TYPES (right) differ: add the new format there, in DocDir's order (NFR-010)"
    );
}

#[test]
fn a_new_format_in_docdir_is_noticed() {
    let script = "if redo-ifchange \"$2.plantuml\"; then\n  x \"$2.plantuml\"\nelif [ -f \"$2.mermaid\" ]; then\n  mmdc \"${2}.mermaid\" > \"$3\"\nfi\n";
    assert_eq!(docdir_formats(script), ["plantuml", "mermaid"]);
    let script = "function object {\n  for ext in plantuml mermaid new; do\n    if [ -f \"$2.$ext\" ]; then\n      break\n    fi\n  done\n  plantuml \"$2.plantuml\"\n}\n";
    assert_eq!(docdir_formats(script), ["plantuml", "mermaid", "new"]);
    // Windows checks the submodule out with CRLF.
    assert_eq!(docdir_formats(&script.replace('\n', "\r\n")), ["plantuml", "mermaid", "new"]);
}

#[test]
fn entries_are_complete() {
    for o in OBJECT_TYPES {
        assert!(o.files.contains(&o.ext), "{}: files must contain the extension", o.ext);
        let diagram = o.class == ObjectClass::Diagram;
        assert_eq!(diagram, !o.languages.is_empty(), "{}: diagrams need the languages of their code blocks", o.ext);
        assert_eq!(diagram, o.template.ends_with('\n'), "{}: diagrams need a template", o.ext);
        for l in o.languages {
            assert!(l.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "{l}");
        }
    }
    // No extension or language belongs to two formats.
    for (i, a) in OBJECT_TYPES.iter().enumerate() {
        for b in &OBJECT_TYPES[i + 1..] {
            assert!(!a.files.iter().any(|f| b.files.contains(f)) && !a.languages.iter().any(|l| b.languages.contains(l)), "{} and {}", a.ext, b.ext);
        }
    }
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for p in entries.flatten().map(|e| e.path()) {
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs" || x == "ts" || x == "js") {
            out.push(p);
        }
    }
}

/// Lists of formats elsewhere would be forgotten when one is added. The two
/// rarest names stand for all of them; PlantUML has uses of its own (graphs).
#[test]
fn formats_are_listed_only_once() {
    let mut files = Vec::new();
    for part in ["crates", "editors"] {
        for c in fs::read_dir(repo().join(part)).unwrap().flatten() {
            sources(&c.path().join("src"), &mut files);
        }
    }
    assert!(files.len() > 50, "sources not found");
    let mut found = Vec::new();
    for f in files.iter().filter(|f| !f.ends_with("vdd-core/src/objects.rs")) {
        for (i, line) in fs::read_to_string(f).unwrap().lines().enumerate() {
            let l = line.to_ascii_lowercase();
            if l.contains("pikchr") || l.contains("ditaa") {
                found.push(format!("{}:{}: {}", f.display(), i + 1, line.trim()));
            }
        }
    }
    assert!(found.is_empty(), "take object formats from vdd_core::objects (NFR-010):\n{}", found.join("\n"));
}
