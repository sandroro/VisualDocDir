//! Swapping numbered IDs (STR-016): impact, mentions, plan through a
//! temporary name, lineage; links keep their targets.

use std::fs;
use std::path::{Path, PathBuf};

use vdd_core::structure::apply;
use vdd_core::swap::{plan_swap_ids, swap_impact};
use vdd_core::{check, transact, CheckOptions, Severity, Workspace};

const R1: &str = "urn:uuid:5a0c1b2d-0000-4e8f-9a0b-000000000001";
const R2: &str = "urn:uuid:5a0c1b2d-0000-4e8f-9a0b-000000000002";

fn write(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn text(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn fixture(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("vdd-swap-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join(".git")).unwrap();
    let doc = base.join("Doc");
    write(&doc.join("name.txt"), "urn:uuid:5a0c1b2d-0000-4e8f-9a0b-000000000000\n");
    write(&doc.join("type.txt"), "article\n");
    write(&doc.join("text.md"), "# Doc\n");
    let req = doc.join("10_Req");
    write(&req.join("name.txt"), "urn:uuid:5a0c1b2d-0000-4e8f-9a0b-0000000000aa\n");
    write(&req.join("text.md"), "# Anforderungen\n");
    write(&req.join("REQ-01!/name.txt"), &format!("{R1}\n"));
    write(&req.join("REQ-01!/meta.yaml"), "date: 2026-01-01\ntype: requirement\nshortText: Start\n");
    write(&req.join("REQ-01!/text.md"), "Das System muss starten (vor REQ-02).\n");
    write(&req.join("REQ-02!/name.txt"), &format!("{R2}\n"));
    write(&req.join("REQ-02!/meta.yaml"), "date: 2026-01-01\ntype: requirement\nshortText: Stopp nach REQ-01\n");
    write(&req.join("REQ-02!/text.md"), "Das System muss anhalten.\n");
    write(&req.join("REQ-03!/name.txt"), "urn:uuid:5a0c1b2d-0000-4e8f-9a0b-000000000003\n");
    write(&req.join("REQ-03!/text.md"), "Das System muss neu starten; REQ-012 gibt es nicht.\n");
    write(
        &doc.join("20_Ref/name.txt"),
        "urn:uuid:5a0c1b2d-0000-4e8f-9a0b-0000000000bb\n",
    );
    write(&doc.join("20_Ref/text.md"), &format!("# Verweise\n\nErst [REQ-01](dd:{R1}), dann [][REQ-02].\n\n[REQ-02]: dd:{R2}\n"));
    base
}

fn by_alias(ws: &Workspace, alias: &str) -> usize {
    ws.fragments.iter().position(|f| f.alias == alias).unwrap_or_else(|| panic!("{alias}"))
}

#[test]
fn swap_with_mentions_and_lineage() {
    let base = fixture("all");
    let ws = Workspace::open(&base);
    let (a, b) = (by_alias(&ws, "REQ-01"), by_alias(&ws, "REQ-02"));
    let impact = swap_impact(&ws, a, b).unwrap();
    assert_eq!((impact.id_a.as_str(), impact.id_b.as_str()), ("REQ-01", "REQ-02"));
    assert_eq!(impact.links.len(), 2, "both links shown");
    // Mentions: REQ-01 text, REQ-02 short title, link text in Ref; not REQ-012, not the labels.
    let found: Vec<(String, String)> = impact
        .mentions
        .iter()
        .map(|m| (m.path.strip_prefix(&base).unwrap().to_string_lossy().replace('\\', "/"), m.old.clone()))
        .collect();
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found.contains(&("Doc/20_Ref/text.md".into(), "REQ-01".into())));
    assert_eq!(impact.labels, 2);

    // Keep the mention in the short title as it is.
    let chosen: Vec<_> = impact.mentions.iter().filter(|m| !m.path.ends_with("meta.yaml")).cloned().collect();
    let plan = plan_swap_ids(&ws, a, b, &chosen, Some(base.join(".vdd/lineage.jsonl"))).unwrap();
    transact::check_plan(&plan).unwrap();
    apply(&plan).unwrap();

    let req = base.join("Doc/10_Req");
    assert_eq!(text(&req.join("REQ-01!/name.txt")).trim(), R2);
    assert_eq!(text(&req.join("REQ-02!/name.txt")).trim(), R1);
    assert_eq!(text(&req.join("REQ-02!/text.md")), "Das System muss starten (vor REQ-01).\n");
    assert!(text(&req.join("REQ-01!/meta.yaml")).contains("shortText: Stopp nach REQ-01"), "not chosen: unchanged");
    let r = text(&base.join("Doc/20_Ref/text.md"));
    assert!(r.contains(&format!("[REQ-02](dd:{R1})")) && r.contains("[][REQ-02]") && r.contains(&format!("[REQ-02]: dd:{R2}")), "{r}");
    assert!(!req.read_dir().unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with(".vdd-swap")));
    let log = text(&base.join(".vdd/lineage.jsonl"));
    assert!(log.contains("\"op\":\"swap-ids\"") && log.contains(R1), "{log}");

    let ws = Workspace::open(&base);
    let errors: Vec<_> = check(&ws, &CheckOptions::default()).into_iter().filter(|d| d.severity == Severity::Error || d.code.ends_with("unresolved")).collect();
    assert!(errors.is_empty(), "{errors:?}");
    // Successors are not invented by a swap (LIN-003).
    assert!(vdd_core::ops::lineage_successors(&log).is_empty());
}

#[test]
fn swap_is_refused_where_it_makes_no_sense() {
    let base = fixture("refuse");
    let ws = Workspace::open(&base);
    let r1 = by_alias(&ws, "REQ-01");
    assert!(swap_impact(&ws, r1, r1).is_err());
    assert!(swap_impact(&ws, r1, by_alias(&ws, "Ref")).unwrap_err().contains("same level"));
    assert!(swap_impact(&ws, by_alias(&ws, "Req"), by_alias(&ws, "Ref")).unwrap_err().contains("numbered"));
    // A stale mention (file changed after the preview) is refused.
    let b = by_alias(&ws, "REQ-02");
    let impact = swap_impact(&ws, r1, b).unwrap();
    fs::write(base.join("Doc/10_Req/REQ-01!/text.md"), "Geändert.\n").unwrap();
    let err = plan_swap_ids(&ws, r1, b, &impact.mentions, None).unwrap_err();
    assert!(err.starts_with("the file has changed"), "{err}");
}
