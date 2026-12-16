//! Create dialog and fragment types over the server requests (STR-015,
//! SCH-008, SCH-009): `vdd/newFragmentForm`, `vdd/planInsert` with type,
//! name and meta data, `vdd/planSaveType`, `vdd/templates`, `vdd/metaForm`,
//! and `vdd.insertTyped` for Vim.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use vdd_core::structure::{apply, Plan};
use vdd_lsp::commands::CommandArgs;
use vdd_lsp::State;

fn write(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// Repository with a requirement list, a project type and an included folder.
fn repo(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("vdd-lsp-types-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join(".git")).unwrap();
    let doc = base.join("Doc");
    write(&doc.join("name.txt"), "urn:uuid:7c0f4b1e-0000-4a8e-9a0b-000000000000\n");
    write(&doc.join("type.txt"), "article\n");
    write(&doc.join("text.md"), "# Dokument\n");
    write(&doc.join("10_Req/name.txt"), "urn:uuid:7c0f4b1e-0000-4a8e-9a0b-000000000001\n");
    write(&doc.join("10_Req/text.md"), "# Anforderungen\n");
    write(&doc.join("10_Req/REQ-01!/name.txt"), "urn:uuid:7c0f4b1e-0000-4a8e-9a0b-000000000002\n");
    write(&doc.join("10_Req/REQ-01!/meta.yaml"), "date: 2026-01-01\ntype: requirement\nshortText: Start\nreq:status: approved\n");
    write(&doc.join("10_Req/REQ-01!/text.md"), "Das System muss starten.\n");
    write(&base.join(".vdd/types/Testfall/type.json"), "{\"name\": \"Testfall\", \"description\": \"Ein Testfall\", \"ask\": [\"shortText\", \"tc:level\"]}\n");
    write(&base.join(".vdd/types/Testfall/meta.yaml"), "type: testcase\ntc:status: draft\n");
    write(&base.join(".vdd/types/Testfall/text.md"), "Vorbedingung: …\n");
    write(&base.join(".vdd/config.json"), "{\"include\": [\"shared\", \"fehlt\"]}\n");
    write(&base.join("shared/types/Kapitel/type.json"), "{\"name\": \"Kapitel\", \"kind\": \"section\"}\n");
    write(&base.join("shared/templates/Notiz/template.json"), "{\"name\": \"Notiz\"}\n");
    base
}

fn call(state: &State, method: &str, params: Value) -> Result<Value, String> {
    vdd_lsp::dispatch(state, method, params).expect("known method").map_err(|e| e.1)
}

fn run(state: &mut State, method: &str, params: Value) -> Value {
    let plan = call(state, method, params).unwrap_or_else(|e| panic!("{method}: {e}"));
    apply(&serde_json::from_value::<Plan>(plan.clone()).unwrap()).unwrap();
    state.reload();
    plan
}

#[test]
fn create_dialog_form_and_insert() {
    let base = repo("form");
    let mut state = State::new(vec![base.clone()], "de");
    let r1 = base.join("Doc/10_Req/REQ-01!");
    let form = call(&state, "vdd/newFragmentForm", json!({ "dir": r1, "placement": "after" })).unwrap();
    assert_eq!(form["id"], "REQ-02");
    let keys: Vec<&str> = form["neighbour"].as_array().unwrap().iter().map(|f| f["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["type", "shortText", "req:status"]);
    // Choices come from the schema (req:status is an enumeration).
    assert!(form["neighbour"][2]["values"].as_array().unwrap().iter().any(|v| v == "draft"));
    assert_eq!(form["neighbour"][2]["value"], "draft");
    let names: Vec<(&str, &str)> = form["types"].as_array().unwrap().iter().map(|t| (t["name"].as_str().unwrap(), t["origin"].as_str().unwrap())).collect();
    assert_eq!(names, [("Testfall", "project"), ("Kapitel", "include")]);
    assert_eq!(form["types"][0]["fields"][1]["key"], "tc:level");
    assert!(form["types"][0]["fields"][1]["values"].as_array().unwrap().iter().any(|v| v == "system"));
    assert!(form["typesDir"].as_str().unwrap().ends_with("types"));
    let warnings = form["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].as_str().unwrap().starts_with("Konfigurationsordner nicht gefunden"), "{warnings:?}");

    // Default: as the neighbour, with the fields entered.
    run(
        &mut state,
        "vdd/planInsert",
        json!({ "dir": r1, "placement": "after", "content": { "kind": "text", "markdown": "" },
                "meta": { "type": "requirement", "shortText": "Stopp", "req:status": "draft" } }),
    );
    let m = fs::read_to_string(base.join("Doc/10_Req/REQ-02!/meta.yaml")).unwrap();
    assert!(m.contains("shortText: Stopp\n") && m.contains("req:status: draft\n"), "{m}");

    // With a type: its defaults plus the fields entered.
    let ty = form["types"][0]["dir"].clone();
    run(
        &mut state,
        "vdd/planInsert",
        json!({ "dir": r1, "placement": "after", "content": { "kind": "text", "markdown": "" }, "fragmentType": ty,
                "alias": "TC-01", "meta": { "shortText": "Anmelden", "tc:level": "system" } }),
    );
    let tc = base.join("Doc/10_Req/TC-01!");
    let m = fs::read_to_string(tc.join("meta.yaml")).unwrap();
    assert!(m.contains("type: testcase\n") && m.contains("tc:status: draft\n") && m.contains("tc:level: system\n"), "{m}");
    assert_eq!(fs::read_to_string(tc.join("text.md")).unwrap(), "Vorbedingung: …\n");

    // Errors in German; a type outside the configuration is refused.
    let err = call(&state, "vdd/planInsert", json!({ "dir": r1, "placement": "after", "content": { "kind": "text", "markdown": "" }, "alias": "REQ-02" })).unwrap_err();
    assert!(err.contains("bereits vergeben"), "{err}");
    let err = call(&state, "vdd/planInsert", json!({ "dir": r1, "placement": "after", "content": { "kind": "text", "markdown": "" }, "fragmentType": base.join("Doc") })).unwrap_err();
    assert!(err.starts_with("Fragmenttyp nicht gefunden"), "{err}");

    // Templates from the included folder; metaForm suggests type values with their schemas.
    let templates = call(&state, "vdd/templates", json!(null)).unwrap();
    assert!(templates.as_array().unwrap().iter().any(|t| t["name"] == "Notiz" && t["origin"] == "include"), "{templates}");
    let meta = call(&state, "vdd/metaForm", json!({ "dir": tc })).unwrap();
    let types = meta["types"].as_array().unwrap();
    let tcase = types.iter().find(|t| t["value"] == "testcase").unwrap();
    assert_eq!(tcase["name"], "Testfall");
    assert_eq!(tcase["schemas"], json!(["tc"]));
    assert!(types.iter().any(|t| t["value"] == "requirement" && t["schemas"] == json!(["req"])));
}

#[test]
fn save_type_and_insert_typed_for_vim() {
    let base = repo("save");
    let mut state = State::new(vec![base.clone()], "de");
    state.structure_commands = true;
    run(&mut state, "vdd/planSaveType", json!({ "dir": base.join("Doc/10_Req"), "name": "Anforderungsliste", "description": "Liste" }));
    let saved = base.join(".vdd/types/Anforderungsliste");
    assert!(saved.join("type.json").is_file() && !saved.join("name.txt").exists());
    let err = call(&state, "vdd/planSaveType", json!({ "dir": base.join("Doc/10_Req"), "name": " " })).unwrap_err();
    assert_eq!(err, "Der Fragmenttyp braucht einen Namen.");
    // Saved types are not documents of the workspace.
    assert!(!state.ws.fragments.iter().any(|f| f.dir.starts_with(base.join(".vdd"))));

    // Vim: code actions for types without heading; `type` may carry the title.
    let r1 = base.join("Doc/10_Req/REQ-01!/text.md");
    let actions = state.structure_actions(&r1, 0);
    let typed: Vec<String> = actions
        .iter()
        .filter_map(|a| match a {
            lsp_types::CodeActionOrCommand::CodeAction(a) if a.command.as_ref().is_some_and(|c| c.command == "vdd.insertTyped") => Some(a.title.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(typed, ["Neu nach „REQ-01“: Testfall"]);
    let uri = lsp_types::Url::from_file_path(&r1).unwrap();
    let args: CommandArgs = serde_json::from_value(json!({ "uri": uri, "type": "Testfall Abmelden" })).unwrap();
    let plan = state.plan_command("vdd.insertTyped", &args).unwrap();
    apply(&plan).unwrap();
    let m = fs::read_to_string(base.join("Doc/10_Req/REQ-02!/meta.yaml")).unwrap();
    assert!(m.contains("type: testcase\n") && m.contains("shortText: Abmelden\n"), "{m}");
    state.reload();
    let args: CommandArgs = serde_json::from_value(json!({ "uri": uri, "type": "Kapitel" })).unwrap();
    assert!(state.plan_command("vdd.insertTyped", &args).unwrap_err().contains("Titel"));
    let args: CommandArgs = serde_json::from_value(json!({ "uri": uri, "type": "Unbekannt" })).unwrap();
    assert!(state.plan_command("vdd.insertTyped", &args).unwrap_err().starts_with("unbekannter Fragmenttyp"));
}
