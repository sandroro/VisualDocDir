//! Converting an object over the server (STR-018): `vdd/promoteInfo` for the
//! dialog, `vdd/planPromote` with the choices for the links.

use std::fs;
use std::path::Path;

use serde_json::{json, Value};
use vdd_core::structure::{apply, Plan};
use vdd_lsp::State;

fn write(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn call(state: &State, method: &str, params: Value) -> Result<Value, String> {
    vdd_lsp::dispatch(state, method, params).expect("known method").map_err(|e| e.1)
}

#[test]
fn info_and_plan_over_json() {
    let urn = |n: u8| format!("urn:uuid:6b1d2c3e-0000-4f9a-8b0c-00000000000{n}");
    let base = std::env::temp_dir().join(format!("vdd-lsp-promote-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join(".git")).unwrap();
    let doc = base.join("Doc");
    let (t, other) = (doc.join("10_Txt"), doc.join("20_Othr"));
    let object = "| A |\n|:-:|\n| 1 |";
    for (dir, n, text) in [(&doc, 0, "# Doc\n".to_string()), (&t, 1, format!("Intro.\n\n{object}\n")), (&other, 2, format!("See [x](dd:{}).\n", urn(1)))] {
        write(&dir.join("name.txt"), &format!("{}\n", urn(n)));
        write(&dir.join("text.md"), &text);
    }
    let state = State::new(vec![base.clone()], "de");
    let parts = json!({ "dir": t, "before": "Intro.", "object": object, "after": "" });
    let info = call(&state, "vdd/promoteInfo", parts.clone()).unwrap();
    assert_eq!((&info["kind"], &info["formats"], &info["csvLosses"]), (&json!("table"), &json!(["markdown", "csv"]), &json!(["alignment"])));
    assert_eq!((&info["inPlace"], &info["rest"], &info["target"]["urn"]), (&json!(false), &json!(false), &json!(urn(1))));
    let links = info["links"].as_array().unwrap();
    assert_eq!((links.len(), &links[0]["from"]["urn"]), (1, &json!(urn(2))));

    let mut plan = parts.clone();
    plan["options"] = json!({ "caption": "Werte", "alias": "Werte", "format": "csv" });
    plan["links"] = json!([{ "id": links[0]["id"], "choice": { "action": "object" } }]);
    let plan: Plan = serde_json::from_value(call(&state, "vdd/planPromote", plan).unwrap()).unwrap();
    apply(&plan).unwrap();
    let table = t.join("10_Werte");
    assert!(table.join("text.csv").is_file());
    let new = fs::read_to_string(table.join("name.txt")).unwrap();
    assert_eq!(fs::read_to_string(other.join("text.md")).unwrap(), format!("See [x](dd:{}).\n", new.trim()));
    assert!(fs::read_to_string(base.join(".vdd/lineage.jsonl")).unwrap().contains("promote"));

    let err = call(&state, "vdd/promoteInfo", json!({ "dir": other, "before": "", "object": "Text", "after": "" })).unwrap_err();
    assert_eq!(err, "Am Cursor steht keine Tabelle, kein Bild und kein Diagramm.");
}
