//! DOC-003: the READMEs of the VS Code extension, the standalone app and the
//! Vim configurations are generated from their manuals and must be up to date.

use std::path::Path;

use vdd_core::export_md::{export_markdown, MdOptions};
use vdd_core::Workspace;

#[test]
fn readmes_are_generated_from_the_manuals() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ws = Workspace::open(&repo.join("doc"));
    let uuid = regex::Regex::new("urn:uuid:[0-9a-f]{8}").unwrap();
    for (manual, dir) in [("VDDMan", "editors/vscode"), ("VDDManApp", "crates/vdd-app"), ("VDDManVim", "editors/vim")] {
        let article = ws.fragments.iter().find(|f| f.is_article() && f.alias == manual).expect(manual).id;
        let out_dir = repo.join(dir);
        let opts = MdOptions {
            out_dir: Some(out_dir.clone()),
            header: Some(format!("Generated from the DocDir document doc/{manual} by `vdd export-md` – edit the document, not this file.")),
        };
        let generated = export_markdown(&ws, article, &opts);
        let committed = std::fs::read_to_string(out_dir.join("README.md")).unwrap_or_default().replace("\r\n", "\n");
        assert!(
            generated == committed,
            "{dir}/README.md is outdated; regenerate it with\n  cargo run -p vdd-cli -- export-md doc/{manual} --context doc -o {dir}/README.md"
        );
        // Links into the requirements resolve to speaking names, never to UUIDs.
        assert!(!uuid.is_match(&generated), "{manual}: {:?}", uuid.find(&generated));
    }
}

/// SCH-007: the schema documents in doc/VDDSchema* match the shipped schemas.
#[test]
fn schema_documents_are_up_to_date() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let stale = vdd_core::schema_doc::outdated_schema_docs(&repo.join("doc"));
    assert!(stale.is_empty(), "outdated schema documents {stale:?}; regenerate them with\n  cargo run -p vdd-cli -- schema-doc doc");
}

/// SCH-007: the manual built from docdir.toml has every schema document as appendix.
#[test]
fn manual_has_every_schema_as_appendix() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let config = std::fs::read_to_string(repo.join("docdir.toml")).unwrap();
    let section = config.split("[documents.VDDHandbuch]").nth(1).expect("VDDHandbuch in docdir.toml");
    let deps = section.lines().find(|l| l.starts_with("deps = ")).expect("deps of VDDHandbuch");
    assert!(deps.starts_with("deps = [\"VDDMan\", "), "the manual comes first: {deps}");
    for s in vdd_core::schema::BUILTIN_SCHEMAS {
        let name = vdd_core::schema_doc::article_alias(s);
        assert!(deps.contains(&format!("\"{name}\"")), "docdir.toml: {name} is no appendix of VDDHandbuch");
    }
}
