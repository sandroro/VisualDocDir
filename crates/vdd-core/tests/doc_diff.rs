//! Comparison of documents between two Git states (COL-004).
//!
//! dd:urn:uuid:6e55f345-6317-4223-acd1-3498618469a7?rel=verify

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use vdd_core::doc_diff::{diff, object_at, refs, Change, DiffOptions, DocDiff, Element, Point, Range};
use vdd_core::doc_diff_report as report;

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

fn git_at(dir: &Path, date: &str, args: &[&str]) {
    let ok = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false", "-c", "protocol.file.allow=always"])
        .args(args)
        .current_dir(dir)
        .env("GIT_COMMITTER_DATE", date)
        .env("GIT_AUTHOR_DATE", date)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

fn commit(dir: &Path, date: &str, msg: &str) {
    git_at(dir, date, &["add", "-A"]);
    git_at(dir, date, &["commit", "-q", "-m", msg]);
}

struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl std::ops::Deref for Repo {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

/// Doc: chapter K1 with A, B, C; chapter K2 with a diagram. Tag `base`.
fn fixture(name: &str) -> Repo {
    let base = std::env::temp_dir().join(format!("vdd-doc-diff-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let doc = base.join("doc/Doc");
    frag(&doc, 1, &[("type.txt", "article"), ("text.md", "# Dokument\n")]);
    frag(&doc.join("10_K1"), 10, &[("text.md", "# Kapitel 1\n")]);
    frag(&doc.join("10_K1/10_A!"), 11, &[("text.md", "Eins.\nZwei.\n"), ("meta.yaml", "type: requirement\nreq:status: draft\n")]);
    frag(&doc.join("10_K1/20_B"), 12, &[("text.md", "B.\n")]);
    frag(&doc.join("10_K1/30_C"), 13, &[("text.md", "C.\n"), ("relations.list", &format!("dd:{}?rel=refine\n", u(11)))]);
    frag(&doc.join("20_K2"), 20, &[("text.md", "# Kapitel 2\n")]);
    frag(&doc.join("20_K2/10_D"), 21, &[("object.plantuml", "@startuml\na -> b\n@enduml\n")]);
    fs::write(base.join(".gitignore"), "ignored/\n").unwrap();
    git_at(&base, "2026-12-01T10:00:00", &["init", "-q", "-b", "main"]);
    commit(&base, "2026-12-01T10:00:00", "base");
    git_at(&base, "2026-12-01T10:00:00", &["tag", "base"]);
    Repo(base)
}

fn run(repo: &Path, path: &str, range: &str) -> DocDiff {
    diff(&[repo.join(path)], &Range::parse(range), None, &DiffOptions::default()).unwrap()
}

fn err(repo: &Path, path: &str, range: Range) -> String {
    diff(&[repo.join(path)], &range, None, &DiffOptions::default()).unwrap_err()
}

fn elements(d: &DocDiff) -> Vec<&Element> {
    d.documents.iter().flat_map(|d| &d.elements).collect()
}

/// `alias: kinds` of all changed elements.
fn list(d: &DocDiff) -> Vec<String> {
    elements(d)
        .iter()
        .map(|e| {
            let p = e.new.as_ref().or(e.old.as_ref()).unwrap();
            format!("{}: {}", p.alias_path, e.changes.iter().map(|c| c.label("en")).collect::<Vec<_>>().join(" "))
        })
        .collect()
}

fn rename(repo: &Path, a: &str, b: &str) {
    fs::rename(repo.join(a), repo.join(b)).unwrap();
}

#[test]
fn kinds_of_change() {
    let r = fixture("kinds");
    let doc = r.join("doc/Doc");
    assert!(run(&r, "doc", "base").is_empty());

    fs::write(doc.join("10_K1/10_A!/text.md"), "Eins.\r\nDrei.\r\n").unwrap();
    fs::write(doc.join("10_K1/10_A!/meta.yaml"), "type: requirement\nreq:status: approved\nview: [a, b]\n").unwrap();
    fs::remove_dir_all(doc.join("10_K1/20_B")).unwrap();
    fs::write(doc.join("10_K1/30_C/relations.list"), format!("docdir:///{}?rel=refine\ndd:{}?rel=see\n", u(11), u(99))).unwrap();
    frag(&doc.join("10_K1/30_C/@Note"), 31, &[("text.md", "Stimmt das?\n")]);
    fs::write(doc.join("20_K2/10_D/object.plantuml"), "@startuml\na -> c\n@enduml\n").unwrap();
    fs::write(doc.join("20_K2/default.xml.do"), "x").unwrap();
    frag(&doc.join("20_K2/20_E"), 22, &[("text.md", "Neu.\n")]);
    // Ignored output and empty directories are no elements.
    frag(&doc.join("20_K2/ignored"), 23, &[("text.md", "x")]);
    fs::create_dir_all(doc.join("20_K2/30_Leer")).unwrap();

    let d = run(&r, "doc", "base");
    assert_eq!(
        list(&d),
        [
            "Doc/K1/A: text meta",
            "Doc/K1/B: deleted",
            "Doc/K1/C: relations comments",
            "Doc/K2: files",
            "Doc/K2/D: picture or diagram",
            "Doc/K2/E: new",
        ]
    );
    let e = elements(&d);
    assert_eq!(e[0].id.as_deref(), Some("A"));
    let meta: Vec<_> = e[0].meta.iter().map(|m| (m.key.as_str(), m.old.as_deref(), m.new.as_deref())).collect();
    assert_eq!(meta, [("req:status", Some("draft"), Some("approved")), ("view", None, Some("a, b"))]);
    assert_eq!(e[2].relations.len(), 1, "the spelling of a link is no change");
    assert_eq!((e[2].relations[0].added, e[2].relations[0].rel.as_str()), (true, "see"));
    assert_eq!(e[2].comments[0].new.as_deref(), Some("Stimmt das?\n"));
    assert_eq!(e[3].files, ["default.xml.do"]);
    assert_eq!(d.counts[&Change::New], 1);

    let no = diff(&[r.join("doc")], &Range::parse("base"), None, &DiffOptions { no_comments: true, ..Default::default() }).unwrap();
    assert!(!no.counts.contains_key(&Change::Comments));

    // The same between two commits; back again new and deleted swap.
    commit(&r, "2026-12-02T10:00:00", "change");
    assert_eq!(list(&run(&r, "doc", "base..HEAD")), list(&d));
    assert_eq!(list(&run(&r, "doc", "HEAD..base")).iter().filter(|s| s.ends_with(": new")).count(), 1);
    assert!(run(&r, "doc", "HEAD").is_empty());

    let t = report::text(&d, "de", false);
    for s in ["- Zwei.", "+ Drei.", "req:status: draft → approved", "+ see: ", "Datei: default.xml.do"] {
        assert!(t.contains(s), "{s}: {t}");
    }
    let md = report::markdown(&d, "de", false);
    assert!(md.contains("```diff\n  Eins.\n- Zwei.\n+ Drei.\n```") && md.contains("| − | Kapitel 1 › B | gelöscht |"), "{md}");
    assert!(!report::markdown(&d, "en", true).contains("```"));
}

#[test]
fn moved_and_renamed() {
    let r = fixture("moved");
    // B to the front: new prefixes for all, but only B moved. D to K1, C renamed.
    rename(&r, "doc/Doc/10_K1/10_A!", "doc/Doc/10_K1/15_A!");
    rename(&r, "doc/Doc/10_K1/20_B", "doc/Doc/10_K1/10_B");
    rename(&r, "doc/Doc/10_K1/30_C", "doc/Doc/10_K1/30_Cc");
    rename(&r, "doc/Doc/20_K2/10_D", "doc/Doc/10_K1/40_D");
    let d = run(&r, "doc", "base");
    let l = list(&d);
    // Of two swapped neighbours one moved.
    assert_eq!(l.iter().filter(|s| s.ends_with(": moved")).count(), 2, "{l:?}");
    assert!(l.contains(&"Doc/K1/D: moved".into()) && l.contains(&"Doc/K1/Cc: renamed".into()), "{l:?}");
    assert_eq!(l.len(), 3);
    let t = report::text(&d, "en", false);
    assert!(t.contains("moved: Kapitel 2 → Kapitel 1") && t.contains("renamed: 30_C → 30_Cc"), "{t}");

    // A renamed document is found by its URN, also when named directly.
    rename(&r, "doc/Doc", "doc/Neu");
    assert!(list(&run(&r, "doc/Neu", "base")).contains(&"Neu: renamed".into()));
    commit(&r, "2026-12-02T10:00:00", "renamed");
    assert!(list(&run(&r, "doc/Neu", "base..HEAD")).contains(&"Neu: renamed".into()));
    // The old path still names it.
    assert!(list(&run(&r, "doc/Doc", "base..HEAD")).contains(&"Neu: renamed".into()));
}

#[test]
fn sections_only() {
    let r = fixture("section");
    fs::write(r.join("doc/Doc/text.md"), "# Anders\n").unwrap();
    fs::write(r.join("doc/Doc/10_K1/20_B/text.md"), "Bb.\n").unwrap();
    fs::write(r.join("doc/Doc/20_K2/text.md"), "# K\n").unwrap();
    // Out of the section: moved, not deleted.
    rename(&r, "doc/Doc/10_K1/30_C", "doc/Doc/20_K2/30_C");
    assert_eq!(list(&run(&r, "doc/Doc/10_K1", "base")), ["Doc/K1/B: text", "Doc/K2/C: moved"]);
    // A section that is new or deleted does not show the rest.
    frag(&r.join("doc/Doc/30_K3"), 40, &[("text.md", "# Kapitel 3\n")]);
    assert_eq!(list(&run(&r, "doc/Doc/30_K3", "base")), ["Doc/K3: new"]);
    fs::remove_dir_all(r.join("doc/Doc/10_K1/10_A!")).unwrap();
    assert_eq!(list(&run(&r, "doc/Doc/10_K1/10_A!", "base")), ["Doc/K1/A: deleted"]);
    assert!(err(&r, "doc/nope", Range::parse("base")).contains("no DocDir document"));
}

#[test]
fn split_and_merged() {
    let r = fixture("lineage");
    frag(&r.join("doc/Doc/10_K1/12_A2"), 50, &[("text.md", "Zwei.\n")]);
    fs::remove_dir_all(r.join("doc/Doc/10_K1/30_C")).unwrap();
    fs::create_dir_all(r.join(".vdd")).unwrap();
    let log = format!(
        "{{\"op\":\"split\",\"urn\":\"{a}\",\"successors\":[\"{a}\",\"{n}\"]}}\n{{\"op\":\"merge\",\"urns\":[\"{c}\"],\"successors\":[\"{b}\"]}}\n",
        a = u(11),
        n = u(50),
        c = u(13),
        b = u(12)
    );
    fs::write(r.join(".vdd/lineage.jsonl"), log).unwrap();
    let d = run(&r, "doc", "base");
    let e = elements(&d);
    assert_eq!((e[0].predecessors[0].op.as_str(), &e[0].predecessors[0].urn), ("split", &u(11)));
    assert_eq!((e[1].successors[0].op.as_str(), &e[1].successors[0].urn), ("merge", &u(12)));
}

#[test]
fn days_and_branches() {
    let r = fixture("days");
    let write = |t: &str| fs::write(r.join("doc/Doc/10_K1/20_B/text.md"), t).unwrap();
    write("Tag 5.\n");
    commit(&r, "2026-12-05T00:00:00", "five");
    write("Tag 9.\n");
    commit(&r, "2026-12-09T23:30:00", "nine");
    let days = |since: &str, until: Option<&str>| Range::days(since, until);
    let subjects = |range: Range| {
        let d = diff(&[r.join("doc")], &range, None, &DiffOptions::default()).unwrap();
        (d.from.subject, d.to.subject, d.to.worktree)
    };
    let s = |x: &str| Some(x.to_string());
    // The first second of a day belongs to it; the last one, too.
    assert_eq!(subjects(days("05.12.2026", Some("2026-12-09"))), (s("base"), s("nine"), false));
    assert_eq!(subjects(days("2026-12-06", None)), (s("five"), None, true));
    // Before the first commit everything is new.
    let d = diff(&[r.join("doc")], &days("2026-12-01", Some("2026-12-01")), None, &DiffOptions::default()).unwrap();
    assert_eq!((d.from.commit.clone(), d.counts[&Change::New]), (None, 7));
    assert!(err(&r, "doc", days("2026-12-01", Some("2026-11-30"))).contains("no commit up to"));
    assert!(err(&r, "doc", days("gestern", None)).contains("invalid date"));

    // Diverged branches: directly, or since the common base.
    git_at(&r, "2026-12-10T10:00:00", &["checkout", "-q", "-b", "topic", "base"]);
    fs::write(r.join("doc/Doc/10_K1/30_C/text.md"), "Topic.\n").unwrap();
    commit(&r, "2026-12-10T10:00:00", "topic");
    assert_eq!(list(&run(&r, "doc", "main..topic")), ["Doc/K1/B: text", "Doc/K1/C: text"]);
    assert_eq!(list(&run(&r, "doc", "main...topic")), ["Doc/K1/C: text"]);
    let base = Range { merge_base: true, ..Range::parse("main") };
    let d = diff(&[r.join("doc")], &base, None, &DiffOptions::default()).unwrap();
    assert_eq!(list(&d), ["Doc/K1/C: text"]);
    assert!(d.diverged && !run(&r, "doc", "base..topic").diverged);
    // A revision and a day.
    let mixed = Range { from: Point::Rev("base".into()), to: Point::Day("2026-12-10".into()), merge_base: false };
    assert_eq!(list(&diff(&[r.join("doc")], &mixed, None, &DiffOptions::default()).unwrap()), ["Doc/K1/C: text"]);
    let turned = Range { from: Point::Worktree, to: Point::Rev("base".into()), merge_base: false };
    assert!(err(&r, "doc", turned).contains("only be the newer state"));

    let refs = refs(&r.join("doc")).unwrap();
    assert_eq!(refs.commits.iter().map(|c| c.subject.as_str()).collect::<Vec<_>>(), ["topic", "base"]);
    assert_eq!((refs.branches[0].name.as_str(), refs.branches.len()), ("topic", 2));
    assert_eq!((refs.tags[0].name.as_str(), refs.tags[0].subject.as_str()), ("base", "base"));

    assert!(err(&r, "doc", Range::parse("nope")).contains("unknown revision: nope"));
    assert!(err(&r, "doc", Range::parse("--output=x")).contains("invalid revision"));
}

#[test]
fn shallow_clone_says_so() {
    let r = fixture("shallow");
    fs::write(r.join("doc/Doc/text.md"), "# Zwei\n").unwrap();
    commit(&r, "2026-12-05T10:00:00", "two");
    let url = format!("file://{}{}", if cfg!(windows) { "/" } else { "" }, r.display().to_string().replace('\\', "/"));
    git_at(&r, "2026-12-05T10:00:00", &["clone", "-q", "--depth", "1", &url, "ignored/clone"]);
    let c = r.join("ignored/clone");
    assert!(err(&c, "doc", Range::parse("base")).contains("--unshallow"));
    assert!(err(&c, "doc", Range::days("2026-12-03", None)).contains("--unshallow"));
}

#[test]
fn nothing_is_left_behind() {
    let r = fixture("temp");
    fs::write(r.join("doc/Doc/text.md"), "# Zwei\n").unwrap();
    let status = || Command::new("git").args(["status", "--porcelain"]).current_dir(&*r).output().unwrap().stdout;
    let before = status();
    // An own process: other tests of this one use temporary directories, too.
    let tmp = r.join("ignored/tmp");
    fs::create_dir_all(&tmp).unwrap();
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "helper_compare", "--ignored"])
        .env("TMPDIR", &tmp)
        .env("TMP", &tmp)
        .env("TEMP", &tmp)
        .env("VDD_TEST_REPO", &*r)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    assert_eq!(fs::read_dir(&tmp).unwrap().count(), 0);
    assert_eq!(status(), before);
}

#[test]
#[ignore = "started by nothing_is_left_behind"]
fn helper_compare() {
    let Ok(r) = std::env::var("VDD_TEST_REPO") else { return };
    assert_eq!(list(&run(Path::new(&r), "doc", "base")), ["Doc: text"]);
}

#[test]
fn unsaved_contents_and_old_objects() {
    let r = fixture("overlay");
    let file = r.join("doc/Doc/20_K2/text.md");
    let opts = DiffOptions { overlay: [(file, "# Ungespeichert\n".to_string())].into(), ..Default::default() };
    let d = diff(&[r.join("doc")], &Range::parse("base"), None, &opts).unwrap();
    assert_eq!(elements(&d)[0].new_body.as_ref().unwrap().text.as_deref(), Some("# Ungespeichert\n"));

    let path = "doc/Doc/20_K2/10_D/object.plantuml";
    fs::write(r.join(path), "neu").unwrap();
    let d = run(&r, "doc", "base");
    assert!(object_at(&r.join("doc"), d.from.commit.as_deref(), path).unwrap().starts_with(b"@startuml"));
    assert_eq!(object_at(&r.join("doc"), None, path).unwrap(), b"neu");
    for bad in ["doc/Doc/20_K2/text.md", "../object.png", "doc/../../object.png", "/object.png", "C:/object.png"] {
        assert!(object_at(&r.join("doc"), None, bad).unwrap_err().contains("not an object file"), "{bad}");
    }
}

/// The path of the caller counts, not Git's (links here, short names and
/// `\\\\?\\` on Windows): unsaved contents are found.
#[cfg(unix)]
#[test]
fn repository_spelled_differently() {
    let r = fixture("spelled");
    let link = std::env::temp_dir().join(format!("vdd-doc-diff-link-{}", std::process::id()));
    let _ = fs::remove_file(&link);
    std::os::unix::fs::symlink(&*r, &link).unwrap();
    let file = link.join("doc/Doc/20_K2/text.md");
    let opts = DiffOptions { overlay: [(file.clone(), "# Ungespeichert\n".to_string())].into(), ..Default::default() };
    let d = diff(&[link.join("doc"), r.join("doc/Doc")], &Range::parse("base"), None, &opts);
    fs::remove_file(&link).unwrap();
    let d = d.unwrap();
    let e = elements(&d)[0];
    assert_eq!(e.new_body.as_ref().unwrap().text.as_deref(), Some("# Ungespeichert\n"));
    assert_eq!(e.new.as_ref().unwrap().dir.as_deref(), file.parent());
}
