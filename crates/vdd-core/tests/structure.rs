//! Structure operations executed on a copy of doc/VDDReq; the document must
//! stay free of DocDir errors afterwards.

use std::fs;
use std::path::{Path, PathBuf};

use vdd_core::structure::{apply, delete_impact, plan_delete, plan_insert, plan_move, plan_widened, NewContent, Placement, Resolution};
use vdd_core::{check, CheckOptions, MetaSchema, Severity, Workspace};

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

fn spec_copy(name: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/VDDReq");
    let dst = std::env::temp_dir().join(format!("vdd-struct-{name}-{}", std::process::id())).join("VDDReq");
    let _ = fs::remove_dir_all(dst.parent().unwrap());
    copy_dir(&src, &dst);
    dst
}

fn errors(ws: &Workspace) -> Vec<String> {
    let opts = CheckOptions {
        schema: Some(MetaSchema::with_project_schemas(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas")])),
        ..Default::default()
    };
    check(ws, &opts).into_iter().filter(|d| d.severity != Severity::Info).map(|d| format!("{}: {}", d.path.display(), d.message)).collect()
}

fn by_alias(ws: &Workspace, alias: &str) -> usize {
    ws.fragments.iter().position(|f| f.alias == alias).unwrap_or_else(|| panic!("{alias}"))
}

#[test]
fn insert_into_numbered_and_prefixed_levels() {
    let root = spec_copy("insert");
    let ws = Workspace::open(&root);

    // Requirement list: next ID, inherited type and draft status.
    let last = ws.fragments.iter().filter_map(|f| f.alias.strip_prefix("STR-")?.parse::<u32>().ok()).max().unwrap();
    let next = format!("STR-{:03}", last + 1);
    let plan = plan_insert(&ws, by_alias(&ws, "STR-010"), Placement::After, &NewContent::Text { markdown: "VisualDocDir muss neue Dinge können.".into(), relations: vec![] }).unwrap();
    assert!(plan.focus.as_ref().unwrap().ends_with(format!("{next}!")), "{:?}", plan.focus);
    apply(&plan).unwrap();

    // Section between 20_Anlys and 30_Lsng.
    let plan = plan_insert(&ws, by_alias(&ws, "Anlys"), Placement::After, &NewContent::Section { title: "Begriffe und Größen".into() }).unwrap();
    assert!(plan.focus.as_ref().unwrap().ends_with("25_BgrffUndGrssn"), "{:?}", plan.focus);
    apply(&plan).unwrap();

    // Figure with image as first child of the new section.
    let ws2 = Workspace::open(&root);
    let png = vec![0x89, b'P', b'N', b'G'];
    let plan = plan_insert(&ws2, by_alias(&ws2, "BgrffUndGrssn"), Placement::FirstChild, &NewContent::Figure { caption: "Übersicht <neu>".into(), ext: "png".into(), data: png }).unwrap();
    apply(&plan).unwrap();

    let ws = Workspace::open(&root);
    assert_eq!(errors(&ws), Vec::<String>::new());
    let req = ws.get(by_alias(&ws, &next));
    assert_eq!(req.meta_str("type"), Some("requirement"));
    assert_eq!(req.meta_str("req:status"), Some("draft"));
    assert_eq!(req.meta_str("shortText"), Some("VisualDocDir muss neue Dinge können."));
    let fig = ws.get(by_alias(&ws, "UebrschtNeu"));
    assert_eq!(fig.item_type.as_deref(), Some("figure"));
    assert_eq!(fig.text.as_deref(), Some("<figcaption>Übersicht &lt;neu&gt;</figcaption>\n"));
    assert!(ws.get(fig.children[0]).dir.join("object.png").is_file());
    let text = fs::read_to_string(req.dir.join("text.md")).unwrap();
    assert!(!text.contains('\r'));
}

#[test]
fn move_keeps_urn_and_renames_directory_only() {
    let root = spec_copy("move");
    let ws = Workspace::open(&root);
    let phsn = by_alias(&ws, "Phsn");
    let urn = ws.get(phsn).urn.clone();
    let plan = plan_move(&ws, phsn, by_alias(&ws, "Req"), Placement::Before).unwrap();
    assert_eq!(plan.renames.len(), 1);
    assert!(plan.renames[0].1.ends_with("35_Phsn"), "{:?}", plan.renames);
    apply(&plan).unwrap();
    let ws = Workspace::open(&root);
    let moved = by_alias(&ws, "Phsn");
    assert_eq!(ws.get(moved).urn, urn);
    let order: Vec<&str> = ws.get(ws.root_fragments[0]).children.iter().map(|c| ws.get(*c).alias.as_str()).collect();
    assert!(order.iter().position(|a| *a == "Phsn") < order.iter().position(|a| *a == "Req"), "{order:?}");
    assert!(plan_move(&ws, by_alias(&ws, "Req"), by_alias(&ws, "STR"), Placement::LastChild).is_err());
    // Requirements (STR-001! …) are sorted by name: moving among them is refused.
    let e = plan_move(&ws, by_alias(&ws, "STR-002"), by_alias(&ws, "STR-001"), Placement::Before).unwrap_err();
    assert!(e.contains("given by their names"), "{e}");
    assert_eq!(errors(&ws), Vec::<String>::new());
}

#[test]
fn delete_with_resolutions_leaves_no_broken_links() {
    let root = spec_copy("delete");
    let ws = Workspace::open(&root);
    let sn06 = by_alias(&ws, "SN-06");
    let impact = delete_impact(&ws, sn06);
    assert!(impact.len() >= 3, "{impact:?}");
    let successor = ws.get(by_alias(&ws, "SN-15")).urn.clone().unwrap();
    // First link: point to SN-15; others: remove.
    let res: Vec<_> = impact
        .iter()
        .enumerate()
        .map(|(i, im)| (im.id.clone(), if i == 0 { Resolution::Update { urn: successor.clone() } } else { Resolution::Remove }))
        .collect();
    let lineage = root.parent().unwrap().join(".vdd/lineage.jsonl");
    let plan = plan_delete(&ws, sn06, &res, Some(lineage.clone())).unwrap();
    apply(&plan).unwrap();

    let ws = Workspace::open(&root);
    assert!(ws.fragments.iter().all(|f| f.alias != "SN-06"));
    assert_eq!(errors(&ws), Vec::<String>::new());
    let log = fs::read_to_string(lineage).unwrap();
    assert!(log.contains("\"op\":\"delete\"") && log.contains(&successor), "{log}");
}

#[test]
fn moves_are_recorded_by_git() {
    use std::process::Command;
    let git = |dir: &Path, args: &[&str]| Command::new("git").args(args).current_dir(dir).output();
    let root = spec_copy("gitmv");
    let repo = root.parent().unwrap().to_path_buf();
    if git(&repo, &["init", "-q"]).is_err() {
        return; // no git available
    }
    for args in [
        &["config", "user.email", "test@example.invalid"][..],
        &["config", "user.name", "test"],
        &["config", "core.autocrlf", "false"],
        &["add", "."],
        &["commit", "-q", "-m", "init"],
    ] {
        assert!(git(&repo, args).unwrap().status.success(), "{args:?}");
    }
    let ws = Workspace::open(&root);
    let plan = plan_move(&ws, by_alias(&ws, "Phsn"), by_alias(&ws, "Req"), Placement::Before).unwrap();
    apply(&plan).unwrap();
    // Staged as rename, not as delete + untracked files.
    let status = String::from_utf8(git(&repo, &["status", "--porcelain"]).unwrap().stdout).unwrap();
    assert!(status.lines().all(|l| l.starts_with("R ")), "{status}");
    assert!(status.contains("50_Phsn/10_Lst/text.md -> VDDReq/35_Phsn/10_Lst/text.md"), "{status}");
}

#[test]
fn id_overflow_requires_widening() {
    let root = spec_copy("widen");
    // Requirement list STR-001 … STR-0nn: simulate a full 2-digit level.
    let sn = root.join("15_SN");
    let ws = Workspace::open(&root);
    let last = ws.fragments.iter().filter_map(|f| f.alias.strip_prefix("SN-")?.parse::<u32>().ok()).max().unwrap();
    for n in last + 1..=99 {
        let d = sn.join(format!("SN-{n:02}!"));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("name.txt"), format!("urn:uuid:sn-{n}\n")).unwrap();
        fs::write(d.join("text.md"), "x\n").unwrap();
    }
    let ws = Workspace::open(&root);
    let err = plan_insert(&ws, by_alias(&ws, "SN-99"), Placement::After, &NewContent::Text { markdown: "neu".into(), relations: vec![] }).unwrap_err();
    assert!(err.contains("widen"), "{err}");

    let lineage = root.parent().unwrap().join(".vdd/lineage.jsonl");
    let plan = vdd_core::structure::plan_widen_ids(&ws, by_alias(&ws, "SN-06"), Some(lineage.clone())).unwrap();
    assert_eq!(plan.renames.len(), 99);
    let urn = ws.get(by_alias(&ws, "SN-06")).urn.clone();
    apply(&plan).unwrap();
    let ws = Workspace::open(&root);
    assert_eq!(ws.get(by_alias(&ws, "SN-006")).urn, urn, "URN unchanged");
    let plan = plan_insert(&ws, by_alias(&ws, "SN-099"), Placement::After, &NewContent::Text { markdown: "neu".into(), relations: vec![] }).unwrap();
    assert!(plan.focus.as_ref().unwrap().ends_with("SN-100!"), "{:?}", plan.focus);
    apply(&plan).unwrap();
    let ws = Workspace::open(&root);
    assert_eq!(errors(&ws), Vec::<String>::new());
    let order: Vec<&str> = ws.get(by_alias(&ws, "SN")).children.iter().map(|c| ws.get(*c).alias.as_str()).collect();
    assert_eq!(order.last(), Some(&"SN-100"));
    assert!(fs::read_to_string(lineage).unwrap().contains("[\"SN-06!\",\"SN-006!\"]"));

    // Mixed widths are reported.
    fs::rename(sn.join("SN-006!"), sn.join("SN-06!")).unwrap();
    let ws = Workspace::open(&root);
    assert!(check(&ws, &CheckOptions::default()).iter().any(|d| d.code == "id-width-mixed"));
}

/// DocDir sorts by byte order: after `90_…` a new fragment must not be
/// `100_…` (it would sort first); it takes the room up to `99_` and only
/// then the level is renumbered with a wider prefix (STR-002).
#[test]
fn prefix_after_90_keeps_the_order() {
    let base = std::env::temp_dir().join(format!("vdd-struct-ninety-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let doc = base.join("Doc");
    let write = |p: PathBuf, t: &str| {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, t).unwrap();
    };
    write(doc.join("name.txt"), "urn:uuid:00000000-0000-4000-8000-000000000901\n");
    write(doc.join("type.txt"), "article\n");
    write(doc.join("text.md"), "# Doc\n");
    for (i, n) in [10, 20, 30, 40, 50, 60, 70, 80, 90].iter().enumerate() {
        let d = doc.join(format!("{n}_Txt{i}"));
        write(d.join("name.txt"), &format!("urn:uuid:00000000-0000-4000-8000-0000000009{:02}\n", 10 + i));
        write(d.join("text.md"), &format!("Text {i}.\n"));
    }
    let order = |ws: &Workspace| -> Vec<String> { ws.get(ws.root_fragments[0]).children.iter().map(|c| ws.get(*c).dir_name.clone()).collect() };
    let text = |markdown: &str| NewContent::Text { markdown: markdown.into(), relations: vec![] };
    let mut names = Vec::new();
    for k in 0..5 {
        let ws = Workspace::open(&doc);
        let last = *ws.get(ws.root_fragments[0]).children.last().unwrap();
        let plan = plan_insert(&ws, last, Placement::After, &text(&format!("Neu {k}."))).unwrap();
        // The editor is asked whether to widen instead (STR-002).
        let choice = plan.prefix_choice.clone().expect("prefix choice");
        assert_eq!(choice.level, doc);
        assert_eq!(choice.gap.is_some(), k < 4, "{choice:?}");
        names.push(plan.focus.as_ref().unwrap().file_name().unwrap().to_string_lossy().into_owned());
        apply(&plan).unwrap();
        let ws = Workspace::open(&doc);
        let o = order(&ws);
        // The new fragment is always the last one in DocDir order.
        assert_eq!(o.last().unwrap(), names.last().unwrap(), "{o:?}");
    }
    assert!(names[0].starts_with("95_") && names[1].starts_with("97_") && names[2].starts_with("98_") && names[3].starts_with("99_"), "{names:?}");
    // No room left: the prefixes get one more digit (git mv), the editor confirms.
    let ws = Workspace::open(&doc);
    let o = order(&ws);
    assert!(o[0] == "010_Txt0" && o[8] == "090_Txt8" && o[9].starts_with("095_") && names[4].starts_with("100_"), "{o:?} {names:?}");
    assert_eq!(errors(&ws), Vec::<String>::new());
}

/// "Widen" instead of the room left: siblings get a leading zero, the new
/// fragment `100_…`, in one plan (STR-002).
#[test]
fn widened_prefixes_on_request() {
    let base = std::env::temp_dir().join(format!("vdd-struct-prefixwiden-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let doc = base.join("Doc");
    let write = |p: PathBuf, t: &str| {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, t).unwrap();
    };
    write(doc.join("name.txt"), "urn:uuid:00000000-0000-4000-8000-000000000a01\n");
    write(doc.join("type.txt"), "article\n");
    write(doc.join("text.md"), "# Doc\n");
    for (i, n) in [10, 20, 90].iter().enumerate() {
        let d = doc.join(format!("{n}_Txt{i}"));
        write(d.join("name.txt"), &format!("urn:uuid:00000000-0000-4000-8000-000000000a{:02}\n", 10 + i));
        write(d.join("text.md"), &format!("Erster Absatz {i}.\n\nZweiter Absatz.\n"));
    }
    let ws = Workspace::open(&doc);
    // Split the last text: the second part goes behind 90_.
    let last = ws.fragments.iter().position(|f| f.dir_name == "90_Txt2").unwrap();
    let plan = vdd_core::ops::plan_split(&ws, last, "Erster Absatz 2.", "Zweiter Absatz.", false, None).unwrap();
    let gap = plan.focus.clone().unwrap();
    assert!(gap.file_name().unwrap().to_string_lossy().starts_with("95_"), "{gap:?}");
    let wide = plan_widened(&plan).unwrap();
    assert!(wide.prefix_choice.is_none());
    let focus = wide.focus.clone().unwrap();
    assert!(focus.file_name().unwrap().to_string_lossy().starts_with("100_"), "{focus:?}");
    assert!(wide.creates.iter().all(|c| !c.path.starts_with(&gap)));
    assert_eq!(wide.renames.len(), 3, "{:?}", wide.renames);
    assert!(plan_widened(&wide).is_err());
    apply(&wide).unwrap();
    let ws = Workspace::open(&doc);
    let o: Vec<String> = ws.get(ws.root_fragments[0]).children.iter().map(|c| ws.get(*c).dir_name.clone()).collect();
    assert_eq!(o[..3], ["010_Txt0", "020_Txt1", "090_Txt2"]);
    assert!(o[3].starts_with("100_"), "{o:?}");
    // The split fragment kept its URN and got the first part.
    assert_eq!(fs::read_to_string(doc.join("090_Txt2/text.md")).unwrap().trim(), "Erster Absatz 2.");
    assert_eq!(errors(&ws), Vec::<String>::new());
}
