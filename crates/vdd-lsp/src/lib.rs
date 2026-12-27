//! Language server for DocDir WorkingDirs (VisualDocDir phase 1).
//!
//! Features: diagnostics (DocDir checks), hover with speaking names, go to
//! definition, references (backlinks), link completion by name and inlay
//! hints that show the speaking name after every `dd:urn:…` link.
//! Structure operations as code actions and commands for editors without the
//! visual editor (Vim/Neovim, PLT-003): see [`commands`].

mod actions;
pub mod check_req;
pub mod commands;
pub mod diff_req;
mod meta;
pub mod ops_req;
pub mod structure_ops;
pub mod code_req;
pub mod state;
pub mod trace_req;
pub mod types_req;
pub mod promote_req;
pub mod swap_req;
mod symbols;

use std::error::Error;
use std::path::PathBuf;

use lsp_server::{Connection, Message, Notification, Request, RequestId, Response};
use lsp_types as lsp;
use lsp_types::notification::{
    DidChangeTextDocument, DidChangeWatchedFiles, DidCloseTextDocument, DidOpenTextDocument, DidSaveTextDocument,
    Notification as _, PublishDiagnostics,
};
use lsp_types::request::{
    ApplyWorkspaceEdit, CodeActionRequest, Completion, ExecuteCommand, GotoDefinition, HoverRequest, InlayHintRequest,
    References, Request as _, ShowDocument, WorkspaceSymbolRequest,
};
use serde::Deserialize;

pub use state::State;
/// LSP types for hosts that call the state directly (standalone app).
pub use lsp_types;

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

/// Server-specific initialization options (`initializationOptions`).
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InitOptions {
    /// URNs that exist outside the workspace and must not be reported as unresolved.
    pub external_urns: Vec<String>,
    /// Further WorkingDirs (e.g. other repositories) used to resolve links.
    pub additional_roots: Vec<PathBuf>,
    /// `fragment.full.xml` files of a DocDir build; empty: search the folders.
    pub revision_files: Vec<PathBuf>,
    /// Directories with document templates shipped by the client (SCH-005).
    pub template_dirs: Vec<PathBuf>,
    /// Personal configuration folders with `templates/` and `types/` (SCH-008),
    /// absolute or relative to the repository root.
    pub config_dirs: Vec<PathBuf>,
    /// Search source code comments for DocDir links (TRC-006); default true.
    pub code_links: Option<bool>,
    /// File extensions of source code; default: common languages.
    pub code_extensions: Option<Vec<String>>,
    /// Structure operations as code actions and commands (PLT-003); default
    /// true. Clients with the visual editor (VS Code) switch them off.
    pub structure_commands: Option<bool>,
    /// Build settings that decide which DocDir is used (CHK-005).
    pub docdir: vdd_core::docdir::DocdirSettings,
}

/// Parameters of `vdd/document`: any file or directory inside the article.
#[derive(Debug, Deserialize)]
pub struct DocumentParams {
    pub uri: lsp::Url,
}

/// Capabilities announced to the client.
pub fn capabilities() -> lsp::ServerCapabilities {
    lsp::ServerCapabilities {
        text_document_sync: Some(lsp::TextDocumentSyncCapability::Options(lsp::TextDocumentSyncOptions {
            open_close: Some(true),
            change: Some(lsp::TextDocumentSyncKind::FULL),
            save: Some(lsp::TextDocumentSyncSaveOptions::Supported(true)),
            ..Default::default()
        })),
        hover_provider: Some(lsp::HoverProviderCapability::Simple(true)),
        definition_provider: Some(lsp::OneOf::Left(true)),
        references_provider: Some(lsp::OneOf::Left(true)),
        completion_provider: Some(lsp::CompletionOptions {
            trigger_characters: Some(vec![":".into(), "/".into()]),
            ..Default::default()
        }),
        inlay_hint_provider: Some(lsp::OneOf::Left(true)),
        workspace_symbol_provider: Some(lsp::OneOf::Left(true)),
        code_action_provider: Some(lsp::CodeActionProviderCapability::Options(lsp::CodeActionOptions {
            code_action_kinds: Some(vec![lsp::CodeActionKind::QUICKFIX]),
            ..Default::default()
        })),
        ..Default::default()
    }
}

/// Runs the server on the given connection until shutdown.
pub fn run(conn: &Connection) -> Result<()> {
    let (id, params) = conn.initialize_start()?;
    let params: lsp::InitializeParams = serde_json::from_value(params)?;
    let opts: InitOptions = params
        .initialization_options
        .clone()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    let client = commands::ClientEdits::from_capabilities(&params.capabilities);
    let structure = opts.structure_commands.unwrap_or(true);
    let mut caps = capabilities();
    if structure {
        caps.execute_command_provider = Some(lsp::ExecuteCommandOptions {
            commands: commands::COMMANDS.iter().map(|c| c.to_string()).collect(),
            ..Default::default()
        });
        caps.code_action_provider = Some(lsp::CodeActionProviderCapability::Options(lsp::CodeActionOptions {
            code_action_kinds: Some(vec![
                lsp::CodeActionKind::QUICKFIX,
                lsp::CodeActionKind::REFACTOR,
                lsp::CodeActionKind::new("refactor.move"),
                lsp::CodeActionKind::REFACTOR_EXTRACT,
                lsp::CodeActionKind::REFACTOR_INLINE,
            ]),
            ..Default::default()
        }));
    }
    conn.initialize_finish(
        id,
        serde_json::json!({
            "capabilities": caps,
            "serverInfo": { "name": "vdd-lsp", "version": env!("CARGO_PKG_VERSION") },
        }),
    )?;

    let folders = workspace_folders(&params);
    let lang = params.locale.clone().unwrap_or_else(|| "en".into());

    let mut state = State::new(folders, &lang);
    state.structure_commands = structure;
    state.set_external_urns(opts.external_urns);
    state.template_dirs = opts.template_dirs;
    state.config_dirs = opts.config_dirs;
    state.docdir = opts.docdir;
    if opts.code_links.is_some() || opts.code_extensions.is_some() {
        state.code.enabled = opts.code_links.unwrap_or(true);
        if let Some(ext) = opts.code_extensions.filter(|e| !e.is_empty()) {
            state.code.extensions = ext;
        }
        state.rescan_code();
    }
    if !opts.additional_roots.is_empty() || !opts.revision_files.is_empty() {
        state.configure(opts.additional_roots, opts.revision_files);
    }
    publish(conn, &mut state)?;

    // Workspace edits sent to the client: request id → fragment to open afterwards.
    let mut pending: std::collections::HashMap<RequestId, Option<PathBuf>> = std::collections::HashMap::new();
    let mut next_edit = 0u32;
    for msg in &conn.receiver {
        match msg {
            Message::Request(req) => {
                if conn.handle_shutdown(&req)? {
                    return Ok(());
                }
                if req.method == ExecuteCommand::METHOD {
                    let id = req.id.clone();
                    let response = match execute_command(&state, &client, req.params) {
                        Ok((edit, label, focus)) => {
                            next_edit += 1;
                            let edit_id = RequestId::from(format!("vdd-edit-{next_edit}"));
                            pending.insert(edit_id.clone(), focus);
                            let p = lsp::ApplyWorkspaceEditParams { label: Some(label), edit };
                            conn.sender
                                .send(Message::Request(Request::new(edit_id, ApplyWorkspaceEdit::METHOD.into(), p)))?;
                            Response::new_ok(id, serde_json::Value::Null)
                        }
                        Err(msg) => Response::new_err(id, lsp_server::ErrorCode::RequestFailed as i32, msg),
                    };
                    conn.sender.send(Message::Response(response))?;
                    continue;
                }
                handle_request(conn, &state, req)?;
            }
            Message::Notification(n) => {
                if handle_notification(&mut state, n)? {
                    publish(conn, &mut state)?;
                }
            }
            Message::Response(r) => {
                let Some(focus) = pending.remove(&r.id) else { continue };
                let result: Option<lsp::ApplyWorkspaceEditResponse> = r.result.and_then(|v| serde_json::from_value(v).ok());
                match result {
                    Some(res) if res.applied => {
                        state.reload();
                        publish(conn, &mut state)?;
                        if let (Some(dir), true) = (focus, client.show_document) {
                            if let Ok(uri) = lsp::Url::from_file_path(state.focus_file(&dir)) {
                                let p = lsp::ShowDocumentParams { uri, external: None, take_focus: Some(true), selection: None };
                                next_edit += 1;
                                let show = RequestId::from(format!("vdd-show-{next_edit}"));
                                conn.sender.send(Message::Request(Request::new(show, ShowDocument::METHOD.into(), p)))?;
                            }
                        }
                    }
                    other => {
                        // Partly applied edits: re-read what is on disk.
                        state.reload();
                        publish(conn, &mut state)?;
                        let reason = other.and_then(|o| o.failure_reason).or(r.error.map(|e| e.message)).unwrap_or_default();
                        let message = if state.de() {
                            format!("VisualDocDir: Änderung nicht angewendet. {reason}")
                        } else {
                            format!("VisualDocDir: change not applied. {reason}")
                        };
                        let p = lsp::ShowMessageParams { typ: lsp::MessageType::ERROR, message };
                        conn.sender
                            .send(Message::Notification(Notification::new(lsp::notification::ShowMessage::METHOD.into(), p)))?;
                    }
                }
            }
        }
    }
    Ok(())
}

/// Plans a command and converts the plan into a workspace edit (PLT-003).
fn execute_command(
    state: &State,
    client: &commands::ClientEdits,
    raw: serde_json::Value,
) -> std::result::Result<(lsp::WorkspaceEdit, String, Option<PathBuf>), String> {
    let p: lsp::ExecuteCommandParams = serde_json::from_value(raw).map_err(|e| e.to_string())?;
    if !state.structure_commands {
        return Err(format!("unsupported command: {}", p.command));
    }
    if !client.usable() {
        return Err(if state.de() {
            "Der Editor kann keine Dateien anlegen, umbenennen und löschen (workspace/applyEdit mit documentChanges und resourceOperations) – Strukturbefehle sind nicht möglich.".into()
        } else {
            "The editor cannot create, rename and delete files (workspace/applyEdit with documentChanges and resourceOperations) – structure commands are not possible.".into()
        });
    }
    let args: commands::CommandArgs = match p.arguments.into_iter().next() {
        Some(v) => serde_json::from_value(v).map_err(|e| e.to_string())?,
        None => commands::CommandArgs::default(),
    };
    let plan = state.plan_command(&p.command, &args)?;
    vdd_core::transact::check_plan(&plan).map_err(|e| state.localize_ops(e))?;
    let edit = state.plan_to_edit(&plan)?;
    Ok((edit, format!("VisualDocDir: {}", p.command), plan.focus))
}

#[allow(deprecated)] // root_uri/root_path are the fallback for old clients
fn workspace_folders(params: &lsp::InitializeParams) -> Vec<PathBuf> {
    if let Some(folders) = &params.workspace_folders {
        return folders.iter().filter_map(|f| f.uri.to_file_path().ok()).collect();
    }
    params
        .root_uri
        .as_ref()
        .and_then(|u| u.to_file_path().ok())
        .or_else(|| params.root_path.as_ref().map(PathBuf::from))
        .into_iter()
        .collect()
}

fn publish(conn: &Connection, state: &mut State) -> Result<()> {
    for p in state.diagnostics() {
        conn.sender
            .send(Message::Notification(Notification::new(PublishDiagnostics::METHOD.into(), p)))?;
    }
    Ok(())
}

fn path_of(uri: &lsp::Url) -> Option<PathBuf> {
    uri.to_file_path().ok()
}

fn params<P: serde::de::DeserializeOwned>(v: serde_json::Value) -> std::result::Result<P, Response> {
    serde_json::from_value(v).map_err(|e| {
        Response::new_err(RequestId::from(0), lsp_server::ErrorCode::InvalidParams as i32, e.to_string())
    })
}

fn handle_request(conn: &Connection, state: &State, req: Request) -> Result<()> {
    let Request { id, method, params: raw } = req;
    let result: std::result::Result<serde_json::Value, Response> = (|| {
        Ok(match method.as_str() {
            HoverRequest::METHOD => {
                let p: lsp::HoverParams = params(raw)?;
                let tdp = p.text_document_position_params;
                serde_json::json!(path_of(&tdp.text_document.uri).and_then(|path| state.hover(&path, tdp.position)))
            }
            GotoDefinition::METHOD => {
                let p: lsp::GotoDefinitionParams = params(raw)?;
                let tdp = p.text_document_position_params;
                serde_json::json!(path_of(&tdp.text_document.uri)
                    .and_then(|path| state.definition(&path, tdp.position))
                    .map(lsp::GotoDefinitionResponse::Scalar))
            }
            References::METHOD => {
                let p: lsp::ReferenceParams = params(raw)?;
                let tdp = p.text_document_position;
                serde_json::json!(path_of(&tdp.text_document.uri)
                    .map(|path| state.references(&path, tdp.position))
                    .unwrap_or_default())
            }
            Completion::METHOD => {
                let p: lsp::CompletionParams = params(raw)?;
                let tdp = p.text_document_position;
                serde_json::json!(path_of(&tdp.text_document.uri).and_then(|path| state.completion(&path, tdp.position)))
            }
            InlayHintRequest::METHOD => {
                let p: lsp::InlayHintParams = params(raw)?;
                serde_json::json!(path_of(&p.text_document.uri)
                    .map(|path| state.inlay_hints(&path))
                    .unwrap_or_default())
            }
            WorkspaceSymbolRequest::METHOD => {
                let p: lsp::WorkspaceSymbolParams = params(raw)?;
                serde_json::json!(lsp::WorkspaceSymbolResponse::Nested(state.workspace_symbols(&p.query)))
            }
            CodeActionRequest::METHOD => {
                let p: lsp::CodeActionParams = params(raw)?;
                let mut actions: Vec<lsp::CodeActionOrCommand> = Vec::new();
                if let Some(path) = path_of(&p.text_document.uri) {
                    actions.extend(state.code_actions(&path, &p.context.diagnostics).into_iter().map(lsp::CodeActionOrCommand::CodeAction));
                    if state.structure_commands {
                        actions.extend(state.structure_actions(&path, p.range.start.line));
                    }
                }
                serde_json::json!(actions)
            }
            m if m.starts_with("vdd/") => match dispatch(state, m, raw) {
                Some(Ok(v)) => v,
                Some(Err((code, msg))) => return Err(Response::new_err(RequestId::from(0), code, msg)),
                None => {
                    return Err(Response::new_err(
                        RequestId::from(0),
                        lsp_server::ErrorCode::MethodNotFound as i32,
                        format!("unsupported request: {method}"),
                    ))
                }
            },
            _ => {
                return Err(Response::new_err(
                    RequestId::from(0),
                    lsp_server::ErrorCode::MethodNotFound as i32,
                    format!("unsupported request: {method}"),
                ))
            }
        })
    })();
    let response = match result {
        Ok(v) => Response { id, result: Some(v), error: None },
        Err(e) => Response { id, result: None, error: e.error },
    };
    conn.sender.send(Message::Response(response))?;
    Ok(())
}

/// Error of [`dispatch`]: JSON-RPC error code and message for the user.
pub type DispatchError = (i32, String);

/// Answers a VisualDocDir request (`vdd/…`) – shared by the language server
/// and hosts without LSP (standalone app, PLT-004). None if the method is unknown.
pub fn dispatch(state: &State, method: &str, raw: serde_json::Value) -> Option<std::result::Result<serde_json::Value, DispatchError>> {
    fn p<P: serde::de::DeserializeOwned>(v: serde_json::Value) -> std::result::Result<P, DispatchError> {
        serde_json::from_value(v).map_err(|e| (lsp_server::ErrorCode::InvalidParams as i32, e.to_string()))
    }
    fn ok<T: serde::Serialize>(r: std::result::Result<T, String>) -> std::result::Result<serde_json::Value, DispatchError> {
        r.map(|v| serde_json::json!(v)).map_err(|e| (lsp_server::ErrorCode::InvalidRequest as i32, e))
    }
    let result = (|| {
        Ok(Some(match method {
            "vdd/articles" => serde_json::json!(state.articles()),
            "vdd/planInsert" => ok(state.plan_insert(&p(raw)?))?,
            "vdd/planMove" => ok(state.plan_move(&p(raw)?))?,
            "vdd/planWidenIds" => ok(state.plan_widen_ids(&p(raw)?))?,
            "vdd/deleteImpact" => ok(state.delete_impact(&p(raw)?))?,
            "vdd/planDelete" => ok(state.plan_delete(&p(raw)?))?,
            "vdd/planCopy" => ok(state.plan_copy(&p(raw)?))?,
            "vdd/planSplit" => ok(state.plan_split(&p(raw)?))?,
            "vdd/mergeImpact" => ok(state.merge_impact(&p(raw)?))?,
            "vdd/planMerge" => ok(state.plan_merge(&p(raw)?))?,
            "vdd/metaForm" => ok(state.meta_form(&p(raw)?))?,
            "vdd/planMeta" => ok(state.plan_meta(&p(raw)?))?,
            "vdd/planRelations" => ok(state.plan_relations(&p(raw)?))?,
            "vdd/planAnnotation" => ok(state.plan_annotation(&p(raw)?))?,
            "vdd/planRepairText" => ok(state.plan_table_list(&p(raw)?, ops_req::Convert::RepairText))?,
            "vdd/planSplitTable" => ok(state.plan_table_list(&p(raw)?, ops_req::Convert::SplitTable))?,
            "vdd/planJoinTable" => ok(state.plan_table_list(&p(raw)?, ops_req::Convert::JoinTable))?,
            "vdd/planSplitList" => ok(state.plan_table_list(&p(raw)?, ops_req::Convert::SplitList))?,
            "vdd/planJoinList" => ok(state.plan_table_list(&p(raw)?, ops_req::Convert::JoinList))?,
            "vdd/templates" => serde_json::json!(state.templates()),
            "vdd/planFromTemplate" => ok(state.plan_from_template(&p(raw)?))?,
            "vdd/planNewCollection" => ok(state.plan_new_collection(&p(raw)?))?,
            "vdd/registration" => ok(state.registration(&p(raw)?))?,
            "vdd/planRegisterDocument" => ok(state.plan_register_document(&p(raw)?))?,
            "vdd/planSaveTemplate" => ok(state.plan_save_template(&p(raw)?))?,
            "vdd/swapImpact" => ok(state.swap_impact(&p(raw)?))?,
            "vdd/planSwapIds" => ok(state.plan_swap_ids(&p(raw)?))?,
            "vdd/promoteInfo" => ok(state.promote_info(&p(raw)?))?,
            "vdd/planPromote" => ok(state.plan_promote(&p(raw)?))?,
            "vdd/newFragmentForm" => ok(state.new_fragment_form(&p(raw)?))?,
            "vdd/planSaveType" => ok(state.plan_save_type(&p(raw)?))?,
            "vdd/planImport" => ok(state.plan_import(&p(raw)?))?,
            "vdd/planRestyle" => ok(state.plan_restyle(&p(raw)?))?,
            "vdd/traceGraph" => ok(state.trace_graph(&p(raw)?))?,
            "vdd/traceMatrix" => ok(state.trace_matrix(&p(raw)?))?,
            "vdd/traceCoverage" => ok(state.trace_coverage(&p(raw)?))?,
            "vdd/traceImpact" => ok(state.trace_impact(&p(raw)?))?,
            "vdd/traceFacets" => serde_json::json!(state.trace_facets()),
            "vdd/planConfirmRelation" => ok(state.plan_confirm_relation(&p(raw)?))?,
            "vdd/tracePlantuml" => ok(state.trace_plantuml(&p(raw)?))?,
            "vdd/planGraphDiagram" => ok(state.plan_graph_diagram(&p(raw)?))?,
            "vdd/planAddRelation" => ok(state.plan_add_relation(&p(raw)?))?,
            "vdd/planEditRelation" => ok(state.plan_edit_relation(&p(raw)?))?,
            "vdd/traceDiff" => ok(state.trace_diff(&p(raw)?))?,
            "vdd/planSuggestion" => ok(state.plan_suggestion(&p(raw)?))?,
            "vdd/problems" => ok(state.problems(&p(raw)?))?,
            "vdd/docDiff" => ok(state.doc_diff(&p(raw)?))?,
            "vdd/gitRefs" => ok(state.git_refs(&p(raw)?))?,
            "vdd/diffObject" => ok(state.diff_object(&p(raw)?))?,
            "vdd/imports" => serde_json::json!(state.imports()),
            // Checks a plan against the disk before the client executes it (NFR-002).
            "vdd/planWidened" => ok(vdd_core::structure::plan_widened(&p(raw)?))?,
            "vdd/checkPlan" => ok(vdd_core::transact::check_plan(&p(raw)?).map_err(|e| state.localize_ops(e)))?,
            "vdd/planDeclareSchema" => ok(state.plan_declare_schema(&p(raw)?))?,
            "vdd/relationTypes" => serde_json::json!(state.relation_types()),
            "vdd/lineageOf" => ok(state.lineage_of(&p(raw)?))?,
            "vdd/searchFragments" => {
                let q: structure_ops::SearchParams = p(raw)?;
                serde_json::json!(state.search_fragments(&q.query, q.filter.as_ref()))
            }
            "vdd/document" => {
                let q: DocumentParams = p(raw)?;
                serde_json::json!(path_of(&q.uri).and_then(|path| state.document(&path)))
            }
            _ => return Ok(None),
        }))
    })();
    result.transpose()
}

/// Handles a notification; returns whether diagnostics should be republished.
fn handle_notification(state: &mut State, n: Notification) -> Result<bool> {
    match n.method.as_str() {
        DidOpenTextDocument::METHOD => {
            let p: lsp::DidOpenTextDocumentParams = serde_json::from_value(n.params)?;
            if let Some(path) = path_of(&p.text_document.uri) {
                state.open_document(path, p.text_document.text);
            }
            Ok(true)
        }
        DidChangeTextDocument::METHOD => {
            let p: lsp::DidChangeTextDocumentParams = serde_json::from_value(n.params)?;
            if let (Some(path), Some(change)) = (path_of(&p.text_document.uri), p.content_changes.into_iter().last()) {
                state.open_document(path, change.text);
            }
            Ok(true)
        }
        DidCloseTextDocument::METHOD => {
            let p: lsp::DidCloseTextDocumentParams = serde_json::from_value(n.params)?;
            if let Some(path) = path_of(&p.text_document.uri) {
                state.close_document(&path);
            }
            Ok(true)
        }
        DidSaveTextDocument::METHOD => Ok(false), // content already known from didChange
        "vdd/buildDiagnostics" => {
            #[derive(serde::Deserialize)]
            struct P {
                items: Vec<state::BuildDiagnostic>,
            }
            let p: P = serde_json::from_value(n.params)?;
            state.build_diagnostics = p.items;
            Ok(true)
        }
        // Changed build settings: another DocDir may draw other formats (CHK-005).
        "vdd/docdirSettings" => {
            state.docdir = serde_json::from_value(n.params)?;
            Ok(true)
        }
        "vdd/reload" => {
            state.reload();
            Ok(true)
        }
        DidChangeWatchedFiles::METHOD => {
            let p: lsp::DidChangeWatchedFilesParams = serde_json::from_value(n.params)?;
            let changes: Vec<(PathBuf, bool)> = p
                .changes
                .iter()
                .filter_map(|c| Some((path_of(&c.uri)?, c.typ == lsp::FileChangeType::CHANGED)))
                .collect();
            Ok(state.files_changed(&changes))
        }
        _ => Ok(false),
    }
}
