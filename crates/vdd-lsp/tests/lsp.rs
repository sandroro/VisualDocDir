//! Tests of the language server against doc/VDDReq.

use std::path::{Path, PathBuf};

use lsp_server::{Connection, Message, Notification, Request, RequestId};
use lsp_types as lsp;
use lsp_types::Url;
use vdd_lsp::State;

fn spec() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/VDDReq")
}

/// Directory of the fragment with the given alias.
fn frag_dir(state: &State, alias: &str) -> PathBuf {
    state.ws.fragments.iter().find(|f| f.alias == alias).unwrap_or_else(|| panic!("{alias}")).dir.clone()
}

fn hover_text(h: lsp::Hover) -> String {
    match h.contents {
        lsp::HoverContents::Markup(m) => m.value,
        other => panic!("unexpected hover {other:?}"),
    }
}

#[test]
fn hover_shows_speaking_name_of_relation_target() {
    let state = State::new(vec![spec()], "de");
    let file = frag_dir(&state, "STR-007").join("relations.list");
    let h = state.hover(&file, lsp::Position::new(0, 5)).expect("hover on relation");
    let text = hover_text(h);
    assert!(text.contains("**Fortlaufendes Dokument**"), "{text}");
    assert!(text.contains("_refine_"), "{text}");
    assert!(text.contains("VDDReq/SN/SN-06"), "{text}");
}

#[test]
fn definition_and_references() {
    let state = State::new(vec![spec()], "de");
    let file = frag_dir(&state, "STR-007").join("text.md");
    // Line 2: "[DEL-001]: dd:urn:uuid:…"
    let loc = state.definition(&file, lsp::Position::new(2, 15)).expect("definition");
    assert!(loc.uri.path().contains("DEL-001"), "{loc:?}");

    let sn02 = frag_dir(&state, "SN-02").join("text.md");
    let refs = state.references(&sn02, lsp::Position::new(0, 0));
    assert!(refs.len() >= 3, "SN-02 is refined by several requirements: {refs:?}");
}

#[test]
fn inlay_hints_name_every_link() {
    let state = State::new(vec![spec()], "de");
    let file = frag_dir(&state, "PLT-004").join("relations.list");
    let hints = state.inlay_hints(&file);
    let labels: Vec<String> = hints
        .into_iter()
        .map(|h| match h.label {
            lsp::InlayHintLabel::String(s) => s,
            _ => String::new(),
        })
        .collect();
    assert_eq!(labels, vec!["▸ Zielgruppe", "▸ Standalone verbindlich"]);
}

#[test]
fn completion_offers_fragments_by_name() {
    let mut state = State::new(vec![spec()], "de");
    let file = frag_dir(&state, "STR-001").join("text.md");
    let text = std::fs::read_to_string(&file).unwrap() + "Siehe [x](dd:\n";
    let line = text.lines().count() as u32 - 1;
    state.open_document(file.clone(), text);
    let Some(lsp::CompletionResponse::List(list)) = state.completion(&file, lsp::Position::new(line, 13)) else {
        panic!("no completion");
    };
    let item = list.items.iter().find(|i| i.label == "Zielgruppe").expect("SN-01 offered");
    let Some(lsp::CompletionTextEdit::Edit(edit)) = &item.text_edit else { panic!("edit") };
    assert!(edit.new_text.starts_with("dd:urn:uuid:"));
    assert_eq!(edit.range.start.character, 10, "replaces the typed 'dd:'");
    assert_eq!(edit.range.end.character, 13);
    // The fragment itself is not offered.
    assert!(list.items.iter().all(|i| i.label != "Automatische Fragmentstruktur"));
}

/// The published diagnostics without mere suggestions (CHK-007), which the
/// specification may have.
fn problems(state: &mut State) -> Vec<lsp::PublishDiagnosticsParams> {
    let mut out = state.diagnostics();
    out.iter_mut().for_each(|p| p.diagnostics.retain(|d| d.severity < Some(lsp::DiagnosticSeverity::INFORMATION)));
    out
}

#[test]
fn diagnostics_follow_unsaved_edits() {
    let mut state = State::new(vec![spec()], "en");
    assert!(problems(&mut state).iter().all(|p| p.diagnostics.is_empty()));

    // Typing a broken link produces a warning at its position …
    let file = frag_dir(&state, "STR-002").join("text.md");
    let text = std::fs::read_to_string(&file).unwrap();
    state.open_document(file.clone(), format!("{text}\n[x]: dd:urn:uuid:does-not-exist\n"));
    let diags = problems(&mut state);
    let d = diags.iter().find(|p| !p.diagnostics.is_empty()).expect("warning");
    assert_eq!(d.uri, Url::from_file_path(&file).unwrap());
    assert_eq!(d.diagnostics[0].range.start.character, 5);

    // … and closing the unsaved buffer clears it again.
    state.close_document(&file);
    let diags = problems(&mut state);
    assert!(diags.iter().all(|p| p.diagnostics.is_empty()), "{diags:?}");
    assert!(diags.iter().any(|p| p.uri == d.uri), "cleared diagnostics are republished empty");
}

#[test]
fn end_to_end_over_lsp_protocol() {
    let (server, client) = Connection::memory();
    let handle = std::thread::spawn(move || vdd_lsp::run(&server).map_err(|e| e.to_string()));

    let root = Url::from_file_path(spec()).unwrap();
    let send_req = |id: i32, method: &str, params: serde_json::Value| {
        client
            .sender
            .send(Message::Request(Request { id: RequestId::from(id), method: method.into(), params }))
            .unwrap();
    };
    let recv_response = |id: i32| loop {
        match client.receiver.recv().unwrap() {
            Message::Response(r) if r.id == RequestId::from(id) => return r,
            _ => continue,
        }
    };

    send_req(1, "initialize", serde_json::json!({
        "capabilities": {},
        "workspaceFolders": [{ "uri": root, "name": "spec" }],
        "locale": "de",
    }));
    let init = recv_response(1);
    assert!(init.result.unwrap()["capabilities"]["inlayHintProvider"].as_bool().unwrap());
    client
        .sender
        .send(Message::Notification(Notification::new("initialized".into(), serde_json::json!({}))))
        .unwrap();

    let state = State::new(vec![spec()], "de");
    let file = Url::from_file_path(frag_dir(&state, "STR-007").join("relations.list")).unwrap();
    send_req(2, "textDocument/hover", serde_json::json!({
        "textDocument": { "uri": file },
        "position": { "line": 0, "character": 5 },
    }));
    let hover = recv_response(2).result.unwrap();
    assert!(hover["contents"]["value"].as_str().unwrap().contains("Fortlaufendes Dokument"));

    send_req(3, "textDocument/unknown", serde_json::json!({}));
    assert!(recv_response(3).error.is_some());

    send_req(4, "shutdown", serde_json::Value::Null);
    recv_response(4);
    client
        .sender
        .send(Message::Notification(Notification::new("exit".into(), serde_json::Value::Null)))
        .unwrap();
    handle.join().unwrap().unwrap();
}
