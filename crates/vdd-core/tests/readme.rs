//! DOC-003: the README of the VS Code extension is generated from the
//! manual doc/VDDMan and must be up to date.

use std::path::Path;

use vdd_core::export_md::{export_markdown, MdOptions};
use vdd_core::Workspace;

#[test]
fn extension_readme_is_generated_from_the_manual() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ws = Workspace::open(&repo.join("doc"));
    let article = ws.fragments.iter().find(|f| f.is_article() && f.alias == "VDDMan").expect("doc/VDDMan").id;
    let out_dir = repo.join("editors/vscode");
    let opts = MdOptions {
        out_dir: Some(out_dir.clone()),
        header: Some("Generated from the DocDir document doc/VDDMan by `vdd export-md` – edit the document, not this file.".into()),
    };
    let generated = export_markdown(&ws, article, &opts);
    let committed = std::fs::read_to_string(out_dir.join("README.md")).unwrap_or_default().replace("\r\n", "\n");
    assert!(
        generated == committed,
        "editors/vscode/README.md is outdated; regenerate it with\n  cargo run -p vdd-cli -- export-md doc/VDDMan --context doc -o editors/vscode/README.md"
    );
    // Links into the requirements resolve to speaking names, never to UUIDs.
    let uuid = regex::Regex::new("urn:uuid:[0-9a-f]{8}").unwrap();
    assert!(!uuid.is_match(&generated), "{:?}", uuid.find(&generated));
}

/// SCH-007: the schema documents in doc/VDDSchema* match the shipped schemas.
#[test]
fn schema_documents_are_up_to_date() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let stale = vdd_core::schema_doc::outdated_schema_docs(&repo.join("doc"));
    assert!(stale.is_empty(), "outdated schema documents {stale:?}; regenerate them with\n  cargo run -p vdd-cli -- schema-doc doc");
}
