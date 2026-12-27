//! CHK-002: messages of a DocDir build appear at the causing fragment.

use std::path::Path;

use lsp_types as lsp;
use vdd_lsp::state::BuildDiagnostic;
use vdd_lsp::State;

/// The published diagnostics without mere suggestions (CHK-007), which the
/// specification may have.
fn problems(state: &mut State) -> Vec<lsp::PublishDiagnosticsParams> {
    let mut out = state.diagnostics();
    out.iter_mut().for_each(|p| p.diagnostics.retain(|d| d.severity < Some(lsp::DiagnosticSeverity::INFORMATION)));
    out
}

#[test]
fn build_messages_are_attached_to_fragments() {
    let spec = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/VDDReq");
    let mut state = State::new(vec![spec], "de");
    assert!(problems(&mut state).iter().all(|p| p.diagnostics.is_empty()));

    let f = state.ws.fragments.iter().find(|f| f.alias == "STR-001").unwrap();
    let urn = f.urn.clone().unwrap();
    let file = f.dir.join("text.md");
    state.build_diagnostics = vec![
        BuildDiagnostic { urn: Some(urn), path: None, line: None, message: "xmllint: parser error".into(), severity: "err".into() },
        BuildDiagnostic { urn: Some("urn:uuid:00000000-0000-4000-8000-000000000000".into()), path: None, line: None, message: "unknown".into(), severity: "warning".into() },
    ];
    let published = problems(&mut state);
    let uri = lsp::Url::from_file_path(&file).unwrap();
    let p = published.iter().find(|p| p.uri == uri).expect("diagnostic on STR-001/text.md");
    assert_eq!(p.diagnostics.len(), 1);
    assert_eq!(p.diagnostics[0].source.as_deref(), Some("docdir-build"));
    assert_eq!(p.diagnostics[0].severity, Some(lsp::DiagnosticSeverity::ERROR));

    // The next build without messages clears them.
    state.build_diagnostics.clear();
    let cleared = problems(&mut state);
    assert!(cleared.iter().any(|p| p.uri == uri && p.diagnostics.is_empty()));
}
