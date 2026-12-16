//! IMP-004/IMP-005: imported WorkingDirs are loaded read only (external,
//! not checked), links into them resolve, and import frames are listed.

use std::fs;
use std::path::Path;

use vdd_lsp::State;

fn write(p: &Path, t: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, t).unwrap();
}

#[test]
fn imported_workdirs_are_loaded() {
    let base = std::env::temp_dir().join(format!("vdd-lsp-import-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    write(&base.join("flake.nix"), "{ }\n# vdd:documents:end\n");
    // Frame (filled by the build) and the WorkingDir of DocDir's import-jira.
    write(&base.join("imports/Jira/import.json"), r#"{"kind":"jira","alias":"Jira","input":"jira-Jira","storage":"local"}"#);
    write(&base.join("imports/Jira/name.txt"), "urn:uuid:00000000-0000-4000-8000-0000000000f0");
    let wd = base.join(".vdd/import/Jira/workdir");
    write(&wd.join("name.txt"), "urn:jira:dummy");
    write(&wd.join("DEMO/name.txt"), "urn:jira:project:1");
    write(&wd.join("DEMO/type.txt"), "article");
    write(&wd.join("DEMO/text.md"), "# Demo");
    write(&wd.join("DEMO/0000000001_1/name.txt"), "urn:jira:issue:1");
    // Imported content is not checked: a broken link there gives no diagnostic.
    write(&wd.join("DEMO/0000000001_1/text.md"), "# Vorgang\n\nSiehe [][X].\n\n[X]: dd:urn:uuid:00000000-0000-4000-8000-00000000dead\n");
    // A document of the user linking to an issue.
    let doc = base.join("Spec");
    write(&doc.join("name.txt"), "urn:uuid:00000000-0000-4000-8000-0000000000a0");
    write(&doc.join("type.txt"), "article");
    write(&doc.join("text.md"), "# Spec\n\nUmsetzung von [][I].\n\n[I]: dd:urn:jira:issue:1\n");

    let mut state = State::new(vec![base.clone()], "de");
    // The frame is no document; the imported project is an imported article.
    let articles = state.articles();
    assert!(!articles.iter().any(|a| a.dir.starts_with(base.join("imports"))));
    let demo = articles.iter().find(|a| a.alias == "DEMO").expect("imported article");
    assert!(demo.imported && demo.external);
    assert!(!articles.iter().find(|a| a.alias == "Spec").unwrap().imported);

    // Link to the issue resolves, imported content is not checked.
    let published = state.diagnostics();
    assert!(published.iter().all(|p| p.diagnostics.is_empty()), "{published:#?}");

    let imports = state.imports();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].workdir.as_deref(), Some(wd.as_path()));
}
