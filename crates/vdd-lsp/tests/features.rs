//! Tests of meta completion, workspace symbols and quick fixes.

use std::fs;
use std::path::{Path, PathBuf};

use lsp_types as lsp;
use vdd_lsp::State;

fn spec() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/VDDReq")
}

fn frag_dir(state: &State, alias: &str) -> PathBuf {
    state.ws.fragments.iter().find(|f| f.alias == alias).unwrap_or_else(|| panic!("{alias}")).dir.clone()
}

/// A small WorkingDir in a fresh temp directory.
fn temp_doc(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("vdd-lsp-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("10_A")).unwrap();
    fs::write(root.join("name.txt"), "urn:uuid:root\n").unwrap();
    fs::write(root.join("type.txt"), "article\n").unwrap();
    fs::write(root.join("text.md"), "# Doc\n").unwrap();
    fs::write(root.join("10_A/text.md"), "# A\n").unwrap(); // no name.txt
    fs::write(root.join("10_A/meta.yaml"), "req:status: done\n").unwrap();
    root
}

fn items(r: Option<lsp::CompletionResponse>) -> Vec<lsp::CompletionItem> {
    match r {
        Some(lsp::CompletionResponse::Array(v)) => v,
        Some(lsp::CompletionResponse::List(l)) => l.items,
        None => Vec::new(),
    }
}

#[test]
fn meta_completion_offers_keys_and_values() {
    let mut state = State::new(vec![spec()], "de");
    let file = frag_dir(&state, "STR-001").join("meta.yaml");
    let text = fs::read_to_string(&file).unwrap();

    // Key position on a new line: schema fields not yet present.
    state.open_document(file.clone(), format!("{text}req:"));
    let line = text.lines().count() as u32;
    let keys = items(state.completion(&file, lsp::Position::new(line, 0)));
    assert!(keys.iter().any(|i| i.label == "req:verification"));
    assert!(keys.iter().all(|i| i.label != "req:status"), "present keys are not offered again");

    // Value position.
    state.open_document(file.clone(), format!("{text}req:verification: "));
    let values = items(state.completion(&file, lsp::Position::new(line, 18)));
    let labels: Vec<&str> = values.iter().map(|i| i.label.as_str()).collect();
    assert_eq!(labels, ["inspection", "analysis", "demonstration", "test"]);

    // Hover on a key.
    let h = state.hover(&file, lsp::Position::new(text.lines().position(|l| l.starts_with("req:priority")).unwrap() as u32, 2));
    let lsp::HoverContents::Markup(m) = h.expect("hover").contents else { panic!() };
    assert!(m.value.contains("must | should | could | wont"), "{}", m.value);
}

#[test]
fn workspace_symbols_filter_by_kind_meta_and_text() {
    let state = State::new(vec![spec()], "de");
    let reqs = state.workspace_symbols("type=requirement");
    assert!(reqs.len() >= 90, "{}", reqs.len());
    let should = state.workspace_symbols("type=requirement req:priority=should");
    assert!(!should.is_empty() && should.len() < reqs.len());
    let figures = state.workspace_symbols("kind:abbildung");
    assert_eq!(figures.len(), 1);
    assert_eq!(figures[0].name, "Komponenten von VisualDocDir");
    let text = state.workspace_symbols("standalone");
    assert!(text.iter().any(|s| s.name == "Standalone verbindlich"));
}

#[test]
fn quick_fixes() {
    let root = temp_doc("fixes");
    let mut state = State::new(vec![root.clone()], "de");
    let diags = state.diagnostics();
    let a_text = root.join("10_A").join("text.md");
    let a_meta = root.join("10_A").join("meta.yaml");
    let find = |file: &Path, code: &str| -> lsp::Diagnostic {
        let uri = lsp::Url::from_file_path(file).unwrap();
        diags
            .iter()
            .filter(|p| p.uri == uri)
            .flat_map(|p| p.diagnostics.clone())
            .find(|d| d.code == Some(lsp::NumberOrString::String(code.into())))
            .unwrap_or_else(|| panic!("no {code} on {}", file.display()))
    };

    // Missing name.txt: create it with a fresh URN.
    let d = find(&a_text, "name-missing");
    let actions = state.code_actions(&a_text, &[d]);
    assert_eq!(actions[0].title, "name.txt mit neuer URN anlegen");
    let json = serde_json::to_string(&actions[0].edit).unwrap();
    assert!(json.contains("\"kind\":\"create\"") && json.contains("urn:uuid:"), "{json}");

    // Invalid enum value: one action per allowed value, replacing only the value.
    let d = find(&a_meta, "meta-invalid-value");
    let actions = state.code_actions(&a_meta, &[d]);
    assert_eq!(actions.len(), 7);
    let edits = actions[0].edit.as_ref().unwrap().changes.as_ref().unwrap();
    let e = &edits.values().next().unwrap()[0];
    assert_eq!((e.range.start.character, e.range.end.character, e.new_text.as_str()), (12, 16, "draft"));

    // Undeclared namespace: create default.xml.attrs.do at the article.
    let d = find(&a_meta, "meta-namespace-undeclared");
    let actions = state.code_actions(&a_meta, &[d]);
    let json = serde_json::to_string(&actions[0].edit).unwrap();
    assert!(json.contains("default.xml.attrs.do") && json.contains("urn:visualdocdir:schema:requirement"), "{json}");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn structure_requests_over_json() {
    use vdd_lsp::structure_ops::{DirParams, InsertParams};
    let state = State::new(vec![spec()], "de");
    let dir = frag_dir(&state, "SN-06");
    // A pasted PNG arrives base64-encoded.
    let p: InsertParams = serde_json::from_value(serde_json::json!({
        "dir": dir,
        "placement": "after",
        "content": { "kind": "figure", "caption": "Skizze", "ext": "png", "data": "iVBORw0K" }
    }))
    .unwrap();
    let plan = serde_json::to_value(state.plan_insert(&p).unwrap()).unwrap();
    let creates = plan["creates"].as_array().unwrap();
    let png = creates.iter().find(|c| c["path"].as_str().unwrap().ends_with("object.png")).unwrap();
    assert_eq!(png["data"], "iVBORw0K");
    let last = state.ws.fragments.iter().filter_map(|f| f.alias.strip_prefix("SN-")?.parse::<u32>().ok()).max().unwrap();
    assert!(plan["focus"].as_str().unwrap().ends_with(&format!("SN-{:02}!", last + 1)), "{}", plan["focus"]);

    let impact = state.delete_impact(&DirParams { dir }).unwrap();
    assert_eq!(impact.target.name, "Fortlaufendes Dokument");
    assert!(impact.links.iter().all(|l| l.rel.as_deref() == Some("refine")));
}
