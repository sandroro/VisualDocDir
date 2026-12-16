//! Editing relations from the graph (TRC-008), the graph as PlantUML
//! (TRC-009) and the traceability diff between Git states (TRC-010).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use vdd_core::structure::apply;
use vdd_core::trace::{self, Direction, RelationChange, TraceFilter, TraceIndex};
use vdd_core::trace_diff;
use vdd_core::Workspace;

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

/// Doc with requirements R1, R2 and test T1 (verifies R1 in relations.list,
/// links R2 in the text with rel=see).
fn fixture(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("vdd-trace-edit-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let doc = base.join("Doc");
    frag(&doc, 1, &[("type.txt", "article"), ("text.md", "# Dokument\n")]);
    frag(&doc.join("10_R1"), 11, &[("text.md", "Das System muss A.\n"), ("meta.yaml", "type: requirement\nshortName: R1\n")]);
    frag(&doc.join("20_R2"), 12, &[("text.md", "Das System muss B.\n"), ("meta.yaml", "type: requirement\n")]);
    frag(
        &doc.join("30_T1"),
        21,
        &[
            ("text.md", &format!("Siehe [B][].\n\n[B]: dd:{}?rel=see\n", u(12))),
            ("meta.yaml", "type: testcase\n"),
            ("relations.list", &format!("dd:{}?rel=verify&rev=abc\n", u(11))),
        ],
    );
    base
}

fn edge_at(ws: &Workspace, from: u32, to: u32) -> (String, u32) {
    let f = ws.by_urn(&u(from))[0];
    let r = ws.outgoing(f).into_iter().find(|r| ws.link(*r).uri.urn == u(to)).expect("edge");
    let l = ws.link(r);
    (l.file.clone(), l.start.line)
}

#[test]
fn add_change_and_remove_relations() {
    let base = fixture("edit");
    let ws = Workspace::open(&base);
    let t1 = ws.by_urn(&u(21))[0];
    let r2 = ws.by_urn(&u(12))[0];

    // New relation R2 → R1 (refine) in a new relations.list.
    let plan = trace::plan_add_relation(&ws, r2, &u(11), "refine").unwrap();
    apply(&plan).unwrap();
    assert_eq!(fs::read_to_string(base.join("Doc/20_R2/relations.list")).unwrap(), format!("dd:{}?rel=refine\n", u(11)));
    let ws = Workspace::open(&base);
    assert!(trace::plan_add_relation(&ws, r2, &u(11), "refine").unwrap_err().contains("already exists"));
    assert!(trace::plan_add_relation(&ws, r2, &u(12), "see").unwrap_err().contains("itself"));
    assert!(trace::plan_add_relation(&ws, r2, &u(99), "see").unwrap_err().contains("not found"));
    assert!(trace::plan_add_relation(&ws, r2, &u(11), "a b").unwrap_err().contains("invalid"));

    // Retarget T1 —verify→ R1 to R2: the pinned rev= is dropped.
    let (file, line) = edge_at(&ws, 21, 11);
    let plan = trace::plan_edit_relation(&ws, t1, &file, line, &u(11), &RelationChange::Retarget { urn: u(12) }).unwrap();
    apply(&plan).unwrap();
    assert_eq!(fs::read_to_string(base.join("Doc/30_T1/relations.list")).unwrap(), format!("dd:{}?rel=verify\n", u(12)));

    // Change the type of the text link (rel=see → rel=test); the text stays.
    let ws = Workspace::open(&base);
    let t1 = ws.by_urn(&u(21))[0];
    let f = ws.by_urn(&u(21))[0];
    let r = ws.outgoing(f).into_iter().find(|r| ws.link(*r).file == "text.md").unwrap();
    let (tf, tl) = (ws.link(r).file.clone(), ws.link(r).start.line);
    let plan = trace::plan_edit_relation(&ws, t1, &tf, tl, &u(12), &RelationChange::SetRel { rel: "test".into() }).unwrap();
    apply(&plan).unwrap();
    assert_eq!(fs::read_to_string(base.join("Doc/30_T1/text.md")).unwrap(), format!("Siehe [B][].\n\n[B]: dd:{}?rel=test\n", u(12)));
    // Removing a text link is left to the text.
    let ws = Workspace::open(&base);
    let t1 = ws.by_urn(&u(21))[0];
    assert!(trace::plan_edit_relation(&ws, t1, &tf, tl, &u(12), &RelationChange::Remove).unwrap_err().contains("text"));

    // Remove the relation: relations.list becomes empty and is deleted.
    let (file, line) = {
        let r = ws.outgoing(t1).into_iter().find(|r| ws.link(*r).file == "relations.list").unwrap();
        (ws.link(r).file.clone(), ws.link(r).start.line)
    };
    let plan = trace::plan_edit_relation(&ws, t1, &file, line, &u(12), &RelationChange::Remove).unwrap();
    assert_eq!(plan.deletes, [base.join("Doc/30_T1/relations.list")]);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn set_param_keeps_the_rest() {
    assert_eq!(trace::set_param("dd:urn:x?rel=a&rev=1", "rel", Some("b")), "dd:urn:x?rel=b&rev=1");
    assert_eq!(trace::set_param("dd:urn:x?rel=a&rev=1", "rev", None), "dd:urn:x?rel=a");
    assert_eq!(trace::set_param("dd:urn:x", "rel", Some("see")), "dd:urn:x?rel=see");
    assert_eq!(trace::set_param("dd:urn:x?rev=1", "rev", None), "dd:urn:x");
}

#[test]
fn graph_as_plantuml() {
    let base = fixture("puml");
    let ws = Workspace::open(&base);
    let idx = TraceIndex::new(&ws, None, false);
    let g = idx.graph(ws.by_urn(&u(21))[0], 2, Direction::Both, &TraceFilter::default());
    let src = trace::plantuml(&g);
    assert!(src.starts_with("@startuml\n") && src.ends_with("@enduml\n"));
    assert!(src.contains("object \"Das System muss A.\" as n") || src.contains("object \"**R1**"), "{src}");
    assert!(src.contains("<<testcase>> #FFF4C2"), "start element highlighted: {src}");
    assert!(src.contains("--> n") && src.contains(": verify") && src.contains(": see"), "{src}");

    // As fragment: object.plantuml in a figure after T1.
    let plan = vdd_core::structure::plan_insert(
        &ws,
        ws.by_urn(&u(21))[0],
        vdd_core::structure::Placement::After,
        &vdd_core::structure::NewContent::Diagram { ext: "plantuml".into(), source: src.clone(), caption: "Relationen".into() },
    )
    .unwrap();
    assert!(plan.creates.iter().any(|c| c.path.ends_with("object.plantuml") && c.text.as_deref() == Some(src.as_str())));
    let _ = fs::remove_dir_all(&base);
}

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git")
        .status
        .success();
    assert!(ok, "git {args:?}");
}

#[test]
fn diff_against_a_git_revision() {
    let base = fixture("diff");
    git(&base, &["init", "-q"]);
    git(&base, &["add", "-A"]);
    git(&base, &["commit", "-q", "-m", "base"]);
    git(&base, &["tag", "base"]);

    // Changes: R1 changed (T1 verifies it → to check), T1's text link removed,
    // new relation R2 → R1.
    fs::write(base.join("Doc/10_R1/text.md"), "Das System muss A schneller.\n").unwrap();
    fs::write(base.join("Doc/30_T1/text.md"), "Ohne Link.\n").unwrap();
    fs::write(base.join("Doc/20_R2/relations.list"), format!("dd:{}?rel=refine\n", u(11))).unwrap();

    let ws = Workspace::open(&base);
    let d = trace_diff::diff_rev(&ws, None, &TraceFilter::default(), "base").unwrap();
    let names = |v: &[trace_diff::DiffEdge]| v.iter().map(|e| format!("{}-{}-{}", e.from.alias_path, e.rel, e.to.alias_path)).collect::<Vec<_>>();
    assert_eq!(names(&d.added), ["Doc/R2-refine-Doc/R1"]);
    assert_eq!(names(&d.removed), ["Doc/T1-see-Doc/R2"]);
    assert_eq!(names(&d.check), ["Doc/T1-verify-Doc/R1"]);
    assert!(d.check[0].target_changed);
    assert!(d.new_roots.is_empty());

    // Unknown revision.
    assert!(trace_diff::diff_rev(&ws, None, &TraceFilter::default(), "nope").unwrap_err().contains("nope"));
    assert!(trace_diff::diff_rev(&ws, None, &TraceFilter::default(), "--output=x").unwrap_err().contains("invalid"));
    // Empty revision: the default branch (here master).
    let other = fixture("default-base");
    git(&other, &["init", "-q", "-b", "master"]);
    git(&other, &["add", "-A"]);
    git(&other, &["commit", "-q", "-m", "base"]);
    assert_eq!(trace_diff::default_base(&other).as_deref(), Some("master"));
    let d = trace_diff::diff_rev(&Workspace::open(&other), None, &TraceFilter::default(), "").unwrap();
    assert_eq!(d.base, "master");
    let _ = fs::remove_dir_all(&other);

    // No temporary directories left behind.
    let left = fs::read_dir(std::env::temp_dir())
        .unwrap()
        .filter_map(|e| e.ok())
        .any(|e| e.file_name().to_string_lossy().starts_with(&format!("vdd-trace-diff-{}-", std::process::id())));
    assert!(!left);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn untar_refuses_paths_outside() {
    let mut hdr = vec![0u8; 512];
    hdr[..9].copy_from_slice(b"../evil\0\0");
    hdr[124..135].copy_from_slice(b"00000000000");
    hdr[156] = b'0';
    let mut data = hdr;
    data.extend(vec![0u8; 1024]);
    let dest = std::env::temp_dir().join(format!("vdd-untar-{}", std::process::id()));
    assert!(trace_diff::untar(&data, &dest).unwrap_err().contains("refused"));
    let _ = fs::remove_dir_all(&dest);
}

