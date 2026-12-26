//! Standalone app (PLT-004): the host answers the editor's messages like the
//! VS Code panel; the server only lets the app window in.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use vdd_app::host::Host;
use vdd_app::server::{Request, Server};
use vdd_app::settings::Settings;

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

fn fixture(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("vdd-app-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let doc = base.join("Spec");
    frag(&doc, 1, &[("type.txt", "article"), ("text.md", "# Spezifikation\n")]);
    frag(&doc.join("10_Intr"), 2, &[("text.md", "# Einleitung\n")]);
    frag(&doc.join("10_Intr/10_Txt"), 3, &[("text.md", "Erster Absatz.\n")]);
    base
}

fn host(base: &Path) -> (Host, Arc<Mutex<Vec<String>>>) {
    let mut settings = Settings::load(&base.join(".config"));
    settings.lang = "de".into();
    let mut h = Host::new(vec![base.to_path_buf()], settings, vec![]);
    let opened = Arc::new(Mutex::new(Vec::new()));
    let o = Arc::clone(&opened);
    h.open_external = Box::new(move |t| o.lock().unwrap().push(t.to_string()));
    (h, opened)
}

fn of_type<'a>(out: &'a [Value], t: &str) -> Option<&'a Value> {
    out.iter().find(|m| m["type"] == t)
}

#[test]
fn editor_messages_plans_and_undo() {
    let base = fixture("host");
    let (mut h, opened) = host(&base);
    let doc = base.join("Spec");
    let sid = h.new_session(&doc.join("10_Intr"), Some(doc.join("10_Intr"))).expect("session");

    // ready → model of the whole document, focus, Git state.
    let out = h.handle(&sid, &json!({ "type": "ready" }));
    let load = of_type(&out, "load").expect("load");
    assert_eq!(load["model"]["alias"], "Spec");
    assert_eq!(load["lang"], "de");
    assert_eq!(load["model"]["fragments"].as_array().unwrap().len(), 3);
    assert!(of_type(&out, "focus").is_some());
    assert!(of_type(&out, "gitStatus").is_some());

    // Saving writes UTF-8 with LF; outside the workspace nothing is written.
    h.handle(&sid, &json!({ "type": "save", "dir": doc.join("10_Intr/10_Txt"), "file": "text.md", "text": "Geändert.\r\nZweite Zeile.\r\n" }));
    assert_eq!(fs::read_to_string(doc.join("10_Intr/10_Txt/text.md")).unwrap(), "Geändert.\nZweite Zeile.\n");
    let outside = std::env::temp_dir().join(format!("vdd-app-outside-{}", std::process::id()));
    fs::create_dir_all(&outside).unwrap();
    h.handle(&sid, &json!({ "type": "save", "dir": outside, "file": "x.md", "text": "nein" }));
    assert!(!outside.join("x.md").exists());
    h.handle(&sid, &json!({ "type": "save", "dir": doc, "file": "../../evil.md", "text": "nein" }));
    assert!(!base.parent().unwrap().join("evil.md").exists());

    // rpc → plan of the server; only whitelisted methods.
    let out = h.handle(&sid, &json!({ "type": "rpc", "id": 7, "method": "vdd/planInsert", "params": { "dir": doc.join("10_Intr/10_Txt"), "placement": "after", "content": { "kind": "section", "title": "Neuer Abschnitt" } } }));
    let resp = of_type(&out, "response").unwrap();
    assert_eq!(resp["id"], 7);
    let plan = resp["result"].clone();
    assert!(plan["creates"].as_array().unwrap().len() >= 2, "{plan}");
    let out = h.handle(&sid, &json!({ "type": "rpc", "id": 8, "method": "vdd/planNewCollection", "params": {} }));
    assert!(of_type(&out, "response").unwrap()["error"].as_str().unwrap().contains("unknown method"));

    // execute → files written, model updated; undo restores.
    let out = h.handle(&sid, &json!({ "type": "execute", "id": 9, "plan": plan }));
    assert_eq!(of_type(&out, "response").unwrap()["result"], true);
    let update = of_type(&out, "update").unwrap();
    assert_eq!(update["model"]["fragments"].as_array().unwrap().len(), 4);
    let created = PathBuf::from(update["focus"].as_str().unwrap());
    assert!(created.join("name.txt").is_file());
    let out = h.handle(&sid, &json!({ "type": "undo", "id": 10 }));
    assert_eq!(of_type(&out, "response").unwrap()["result"], true);
    assert!(!created.exists());
    assert_eq!(of_type(&out, "update").unwrap()["model"]["fragments"].as_array().unwrap().len(), 3);
    let out = h.handle(&sid, &json!({ "type": "undo", "id": 11 }));
    assert_eq!(of_type(&out, "response").unwrap()["result"], false);

    // A plan touching files outside the workspace is refused.
    let evil = json!({ "edits": [], "renames": [], "creates": [{ "path": outside.join("y.txt"), "text": "x", "data": null }], "deletes": [], "lineage": [], "lineageFile": null, "focus": null });
    let out = h.handle(&sid, &json!({ "type": "execute", "id": 12, "plan": evil }));
    assert!(of_type(&out, "response").unwrap()["error"].as_str().unwrap().contains("Außerhalb"));
    assert!(!outside.join("y.txt").exists());

    // Navigation and OS integration.
    let out = h.handle(&sid, &json!({ "type": "openUrn", "urn": u(3) }));
    assert!(of_type(&out, "navigate").unwrap()["url"].as_str().unwrap().starts_with("/edit?doc="));
    h.handle(&sid, &json!({ "type": "openOrigin", "url": "https://jira.example/browse/X-1" }));
    h.handle(&sid, &json!({ "type": "openOrigin", "url": "file:///etc/passwd" }));
    assert_eq!(opened.lock().unwrap().as_slice(), ["https://jira.example/browse/X-1"]);
    // A build without a collection (flake.nix) fails with the reason.
    let out = h.handle(&sid, &json!({ "type": "build", "stage": "html" }));
    // Usually "running"; the build can also have failed before the answer.
    let mut state = of_type(&out, "buildState").unwrap().clone();
    for _ in 0..100 {
        if state["state"] != "running" {
            break;
        }
        if let Some(b) = of_type(&h.handle(&sid, &json!({ "type": "poll" })), "buildState") {
            state = b.clone();
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(state["state"], "failed", "{state}");
    assert!(state["what"].as_str().unwrap().contains("flake.nix"), "{state}");
    // Nothing new afterwards.
    assert!(of_type(&h.handle(&sid, &json!({ "type": "poll" })), "buildState").is_none());
    // Unknown session: back to the start page.
    assert_eq!(h.handle("nope", &json!({ "type": "ready" }))[0]["type"], "navigate");

    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&outside);
}

fn request(method: &str, target: &str, headers: &[(&str, &str)], body: &str) -> Request {
    let (path, q) = target.split_once('?').unwrap_or((target, ""));
    Request {
        method: method.into(),
        path: vdd_app::server::url_decode(path),
        query: q.split('&').filter(|p| !p.is_empty()).map(|p| { let (k, v) = p.split_once('=').unwrap_or((p, "")); (k.to_string(), vdd_app::server::url_decode(v)) }).collect(),
        headers: headers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        body: body.as_bytes().to_vec(),
    }
}

#[test]
fn server_lets_only_the_app_window_in() {
    let base = fixture("server");
    let (h, _) = host(&base);
    let media = base.join("media");
    fs::create_dir_all(&media).unwrap();
    fs::write(media.join("editor.js"), "// editor").unwrap();
    fs::write(media.join("source.js"), "// source editor").unwrap();
    let mut s = Server::new(h, media, "secret".into());
    let _listener = s.bind(0).unwrap();
    let hostname = format!("127.0.0.1:{}", s.port);
    let cookie = format!("{}=secret", s.cookie_name());
    let cookie = cookie.as_str();

    // Entry with the token sets the cookie.
    let r = s.respond(&request("GET", "/?token=secret", &[("host", &hostname)], ""));
    assert_eq!(r.status, 303);
    assert!(r.headers.iter().any(|(k, v)| k == "Set-Cookie" && v.contains(&format!("vdd_token_{}=secret", s.port)) && v.contains("SameSite=Strict")));
    // Wrong token, no cookie, foreign Host (DNS rebinding) or Origin: denied.
    assert_eq!(s.respond(&request("GET", "/?token=wrong", &[("host", &hostname)], "")).status, 403);
    assert_eq!(s.respond(&request("GET", "/", &[("host", &hostname)], "")).status, 403);
    // The cookie of another instance (other port) does not count.
    assert_eq!(s.respond(&request("GET", "/", &[("host", &hostname), ("cookie", "vdd_token_1=secret")], "")).status, 403);
    assert_eq!(s.respond(&request("GET", "/", &[("host", "evil.example"), ("cookie", cookie)], "")).status, 403);
    assert_eq!(s.respond(&request("POST", "/msg?s=x", &[("host", &hostname), ("cookie", cookie), ("origin", "http://evil.example")], "{}")).status, 403);

    // Start page lists the document; the editor page creates a session.
    let ok = [("host", hostname.as_str()), ("cookie", cookie)];
    let r = s.respond(&request("GET", "/", &ok, ""));
    let page = String::from_utf8(r.body).unwrap();
    assert!(page.contains("Spezifikation") && page.contains("/edit?doc="), "{page}");
    let doc = base.join("Spec").to_string_lossy().to_string();
    let r = s.respond(&request("GET", &format!("/edit?doc={}", vdd_app::server::url_encode(&doc)), &ok, ""));
    let page = String::from_utf8(r.body).unwrap();
    let sid = page.split("name=\"vdd-session\" content=\"").nth(1).unwrap().split('"').next().unwrap().to_string();
    assert!(page.contains("/media/editor.js") && page.contains("/app.js"));
    let r = s.respond(&request("POST", &format!("/msg?s={sid}"), &ok, r#"{"type":"ready"}"#));
    let out: Vec<Value> = serde_json::from_slice(&r.body).unwrap();
    assert_eq!(out[0]["type"], "load");

    // The program log names Git, which the editor asked for the state (PLT-011).
    let r = s.respond(&request("GET", "/programs", &ok, ""));
    let page = String::from_utf8(r.body).unwrap();
    assert!(page.contains("<code>git ") && page.contains("/log.js") && page.contains(">lokal</td>"), "{page}");
    // The bar gets the last program once, not with every poll.
    let poll = || -> Vec<Value> { serde_json::from_slice(&s.respond(&request("POST", &format!("/msg?s={sid}"), &ok, r#"{"type":"poll"}"#)).body).unwrap() };
    let note = poll().into_iter().find(|m| m["type"] == "programs").unwrap();
    assert!(!note["last"].as_str().unwrap().is_empty() && note["text"].is_string(), "{note}");
    assert_eq!(s.respond(&request("GET", "/programs", &[("host", &hostname)], "")).status, 403);
    assert_eq!(s.respond(&request("GET", "/log.js", &ok, "")).status, 200);

    // Files: only the bundle and the workspace, with a sandbox CSP.
    assert_eq!(s.respond(&request("GET", "/media/editor.js", &ok, "")).status, 200);
    assert_eq!(s.respond(&request("GET", "/media/source.js", &ok, "")).status, 200);
    assert_eq!(s.respond(&request("GET", "/media/../Cargo.toml", &ok, "")).status, 404);
    let txt = base.join("Spec/10_Intr/10_Txt/text.md").to_string_lossy().to_string();
    let r = s.respond(&request("GET", &format!("/file?path={}", vdd_app::server::url_encode(&txt)), &ok, ""));
    assert_eq!(r.status, 200);
    assert!(r.headers.iter().any(|(k, v)| k == "Content-Security-Policy" && v.starts_with("sandbox")));
    let cargo = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml").to_string_lossy().to_string();
    assert_eq!(s.respond(&request("GET", &format!("/file?path={}", vdd_app::server::url_encode(&cargo)), &ok, "")).status, 404);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn url_coding() {
    let s = "D:\\Arbeit\\Größe & Co/x?y=1";
    assert_eq!(vdd_app::server::url_decode(&vdd_app::server::url_encode(s)), s);
    assert_eq!(vdd_app::server::url_decode("a+b%2"), "a b%2");
}

#[test]
fn start_page_creates_collections_and_documents() {
    let base = fixture("new");
    let mut settings = Settings::load(&base.join(".config"));
    settings.lang = "de".into();
    let templates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates");
    let h = Host::new(vec![base.join("Spec")], settings, vec![templates]);
    let mut s = Server::new(h, base.join("media"), "secret".into());
    let _listener = s.bind(0).unwrap();
    let picked = base.clone();
    s.picker = Box::new(move |title, _start| (!title.is_empty()).then(|| picked.clone()));
    let hostname = format!("127.0.0.1:{}", s.port);
    let cookie = format!("{}=secret", s.cookie_name());
    let ok = [("host", hostname.as_str()), ("cookie", cookie.as_str())];
    let page = |s: &Server| String::from_utf8(s.respond(&request("GET", "/", &ok, "")).body).unwrap();

    // The start page offers templates, folder dialogs and both forms.
    let p = page(&s);
    assert!(p.contains("action=\"/new-document\"") && p.contains("action=\"/new-collection\"") && p.contains("data-pick=\"nd-parent\""), "{p}");
    assert!(p.contains("Leeres Dokument") || p.contains("Leeres_Dokument"), "{p}");
    // Folder dialog.
    let r = s.respond(&request("POST", "/pick", &ok, r#"{"title":"Ordner"}"#));
    let v: Value = serde_json::from_slice(&r.body).unwrap();
    assert_eq!(PathBuf::from(v["path"].as_str().unwrap()), base);

    // New collection: folder with flake.nix, becomes the open folder.
    let form = format!("name=Meine+Sammlung&base={}", vdd_app::server::url_encode(&base.to_string_lossy()));
    assert_eq!(s.respond(&request("POST", "/new-collection", &ok, &form)).status, 303);
    let coll = base.join("MeineSammlung");
    assert!(coll.join("flake.nix").is_file() && coll.join("flake.lock").is_file());
    assert!(page(&s).contains("MeineSammlung"));
    // Again: refused with a message on the start page.
    s.respond(&request("POST", "/new-collection", &ok, &form));
    assert!(page(&s).contains("class=\"notice\""));

    // New document from a template in the collection: registered in flake.nix, editor opens.
    let tpl = templates_dir().join("Leeres_Dokument");
    let form = format!(
        "template={}&parent={}&title=Größere+Übersicht&alias=",
        vdd_app::server::url_encode(&tpl.to_string_lossy()),
        vdd_app::server::url_encode(&coll.to_string_lossy())
    );
    let r = s.respond(&request("POST", "/new-document", &ok, &form));
    assert_eq!(r.status, 303);
    let loc = r.headers.iter().find(|(k, _)| k == "Location").unwrap().1.clone();
    assert!(loc.starts_with("/edit?doc="), "{loc}");
    let doc = coll.join("GroessereUebersicht");
    assert!(doc.join("name.txt").is_file() && doc.join("type.txt").is_file());
    assert!(fs::read_to_string(coll.join("flake.nix")).unwrap().contains("GroessereUebersicht = dd.pipeline.env"));
    assert!(page(&s).contains("Größere Übersicht"));
    // Missing title: message instead of a document.
    let form = format!("template={}&parent={}&title=", vdd_app::server::url_encode(&tpl.to_string_lossy()), vdd_app::server::url_encode(&coll.to_string_lossy()));
    s.respond(&request("POST", "/new-document", &ok, &form));
    assert!(page(&s).contains("Titel"));
    let _ = fs::remove_dir_all(&base);
}

fn templates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates")
}

#[test]
fn aliases_from_titles() {
    use vdd_app::host::alias_from_title;
    assert_eq!(alias_from_title("Größere Übersicht"), "GroessereUebersicht");
    assert_eq!(alias_from_title("  "), "Dokument");
    assert_eq!(alias_from_title("Anforderungen an die Schnittstelle zum Bordnetz"), "AnforderungenAnDie");
}

#[test]
fn docdir_view_and_rendered_objects() {
    let base = fixture("view");
    let diagram = base.join("Spec/10_Intr/10_Txt");
    fs::remove_file(diagram.join("text.md")).unwrap();
    fs::write(diagram.join("object.dot"), "digraph { a -> b }\n").unwrap();
    fs::write(base.join("flake.nix"), "{ }
").unwrap();
    // HTML export of an earlier build with a rendered diagram of fragment 3.
    let out = base.join(".vdd/build/Spec-html");
    fs::create_dir_all(out.join("img")).unwrap();
    fs::write(out.join("Spec.html"), format!("<html><head></head><body><div id=\"{}\"><img src=\"img/d%201.svg\"></div></body></html>", u(3))).unwrap();
    fs::write(out.join("img/d 1.svg"), "<svg/>").unwrap();
    let (h, _) = host(&base);
    let mut s = Server::new(h, base.join("media"), "secret".into());
    let _listener = s.bind(0).unwrap();
    let hostname = format!("127.0.0.1:{}", s.port);
    let sid = s.host.lock().unwrap().new_session(&base.join("Spec"), None).unwrap();

    let out = s.host.lock().unwrap().handle(&sid, &json!({ "type": "ready" }));
    let bo = of_type(&out, "buildOutput").unwrap();
    assert_eq!(bo["available"], true);
    let obj = bo["objects"][u(3)].as_str().unwrap().to_string();
    assert!(obj.starts_with("/docdir/secret/0/img/d%201.svg"), "{obj}");
    assert_eq!(bo["outdated"], json!([]), "drawn after the last change");
    // Sources newer than the start of the build are outdated.
    fs::write(base.join(".vdd/build/Spec-html.time"), "1000\n").unwrap();
    let bo = s.host.lock().unwrap().handle(&sid, &json!({ "type": "ready" }));
    let bo = of_type(&bo, "buildOutput").unwrap();
    assert_eq!(bo["time"], 1000);
    assert_eq!(bo["outdated"], json!([u(3)]));
    // Served with the token in the path, sandboxed; not without it or outside.
    let r = s.respond(&request("GET", &obj, &[("host", &hostname)], ""));
    assert_eq!((r.status, String::from_utf8(r.body).unwrap().as_str()), (200, "<svg/>"));
    assert!(r.headers.iter().any(|(k, v)| k == "Content-Security-Policy" && v.starts_with("sandbox")));
    assert_eq!(s.respond(&request("GET", "/docdir/wrong/0/Spec.html", &[("host", &hostname)], "")).status, 403);
    assert_eq!(s.respond(&request("GET", "/docdir/secret/0/../../flake.nix", &[("host", &hostname)], "")).status, 404);

    // DocDir view at a fragment: new window on the export.
    let out = s.host.lock().unwrap().handle(&sid, &json!({ "type": "showDocDir", "urn": u(3) }));
    let nav = of_type(&out, "navigate").unwrap();
    assert_eq!(nav["url"], format!("/docdir/secret/0/Spec.html#{}", u(3)));
    assert_eq!(nav["newWindow"], true);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn imports_are_set_up_with_secrets_outside_the_settings() {
    let base = fixture("imports");
    let mut settings = Settings::load(&base.join(".config"));
    settings.lang = "de".into();
    let h = Host::new(vec![base.clone()], settings, vec![]);
    let mut s = Server::new(h, base.join("media"), "secret".into());
    let _listener = s.bind(0).unwrap();
    let hostname = format!("127.0.0.1:{}", s.port);
    let cookie = format!("{}=secret", s.cookie_name());
    let ok = [("host", hostname.as_str()), ("cookie", cookie.as_str())];
    let page = |s: &Server, p: &str| String::from_utf8(s.respond(&request("GET", p, &ok, "")).body).unwrap();

    // Without a collection: refused with a hint.
    let form = "kind=jira&name=Tickets&url=https%3A%2F%2Fjira.example.org%2F&jql=project+%3D+ABC&auth=password&user=anna&secret=Geheim%21&storage=local";
    s.respond(&request("POST", "/import-setup", &ok, form));
    let p = page(&s, "/imports");
    assert!(p.contains("Collection") && p.contains("class=\"notice\""), "{p}");
    assert!(p.contains("value=\"anna\""), "input kept: {p}");
    assert!(!p.contains("Geheim"), "secret never echoed");

    // In a new collection: frame, connection in the settings, secret in the store.
    let form_c = format!("name=Sammlung&base={}", vdd_app::server::url_encode(&base.to_string_lossy()));
    s.respond(&request("POST", "/new-collection", &ok, &form_c));
    let coll = base.join("Sammlung");
    // Without Windows the OS secret store (Secret Service) needs a desktop session.
    #[cfg(not(windows))]
    let form = form.replace("&secret=Geheim%21", "");
    let form = format!("root={}&{form}", vdd_app::server::url_encode(&coll.to_string_lossy()));
    s.respond(&request("POST", "/import-setup", &ok, &form));
    let p = page(&s, "/imports");
    assert!(p.contains("Import Tickets eingerichtet") && p.contains("https://jira.example.org – project = ABC"), "{p}");
    let settings = fs::read_to_string(base.join(".config/settings.json")).unwrap();
    assert!(settings.contains("\"jql\": \"project = ABC\"") && !settings.contains("Geheim"), "{settings}");
    assert!(fs::read_to_string(coll.join("flake.nix")).unwrap().contains("jira-Tickets"));
    #[cfg(windows)]
    {
        assert!(p.contains("Zugangsdaten gespeichert"), "{p}");
        let stored = fs::read_to_string(base.join(".config/secrets/import.Tickets.dpapi")).unwrap();
        assert!(!stored.contains("Geheim"));
        assert_eq!(s.host.lock().unwrap().secrets.get("import.Tickets").as_deref(), Some("Geheim!"));
    }
    // Changing the connection keeps the frame; forgetting deletes the secret.
    let edit = page(&s, "/imports?edit=Tickets");
    assert!(edit.contains("Verbindung von Tickets") && edit.contains("readonly"), "{edit}");
    s.respond(&request("POST", "/import-setup", &ok, "kind=jira&name=Tickets&url=https%3A%2F%2Fjira.example.org&jql=project+%3D+XYZ&auth=password&user=anna"));
    assert!(page(&s, "/imports").contains("project = XYZ"));
    s.respond(&request("POST", "/import-forget?alias=Tickets", &ok, ""));
    #[cfg(windows)]
    assert!(page(&s, "/imports").contains("Zugangsdaten fehlen"));
    // Without credentials the import does not start.
    s.respond(&request("POST", "/import-run?alias=Tickets", &ok, ""));
    assert!(page(&s, "/imports").contains("fehlen Passwort oder Token"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn source_editor_works_on_unsaved_text() {
    let base = fixture("source");
    let doc = base.join("Spec");
    // A requirement-like fragment linked from a source file (TRC-006).
    fs::write(doc.join("10_Intr/10_Txt/text.md"), format!("Siehe [Einleitung](dd:{}).\n", u(2))).unwrap();
    fs::create_dir_all(base.join("src")).unwrap();
    fs::write(base.join("src/main.rs"), format!("// dd:{}?rel=implement\r\nfn main() {{}}\r\n", u(3))).unwrap();
    let (mut h, _) = host(&base);
    let sid = h.new_session(&doc, None).unwrap();
    let txt = doc.join("10_Intr/10_Txt/text.md");

    // "Open source" of the visual editor opens the own source editor.
    let out = h.handle(&sid, &json!({ "type": "openFile", "dir": doc.join("10_Intr/10_Txt"), "file": "text.md", "line": 0 }));
    let nav = of_type(&out, "navigate").unwrap();
    assert!(nav["url"].as_str().unwrap().starts_with("/source?path=") && nav["newWindow"] == true, "{nav}");

    let load = h.source_request(&json!({ "op": "load", "path": txt })).unwrap();
    assert_eq!(load["file"], "text.md");
    assert_eq!(load["siblings"], json!(["text.md", "name.txt"]));
    assert!(load["visual"].as_str().unwrap().starts_with("/edit?doc="));
    // Display name behind the link (inlay hint).
    assert!(load["analysis"]["hints"].as_array().unwrap().iter().any(|x| x["label"].as_str().unwrap().contains("Einleitung")), "{load}");
    // Unsaved text with a broken link: diagnostic, file unchanged.
    let broken = format!("Siehe [x](dd:{}).\n", u(99));
    let a = h.source_request(&json!({ "op": "analyze", "path": txt, "text": broken })).unwrap();
    assert!(!a["diagnostics"].as_array().unwrap().is_empty(), "{a}");
    assert!(fs::read_to_string(&txt).unwrap().contains(&u(2)));
    // Completion and definition.
    let c = h.source_request(&json!({ "op": "complete", "path": txt, "text": "dd:", "line": 0, "character": 3 })).unwrap();
    assert!(c.as_array().unwrap().iter().any(|i| i["label"].as_str().unwrap().contains("Einleitung")), "{c}");
    let d = h.source_request(&json!({ "op": "definition", "path": txt, "text": format!("dd:{}\n", u(2)), "line": 0, "character": 5 })).unwrap();
    assert!(d["visual"].as_str().unwrap().contains("focus="), "{d}");
    // Saving: fragment files with LF; source files keep CRLF.
    h.source_request(&json!({ "op": "save", "path": txt, "text": "Neu.\n" })).unwrap();
    assert_eq!(fs::read_to_string(&txt).unwrap(), "Neu.\n");
    let rs = base.join("src/main.rs");
    let l = h.source_request(&json!({ "op": "load", "path": rs })).unwrap();
    assert_eq!(l["crlf"].as_bool(), Some(true));
    assert!(l["analysis"]["hints"].as_array().unwrap().iter().any(|x| x["label"].as_str().unwrap().contains("Erster Absatz") || x["label"].as_str().unwrap().contains("Txt")), "{l}");
    h.source_request(&json!({ "op": "save", "path": rs, "text": "fn main() {}\n", "crlf": true })).unwrap();
    assert_eq!(fs::read_to_string(&rs).unwrap(), "fn main() {}\r\n");
    // Nothing outside the workspace.
    let outside = std::env::temp_dir().join(format!("vdd-app-src-outside-{}.txt", std::process::id()));
    fs::write(&outside, "x").unwrap();
    assert!(h.source_request(&json!({ "op": "load", "path": outside })).is_err());
    assert!(h.source_request(&json!({ "op": "save", "path": outside, "text": "y" })).is_err());
    assert_eq!(fs::read_to_string(&outside).unwrap(), "x");
    let _ = fs::remove_file(&outside);
    let _ = fs::remove_dir_all(&base);
}

/// The Tauri window gets the switches of the browser window plus Tauri's
/// own WebView2 defaults, in one `--disable-features` (ENV-008).
#[test]
fn webview2_args_merge_quiet_switches() {
    let a = vdd_app::os::webview2_args();
    assert_eq!(a.matches("--disable-features=").count(), 1, "{a}");
    for s in ["--disable-background-networking", "--disable-component-update", "--no-pings", "msSmartScreenProtection", "msWebOOUI", "Translate", "AutofillServerCommunication"] {
        assert!(a.contains(s), "{s} missing in {a}");
    }
}

/// Create dialog in the app (STR-015): personal configuration folders from
/// the settings (SCH-008) reach the server; the requests are whitelisted.
#[test]
fn create_dialog_with_personal_types() {
    let base = fixture("types");
    let personal = base.join("Eigene");
    fs::create_dir_all(personal.join("types/Notiz")).unwrap();
    fs::write(personal.join("types/Notiz/type.json"), "{\"name\": \"Notiz\", \"kind\": \"text\"}\n").unwrap();
    let mut settings = Settings::load(&base.join(".config"));
    settings.lang = "de".into();
    settings.config_dirs = vec![PathBuf::from("Eigene")];
    let mut h = Host::new(vec![base.to_path_buf()], settings, vec![]);
    let doc = base.join("Spec");
    let sid = h.new_session(&doc.join("10_Intr"), Some(doc.join("10_Intr"))).expect("session");
    let out = h.handle(&sid, &json!({ "type": "rpc", "id": 1, "method": "vdd/newFragmentForm", "params": { "dir": doc.join("10_Intr/10_Txt"), "placement": "after" } }));
    let form = &of_type(&out, "response").unwrap()["result"];
    assert_eq!(form["types"][0]["name"], "Notiz", "{form}");
    assert_eq!(form["types"][0]["origin"], "personal");
    let out = h.handle(&sid, &json!({ "type": "rpc", "id": 2, "method": "vdd/planSaveType", "params": { "dir": doc.join("10_Intr"), "name": "Einleitung" } }));
    let plan = &of_type(&out, "response").unwrap()["result"];
    assert!(plan["creates"].as_array().unwrap().iter().any(|c| c["path"].as_str().unwrap().replace('\\', "/").ends_with(".vdd/types/Einleitung/type.json")), "{plan}");
}

/// PLT-009: the chosen mode is saved and in every page; unknown values follow the system.
#[test]
fn light_and_dark_mode() {
    let base = fixture("theme");
    let (h, _) = host(&base);
    let mut s = Server::new(h, base.join("media"), "secret".into());
    let _listener = s.bind(0).unwrap();
    let hostname = format!("127.0.0.1:{}", s.port);
    let cookie = format!("{}=secret", s.cookie_name());
    let auth = [("host", hostname.as_str()), ("cookie", cookie.as_str())];
    let source = format!("/source?path={}", vdd_app::server::url_encode(&base.join("Spec/text.md").to_string_lossy()));
    let edit = format!("/edit?doc={}", vdd_app::server::url_encode(&base.join("Spec").to_string_lossy()));
    let log = edit.replace("/edit", "/build-log");
    let pages = || ["/", "/imports", source.as_str(), edit.as_str(), log.as_str()].map(|p| String::from_utf8(s.respond(&request("GET", p, &auth, "")).body).unwrap());
    let set = |theme: &str| s.respond(&request("POST", "/theme", &auth, &json!({ "theme": theme }).to_string())).status;

    for p in pages() {
        assert!(p.contains("<html lang=\"de\">") && p.contains("prefers-color-scheme: dark") && p.contains("/theme.js"), "{p}");
        // The switch is on every page.
        assert!(p.contains("data-mode=\"dark\" aria-pressed=\"false\"") && p.contains("data-mode=\"system\" aria-pressed=\"true\""), "{p}");
    }
    assert_eq!(set("dark"), 200);
    assert_eq!(Settings::load(&base.join(".config")).theme, "dark");
    for p in pages() {
        assert!(p.contains("<html lang=\"de\" data-theme=\"dark\">") && p.contains("data-mode=\"dark\" aria-pressed=\"true\""), "{p}");
    }
    assert_eq!(set("bunt"), 200);
    assert_eq!(Settings::load(&base.join(".config")).theme, "system");
    // Only the app's own window may change it.
    assert_eq!(s.respond(&request("POST", "/theme", &[("host", &hostname)], "{}")).status, 403);
    let _ = fs::remove_dir_all(&base);
}

/// The layout of the areas around the text survives a restart and holds for
/// every document (EDT-024).
#[test]
fn layout_survives_a_restart() {
    let base = fixture("layout");
    let ready = |h: &mut Host| {
        let sid = h.new_session(&base.join("Spec"), None).expect("session");
        let out = h.handle(&sid, &json!({ "type": "ready" }));
        (sid, of_type(&out, "load").expect("load")["layout"].clone())
    };
    let (mut h, _) = host(&base);
    let (sid, first) = ready(&mut h);
    assert!(first.is_null(), "default layout: {first}");
    let layout = json!({ "version": 1, "docks": { "left": [], "right": ["meta"], "bottom": ["outline"] }, "infoOff": true });
    h.handle(&sid, &json!({ "type": "layout", "layout": layout }));
    h.handle(&sid, &json!({ "type": "layout", "layout": "broken" }));
    drop(h);

    let (mut h, _) = host(&base);
    assert_eq!(ready(&mut h).1, layout);
}

/// The build settings of the app decide about the DocDir (CHK-005): the model
/// names the formats it does not draw and marks the diagram.
#[test]
fn build_settings_choose_the_docdir() {
    let base = fixture("docdir");
    let o = vdd_core::objects::OBJECT_TYPES.iter().find(|o| o.since.is_some()).unwrap();
    let doc = base.join("Spec");
    frag(&doc.join("10_Intr/20_Img"), 4, &[(&format!("object.{}", o.ext), o.template)]);
    fs::write(base.join("flake.nix"), "{}").unwrap();
    let mut settings = Settings::load(&base.join(".config"));
    settings.lang = "de".into();
    settings.build.backend = "docker".into();
    settings.build.docker_image = "ghcr.io/sandroro/docdir:v1.1.0".into();
    let mut h = Host::new(vec![base.to_path_buf()], settings, vec![]);
    let load = |h: &mut Host| {
        let sid = h.new_session(&doc, None).expect("session");
        let out = h.handle(&sid, &json!({ "type": "ready" }));
        of_type(&out, "load").expect("load")["model"].clone()
    };
    let m = load(&mut h);
    let marked = |m: &Value| m["fragments"].as_array().unwrap().iter().filter(|f| !f["docdirProblem"].is_null()).cloned().collect::<Vec<_>>();
    assert!(m["docdirLacks"][o.ext].as_str().unwrap().contains("DocDir 1.1.0"), "{}", m["docdirLacks"]);
    assert_eq!(m["docdirLacks"].as_object().unwrap().len(), 1);
    assert_eq!(marked(&m).len(), 1);
    assert_eq!(marked(&m)[0]["docdirProblem"]["severity"], "warning");
    h.settings.build.docker_image = "ghcr.io/sandroro/docdir:v1.2.0".into();
    h.open_folder(base.clone());
    let m = load(&mut h);
    assert!(m["docdirLacks"].as_object().unwrap().is_empty() && marked(&m).is_empty());
    let _ = fs::remove_dir_all(&base);
}
