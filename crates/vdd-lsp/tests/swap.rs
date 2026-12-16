//! Swapping IDs over the server (STR-016): `vdd/swapImpact` with mentions
//! in fragments and source code, `vdd/planSwapIds`, and `vdd.swapIds` for Vim
//! (first the preview, then `replace` or `keep`).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use vdd_core::structure::{apply, Plan};
use vdd_lsp::commands::CommandArgs;
use vdd_lsp::State;

const R1: &str = "urn:uuid:6b1d2c3e-0000-4f9a-8b0c-000000000001";
const R2: &str = "urn:uuid:6b1d2c3e-0000-4f9a-8b0c-000000000002";

fn write(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn repo(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("vdd-lsp-swap-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join(".git")).unwrap();
    let doc = base.join("Doc");
    write(&doc.join("name.txt"), "urn:uuid:6b1d2c3e-0000-4f9a-8b0c-000000000000\n");
    write(&doc.join("type.txt"), "article\n");
    write(&doc.join("text.md"), "# Dokument\n");
    write(&doc.join("10_Req/name.txt"), "urn:uuid:6b1d2c3e-0000-4f9a-8b0c-0000000000aa\n");
    write(&doc.join("10_Req/text.md"), "# Anforderungen\n");
    write(&doc.join("10_Req/REQ-01!/name.txt"), &format!("{R1}\n"));
    write(&doc.join("10_Req/REQ-01!/text.md"), "Starten.\n");
    write(&doc.join("10_Req/REQ-02!/name.txt"), &format!("{R2}\n"));
    write(&doc.join("10_Req/REQ-02!/text.md"), "Anhalten, erst nach REQ-01.\n");
    write(&base.join("src/main.c"), &format!("// REQ-02: dd:{R2}?rel=implement\nint main(void) {{ return 0; }}\n"));
    base
}

fn call(state: &State, method: &str, params: Value) -> Result<Value, String> {
    vdd_lsp::dispatch(state, method, params).expect("known method").map_err(|e| e.1)
}

#[test]
fn preview_and_swap_over_json() {
    let base = repo("json");
    let state = State::new(vec![base.clone()], "de");
    let (r1, r2) = (base.join("Doc/10_Req/REQ-01!"), base.join("Doc/10_Req/REQ-02!"));
    let impact = call(&state, "vdd/swapImpact", json!({ "dir": r2, "other": r1 })).unwrap();
    assert_eq!((impact["idA"].as_str(), impact["idB"].as_str()), (Some("REQ-02"), Some("REQ-01")));
    let mentions = impact["mentions"].as_array().unwrap();
    assert_eq!(mentions.len(), 2, "{impact}");
    let code = mentions.iter().find(|m| m["path"].as_str().unwrap().ends_with("main.c")).expect("mention in source code");
    assert_eq!(code["place"], "main.c");
    assert!(code["aliasPath"].is_null());
    let prose = mentions.iter().find(|m| m["path"].as_str().unwrap().ends_with("text.md")).unwrap();
    assert_eq!((prose["old"].as_str(), prose["new"].as_str(), prose["line"].as_u64()), (Some("REQ-01"), Some("REQ-02"), Some(1)));
    assert!(prose["aliasPath"].as_str().unwrap().ends_with("REQ-02"));

    // Only the prose mention follows; the code comment stays.
    let plan = call(&state, "vdd/planSwapIds", json!({ "dir": r2, "other": r1, "mentions": [prose] })).unwrap();
    apply(&serde_json::from_value::<Plan>(plan).unwrap()).unwrap();
    assert_eq!(fs::read_to_string(r1.join("name.txt")).unwrap().trim(), R2);
    assert_eq!(fs::read_to_string(r1.join("text.md")).unwrap(), "Anhalten, erst nach REQ-02.\n");
    assert!(fs::read_to_string(base.join("src/main.c")).unwrap().starts_with("// REQ-02:"));

    let err = call(&state, "vdd/swapImpact", json!({ "dir": r1, "other": base.join("Doc/10_Req") })).unwrap_err();
    assert_eq!(err, "Nur Fragmente derselben Ebene können ihre IDs tauschen.");
}

#[test]
fn vim_swap_needs_the_preview_first() {
    let base = repo("vim");
    let mut state = State::new(vec![base.clone()], "de");
    state.structure_commands = true;
    let file = base.join("Doc/10_Req/REQ-02!/text.md");
    // Code actions: swap instead of move on numbered levels.
    let actions: Vec<String> = state
        .structure_actions(&file, 0)
        .iter()
        .filter_map(|a| match a {
            lsp_types::CodeActionOrCommand::CodeAction(a) => a.command.as_ref().map(|c| format!("{} {}", c.command, a.title)),
            _ => None,
        })
        .collect();
    assert!(actions.iter().any(|a| a == "vdd.swapIds IDs von „REQ-02“ und „REQ-01“ tauschen (Vorschau)"), "{actions:?}");
    assert!(!actions.iter().any(|a| a.starts_with("vdd.moveUp")), "{actions:?}");

    let uri = lsp_types::Url::from_file_path(&file).unwrap();
    let args = |extra: Value| -> CommandArgs {
        let mut v = json!({ "uri": uri, "direction": "up" });
        v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        serde_json::from_value(v).unwrap()
    };
    let preview = state.plan_command("vdd.swapIds", &args(json!({}))).unwrap_err();
    assert!(preview.starts_with("REQ-02 ↔ REQ-01: 0 Links") && preview.contains("2 Erwähnungen") && preview.contains("main.c:1"), "{preview}");
    let plan = state.plan_command("vdd.swapIds", &args(json!({ "mentions": "replace" }))).unwrap();
    apply(&plan).unwrap();
    assert!(fs::read_to_string(base.join("src/main.c")).unwrap().starts_with("// REQ-01:"));
    state.reload();
    let plan = state.plan_command("vdd.swapIds", &args(json!({ "mentions": "keep" }))).unwrap();
    assert!(plan.edits.is_empty() && plan.renames.len() == 3);
    let first = lsp_types::Url::from_file_path(base.join("Doc/10_Req/REQ-01!/text.md")).unwrap();
    let a: CommandArgs = serde_json::from_value(json!({ "uri": first, "direction": "up", "mentions": "keep" })).unwrap();
    assert!(state.plan_command("vdd.swapIds", &a).unwrap_err().contains("keine benachbarte ID"));
}
