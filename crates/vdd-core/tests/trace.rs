//! Traceability (TRC-001 … TRC-005, TRC-007, REF-012) on a small collection:
//! a requirements document and a test document with relations.

use std::fs;
use std::path::{Path, PathBuf};

use vdd_core::trace::{Direction, TraceFilter, TraceIndex};
use vdd_core::{Revisions, Workspace};

fn u(n: u32) -> String {
    format!("urn:uuid:00000000-0000-4000-8000-{n:012}")
}

fn frag(dir: &Path, n: u32, files: &[(&str, &str)]) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("name.txt"), u(n)).unwrap();
    for (f, t) in files {
        fs::write(dir.join(f), t).unwrap();
    }
}

const REV_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const REV_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

/// Req doc: section 10_Req with R1, R2, R3 (requirements). Test doc: T1 verifies R1
/// (pinned to an old revision → suspect), T2 verifies the section 10_Req,
/// Design D1 implements R2 and is verified by T1 via a text link with rel.
fn fixture() -> PathBuf {
    // One directory per call: the tests run in parallel threads of one process.
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let base = std::env::temp_dir().join(format!("vdd-trace-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let req = base.join("Req");
    frag(&req, 1, &[("type.txt", "article"), ("text.md", "# Anforderungen\n")]);
    frag(&req.join("10_Req"), 2, &[("text.md", "# Funktionen\n")]);
    for (i, n) in [(1u32, 11u32), (2, 12), (3, 13)] {
        frag(&req.join(format!("10_Req/R{i}")), n, &[("text.md", "Das System muss …\n"), ("meta.yaml", "type: requirement\nshortName: R\n")]);
    }
    let tst = base.join("Test");
    frag(&tst, 3, &[("type.txt", "article"), ("text.md", "# Tests\n")]);
    frag(&tst.join("T1"), 21, &[("text.md", &format!("Prüft auch [][D].\n\n[D]: dd:{}?rel=verify\n", u(31))), ("meta.yaml", "type: testcase\n"), ("relations.list", &format!("dd:{}?rel=verify&rev={REV_A}\n", u(11)))]);
    frag(&tst.join("T2"), 22, &[("text.md", "Gesamttest\n"), ("meta.yaml", "type: testcase\n"), ("relations.list", &format!("dd:{}?rel=verify\n", u(2)))]);
    frag(&tst.join("D1"), 31, &[("text.md", "Entwurf\n"), ("meta.yaml", "type: design\n"), ("relations.list", &format!("dd:{}?rel=implement\n", u(12)))]);
    base
}

fn revisions() -> Revisions {
    let mut r = Revisions::default();
    r.parse(&format!("<fragment rev=\"{REV_B}\"><name>{}</name><item rev=\"{REV_B}\"></item></fragment>", u(11)));
    r
}

#[test]
fn graph_with_depth_direction_and_filters() {
    let base = fixture();
    let ws = Workspace::open(&base);
    let revs = revisions();
    let idx = TraceIndex::new(&ws, Some(&revs), false);
    let r1 = ws.by_urn(&u(11))[0];
    let names = |g: &vdd_core::trace::TraceGraph| {
        let mut v: Vec<String> = g.nodes.iter().map(|n| n.alias_path.clone()).collect();
        v.sort();
        v
    };

    // Depth 1 around R1: T1 verifies it (pinned to an old revision → suspect).
    let g = idx.graph(r1, 1, Direction::Both, &TraceFilter::default());
    assert_eq!(names(&g), ["Req/Req/R1", "Test/T1"]);
    assert_eq!(g.levels[1], -1);
    assert_eq!(g.edges.len(), 1);
    assert!(g.edges[0].suspect && g.edges[0].rel == "verify");
    assert!(g.truncated, "T1 has further relations");

    // Depth 2: T1 → D1 (text link with rel) and D1 → R2.
    let g = idx.graph(r1, 3, Direction::Both, &TraceFilter::default());
    assert_eq!(names(&g), ["Req/Req/R1", "Req/Req/R2", "Test/D1", "Test/T1"]);
    // Only outgoing from R1: nothing.
    assert_eq!(idx.graph(r1, 3, Direction::Out, &TraceFilter::default()).nodes.len(), 1);
    // Relation type filter: only implement → R2 is not reached from R1.
    let f = TraceFilter { rels: vec!["verify".into()], ..Default::default() };
    assert_eq!(names(&idx.graph(r1, 3, Direction::Both, &f)), ["Req/Req/R1", "Test/D1", "Test/T1"]);
    // Element filter: only test cases.
    let f = TraceFilter { types: vec!["testcase".into()], ..Default::default() };
    assert_eq!(names(&idx.graph(r1, 3, Direction::Both, &f)), ["Req/Req/R1", "Test/T1"]);
}

#[test]
fn matrix_coverage_impact_counts() {
    let base = fixture();
    let ws = Workspace::open(&base);
    let idx = TraceIndex::new(&ws, None, false);
    let doc = |a: &str| ws.fragments.iter().find(|f| f.alias == a).unwrap().id;
    let reqs = TraceFilter { types: vec!["requirement".into()], ..Default::default() };
    let tests = TraceFilter { types: vec!["testcase".into(), "design".into()], ..Default::default() };
    let rows = idx.scope(Some(doc("Req")), &reqs);
    let cols = idx.scope(Some(doc("Test")), &tests);
    assert_eq!(rows.len(), 3);

    // Matrix requirements × tests, relations from the tests (columns) to the requirements.
    let m = idx.matrix(&rows, &cols, &TraceFilter::default(), true);
    let row = |a: &str| m.rows.iter().position(|n| n.alias_path.ends_with(a)).unwrap();
    assert_eq!(m.cells.len(), 2, "{:?}", m.cells);
    assert!(m.cells.iter().any(|c| c.row == row("R1") && c.rels == ["←verify"]));
    // R3 is not covered (T2 verifies the enclosing section, not R3 itself).
    assert_eq!(m.uncovered_rows, vec![row("R3")]);

    // Coverage: requirements without incoming verify → R2, R3.
    let missing = idx.uncovered(&rows, &["verify".into()], Direction::In);
    let mut a: Vec<&str> = missing.iter().map(|n| n.alias_path.as_str()).collect();
    a.sort();
    assert_eq!(a, ["Req/Req/R2", "Req/Req/R3"]);

    // Impact of a change of R3: T2 (verifies the enclosing section).
    let r3 = ws.by_urn(&u(13))[0];
    let imp = idx.impact(r3, &TraceFilter::default(), 5);
    assert_eq!(imp.iter().map(|e| e.node.alias_path.as_str()).collect::<Vec<_>>(), ["Test/T2"]);
    assert_eq!(imp[0].via.alias_path, "Req/Req");
    // Impact of R2: D1 implements it, T1 verifies D1 (depth 2).
    let r2 = ws.by_urn(&u(12))[0];
    let imp = idx.impact(r2, &TraceFilter::default(), 5);
    let got: Vec<(&str, usize)> = imp.iter().map(|e| (e.node.alias_path.as_str(), e.depth)).collect();
    assert!(got.contains(&("Test/D1", 1)) && got.contains(&("Test/T1", 2)) && got.contains(&("Test/T2", 1)), "{got:?}");

    // Counts at T1: verify out 2.
    let t1 = ws.by_urn(&u(21))[0];
    let c = idx.counts(t1);
    assert_eq!(c.len(), 1);
    assert_eq!((c[0].rel.as_str(), c[0].incoming, c[0].outgoing), ("verify", 0, 2));

    // Facets for the filter controls.
    let f = idx.facets();
    assert!(f.rels.contains("verify") && f.rels.contains("implement"));
    assert!(f.types.contains("requirement") && f.documents.contains("Test"));

    // Plain links count only on request.
    fs::write(base.join("Test/T2/text.md"), format!("Siehe [][R].\n\n[R]: dd:{}\n", u(13))).unwrap();
    let ws = Workspace::open(&base);
    let with = TraceIndex::new(&ws, None, true);
    let r3 = ws.by_urn(&u(13))[0];
    assert_eq!(with.counts(r3)[0].rel, "link");
    assert!(TraceIndex::new(&ws, None, false).counts(r3).is_empty());
}

#[test]
fn confirm_suspect_relation() {
    let base = fixture();
    let ws = Workspace::open(&base);
    let revs = revisions();
    let t1 = ws.by_urn(&u(21))[0];
    let plan = vdd_core::trace::plan_confirm(&ws, &revs, t1, "relations.list", 0, &u(11)).unwrap();
    vdd_core::structure::apply(&plan).unwrap();
    let text = fs::read_to_string(base.join("Test/T1/relations.list")).unwrap();
    assert_eq!(text, format!("dd:{}?rel=verify&rev={REV_B}\n", u(11)));
    // Now no longer suspect; confirming again is refused.
    let ws = Workspace::open(&base);
    let idx = TraceIndex::new(&ws, Some(&revs), false);
    let r1 = ws.by_urn(&u(11))[0];
    assert!(!idx.graph(r1, 1, Direction::In, &TraceFilter::default()).edges[0].suspect);
    assert!(vdd_core::trace::plan_confirm(&ws, &revs, t1, "relations.list", 0, &u(11)).is_err());
    // Without a known revision of the target: refused with a hint to build.
    let t2 = ws.by_urn(&u(22))[0];
    assert!(vdd_core::trace::plan_confirm(&ws, &revs, t2, "relations.list", 0, &u(2)).unwrap_err().contains("build"));
}
