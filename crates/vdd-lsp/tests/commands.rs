//! Structure commands for Vim/Neovim (PLT-003): code actions, executeCommand
//! and workspace/applyEdit over the LSP protocol, with a test client that
//! executes the workspace edits like an editor.

use std::fs;
use std::path::{Path, PathBuf};

use lsp_server::{Connection, Message, Notification, Request, RequestId, Response};
use lsp_types as lsp;
use lsp_types::Url;
use vdd_lsp::State;

const A: &str = "urn:uuid:0d3a6c1e-1111-4a8e-9a0b-000000000001";
const B: &str = "urn:uuid:0d3a6c1e-2222-4a8e-9a0b-000000000002";
const C: &str = "urn:uuid:0d3a6c1e-3333-4a8e-9a0b-000000000003";

/// Document with sections A, B, C; C links to B.
fn temp_doc(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("vdd-lsp-cmd-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let root = base.join("Doc");
    for (dir, urn, text) in [
        ("10_A", A, "# Alpha\n\nErster Absatz.\n\nZweiter Absatz.\n"),
        ("20_B", B, "# Beta\n"),
        ("30_C", C, "# Gamma\n\nSiehe [Beta](dd:urn:uuid:0d3a6c1e-2222-4a8e-9a0b-000000000002).\n"),
    ] {
        fs::create_dir_all(root.join(dir)).unwrap();
        fs::write(root.join(dir).join("name.txt"), format!("{urn}\n")).unwrap();
        fs::write(root.join(dir).join("text.md"), text).unwrap();
    }
    fs::write(root.join("name.txt"), "urn:uuid:0d3a6c1e-0000-4a8e-9a0b-000000000000\n").unwrap();
    fs::write(root.join("type.txt"), "article\n").unwrap();
    fs::write(root.join("text.md"), "# Dokument\n").unwrap();
    base
}

/// URNs of the subfragment directories in name order.
fn order(root: &Path) -> Vec<String> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(root).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    dirs.iter().filter_map(|d| fs::read_to_string(d.join("name.txt")).ok()).map(|s| s.trim().to_string()).collect()
}

fn dir_of(root: &Path, urn: &str) -> PathBuf {
    fs::read_dir(root)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|d| fs::read_to_string(d.join("name.txt")).map(|s| s.trim() == urn).unwrap_or(false))
        .unwrap_or_else(|| panic!("{urn} not found"))
}

fn titles(actions: &[lsp::CodeActionOrCommand]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|a| match a {
            lsp::CodeActionOrCommand::CodeAction(a) => a.command.as_ref().map(|c| c.command.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn code_actions_offer_the_possible_operations() {
    let base = temp_doc("actions");
    let root = base.join("Doc");
    let mut state = State::new(vec![base.clone()], "de");
    state.structure_commands = true;

    // First section: no "up"/"indent"; split only from a line with text before it.
    let a = root.join("10_A/text.md");
    assert_eq!(titles(&state.structure_actions(&a, 0)), ["vdd.moveDown", "vdd.merge", "vdd.delete"]);
    assert_eq!(titles(&state.structure_actions(&a, 4)), ["vdd.moveDown", "vdd.split", "vdd.merge", "vdd.delete"]);

    // B has incoming links: two delete variants.
    let b = state.structure_actions(&root.join("20_B/name.txt"), 0);
    assert_eq!(titles(&b), ["vdd.moveUp", "vdd.moveDown", "vdd.indent", "vdd.merge", "vdd.delete", "vdd.delete"]);
    let lsp::CodeActionOrCommand::CodeAction(del) = &b[4] else { panic!() };
    assert!(del.title.contains("1 Links darauf entfernen"), "{}", del.title);

    // The document root has no structure actions besides those of its children.
    assert!(titles(&state.structure_actions(&root.join("text.md"), 0)).is_empty());

    // Plans: delete with links needs a decision; the message names the options.
    let args = |v: serde_json::Value| serde_json::from_value::<vdd_lsp::commands::CommandArgs>(v).unwrap();
    let b_uri = Url::from_file_path(root.join("20_B")).unwrap();
    let err = state.plan_command("vdd.delete", &args(serde_json::json!({ "uri": b_uri }))).unwrap_err();
    assert!(err.contains("remove") && err.contains("break"), "{err}");
    let plan = state.plan_command("vdd.delete", &args(serde_json::json!({ "uri": b_uri, "links": "remove" }))).unwrap();
    assert_eq!(plan.deletes, [root.join("20_B")]);
    let edit = state.plan_to_edit(&plan).unwrap();
    let Some(lsp::DocumentChanges::Operations(ops)) = edit.document_changes else { panic!() };
    assert!(matches!(&ops[0], lsp::DocumentChangeOperation::Edit(e) if e.text_document.uri.path().ends_with("30_C/text.md")));
    assert!(ops.iter().any(|o| matches!(o, lsp::DocumentChangeOperation::Op(lsp::ResourceOp::Delete(_)))));

    // Section titles are required; imported documents are refused elsewhere.
    let err = state.plan_command("vdd.insertSection", &args(serde_json::json!({ "uri": b_uri }))).unwrap_err();
    assert!(err.contains("Titel"), "{err}");
    let _ = fs::remove_dir_all(&base);
}

// ------------------------------------------------------------- protocol

/// Executes a workspace edit like an editor (text edits on the original text).
fn apply(edit: &lsp::WorkspaceEdit) {
    let Some(lsp::DocumentChanges::Operations(ops)) = &edit.document_changes else { panic!("documentChanges expected") };
    for op in ops {
        match op {
            lsp::DocumentChangeOperation::Edit(e) => {
                let path = e.text_document.uri.to_file_path().unwrap();
                let text = fs::read_to_string(&path).unwrap_or_default();
                let offset = |p: lsp::Position| -> usize {
                    let mut off = 0;
                    for (i, line) in text.split('\n').enumerate() {
                        if i as u32 == p.line {
                            return off + line.chars().take(p.character as usize).map(char::len_utf8).sum::<usize>();
                        }
                        off += line.len() + 1;
                    }
                    text.len()
                };
                let mut edits: Vec<(usize, usize, String)> = e
                    .edits
                    .iter()
                    .map(|x| match x {
                        lsp::OneOf::Left(t) => (offset(t.range.start), offset(t.range.end), t.new_text.clone()),
                        lsp::OneOf::Right(t) => (offset(t.text_edit.range.start), offset(t.text_edit.range.end), t.text_edit.new_text.clone()),
                    })
                    .collect();
                edits.sort_by_key(|e| std::cmp::Reverse(e.0));
                let mut out = text.clone();
                for (s, e, t) in edits {
                    out.replace_range(s..e, &t);
                }
                fs::write(&path, out).unwrap();
            }
            lsp::DocumentChangeOperation::Op(lsp::ResourceOp::Create(c)) => {
                let path = c.uri.to_file_path().unwrap();
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                if !path.exists() {
                    fs::write(&path, "").unwrap();
                }
            }
            lsp::DocumentChangeOperation::Op(lsp::ResourceOp::Rename(r)) => {
                let to = r.new_uri.to_file_path().unwrap();
                fs::create_dir_all(to.parent().unwrap()).unwrap();
                fs::rename(r.old_uri.to_file_path().unwrap(), to).unwrap();
            }
            lsp::DocumentChangeOperation::Op(lsp::ResourceOp::Delete(d)) => {
                let path = d.uri.to_file_path().unwrap();
                if path.is_dir() {
                    fs::remove_dir_all(path).unwrap();
                } else {
                    let _ = fs::remove_file(path);
                }
            }
        }
    }
}

struct Client {
    conn: Connection,
    next: i32,
    /// Server requests received while waiting for a response.
    queued: std::cell::RefCell<std::collections::VecDeque<Request>>,
}

impl Client {
    fn request(&mut self, method: &str, params: serde_json::Value) -> Response {
        self.next += 1;
        let id = RequestId::from(self.next);
        self.conn.sender.send(Message::Request(Request { id: id.clone(), method: method.into(), params })).unwrap();
        loop {
            match self.conn.receiver.recv().unwrap() {
                Message::Response(r) if r.id == id => return r,
                Message::Request(r) => self.queued.borrow_mut().push_back(r),
                _ => continue,
            }
        }
    }

    /// Next server request with the given method (other messages are skipped).
    fn server_request(&self, method: &str) -> Request {
        let pos = self.queued.borrow().iter().position(|r| r.method == method);
        if let Some(i) = pos {
            return self.queued.borrow_mut().remove(i).unwrap();
        }
        loop {
            match self.conn.receiver.recv_timeout(std::time::Duration::from_secs(20)).expect("server request") {
                Message::Request(r) if r.method == method => return r,
                _ => continue,
            }
        }
    }

    fn reply(&self, id: RequestId, result: serde_json::Value) {
        self.conn.sender.send(Message::Response(Response::new_ok(id, result))).unwrap();
    }

    fn notify(&self, method: &str, params: serde_json::Value) {
        self.conn.sender.send(Message::Notification(Notification::new(method.into(), params))).unwrap();
    }
}

fn start(base: &Path, capabilities: serde_json::Value) -> (Client, std::thread::JoinHandle<Result<(), String>>) {
    let (server, conn) = Connection::memory();
    let handle = std::thread::spawn(move || vdd_lsp::run(&server).map_err(|e| e.to_string()));
    let mut client = Client { conn, next: 0, queued: Default::default() };
    let root = Url::from_file_path(base).unwrap();
    let init = client.request(
        "initialize",
        serde_json::json!({ "capabilities": capabilities, "workspaceFolders": [{ "uri": root, "name": "t" }], "locale": "de" }),
    );
    let caps = &init.result.unwrap()["capabilities"];
    assert!(caps["executeCommandProvider"]["commands"].as_array().unwrap().iter().any(|c| c == "vdd.moveUp"));
    client.notify("initialized", serde_json::json!({}));
    (client, handle)
}

fn stop(mut client: Client, handle: std::thread::JoinHandle<Result<(), String>>) {
    client.request("shutdown", serde_json::Value::Null);
    client.notify("exit", serde_json::Value::Null);
    handle.join().unwrap().unwrap();
}

fn neovim_capabilities() -> serde_json::Value {
    serde_json::json!({
        "workspace": {
            "applyEdit": true,
            "workspaceEdit": { "documentChanges": true, "resourceOperations": ["create", "rename", "delete"] },
        },
        "window": { "showDocument": { "support": true } },
    })
}

#[test]
fn commands_run_over_the_protocol() {
    let base = temp_doc("protocol");
    let root = base.join("Doc");
    let (mut client, handle) = start(&base, neovim_capabilities());

    // Code actions over the protocol: refactor actions with commands.
    let a_text = Url::from_file_path(root.join("10_A/text.md")).unwrap();
    let r = client.request(
        "textDocument/codeAction",
        serde_json::json!({
            "textDocument": { "uri": a_text },
            "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 0 } },
            "context": { "diagnostics": [] },
        }),
    );
    let actions = r.result.unwrap();
    assert!(actions.as_array().unwrap().iter().any(|a| a["command"]["command"] == "vdd.moveDown"), "{actions}");

    // Move A down: the server asks the client to apply the plan.
    let r = client.request("workspace/executeCommand", serde_json::json!({ "command": "vdd.moveDown", "arguments": [{ "uri": a_text }] }));
    assert!(r.error.is_none(), "{:?}", r.error);
    let req = client.server_request("workspace/applyEdit");
    let p: lsp::ApplyWorkspaceEditParams = serde_json::from_value(req.params).unwrap();
    apply(&p.edit);
    client.reply(req.id, serde_json::json!({ "applied": true }));
    assert_eq!(order(&root), [B, A, C]);
    // Then it opens the moved fragment.
    let show = client.server_request("window/showDocument");
    assert!(show.params["uri"].as_str().unwrap().ends_with("/text.md"), "{}", show.params);
    client.reply(show.id, serde_json::json!({ "success": true }));

    // New section after B, from the reloaded workspace.
    let b = Url::from_file_path(dir_of(&root, B).join("text.md")).unwrap();
    let r = client.request(
        "workspace/executeCommand",
        serde_json::json!({ "command": "vdd.insertSection", "arguments": [{ "uri": b, "title": "Neuer Teil" }] }),
    );
    assert!(r.error.is_none(), "{:?}", r.error);
    let req = client.server_request("workspace/applyEdit");
    let p: lsp::ApplyWorkspaceEditParams = serde_json::from_value(req.params).unwrap();
    apply(&p.edit);
    client.reply(req.id, serde_json::json!({ "applied": true }));
    let urns = order(&root);
    assert_eq!(urns.len(), 4);
    assert_eq!((urns[0].as_str(), urns[2].as_str(), urns[3].as_str()), (B, A, C));
    let new_dir = dir_of(&root, &urns[1]);
    assert_eq!(fs::read_to_string(new_dir.join("text.md")).unwrap(), "# Neuer Teil\n");
    let show = client.server_request("window/showDocument");
    client.reply(show.id, serde_json::json!({ "success": true }));

    // Delete B and remove the link in C (text stays).
    let r = client.request(
        "workspace/executeCommand",
        serde_json::json!({ "command": "vdd.delete", "arguments": [{ "uri": b, "links": "remove" }] }),
    );
    assert!(r.error.is_none(), "{:?}", r.error);
    let req = client.server_request("workspace/applyEdit");
    let p: lsp::ApplyWorkspaceEditParams = serde_json::from_value(req.params).unwrap();
    apply(&p.edit);
    client.reply(req.id, serde_json::json!({ "applied": true }));
    assert!(!order(&root).contains(&B.to_string()));
    let c_text = fs::read_to_string(dir_of(&root, C).join("text.md")).unwrap();
    assert!(c_text.contains("Siehe Beta.") && !c_text.contains("dd:"), "{c_text}");

    // Errors come back as error responses with a message for the user.
    let a_now = Url::from_file_path(dir_of(&root, A)).unwrap();
    let r = client.request("workspace/executeCommand", serde_json::json!({ "command": "vdd.outdent", "arguments": [{ "uri": a_now }] }));
    let msg = r.error.expect("outdent of a top-level section fails").message;
    assert!(msg.contains("obersten Ebene"), "{msg}");
    stop(client, handle);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn clients_without_resource_operations_get_a_clear_message() {
    let base = temp_doc("noops");
    let root = base.join("Doc");
    let caps = serde_json::json!({ "workspace": { "applyEdit": true, "workspaceEdit": { "documentChanges": true } } });
    let (mut client, handle) = start(&base, caps);
    let a = Url::from_file_path(root.join("10_A/text.md")).unwrap();
    let r = client.request("workspace/executeCommand", serde_json::json!({ "command": "vdd.moveDown", "arguments": [{ "uri": a }] }));
    let msg = r.error.expect("refused").message;
    assert!(msg.contains("resourceOperations"), "{msg}");
    assert_eq!(order(&root), [A, B, C], "nothing changed");
    stop(client, handle);
    let _ = fs::remove_dir_all(&base);
}

/// Changed build settings are checked at once (CHK-005).
#[test]
fn docdir_settings_apply_without_restart() {
    let base = std::env::temp_dir().join(format!("vdd-lsp-docdir-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let o = vdd_core::objects::OBJECT_TYPES.iter().find(|o| o.since.is_some()).unwrap();
    for (dir, n, file, text) in [("Spec", 1, "text.md".to_string(), "# Spec\n"), ("Spec/10_Img", 2, format!("object.{}", o.ext), o.template)] {
        std::fs::create_dir_all(base.join(dir)).unwrap();
        std::fs::write(base.join(dir).join("name.txt"), format!("urn:uuid:00000000-0000-4000-8000-{n:012}")).unwrap();
        std::fs::write(base.join(dir).join(file), text).unwrap();
    }
    std::fs::write(base.join("Spec/type.txt"), "article").unwrap();
    let (mut client, handle) = start(&base, neovim_capabilities());
    let uri = Url::from_file_path(base.join("Spec")).unwrap();
    let lacks = |client: &mut Client, docdir: &str| {
        client.notify("vdd/docdirSettings", serde_json::json!({ "docdir": docdir }));
        client.request("vdd/document", serde_json::json!({ "uri": uri })).result.unwrap()["docdirLacks"].as_object().unwrap().len()
    };
    assert_eq!(lacks(&mut client, "1.1.0"), 1);
    assert_eq!(lacks(&mut client, "1.2.0"), 0);
    stop(client, handle);
    let _ = std::fs::remove_dir_all(&base);
}
