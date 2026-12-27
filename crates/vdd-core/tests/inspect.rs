//! Suggestions and their switches (CHK-007).
//!
//! dd:urn:uuid:e3d14d19-01c0-4bda-8252-8c56e573eb3b?rel=verify

use std::fs;
use std::path::{Path, PathBuf};

use vdd_core::check::{check, CheckOptions};
use vdd_core::document::document_model;
use vdd_core::inspect::{plan_link_ids, plan_switch_off};
use vdd_core::{FragmentId, Workspace};

struct Repo(PathBuf, u32);

impl Repo {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("vdd-inspect-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".git")).unwrap();
        let mut r = Repo(dir, 0);
        r.add("D", &[("text.md", "# Doc\n"), ("type.txt", "article")]);
        r
    }

    fn add(&mut self, path: &str, files: &[(&str, &str)]) {
        self.1 += 1;
        let dir = self.0.join(path);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("name.txt"), format!("urn:uuid:{}\n", self.1)).unwrap();
        for (n, t) in files {
            fs::write(dir.join(n), t).unwrap();
        }
    }

    fn ws(&self) -> Workspace {
        Workspace::load(&Workspace::discover(&self.0))
    }

    /// Alias and code of every suggestion.
    fn found(&self) -> Vec<(String, &'static str)> {
        let ws = self.ws();
        let rules = ["caption-missing", "id-unlinked", "requirement-incomplete", "object-inline", "text-long", "list-number"];
        let diags = check(&ws, &CheckOptions { lang: "de".into(), ..Default::default() });
        diags.iter().filter(|d| rules.contains(&d.code)).map(|d| (ws.get(d.fragment.unwrap()).alias.clone(), d.code)).collect()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn id(ws: &Workspace, alias: &str) -> FragmentId {
    ws.fragments.iter().find(|f| f.alias == alias).unwrap().id
}

#[test]
fn captions_and_requirements() {
    let mut r = Repo::new("rules");
    let figure = ("type.txt", "figure");
    r.add("D/10_Fig", &[figure, ("text.txt", "<figcaption>Bild</figcaption>")]);
    r.add("D/10_Fig/Img", &[("object.svg", "<svg/>")]);
    r.add("D/20_Bare", &[figure, ("text.txt", "<figcaption></figcaption>")]);
    r.add("D/20_Bare/Img2", &[("object.svg", "<svg/>")]);
    r.add("D/30_Alone", &[("object.plantuml", "@startuml\n@enduml\n")]);
    r.add("D/40_Csv", &[("text.csv", "a,b\n1,2\n")]);
    r.add("D/45_CsvCap", &[("text.csv", "a,b\n1,2\n,\nTitel,\n")]);
    r.add("D/50_Html", &[("text.txt", "<table><tr><td>1</td></tr></table>")]);
    r.add("D/55_HtmlCap", &[("text.txt", "<table><caption>T</caption><tr><td>1</td></tr></table>")]);
    r.add("D/60_Full", &[("text.md", "Text\n"), ("meta.yaml", "type: requirement\nshortText: A\n")]);
    r.add("D/65_Head", &[("text.md", "# Titel\n"), ("meta.yaml", "type: requirement\n")]);
    r.add("D/70_NoTitle", &[("text.md", "Text\n"), ("meta.yaml", "type: requirement\n")]);
    let f = |a: &str, c| (a.to_string(), c);
    let captions = [f("Bare", "caption-missing"), f("Alone", "caption-missing"), f("Csv", "caption-missing"), f("Html", "caption-missing")];
    assert_eq!(r.found(), [&captions[..], &[f("NoTitle", "requirement-incomplete")]].concat());

    // The status counts once a requirement of the document has one.
    r.add("D/80_Status", &[("text.md", "Text\n"), ("meta.yaml", "type: requirement\nshortText: A\nx:status: draft\n")]);
    let more = ["Full", "Head", "NoTitle"].map(|a| f(a, "requirement-incomplete"));
    assert_eq!(r.found(), [&captions[..], &more[..]].concat());
}

#[test]
fn plain_ids_become_links() {
    let mut r = Repo::new("ids");
    let text = "# Zu STR-002\n\nSiehe STR-001, STR-001 und (`STR-002`), [STR-002](x), datei-STR-002.md, STR-0011.\n\nÄ: STR-002–STR-003, STR-009\n";
    r.add("D/10_T", &[("text.md", text)]);
    for i in 1..4 {
        r.add(&format!("D/20_R/STR-00{i}!"), &[("text.md", if i == 3 { "Ich bin STR-003, nicht STR-001.\n\n[STR-001]: dd:urn:uuid:5\n" } else { "x\n" })]);
    }
    fs::write(r.0.join("D/20_R/text.md"), "# R\n").unwrap();
    fs::write(r.0.join("D/20_R/name.txt"), "urn:uuid:90\n").unwrap();
    let ws = r.ws();
    let urn = |a: &str| ws.get(id(&ws, a)).urn.clone().unwrap();
    assert_eq!(r.found().iter().filter(|f| f.0 == "T").count(), 3, "once per ID: {:?}", r.found());

    let plan = plan_link_ids(&ws, id(&ws, "T"), None).unwrap();
    let new = plan.edits[0].new_text.clone();
    assert_eq!(new, format!("# Zu STR-002\n\nSiehe [STR-001][STR-001], STR-001 und (`STR-002`), [STR-002](x), datei-STR-002.md, STR-0011.\n\nÄ: [STR-002][STR-002]–[STR-003][STR-003], STR-009\n\n[STR-001]: dd:{}\n[STR-002]: dd:{}\n[STR-003]: dd:{}\n", urn("STR-001"), urn("STR-002"), urn("STR-003")));
    fs::write(r.0.join("D/10_T/text.md"), &new).unwrap();
    assert!(!r.found().iter().any(|f| f.0 == "T"), "{:?}", r.found());

    // One of them; behind existing definitions there is no blank line.
    fs::write(r.0.join("D/10_T/text.md"), "STR-001 STR-002 [a][A]\n\n[A]: http://x\n").unwrap();
    let ws = r.ws();
    let plan = plan_link_ids(&ws, id(&ws, "T"), Some(8)).unwrap();
    assert_eq!(plan.edits[0].new_text, format!("STR-001 [STR-002][STR-002] [a][A]\n\n[A]: http://x\n[STR-002]: dd:{}\n", urn("STR-002")));

    // The same ID in two other documents: no guess.
    r.add("E", &[("text.md", "# E\n\nSTR-001\n"), ("type.txt", "article")]);
    assert!(r.found().iter().any(|f| f.0 == "E"));
    r.add("F", &[("text.md", "# F\n"), ("type.txt", "article")]);
    r.add("F/STR-001!", &[("text.md", "x\n")]);
    assert!(!r.found().iter().any(|f| f.0 == "E"));
}

#[test]
fn hints_can_be_switched_off() {
    let mut r = Repo::new("off");
    for n in ["10_A", "20_B"] {
        r.add(&format!("D/{n}"), &[("text.csv", "a,b\n1,2\n")]);
    }
    r.add("D/30_C", &[("text.md", "3. a\n")]);
    let write = |r: &Repo, alias: &str, code: &str, project: bool| {
        let ws = r.ws();
        let plan = plan_switch_off(&ws, id(&ws, alias), code, project).unwrap();
        assert_eq!(plan.creates.len(), 1);
        let path: &Path = &plan.creates[0].path;
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, plan.creates[0].text.as_ref().unwrap()).unwrap();
    };
    let aliases = |r: &Repo| r.found().into_iter().map(|f| f.0).collect::<Vec<_>>();
    assert_eq!(aliases(&r), ["A", "B", "C"]);
    fs::create_dir_all(r.0.join(".vdd")).unwrap();
    fs::write(r.0.join(".vdd/config.json"), r#"{"include": ["x"]}"#).unwrap();
    write(&r, "A", "caption-missing", false);
    assert_eq!(aliases(&r), ["B", "C"]);
    write(&r, "B", "caption-missing", true);
    write(&r, "C", "list-number", false);
    assert!(aliases(&r).is_empty());
    assert!(fs::read_to_string(r.0.join(".vdd/config.json")).unwrap().contains("\"include\""), "other settings stay");
    let ws = r.ws();
    let m = document_model(&ws, id(&ws, "D"), "de");
    assert!(m.fragments.iter().all(|f| f.suggestions.is_empty()));

    // Errors and warnings stay; a broken file is not overwritten.
    assert!(plan_switch_off(&ws, id(&ws, "A"), "html-unknown", true).is_err());
    fs::write(r.0.join(".vdd/config.json"), "{ kaputt").unwrap();
    assert!(plan_switch_off(&ws, id(&ws, "A"), "caption-missing", true).is_err());
}

#[test]
fn objects_within_the_text() {
    let table = "| a | b |\n|---|---|\n| 1 | 2 |\n";
    let diagram = "```plantuml\nA -> B\n\nB -> A\n```\n";
    for (text, found) in [
        (format!("Text\n\n{table}"), Some("| a | b |")),
        (format!("{table}\n: Titel\n\nText\n"), Some("| a | b |")),
        (format!("Text\n\n{diagram}\nText\n"), Some("```plantuml")),
        (diagram.to_string(), Some("```plantuml")),
        ("Text\n\n![Bild](b%20c.svg)\n".into(), Some("![Bild](b%20c.svg)")),
        // A table alone is an element of its own already.
        (format!("{table}\nTable: Titel\n"), None),
        // Neither code nor lists, inline or remote pictures.
        (format!("Text\n\n```\n{table}\n```\n"), None),
        ("Text\n\n```rust\nlet a = 1;\n```\n".into(), None),
        ("- Text\n\n  | a |\n  |---|\n".into(), None),
        ("Text ![Bild](b%20c.svg) Text\n\n![x](fehlt.svg)\n\n![y](https://x/y.png)\n".into(), None),
        (format!("Text\n\n{table}\n<div data-dd-placeholder=\"subfragments\"></div>\n"), None),
    ] {
        let mut r = Repo::new("inline");
        r.add("D/10_T", &[("text.md", &text), ("b c.svg", "<svg/>")]);
        let ws = r.ws();
        let m = document_model(&ws, id(&ws, "D"), "de");
        let s: Vec<_> = m.fragments[1].suggestions.iter().filter(|s| s.code == "object-inline").collect();
        assert_eq!(s.len(), found.iter().len(), "{text}");
        if let Some(start) = found {
            let (a, b) = s[0].range.unwrap();
            assert!(text[a..].starts_with(start) && s[0].fix, "{text}");
            // The editor can really convert it.
            let parts = vdd_core::promote::Parts { before: text[..a].into(), object: text[a..b].into(), after: text[b..].into() };
            vdd_core::promote::promotion(&ws, id(&ws, "T"), &parts).unwrap();
        }
    }
}

#[test]
fn long_texts() {
    let mut r = Repo::new("long");
    let words = |n: usize| "Wort ".repeat(n);
    r.add("D/10_Long", &[("text.md", &words(601))]);
    r.add("D/20_Ok", &[("text.md", &format!("{}\n\n```\n{}\n```\n\n[a]: http://x\n", words(600), words(600)))]);
    let long = |r: &Repo| r.found().into_iter().filter(|f| f.1 == "text-long").map(|f| f.0).collect::<Vec<_>>();
    assert_eq!(long(&r), ["Long"]);
    fs::create_dir_all(r.0.join(".vdd")).unwrap();
    fs::write(r.0.join(".vdd/config.json"), r#"{"checks": {"maxWords": 599}}"#).unwrap();
    assert_eq!(long(&r), ["Long", "Ok"]);
}
