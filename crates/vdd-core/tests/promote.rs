//! Tables, images and diagrams of a text become fragments of their own (STR-018).

use std::fs;
use std::path::{Path, PathBuf};

use vdd_core::objects::{ObjectClass, OBJECT_TYPES};
use vdd_core::promote::{plan_promote, promotion, LinkChoice, Loss, ObjectKind, Options, Parts, TableFormat};
use vdd_core::structure::{apply, LinkId, Plan};
use vdd_core::{check, CheckOptions, Severity, Workspace};

const T: &str = "urn:uuid:00000000-0000-4000-8000-000000000002";
const OTHER: &str = "urn:uuid:00000000-0000-4000-8000-000000000003";

fn write(p: PathBuf, s: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap();
}

fn fragment(dir: &Path, urn: &str, text: &str) {
    write(dir.join("name.txt"), &format!("{urn}\n"));
    write(dir.join("text.md"), text);
}

/// A document with a requirement `REQ-001!` and a fragment linking to it.
fn doc(name: &str, text: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("vdd-promote-{name}-{}", std::process::id())).join("Doc");
    let _ = fs::remove_dir_all(root.parent().unwrap());
    fragment(&root, "urn:uuid:00000000-0000-4000-8000-000000000001", "# Doc\n");
    write(root.join("type.txt"), "article\n");
    fragment(&root.join("REQ-001!"), T, text);
    write(root.join("REQ-001!/meta.yaml"), "date: 2026-01-01\ntype: requirement\n");
    fragment(&root.join("REQ-002!"), OTHER, &format!("See [the table](dd:{T}) and [again][R].\n\n[R]: dd:{T}?rel=refine&rev=abc\n"));
    write(root.join("REQ-002!/relations.list"), &format!("dd:{T}?rel=verify\n"));
    root
}

fn parts(before: &str, object: &str, after: &str) -> Parts {
    Parts { before: before.into(), object: object.into(), after: after.into() }
}

fn caption(c: &str) -> Options {
    Options { caption: c.into(), ..Default::default() }
}

fn req(ws: &Workspace) -> usize {
    ws.by_urn(T)[0]
}

fn done(root: &Path, plan: &Plan) -> Workspace {
    apply(plan).unwrap();
    let ws = Workspace::open(root);
    let errors: Vec<_> = check(&ws, &CheckOptions::default()).into_iter().filter(|d| d.severity == Severity::Error).map(|d| format!("{}: {}", d.path.display(), d.message)).collect();
    assert_eq!(errors, Vec::<String>::new());
    ws
}

fn children(ws: &Workspace) -> Vec<String> {
    ws.get(req(ws)).children.iter().map(|c| ws.get(*c).dir_name.clone()).collect()
}

/// All files with content, to compare a state with an earlier one.
fn tree(dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        if e.path().is_dir() {
            tree(&e.path(), out);
        } else {
            out.push((e.path(), fs::read(e.path()).unwrap()));
        }
    }
    out.sort();
}

const TABLE: &str = "| A | B |\n| --- | --- |\n| **x**, y | [][O] |\n| - | 1. z |";

#[test]
fn table_becomes_first_subfragment_and_the_rest_follows() {
    let defs = format!("[O]: dd:{OTHER}\n[P]: dd:{OTHER}?rel=see");
    let before = "Intro [][O].";
    let after = format!("Table: Alle *Werte* {{#t}}\n\nAfter [p][P].\n\n{defs}");
    let root = doc("table", &format!("{before}\n\n{TABLE}\n\n{after}\n"));
    let ws = Workspace::open(&root);
    let p = parts(before, TABLE, &after);
    let info = promotion(&ws, req(&ws), &p).unwrap();
    assert_eq!((info.kind, info.caption.as_str()), (ObjectKind::Table, "Alle *Werte*"));
    let code = parts("x", "| `A` | `B` |\n| --- | --- |\n| 1 | 2 |", "");
    assert_eq!(promotion(&ws, req(&ws), &code).unwrap().formats[0], TableFormat::Csv);
    assert_eq!(info.formats, [TableFormat::Csv, TableFormat::Markdown]);
    assert_eq!(info.losses, [Loss::Attributes]);
    assert!(info.rest && !info.in_place && !info.container);
    assert_eq!(info.links.len(), 3, "{:?}", info.links);

    let plan = plan_promote(&ws, req(&ws), &p, &caption(&info.caption), &[], Some(root.parent().unwrap().join("lineage.jsonl"))).unwrap();
    // By default all links stay on the parent: only the text itself changes.
    assert_eq!(plan.edits.len(), 1);
    let ws = done(&root, &plan);
    let t = ws.get(req(&ws));
    assert!(t.dir.ends_with("REQ-001!"));
    assert_eq!(t.text.as_deref().unwrap(), format!("Intro [][O].\n\n[O]: dd:{OTHER}\n"));
    assert_eq!(children(&ws), ["10_AlleWrt", "20_AftrP"]);
    let csv = ws.get(t.children[0]);
    assert_eq!(csv.text.as_deref().unwrap(), format!("A,B\n\"**x**, y\",[](dd:{OTHER})\n\\-,1\\. z\n,\nAlle *Werte*,\n"));
    let rest = ws.get(t.children[1]);
    assert_eq!(rest.text.as_deref().unwrap(), format!("After [p][P].\n\n[P]: dd:{OTHER}?rel=see\n"));
    assert!(rest.meta_str("type").is_none(), "part of the requirement, not one of its own");
    let log = fs::read_to_string(root.parent().unwrap().join("lineage.jsonl")).unwrap();
    assert!(log.contains("\"op\":\"promote\"") && log.contains(csv.urn.as_deref().unwrap()));
}

#[test]
fn links_follow_the_choices() {
    let root = doc("links", "Intro.\n");
    let ws = Workspace::open(&root);
    let p = parts("Intro.", TABLE, "After.");
    let links = promotion(&ws, req(&ws), &p).unwrap().links;
    let at = |file: &str, n: usize| links.iter().filter(|l| l.id.path.ends_with(file)).nth(n).unwrap().id.clone();
    let choices = vec![(at("text.md", 0), LinkChoice::Object), (at("text.md", 1), LinkChoice::Rest), (at("relations.list", 0), LinkChoice::Remove)];
    let ws = done(&root, &plan_promote(&ws, req(&ws), &p, &caption("Werte"), &choices, None).unwrap());
    let kids = &ws.get(req(&ws)).children;
    let (table, rest) = (ws.get(kids[0]).urn.clone().unwrap(), ws.get(kids[1]).urn.clone().unwrap());
    let other = ws.get(ws.by_urn(OTHER)[0]);
    // The pinned revision belonged to the old target.
    assert_eq!(other.text.as_deref().unwrap(), format!("See [the table](dd:{table}) and [again][R].\n\n[R]: dd:{rest}?rel=refine\n"));
    assert!(other.relations.is_empty());

    // Without text after the object there is nothing to point to; unknown places are refused.
    let root = doc("links2", "Intro.\n");
    let ws = Workspace::open(&root);
    let p = parts("Intro.", TABLE, "");
    let link = promotion(&ws, req(&ws), &p).unwrap().links[0].id.clone();
    assert!(plan_promote(&ws, req(&ws), &p, &caption(""), &[(link.clone(), LinkChoice::Rest)], None).is_err());
    let stale = LinkId { byte: link.byte + 1, ..link };
    assert!(plan_promote(&ws, req(&ws), &p, &caption(""), &[(stale, LinkChoice::Object)], None).is_err());
}

#[test]
fn formatting_csv_cannot_hold_is_kept_as_markdown() {
    let aligned = "| A | B |\n|:---|---:|\n| 1[^n] | 2 |";
    let root = doc("format", "Intro.\n");
    let ws = Workspace::open(&root);
    let p = parts("Intro.", aligned, "[^n]: Note\n    with more");
    let info = promotion(&ws, req(&ws), &p).unwrap();
    assert_eq!(info.formats, [TableFormat::Markdown, TableFormat::Csv]);
    assert_eq!(info.csv_losses, [Loss::Alignment, Loss::Footnotes]);
    assert!(!info.rest);
    let ws = done(&root, &plan_promote(&ws, req(&ws), &p, &caption("Zahlen"), &[], None).unwrap());
    let table = ws.get(ws.get(req(&ws)).children[0]);
    assert_eq!(table.text.as_deref().unwrap(), format!("{aligned}\n\nTable: Zahlen\n\n[^n]: Note\n    with more\n"));

    // One column: DocDir skips blank lines, so the empty field is quoted.
    let one = plan_promote(&ws, req(&ws), &parts("x", "| A |\n| --- |\n| 1 |", ""), &caption("Eins"), &[], None).unwrap();
    assert!(one.creates.iter().any(|c| c.text.as_deref() == Some("A\n1\n\"\"\nEins\n")), "{:?}", one.creates);

    // A pipe in a cell stays there (EDT-006).
    let pipes = parts("x", "| A | B |\n| --- | --- |\n| `c|d` | e |\n| f&#124;g | h |", "");
    let plan = plan_promote(&ws, req(&ws), &pipes, &caption("P"), &[], None).unwrap();
    assert!(plan.creates.iter().any(|c| c.text.as_deref() == Some("A,B\n`c|d`,e\nf|g,h\n,\nP,\n")), "{:?}", plan.creates);

    // Grid tables, tables with an empty row or surplus cells
    // have no CSV form that reads the same.
    for t in ["+---+---+\n| a | b |\n+===+===+\n| 1 | 2 |\n+---+---+", "| A |\n| --- |\n|  |\n| 1 |", "| A |\n| --- |\n| 1 | 2 |"] {
        assert_eq!(promotion(&ws, req(&ws), &parts("x", t, "")).unwrap().formats, [TableFormat::Markdown], "{t}");
        let csv = Options { format: Some(TableFormat::Csv), ..Default::default() };
        assert!(plan_promote(&ws, req(&ws), &parts("x", t, ""), &csv, &[], None).is_err());
    }
}

#[test]
fn image_becomes_a_figure_and_its_file_moves() {
    let root = doc("image", "Intro.\n");
    let dir = root.join("REQ-001!");
    fs::write(dir.join("my pic.jpg"), [0xff, 0xd8]).unwrap();
    fs::write(dir.join("two.png"), [1]).unwrap();
    let ws = Workspace::open(&root);
    let p = parts("Intro.", "![Über **alles** & mehr](my%20pic.jpg){width=50%}", "![Two](./two.png)\n\n```{include=./two.png}\n```");
    let info = promotion(&ws, req(&ws), &p).unwrap();
    assert_eq!((info.file.as_str(), info.caption.as_str()), ("object.jpeg", "Über alles & mehr"));
    assert_eq!(info.losses, [Loss::Attributes]);
    let plan = plan_promote(&ws, req(&ws), &p, &Options { caption: info.caption, alias: Some("Bld".into()), format: None }, &[], None).unwrap();
    let ws = done(&root, &plan);
    let fig = ws.get(ws.get(req(&ws)).children[0]);
    assert_eq!((fig.alias.as_str(), fig.item_type.as_deref()), ("Bld", Some("figure")));
    assert_eq!(fig.text.as_deref(), Some("<figcaption>Über alles &amp; mehr</figcaption>\n"));
    assert_eq!(fs::read(fig.dir.join("Img/object.jpeg")).unwrap(), [0xff, 0xd8]);
    assert!(!dir.join("my pic.jpg").exists() && dir.join("two.png").exists());
    // The text after it lies one directory deeper now.
    let rest = ws.get(ws.get(req(&ws)).children[1]);
    assert_eq!(rest.text.as_deref(), Some("![Two](../two.png)\n\n```{include=../two.png}\n```\n"));

    // Web images need the network; other formats DocDir does not read.
    for bad in ["![a](https://example.org/a.png)", "![a](missing.png)", "![a](data:image/gif;base64,AAAA)", "text ![a](two.png)"] {
        assert!(promotion(&ws, req(&ws), &parts("x", bad, "")).is_err(), "{bad}");
    }
}

#[test]
fn diagrams_get_their_object_file() {
    let root = doc("diagram", "Intro.\n");
    let ws = Workspace::open(&root);
    for (block, file, text) in [
        ("```plantuml\nA -> B\n```", "object.plantuml", "@startuml\nA -> B\n@enduml\n"),
        ("~~~ {.dot caption=\"Mein Graph\"}\ndigraph { a }\n~~~", "object.dot", "digraph { a }\n"),
        ("```ditaa\n+--+\n```", "object.ditaa", "+--+\n"),
        ("``` pikchr\nbox\n```", "object.pikchr", "box\n"),
        ("```mermaid\nflowchart LR\n```", "object.mermaid", "flowchart LR\n"),
    ] {
        let p = parts("Intro.", block, "");
        let info = promotion(&ws, req(&ws), &p).unwrap();
        assert_eq!((info.kind, info.file.as_str(), info.losses.len()), (ObjectKind::Diagram, file, 0), "{block}");
        assert_eq!(info.caption, if file == "object.dot" { "Mein Graph" } else { "" });
        let plan = plan_promote(&ws, req(&ws), &p, &caption("Ablauf"), &[], None).unwrap();
        let object = plan.creates.iter().find(|c| c.path.ends_with(file)).unwrap();
        assert!(object.path.ends_with(format!("10_Ablf/Img/{file}")), "{:?}", object.path);
        assert_eq!(object.text.as_deref(), Some(text));
        // Without caption: the picture alone.
        let plan = plan_promote(&ws, req(&ws), &p, &caption(""), &[], None).unwrap();
        assert!(plan.creates.iter().any(|c| c.path.ends_with(format!("10_Dgrmm/{file}"))), "{:?}", plan.creates);
    }
    assert!(promotion(&ws, req(&ws), &parts("x", "```rust\nfn main() {}\n```", "")).is_err());
}

/// Every format of the list, so that a new entry is covered at once (NFR-010).
#[test]
fn every_object_format_can_be_converted() {
    let root = doc("formats", "Intro.\n");
    for o in OBJECT_TYPES {
        fs::write(root.join("REQ-001!").join(format!("pic.{}", o.files.last().unwrap())), "x").unwrap();
    }
    let ws = Workspace::open(&root);
    for o in OBJECT_TYPES {
        let blocks: Vec<String> = match o.class {
            ObjectClass::Diagram => o.languages.iter().map(|l| format!("```{l}\n{}```", o.template)).collect(),
            ObjectClass::Image => o.files.last().iter().map(|f| format!("![x](pic.{f})")).collect(),
        };
        for b in blocks {
            let p = parts("Intro.", &b, "");
            assert_eq!(promotion(&ws, req(&ws), &p).unwrap().file, format!("object.{}", o.ext), "{b}");
            let plan = plan_promote(&ws, req(&ws), &p, &caption("Neu"), &[], None).unwrap();
            let object = plan.creates.iter().find(|c| c.path.ends_with(format!("Img/object.{}", o.ext))).expect("object file");
            assert_eq!(object.text.as_deref().unwrap_or(""), o.template, "{b}");
        }
    }
}

#[test]
fn a_text_with_only_the_object_becomes_the_object() {
    let root = doc("inplace", &format!("{TABLE}\n\n[O]: dd:{OTHER}\n"));
    let ws = Workspace::open(&root);
    let p = parts("", TABLE, &format!("[O]: dd:{OTHER}"));
    let info = promotion(&ws, req(&ws), &p).unwrap();
    assert!(info.in_place && info.links.is_empty());
    let ws = done(&root, &plan_promote(&ws, req(&ws), &p, &caption("Werte"), &[], None).unwrap());
    let t = ws.get(req(&ws));
    assert!(t.children.is_empty() && !t.dir.join("text.md").exists() && t.dir.join("text.csv").is_file());
    assert_eq!(t.meta_str("type"), Some("requirement"));

    // The same as Markdown: only the caption is added.
    let root = doc("inplace-md", &format!("{TABLE}\n"));
    let ws = Workspace::open(&root);
    let md = Options { format: Some(TableFormat::Markdown), ..caption("Werte") };
    let ws = done(&root, &plan_promote(&ws, req(&ws), &parts("", TABLE, ""), &md, &[], None).unwrap());
    assert_eq!(ws.get(req(&ws)).text.as_deref(), Some(format!("{TABLE}\n\nTable: Werte\n").as_str()));

    // Object first, text after it: the fragment groups both (DocDir placeholder).
    let root = doc("container", &format!("{TABLE}\n\nAfter.\n"));
    let ws = Workspace::open(&root);
    let p = parts("", TABLE, "After.");
    assert!(promotion(&ws, req(&ws), &p).unwrap().container);
    let ws = done(&root, &plan_promote(&ws, req(&ws), &p, &caption("Werte"), &[], None).unwrap());
    assert_eq!(ws.get(req(&ws)).text.as_deref(), Some("<div data-dd-placeholder=\"subfragments\"></div>\n"));
    assert_eq!(children(&ws), ["10_Wrt", "20_Aftr"]);
}

#[test]
fn new_fragments_come_before_existing_subfragments() {
    for (name, existing, want) in [
        ("gap", vec!["10_A", "20_B"], vec!["03_Wrt", "06_Aftr", "10_A", "20_B"]),
        ("renumber", vec!["00_A", "10_B", "X-1!"], vec!["10_Wrt", "20_Aftr", "30_A", "40_B", "X-1!"]),
        ("ids", vec!["X-1!", "X-2!"], vec!["10_Wrt", "20_Aftr", "X-1!", "X-2!"]),
    ] {
        let root = doc(name, "Intro.\n");
        for (i, e) in existing.iter().enumerate() {
            fragment(&root.join("REQ-001!").join(e), &format!("urn:uuid:00000000-0000-4000-8000-00000000010{i}"), "Kind.\n");
        }
        let ws = Workspace::open(&root);
        let plan = plan_promote(&ws, req(&ws), &parts("Intro.", TABLE, "After."), &caption("Werte"), &[], None).unwrap();
        assert_eq!(plan.prefix_choice.is_some(), name == "renumber", "renames are confirmed");
        let ws = done(&root, &plan);
        assert_eq!(children(&ws), want, "{name}");
    }
    // A text with its own placeholder decides where subfragments go.
    let root = doc("placeholder", "Intro.\n");
    let ws = Workspace::open(&root);
    let p = parts("Intro.", TABLE, "<ul><li data-dd-placeholder=\"subfragments\"/></ul>");
    assert!(promotion(&ws, req(&ws), &p).unwrap_err().contains("placeholder"));
}

#[test]
fn a_failing_step_changes_nothing() {
    let root = doc("atomic", "Intro.\n");
    let ws = Workspace::open(&root);
    let mut plan = plan_promote(&ws, req(&ws), &parts("Intro.", TABLE, "After."), &caption("Werte"), &[], None).unwrap();
    let mut before = Vec::new();
    tree(&root, &mut before);
    // A file where a directory is needed fails after the first new files.
    let mut bad = plan.creates[0].clone();
    bad.path = root.join("REQ-001!/text.md/x");
    plan.creates.push(bad);
    assert!(apply(&plan).is_err());
    let mut after = Vec::new();
    tree(&root, &mut after);
    assert_eq!(before, after);
}
