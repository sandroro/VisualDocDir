//! TRC-001/002/005, REF-012 on the real documents: manual chapters describe
//! requirements (`rel=describe`).

use std::path::Path;

use vdd_core::trace::{Direction, TraceFilter};
use vdd_lsp::trace_req::{CoverageParams, GraphParams, MatrixParams, ScopeParams};
use vdd_lsp::State;

#[test]
fn trace_requests_on_the_documentation() {
    let doc = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc");
    let state = State::new(vec![doc.clone()], "de");
    let imp = state.ws.fragments.iter().find(|f| f.alias == "IMP-001").unwrap().dir.clone();

    // Graph: the import chapter of the manual describes IMP-001.
    let g = state.trace_graph(&GraphParams { dir: imp.clone(), depth: 1, direction: Direction::In, filter: TraceFilter::default() }).unwrap();
    assert!(g.nodes.iter().any(|n| n.document.as_deref() == Some("VDDMan") && n.name.contains("Import")), "{:?}", g.nodes.iter().map(|n| &n.name).collect::<Vec<_>>());
    assert!(g.edges.iter().all(|e| e.rel == "describe"));

    // Matrix: requirements of the IMP group × manual chapters.
    let group = state.ws.get(state.ws.get(state.ws.fragment_by_dir(&imp).unwrap()).parent.unwrap()).dir.clone();
    let reqs = TraceFilter { types: vec!["requirement".into()], ..Default::default() };
    let man = TraceFilter { documents: vec!["VDDMan".into()], ..Default::default() };
    let m = state
        .trace_matrix(&MatrixParams {
            rows: ScopeParams { dir: Some(group), filter: reqs.clone() },
            cols: ScopeParams { dir: None, filter: man.clone() },
            filter: TraceFilter::default(),
            both: true,
        })
        .unwrap();
    assert_eq!(m.rows.len(), 6);
    assert!(m.uncovered_rows.is_empty(), "every IMP requirement is described in the manual");

    // Coverage: some requirements are not described in the manual yet (e.g. phase 4).
    let undescribed = state
        .trace_coverage(&CoverageParams { scope: ScopeParams { dir: None, filter: reqs }, rels: vec!["describe".into()], direction: Direction::In, links: false })
        .unwrap();
    // IMP-001 is described; every reported requirement really has no incoming describe.
    assert!(!undescribed.iter().any(|n| n.alias_path.ends_with("IMP-001")));
    for n in &undescribed {
        let id = state.ws.by_urn(n.urn.as_deref().unwrap())[0];
        let g = state.trace_graph(&GraphParams { dir: state.ws.get(id).dir.clone(), depth: 1, direction: Direction::In, filter: TraceFilter { rels: vec!["describe".into()], ..Default::default() } }).unwrap();
        assert!(g.edges.is_empty(), "{} is described", n.alias_path);
    }

    // Filter values.
    let f = state.trace_facets();
    assert!(f.rels.contains("describe") && f.types.contains("requirement") && f.documents.contains("VDDMan"));

    // Target search with filter (REF-012): only requirements.
    let all = state.search_fragments("Import", None);
    let only = state.search_fragments("Import", Some(&TraceFilter { types: vec!["requirement".into()], ..Default::default() }));
    assert!(only.len() < all.len() && !only.is_empty());
}

/// TRC-008 … TRC-010 through the server: plans for editing relations, the
/// graph as PlantUML fragment and the diff against a Git revision.
#[test]
fn edit_export_and_diff_requests() {
    use vdd_core::trace::RelationChange;
    use vdd_lsp::trace_req::{AddRelationParams, DiffParams, EditRelationParams, GraphDiagramParams};
    let doc = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc");
    let state = State::new(vec![doc.clone()], "de");
    let frag = |alias: &str| state.ws.fragments.iter().find(|f| f.alias == alias).unwrap();
    let imp = frag("IMP-001");
    let graph = GraphParams { dir: imp.dir.clone(), depth: 1, direction: Direction::In, filter: TraceFilter::default() };

    // PlantUML and the plan for the diagram fragment (TRC-009).
    let src = state.trace_plantuml(&graph).unwrap();
    assert!(src.contains("<<requirement>>") && src.contains(": describe"), "{src}");
    let plan = state.plan_graph_diagram(&GraphDiagramParams { graph, anchor: imp.dir.clone(), placement: vdd_core::structure::Placement::After, caption: String::new() }).unwrap();
    assert!(plan.creates.iter().any(|c| c.path.ends_with("object.plantuml")));

    // New relation and German errors (TRC-008).
    let imp2 = frag("IMP-002");
    let plan = state.plan_add_relation(&AddRelationParams { dir: imp2.dir.clone(), urn: imp.urn.clone().unwrap(), rel: "see".into() }).unwrap();
    assert!(plan.edits.len() + plan.creates.len() == 1);
    let err = state.plan_add_relation(&AddRelationParams { dir: imp2.dir.clone(), urn: imp2.urn.clone().unwrap(), rel: "see".into() }).unwrap_err();
    assert!(err.contains("sich selbst"), "{err}");
    let l = &imp.relations[0];
    let plan = state
        .plan_edit_relation(&EditRelationParams { dir: imp.dir.clone(), file: l.file.clone(), line: l.start.line, urn: l.uri.urn.clone(), change: RelationChange::SetRel { rel: "see".into() } })
        .unwrap();
    assert_eq!(plan.edits.len(), 1);

    // Diff against HEAD (TRC-010) and an unknown revision.
    let d = state.trace_diff(&DiffParams { rev: "HEAD".into(), filter: TraceFilter::default() }).unwrap();
    assert_eq!(d.base, "HEAD");
    let err = state.trace_diff(&DiffParams { rev: "keine-solche-rev".into(), filter: TraceFilter::default() }).unwrap_err();
    assert!(err.contains("Unbekannter Git-Stand"), "{err}");
}

/// COL-004: comparison of Git states with unsaved contents, states to choose
/// from and German errors.
#[test]
fn compare_git_states() {
    use serde_json::json;
    let doc = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc").canonicalize().unwrap();
    let mut state = State::new(vec![doc.clone()], "de");
    let imp = state.ws.fragments.iter().find(|f| f.alias == "IMP-001").unwrap().dir.clone();
    state.open_document(imp.join("text.md"), "Nicht gespeichert\n".into());
    let call = |method: &str, p: serde_json::Value| vdd_lsp::dispatch(&state, method, p).expect("known method");
    let compare = |from: serde_json::Value, to: serde_json::Value| call("vdd/docDiff", json!({ "dir": imp, "scope": "dir", "range": { "from": from, "to": to } }));

    let d = compare(json!({ "rev": "HEAD" }), json!("worktree")).unwrap();
    let e = &d["documents"][0]["elements"][0];
    assert_eq!(e["newBody"]["text"], "Nicht gespeichert\n", "{d}");
    assert_eq!(vdd_core::path_key(Path::new(e["new"]["dir"].as_str().unwrap())), vdd_core::path_key(&imp));
    assert_eq!(d["to"]["worktree"], true);

    let error = |r: Result<serde_json::Value, (i32, String)>| r.unwrap_err().1;
    assert!(error(compare(json!({ "rev": "keiner" }), json!("worktree"))).starts_with("Unbekannter Git-Stand: keiner"));
    let e = error(compare(json!({ "day": "1.13.2026" }), json!("worktree")));
    assert!(e.starts_with("Ungültiges Datum") && !e.contains(" or "), "{e}");
    assert!(error(compare(json!("worktree"), json!({ "rev": "HEAD" }))).contains("nur der neuere Stand"));

    let refs = call("vdd/gitRefs", json!({ "dir": imp })).unwrap();
    assert!(!refs["commits"].as_array().unwrap().is_empty());
    let e = error(call("vdd/diffObject", json!({ "dir": imp, "commit": null, "path": "Cargo.toml" })));
    assert!(e.contains("Cargo.toml"), "{e}");
}
