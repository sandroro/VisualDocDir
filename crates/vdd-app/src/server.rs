//! Shell of the standalone app (PLT-004): a small HTTP server on
//! 127.0.0.1 that serves the web editor and passes its messages to the
//! [`Host`]. The window is a browser in app mode (see `os.rs`); a native
//! webview shell (Tauri) can use the same host.
//!
//! Security: only loopback; a random token (cookie, `SameSite=Strict`) is
//! required for every request; the Host header must name the loopback
//! address (no DNS rebinding); files are served only from the workspace and
//! the editor bundle, with a sandboxing CSP.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use vdd_core::proc_log::{self, Access, End};

use crate::host::{edit_url, programs_note, Host};

/// The page script: connects the editor (`window.vddHost`) with the server.
const APP_JS: &str = include_str!("app.js");

/// Style of the source editor (colours: theme.rs).
const SOURCE_CSS: &str = "
html, body { height: 100%; }
body { margin: 0; display: flex; flex-direction: column; font-family: system-ui, 'Segoe UI', sans-serif; color: var(--fg); background: var(--bg); }
.src-bar { display: flex; gap: 0.6rem; align-items: center; padding: 0.3rem 0.8rem; font-size: 0.85rem; border-bottom: 1px solid var(--border); }
.src-bar a { color: inherit; opacity: 0.8; text-decoration: none; }
.src-bar .space { flex: 1; }
#src-doc { font-weight: 600; }
#src-tabs button { background: none; border: 1px solid transparent; border-radius: 4px; padding: 0.15rem 0.5rem; color: var(--fg); cursor: pointer; font: inherit; }
#src-tabs button.on { border-color: var(--border); background: var(--line); font-weight: 600; }
#src-state { color: var(--muted); }
button { font: inherit; padding: 0.2rem 0.7rem; cursor: pointer; }
button.primary { background: var(--btn); color: #fff; border: 1px solid var(--btn); border-radius: 4px; }
.src-path { font: 0.75rem ui-monospace, Consolas, monospace; color: var(--muted); padding: 0.2rem 0.8rem; }
.src-edit { flex: 1; min-height: 0; border-top: 1px solid var(--border); }
.src-edit .cm-editor { height: 100%; color: var(--fg); background: var(--bg); }
.src-edit .cm-editor.cm-focused { outline: none; }
.src-edit .cm-scroller { font: 13px/1.5 ui-monospace, 'Cascadia Code', Consolas, monospace; font-variant-ligatures: none; tab-size: 4; }
.src-edit .cm-content { caret-color: var(--fg); }
.src-edit .cm-cursor { border-left-color: var(--fg); }
.src-edit .cm-gutters { color: var(--hint); background: var(--line); border-right: 1px solid var(--border); }
.src-edit .cm-panels, .src-edit .cm-tooltip { color: var(--fg); background: var(--line); border-color: var(--border); }
.src-edit .cm-tooltip-autocomplete .cm-completionDetail { opacity: 0.7; margin-left: 0.6rem; font-style: normal; }
.src-edit .cm-tooltip-autocomplete > ul > li { padding: 0.2rem 0.6rem; }
.src-edit .cm-tooltip-autocomplete > ul > li[aria-selected] { background: var(--btn); color: #fff; }
.t-kw { color: var(--kw); } .t-str { color: var(--str); } .t-com { color: var(--com); font-style: italic; } .t-key { color: var(--key); }
.t-link, .t-link span { color: var(--link); } .t-link { text-decoration: underline dotted; } .t-head { color: var(--head); font-weight: 700; } .t-em { font-style: italic; } .t-strong { font-weight: 700; } .t-strike { text-decoration: line-through; }
.t-hint { color: var(--hint); font-style: italic; }
.src-hover { min-height: 1.4rem; padding: 0.25rem 0.8rem; font-size: 0.85rem; border-top: 1px solid var(--border); white-space: pre-wrap; max-height: 6rem; overflow: auto; }
.src-diags { list-style: none; margin: 0; padding: 0 0.8rem; max-height: 8rem; overflow: auto; font-size: 0.85rem; }
.src-diags li { cursor: pointer; padding: 0.1rem 0; } .src-diags li:hover { text-decoration: underline; }
.src-diags .error::before { content: '● '; color: var(--err); } .src-diags .warning::before { content: '● '; color: var(--warn); } .src-diags .info::before { content: '● '; color: var(--accent); }
.src-help { color: var(--muted); font-size: 0.75rem; padding: 0.25rem 0.8rem; border-top: 1px solid var(--border); }
[hidden] { display: none !important; }
";

/// Script of the start page: folder dialogs, proposed directory names.
const START_JS: &str = include_str!("start.js");
const LOG_JS: &str = include_str!("log.js");

/// Folder dialog of the shell: (title, start folder) → chosen folder.
pub type Picker = Box<dyn Fn(&str, &Path) -> Option<PathBuf> + Send + Sync>;

/// A random number from the standard library's hasher keys (OS randomness).
pub fn random_u64() -> u64 {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut h = RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    h.write_u32(std::process::id());
    h.finish()
}

/// A token for the session cookie: 128 bits in hex.
pub fn new_token() -> String {
    format!("{:016x}{:016x}", random_u64(), random_u64())
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => match std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or(()) {
                Ok(v) => {
                    out.push(v);
                    i += 2;
                }
                Err(_) => out.push(b'%'),
            },
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn parse_query(q: &str) -> HashMap<String, String> {
    q.split('&').filter(|p| !p.is_empty()).map(|p| match p.split_once('=') {
        Some((k, v)) => (url_decode(k), url_decode(v)),
        None => (url_decode(p), String::new()),
    }).collect()
}

/// Content security policy of the DocDir view: own scripts and files of the
/// build, no connections, forms or popups leaving the sandbox.
pub const DOCDIR_VIEW_CSP: &str = "sandbox allow-scripts allow-popups; default-src 'none'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; media-src 'self'; frame-src 'self'; connect-src 'none'; form-action 'none'; base-uri 'self'";

/// Status of the offline mode on the start page (ENV-006, ENV-007).
fn offline_note(isolation: Option<&vdd_core::proc::Isolation>, de: bool) -> String {
    use vdd_core::proc::Isolation;
    if !vdd_core::proc::offline() {
        return String::new();
    }
    let t = |en: &str, german: &str| if de { german.to_string() } else { en.to_string() };
    let base = t(
        "Offline mode: web links are off, builds run without network; only an import you start runs DocDir with network.",
        "Offline-Modus: Weblinks sind aus, Builds laufen ohne Netz; nur ein Import, den Sie starten, führt DocDir mit Netz aus.",
    );
    match isolation {
        Some(Isolation::Isolated) => format!(
            "<p class=\"hint offline\">{base} {}</p>\n",
            t(
                "The app and the programs it starts have no network (Linux network isolation), except these imports.",
                "App und die von ihr gestarteten Programme haben kein Netz (Linux-Netz-Isolation), außer diesen Importen."
            )
        ),
        Some(Isolation::Unavailable(e)) => format!(
            "<p class=\"notice\" role=\"alert\">{base} {}: {}</p>\n",
            t("Network isolation is not available", "Netz-Isolation ist nicht verfügbar"),
            html_escape(e)
        ),
        None => format!("<p class=\"hint offline\">{base}</p>\n"),
    }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A parsed HTTP request.
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: HashMap<String, String>,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let mut headers = HashMap::new();
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).ok()? == 0 {
            break;
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let len: usize = headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    if len > 256 * 1024 * 1024 {
        return None;
    }
    let mut body = vec![0; len];
    reader.read_exact(&mut body).ok()?;
    let (path, q) = target.split_once('?').unwrap_or((&target, ""));
    Some(Request { method, path: url_decode(path), query: parse_query(q), headers, body })
}

/// An HTTP response.
pub struct Response {
    pub status: u16,
    pub content_type: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    fn new(status: u16, content_type: &str, body: impl Into<Vec<u8>>) -> Response {
        Response { status, content_type: content_type.into(), headers: Vec::new(), body: body.into() }
    }

    fn json(v: &Value) -> Response {
        Response::new(200, "application/json; charset=utf-8", serde_json::to_vec(v).unwrap_or_default())
    }

    fn redirect(to: &str) -> Response {
        let mut r = Response::new(303, "text/plain", "");
        r.headers.push(("Location".into(), to.into()));
        r
    }

    fn write(&self, stream: &mut TcpStream) {
        let reason = match self.status {
            200 => "OK",
            303 => "See Other",
            400 => "Bad Request",
            403 => "Forbidden",
            404 => "Not Found",
            _ => "Error",
        };
        let mut head = format!(
            "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: same-origin\r\nConnection: close\r\n",
            self.status,
            self.content_type,
            self.body.len()
        );
        for (k, v) in &self.headers {
            head.push_str(&format!("{k}: {v}\r\n"));
        }
        head.push_str("\r\n");
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&self.body);
        let _ = stream.flush();
    }
}

fn content_type(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "html" | "htm" => "text/html; charset=utf-8",
        "gif" => "image/gif",
        "json" => "application/json",
        "txt" | "md" | "csv" | "yaml" => "text/plain; charset=utf-8",
        ext => vdd_core::objects::by_file(ext).map_or("application/octet-stream", |o| o.mime),
    }
}

/// The server: host, editor bundle and access token.
pub struct Server {
    pub host: Arc<Mutex<Host>>,
    /// Directory with `editor.js` and `editor.css` (the VS Code extension's media).
    pub media: PathBuf,
    pub token: String,
    pub port: u16,
    /// Native folder dialog (replaced in tests).
    pub picker: Picker,
    last_seen: Arc<Mutex<Instant>>,
    /// Message shown once on the next start page (errors of forms).
    notice: Mutex<Option<String>>,
    /// Input of a refused import form, shown again once (never secrets).
    draft: Mutex<HashMap<String, String>>,
}

impl Server {
    pub fn new(mut host: Host, media: PathBuf, token: String) -> Server {
        host.view_base = format!("/docdir/{token}");
        Server {
            host: Arc::new(Mutex::new(host)),
            media,
            token,
            port: 0,
            picker: Box::new(crate::os::pick_folder),
            last_seen: Arc::new(Mutex::new(Instant::now())),
            notice: Mutex::new(None),
            draft: Mutex::new(HashMap::new()),
        }
    }

    /// Binds to 127.0.0.1 (`port` 0: any free port).
    pub fn bind(&mut self, port: u16) -> std::io::Result<TcpListener> {
        let l = TcpListener::bind(("127.0.0.1", port))?;
        self.port = l.local_addr()?.port();
        Ok(l)
    }

    /// URL that opens the app (sets the token cookie).
    pub fn start_url(&self) -> String {
        format!("http://127.0.0.1:{}/?token={}", self.port, self.token)
    }

    /// Time since the last request (for ending the app when its window is closed).
    pub fn idle(&self) -> Duration {
        self.last_seen.lock().map(|t| t.elapsed()).unwrap_or_default()
    }

    /// Serves until the process ends; one thread per connection.
    pub fn serve(self: &Arc<Self>, listener: TcpListener) {
        for stream in listener.incoming().flatten() {
            let me = Arc::clone(self);
            std::thread::spawn(move || me.connection(stream));
        }
    }

    fn connection(&self, mut stream: TcpStream) {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
        let Some(req) = read_request(&mut stream) else { return };
        let resp = self.respond(&req);
        resp.write(&mut stream);
    }

    /// Cookies belong to the host, not the port: with the port in the name a
    /// second app instance (new port and token) does not lock out the first.
    pub fn cookie_name(&self) -> String {
        format!("vdd_token_{}", self.port)
    }

    fn notify(&self, text: String) {
        if let Ok(mut n) = self.notice.lock() {
            *n = Some(text);
        }
    }

    fn authorized(&self, req: &Request) -> bool {
        let host_ok = req.headers.get("host").is_some_and(|h| h == &format!("127.0.0.1:{}", self.port) || h == &format!("localhost:{}", self.port));
        let origin_ok = req.headers.get("origin").is_none_or(|o| o == &format!("http://127.0.0.1:{}", self.port) || o == &format!("http://localhost:{}", self.port));
        let cookie_ok = req.headers.get("cookie").is_some_and(|c| c.split(';').any(|kv| kv.trim() == format!("{}={}", self.cookie_name(), self.token)));
        host_ok && origin_ok && cookie_ok
    }

    /// Answers one request.
    pub fn respond(&self, req: &Request) -> Response {
        if let Ok(mut t) = self.last_seen.lock() {
            *t = Instant::now();
        }
        // Entry: the token from the start URL becomes a cookie.
        if req.method == "GET" && req.path == "/" && req.query.get("token").is_some_and(|t| *t == self.token) {
            let host_ok = req.headers.get("host").is_some_and(|h| h.starts_with("127.0.0.1:") || h.starts_with("localhost:"));
            if host_ok {
                let mut r = Response::redirect("/");
                r.headers.push(("Set-Cookie".into(), format!("{}={}; HttpOnly; SameSite=Strict; Path=/", self.cookie_name(), self.token)));
                return r;
            }
        }
        // DocDir view: sandboxed (no cookies there), so the token is part of the path.
        if req.method == "GET" {
            if let Some(rest) = req.path.strip_prefix("/docdir/") {
                return self.docdir_file(req, rest);
            }
        }
        if !self.authorized(req) {
            return Response::new(403, "text/html; charset=utf-8", DENIED_PAGE);
        }
        match (req.method.as_str(), req.path.as_str()) {
            ("GET", "/") => self.start_page(),
            ("POST", "/open") => {
                let form = parse_query(&String::from_utf8_lossy(&req.body));
                let folder = PathBuf::from(form.get("folder").map(|s| s.trim()).unwrap_or(""));
                if folder.is_dir() {
                    self.host.lock().unwrap().open_folder(folder);
                } else {
                    let de = self.host.lock().unwrap().settings.lang().starts_with("de");
                    self.notify(if de { format!("Ordner nicht gefunden: {}", folder.display()) } else { format!("Folder not found: {}", folder.display()) });
                }
                Response::redirect("/")
            }
            ("POST", "/new-document") => {
                let form = parse_query(&String::from_utf8_lossy(&req.body));
                let f = |k: &str| form.get(k).map(|s| s.trim().to_string()).unwrap_or_default();
                let r = self.host.lock().unwrap().new_document(Path::new(&f("template")), Path::new(&f("parent")), &f("title"), &f("alias"));
                match r {
                    Ok(dir) => Response::redirect(&edit_url(&dir, Some(&dir))),
                    Err(e) => {
                        self.notify(e);
                        Response::redirect("/")
                    }
                }
            }
            ("POST", "/new-collection") => {
                let form = parse_query(&String::from_utf8_lossy(&req.body));
                let f = |k: &str| form.get(k).map(|s| s.trim().to_string()).unwrap_or_default();
                if let Err(e) = self.host.lock().unwrap().new_collection(Path::new(&f("base")), &f("name")) {
                    self.notify(e);
                }
                Response::redirect("/")
            }
            // Native folder dialog; the host stays usable while it is open.
            ("POST", "/pick") => {
                let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
                let title = v["title"].as_str().unwrap_or("VisualDocDir").chars().take(200).collect::<String>();
                let start = v["start"].as_str().map(PathBuf::from).filter(|p| p.is_dir());
                let start = start.or_else(|| self.host.lock().unwrap().state.folders().first().cloned()).unwrap_or_default();
                let picked = (self.picker)(&title, &start);
                Response::json(&json!({ "path": picked }))
            }
            ("GET", "/build-log") => self.build_log_page(req),
            ("GET", "/programs") => self.programs_page(),
            ("GET", "/imports") => self.imports_page(req),
            ("POST", "/import-setup") => {
                let form = parse_query(&String::from_utf8_lossy(&req.body));
                match self.host.lock().unwrap().setup_import(&form) {
                    Ok(m) => self.notify(m),
                    Err(e) => {
                        self.notify(e);
                        // Keep the input (without secrets) for correcting it.
                        if let Ok(mut d) = self.draft.lock() {
                            *d = form.into_iter().filter(|(k, _)| k != "secret" && k != "keyPassphrase").collect();
                        }
                    }
                }
                Response::redirect("/imports")
            }
            ("POST", "/import-run") => {
                let alias = req.query.get("alias").cloned().unwrap_or_default();
                if let Err(e) = self.host.lock().unwrap().start_import(&alias) {
                    self.notify(e);
                }
                Response::redirect("/imports")
            }
            ("POST", "/import-forget") => {
                let alias = req.query.get("alias").cloned().unwrap_or_default();
                let host = self.host.lock().unwrap();
                host.forget_import_secrets(&alias);
                let de = host.settings.lang().starts_with("de");
                self.notify(if de { format!("Zugangsdaten von {alias} gelöscht.") } else { format!("Credentials of {alias} deleted.") });
                Response::redirect("/imports")
            }
            ("POST", "/build-cancel") => {
                let (key, back) = log_key(req);
                if let Some(job) = self.host.lock().unwrap().jobs.lock().unwrap().get(&key) {
                    job.cancel();
                }
                Response::redirect(&back)
            }
            // Source editor (PLT-007).
            ("GET", "/source") => self.source_page(req),
            ("POST", "/src") => {
                let Ok(v) = serde_json::from_slice::<Value>(&req.body) else { return Response::new(400, "text/plain", "bad json") };
                match self.host.lock().unwrap().source_request(&v) {
                    Ok(r) => Response::json(&json!({ "result": r })),
                    Err(e) => Response::json(&json!({ "error": e })),
                }
            }
            ("GET", "/theme.js") => Response::new(200, "text/javascript; charset=utf-8", crate::theme::THEME_JS),
            // Light or dark mode (PLT-009).
            ("POST", "/theme") => {
                let Ok(v) = serde_json::from_slice::<Value>(&req.body) else { return Response::new(400, "text/plain", "bad json") };
                let mut host = self.host.lock().unwrap();
                host.settings.theme = crate::theme::normalize(v["theme"].as_str().unwrap_or("")).into();
                let _ = host.settings.save();
                Response::new(200, "text/plain", "ok")
            }
            ("GET", "/log.js") => Response::new(200, "text/javascript; charset=utf-8", LOG_JS),
            ("GET", "/start.js") => Response::new(200, "text/javascript; charset=utf-8", START_JS),
            ("GET", "/edit") => self.editor_page(req),
            ("POST", "/msg") => {
                let Ok(msg) = serde_json::from_slice::<Value>(&req.body) else { return Response::new(400, "text/plain", "bad json") };
                let sid = req.query.get("s").cloned().unwrap_or_default();
                let out = self.host.lock().unwrap().handle(&sid, &msg);
                Response::json(&json!(out))
            }
            ("POST", "/ping") => Response::new(200, "text/plain", "ok"),
            ("GET", "/app.js") => Response::new(200, "text/javascript; charset=utf-8", APP_JS),
            ("GET", p) if p.starts_with("/media/") => {
                let name = &p["/media/".len()..];
                if !["editor.js", "editor.css", "source.js"].contains(&name) {
                    return Response::new(404, "text/plain", "not found");
                }
                match std::fs::read(self.media.join(name)) {
                    Ok(b) => Response::new(200, content_type(Path::new(name)), b),
                    Err(_) => Response::new(404, "text/plain", "editor bundle missing (build editors/web)"),
                }
            }
            ("GET", "/file") => {
                let p = PathBuf::from(req.query.get("path").cloned().unwrap_or_default());
                if !self.host.lock().unwrap().inside(&p) || !p.is_file() {
                    return Response::new(404, "text/plain", "not found");
                }
                match std::fs::read(&p) {
                    Ok(b) => {
                        let mut r = Response::new(200, content_type(&p), b);
                        // Workspace content never runs as part of the app.
                        r.headers.push(("Content-Security-Policy".into(), "sandbox; default-src 'none'; img-src 'self' data:; style-src 'unsafe-inline'".into()));
                        r
                    }
                    Err(_) => Response::new(404, "text/plain", "not found"),
                }
            }
            _ => Response::new(404, "text/plain", "not found"),
        }
    }

    /// A file of a build directory: `/docdir/<token>/<index>/<path>`.
    fn docdir_file(&self, req: &Request, rest: &str) -> Response {
        let host_ok = req.headers.get("host").is_some_and(|h| h == &format!("127.0.0.1:{}", self.port) || h == &format!("localhost:{}", self.port));
        let mut parts = rest.splitn(3, '/');
        let (Some(token), Some(n), Some(file)) = (parts.next(), parts.next(), parts.next()) else { return Response::new(404, "text/plain", "not found") };
        if !host_ok || token != self.token {
            return Response::new(403, "text/html; charset=utf-8", DENIED_PAGE);
        }
        if file.split('/').any(|c| c == ".." || c.contains('\\') || c.contains(':')) {
            return Response::new(404, "text/plain", "not found");
        }
        let Some(dir) = n.parse::<usize>().ok().and_then(|n| self.host.lock().unwrap().view_dir(n).map(Path::to_path_buf)) else {
            return Response::new(404, "text/plain", "not found");
        };
        let p = dir.join(file);
        match std::fs::read(&p) {
            Ok(b) => {
                let mut r = Response::new(200, content_type(&p), b);
                // DocDir's own page with its scripts, but without access to the app
                // and without anything from outside (ENV-006): document content
                // (raw HTML, imported Jira text) cannot call home.
                r.headers.push(("Content-Security-Policy".into(), DOCDIR_VIEW_CSP.into()));
                r
            }
            Err(_) => Response::new(404, "text/plain", "not found"),
        }
    }

    /// Log of the last build of a document; reloads itself while it runs.
    fn build_log_page(&self, req: &Request) -> Response {
        let (key, back) = log_key(req);
        let host = self.host.lock().unwrap();
        let lang = host.settings.lang();
        let theme = host.settings.theme.clone();
        let de = lang.starts_with("de");
        let t = |en: &str, german: &str| if de { german.to_string() } else { en.to_string() };
        let jobs = host.jobs.lock().unwrap();
        let Some(job) = jobs.get(&key) else {
            let body = format!("<main class=\"vdd-start\">{}<h1>{}</h1><p>{}</p></main>", crate::theme::corner(&theme, de), t("Build log", "Build-Protokoll"), t("No build of this document yet.", "Für dieses Dokument lief noch kein Build."));
            return Self::page("VisualDocDir", &lang, &theme, &format!("<style>{START_CSS}</style>"), &body);
        };
        let state = match (job.state, de) {
            ("running", true) => format!("läuft seit {} s", job.started.elapsed().as_secs()),
            ("running", false) => format!("running for {} s", job.started.elapsed().as_secs()),
            ("finished", true) => format!("fertig nach {} s", job.seconds),
            ("finished", false) => format!("finished after {} s", job.seconds),
            ("cancelled", _) => t("cancelled", "abgebrochen"),
            (_, true) => format!("fehlgeschlagen nach {} s", job.seconds),
            (_, false) => format!("failed after {} s", job.seconds),
        };
        let mut actions = String::new();
        if job.running() {
            actions.push_str(&format!(
                "<form method=\"post\" action=\"/build-cancel?{}\"><button>{}</button></form>",
                back.split_once('?').map(|x| x.1).unwrap_or(""),
                t("Cancel", "Abbrechen")
            ));
        }
        if let Some(f) = &job.file {
            actions.push_str(&format!("<p>{}: <code>{}</code></p>", t("Result", "Ergebnis"), html_escape(&f.to_string_lossy())));
        }
        if !job.diagnostics.is_empty() {
            actions.push_str(&format!("<p>{} {}</p>", job.diagnostics.len(), t("messages at the elements (shown in the editor).", "Meldungen an den Elementen (im Editor angezeigt).")));
        }
        let refresh = if job.running() { "<meta http-equiv=\"refresh\" content=\"2\">" } else { "" };
        let body = format!(
            "<main class=\"vdd-log\">{}<h1>{} – {}</h1><p class=\"folder\">{}</p>{actions}<pre id=\"log\">{}</pre></main>",
            crate::theme::corner(&theme, de),
            if job.stage == "import" { t("Import log", "Import-Protokoll") } else { t("Build log", "Build-Protokoll") },
            html_escape(&format!("{} ({})", job.alias, job.stage)),
            html_escape(&format!("{state} – {}", job.what)),
            html_escape(&job.log)
        );
        Self::page(&format!("{} – {}", job.alias, t("Build log", "Build-Protokoll")), &lang, &theme, &format!("{refresh}<style>{START_CSS}{LOG_CSS}</style>"), &body)
    }

    /// External programs started last (PLT-011), newest first; `log.js` keeps it up to date.
    fn programs_page(&self) -> Response {
        let (lang, theme) = {
            let host = self.host.lock().unwrap();
            (host.settings.lang(), host.settings.theme.clone())
        };
        let de = lang.starts_with("de");
        let t = |en: &str, german: &str| if de { german.to_string() } else { en.to_string() };
        let mut rows = String::new();
        for e in proc_log::entries().iter().rev() {
            let ms = e.started.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or_default();
            let (class, end) = match &e.end {
                End::Started => ("", t("started", "gestartet")),
                End::Exited { code: Some(0), took, .. } => ("", format!("{} ms", took.as_millis())),
                End::Exited { code, took, message } => ("other", format!("{} ms · {} {} {message}", took.as_millis(), t("exit code", "Exit-Code"), code.map_or("–".into(), |c| c.to_string()))),
                End::Failed(m) => ("failed", m.clone()),
                End::Refused(m) => ("failed", format!("{}: {m}", t("refused in the offline mode", "im Offline-Modus abgelehnt"))),
            };
            let (net, access) = match (&e.end, e.access) {
                (End::Refused(_), _) => ("", "–".to_string()),
                (_, Access::Local) => ("", t("local", "lokal")),
                (_, Access::Possible) => ("net", t("network possible", "Netz möglich")),
                (_, Access::Network) => ("net", t("network", "Netz")),
            };
            let dir = e.dir.as_ref().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
            rows.push_str(&format!("<tr class=\"{class}\"><td><time data-ms=\"{ms}\"></time></td><td title=\"{}\"><code>{}</code></td><td class=\"{net}\">{access}</td><td>{}</td></tr>\n", html_escape(&dir), html_escape(&e.command), html_escape(end.trim())));
        }
        let title = t("Program log", "Programm-Protokoll");
        let body = format!(
            "<main class=\"vdd-log\">{}<h1>{title}</h1><p class=\"folder\">{}</p><p class=\"folder\">{}</p><p><label><input type=\"checkbox\" id=\"follow\" checked> {}</label></p><table class=\"programs\"><thead><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody id=\"log\">\n{rows}</tbody></table></main>\n<script src=\"/log.js\"></script>",
            crate::theme::corner(&theme, de),
            t("External programs such as Git that VisualDocDir started since its start, newest first, at most 500. Nothing is stored; secrets are masked.", "Externe Programme wie Git, die VisualDocDir seit dem Start ausgeführt hat, neueste zuerst, höchstens 500. Nichts wird gespeichert, Zugangsdaten sind ausgeblendet."),
            t("“Network” is judged by the command, the traffic is not measured. In the offline mode VisualDocDir refuses commands that need the network; only imports you start are allowed.", "„Netz“ ist anhand des Befehls eingestuft, der Datenverkehr wird nicht gemessen. Im Offline-Modus lehnt VisualDocDir Befehle ab, die das Netz brauchen; erlaubt sind nur selbst gestartete Importe."),
            t("Update automatically", "Automatisch aktualisieren"),
            t("Time", "Zeit"),
            t("Program", "Programm"),
            t("Network", "Netz"),
            t("Result", "Ergebnis"),
        );
        Self::page(&format!("{title} – VisualDocDir"), &lang, &theme, &format!("<style>{START_CSS}{LOG_CSS}</style>"), &body)
    }

    /// Imports: frames in the collections with connection, credentials and
    /// last run; setting up a new import or changing a connection (PLT-006).
    fn imports_page(&self, req: &Request) -> Response {
        let mut host = self.host.lock().unwrap();
        host.apply_finished_imports();
        let lang = host.settings.lang();
        let theme = host.settings.theme.clone();
        let de = lang.starts_with("de");
        let t = |en: &str, german: &str| if de { german.to_string() } else { en.to_string() };
        let notice = match self.notice.lock().ok().and_then(|mut n| n.take()) {
            Some(n) => format!("<p class=\"notice\" role=\"alert\">{}</p>\n", html_escape(&n)),
            None => String::new(),
        };
        let frames = host.state.imports();
        let articles = host.state.articles();
        let mut running = false;
        let mut list = String::new();
        for fr in &frames {
            let alias = &fr.info.alias;
            let src = host.settings.imports.iter().find(|s| &s.name == alias);
            let conn = match src {
                None => format!("<span class=\"warn\">{}</span>", t("no connection set up yet", "noch keine Verbindung eingerichtet")),
                Some(s) if s.kind == "jira" => html_escape(&format!("{} – {}", s.url.as_deref().unwrap_or(""), s.jql.as_deref().unwrap_or(""))),
                Some(s) if crate::importer::gathers_doors(s) => html_escape(&format!("DOORS {}", s.dataserver.as_deref().unwrap_or(""))),
                Some(_) => html_escape(&format!("{} data/{}", t("DocDir gather service, branch", "DocDir-Gather-Dienst, Branch"), fr.info.input)),
            };
            let creds = match src {
                Some(s) if crate::importer::needs_secret(s) => {
                    if host.secrets.has(&crate::importer::secret_key(alias)) {
                        t("credentials stored", "Zugangsdaten gespeichert")
                    } else {
                        format!("<span class=\"warn\">{}</span>", t("credentials missing", "Zugangsdaten fehlen"))
                    }
                }
                _ => String::new(),
            };
            let storage = match fr.info.storage {
                vdd_core::import::Storage::Branch => format!("Branch data/{}", fr.info.input),
                vdd_core::import::Storage::Local => t("local directory", "lokales Verzeichnis"),
                vdd_core::import::Storage::Volume => t("Docker volume", "Docker-Volume"),
            };
            let job = host.jobs.lock().unwrap().get(&format!("import:{alias}")).map(|j| (j.state, j.what.clone(), j.running()));
            let last = match &job {
                Some((state, what, run)) => {
                    running |= *run;
                    let s = match *state {
                        "running" => t("running", "läuft"),
                        "finished" => t("finished", "fertig"),
                        "cancelled" => t("cancelled", "abgebrochen"),
                        _ => t("failed", "fehlgeschlagen"),
                    };
                    format!("<div class=\"state {state}\">{s}: {}</div>", html_escape(what))
                }
                None => String::new(),
            };
            let doc = fr.workdir.as_ref().and_then(|w| {
                let k = vdd_core::path_key(w);
                articles.iter().find(|a| vdd_core::path_key(&a.dir).starts_with(&k))
            });
            let open = match doc {
                Some(a) => format!("<a href=\"{}\">{}</a>", html_escape(&edit_url(&a.dir, None)), t("Show imported content", "Importierte Inhalte anzeigen")),
                None => String::new(),
            };
            let q = url_encode(alias);
            let run_btn = if job.as_ref().is_some_and(|j| j.2) {
                String::new()
            } else {
                format!("<form method=\"post\" action=\"/import-run?alias={q}\"><button class=\"primary\">{}</button></form>", t("Import now", "Jetzt abrufen"))
            };
            let forget = if creds.is_empty() {
                String::new()
            } else {
                format!("<form method=\"post\" action=\"/import-forget?alias={q}\"><button>{}</button></form>", t("Delete credentials", "Zugangsdaten löschen"))
            };
            list.push_str(&format!(
                "<li><strong>{}</strong> <span class=\"alias\">{} · {}</span><div class=\"path\">{conn}</div><div class=\"path\">{creds}</div>{last}<div class=\"actions\">{run_btn}<a href=\"/imports?edit={q}#setup\">{}</a><a href=\"/build-log?import={q}\" target=\"_blank\">{}</a>{open}{forget}</div></li>\n",
                html_escape(alias),
                html_escape(&fr.info.kind.to_uppercase()),
                html_escape(&storage),
                t("Change connection", "Verbindung ändern"),
                t("Log", "Protokoll"),
            ));
        }
        if frames.is_empty() {
            list = format!("<li class=\"empty\">{}</li>", t("No imports in this folder yet.", "In diesem Ordner gibt es noch keine Importe."));
        }

        // Form: new import or connection of an existing one (`?edit=`), or the refused input.
        let draft: HashMap<String, String> = self.draft.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default();
        let edit = req.query.get("edit").and_then(|e| host.settings.imports.iter().find(|s| &s.name == e)).cloned();
        let mut v: HashMap<&str, String> = HashMap::new();
        if let Some(s) = &edit {
            let o = |x: &Option<String>| x.clone().unwrap_or_default();
            v.extend([
                ("name", s.name.clone()),
                ("kind", s.kind.clone()),
                ("url", o(&s.url)),
                ("jql", o(&s.jql)),
                ("auth", s.auth.clone()),
                ("user", o(&s.user)),
                ("caFile", o(&s.ca_file)),
                ("clientCert", o(&s.client_cert)),
                ("clientKey", o(&s.client_key)),
                ("proxy", o(&s.proxy)),
                ("noProxy", o(&s.no_proxy)),
                ("remote", o(&s.remote)),
                ("dataserver", o(&s.dataserver)),
                ("licenseserver", o(&s.licenseserver)),
                ("modules", s.modules.clone().unwrap_or_default().join("\n")),
            ]);
        }
        for (k, val) in &draft {
            if let Some(key) = ["name", "kind", "url", "jql", "auth", "user", "caFile", "clientCert", "clientKey", "proxy", "noProxy", "remote", "dataserver", "licenseserver", "modules", "title", "storage", "module", "root"].iter().find(|x| **x == k.as_str()) {
                v.insert(key, val.clone());
            }
        }
        let val = |k: &str| html_escape(v.get(k).map(String::as_str).unwrap_or(""));
        let sel = |k: &str, opt: &str, default: bool| if v.get(k).map(|x| x == opt).unwrap_or(default) { " selected" } else { "" };
        let input = |id: &str, label: &str, extra: &str| {
            format!("<label for=\"im-{id}\">{label}</label><input id=\"im-{id}\" name=\"{id}\" value=\"{}\"{extra}>\n", val(id))
        };
        let collections = host.collections();
        let new_frame = !frames.iter().any(|f| v.get("name").is_some_and(|n| *n == f.info.alias));
        let mut setup = String::new();
        if new_frame {
            if collections.is_empty() {
                setup.push_str(&format!("<p class=\"warn\">{}</p>", t("Imports belong to a collection – create one on the start page first.", "Importe gehören zu einer Collection – bitte zuerst auf der Startseite eine anlegen.")));
            }
            let opts: String = collections
                .iter()
                .map(|c| {
                    let c = c.to_string_lossy();
                    let s = if v.get("root").is_some_and(|r| *r == c) { " selected" } else { "" };
                    format!("<option value=\"{0}\"{s}>{0}</option>", html_escape(&c))
                })
                .collect();
            setup.push_str(&format!("<label for=\"im-root\">{}</label><select id=\"im-root\" name=\"root\">{opts}</select>\n", t("Collection", "Collection")));
        }
        setup.push_str(&format!(
            "<label for=\"im-kind\">{}</label><select id=\"im-kind\" name=\"kind\"><option value=\"jira\"{}>Jira</option><option value=\"doors\"{}>DOORS</option></select>\n",
            t("Import from", "Import aus"),
            sel("kind", "jira", true),
            sel("kind", "doors", false)
        ));
        let readonly = if edit.is_some() { " readonly" } else { " required pattern=\"[A-Za-z0-9][A-Za-z0-9_\\-]*\"" };
        setup.push_str(&input("name", &t("Name (alias of the import document)", "Name (Alias des Importdokuments)"), readonly));
        if new_frame {
            setup.push_str(&input("title", &t("Title", "Titel"), ""));
            setup.push_str(&format!(
                "<label for=\"im-storage\">{}</label><select id=\"im-storage\" name=\"storage\"><option value=\"branch\"{}>{}</option><option value=\"local\"{}>{}</option><option value=\"volume\"{}>{}</option></select>\n",
                t("Keep the data in", "Daten ablegen in"),
                sel("storage", "branch", true),
                t("data branch (DocDir workflow)", "Daten-Branch (DocDir-Workflow)"),
                sel("storage", "local", false),
                t("local directory (not versioned)", "lokalem Verzeichnis (nicht versioniert)"),
                sel("storage", "volume", false),
                t("Docker volume of the build backend", "Docker-Volume des Build-Backends"),
            ));
        }
        let mut jira = String::new();
        jira.push_str(&input("url", &t("Jira server URL", "Jira-Server-URL"), " placeholder=\"https://jira.example.org\""));
        jira.push_str(&input("jql", &t("JQL query", "JQL-Abfrage"), " placeholder=\"project = ABC\""));
        jira.push_str(&format!(
            "<label for=\"im-auth\">{}</label><select id=\"im-auth\" name=\"auth\"><option value=\"password\"{}>{}</option><option value=\"token\"{}>{}</option><option value=\"none\"{}>{}</option></select>\n",
            t("Authentication", "Anmeldung"),
            sel("auth", "password", true),
            t("user and password or API token", "Benutzer und Passwort oder API-Token"),
            sel("auth", "token", false),
            t("personal access token", "Personal Access Token"),
            sel("auth", "none", false),
            t("none", "keine"),
        ));
        jira.push_str(&input("caFile", &t("CA certificates (PEM, optional)", "CA-Zertifikate (PEM, optional)"), ""));
        jira.push_str(&input("clientCert", &t("Client certificate (PEM, optional)", "Client-Zertifikat (PEM, optional)"), ""));
        jira.push_str(&input("clientKey", &t("Client key (optional)", "Client-Schlüssel (optional)"), ""));
        jira.push_str(&format!("<label for=\"im-keyPassphrase\">{}</label><input id=\"im-keyPassphrase\" name=\"keyPassphrase\" type=\"password\" autocomplete=\"off\">\n", t("Pass phrase of the client key", "Passphrase des Client-Schlüssels")));
        jira.push_str(&input("proxy", "Proxy", " placeholder=\"http://proxy.example:3128\""));
        jira.push_str(&input("noProxy", &t("Without proxy", "Ohne Proxy"), ""));
        let mut doors = String::new();
        if new_frame {
            doors.push_str(&input("module", &t("Module directory in the gathered data", "Modulverzeichnis in den gesammelten Daten"), ""));
        }
        doors.push_str(&input("remote", &t("Remote with the data branch (default origin)", "Remote mit dem Daten-Branch (Standard origin)"), ""));
        doors.push_str(&format!(
            "<p class=\"hint full\">{}</p>",
            t(
                "Usually DocDir's gather service provides the data branch. Only to run gather-doors here (needs DocDir's DOORS client in the Nix store):",
                "Normalerweise liefert DocDirs Gather-Dienst den Daten-Branch. Nur um gather-doors hier auszuführen (braucht DocDirs DOORS-Client im Nix-Store):"
            )
        ));
        doors.push_str(&input("dataserver", &t("DOORS data server", "DOORS-Datenserver"), " placeholder=\"36677@doors.example\""));
        doors.push_str(&input("licenseserver", &t("License server", "Lizenzserver"), ""));
        doors.push_str(&format!(
            "<label for=\"im-modules\">{}</label><textarea id=\"im-modules\" name=\"modules\" rows=\"3\" placeholder=\"00001234,/Projekt,Lastenheft\">{}</textarea>\n",
            t("Modules (one per line)", "Module (eins je Zeile)"),
            val("modules")
        ));
        let secret_label = t("Password or token (only into the secret store; empty: keep)", "Passwort oder Token (nur in den Secret-Store; leer: unverändert)");
        let form = format!(
            "<form method=\"post\" action=\"/import-setup\" class=\"grid\" id=\"import-form\">\n{setup}<fieldset class=\"grid sub\" data-kind=\"jira\">{jira}</fieldset>\n<fieldset class=\"grid sub\" data-kind=\"doors\">{doors}</fieldset>\n{}<label for=\"im-secret\">{secret_label}</label><input id=\"im-secret\" name=\"secret\" type=\"password\" autocomplete=\"off\">\n<span></span><span><button class=\"primary\">{}</button></span>\n</form>",
            input("user", &t("User", "Benutzer"), ""),
            if edit.is_some() { t("Save connection", "Verbindung speichern") } else { t("Set up import", "Import einrichten") },
        );
        let refresh = if running { "<meta http-equiv=\"refresh\" content=\"2\">" } else { "" };
        let body = format!(
            "<main class=\"vdd-start\">\n{}\n<p><a href=\"/\">◂ {}</a></p>\n<h1>{}</h1>\n{notice}<ul class=\"docs imports\">\n{list}</ul>\n<h2 id=\"setup\">{}</h2>\n<p class=\"hint\">{}</p>\n{form}\n</main>\n<script src=\"/start.js\"></script>",
            crate::theme::corner(&theme, de),
            t("Documents", "Dokumente"),
            t("Imports", "Importe"),
            match &edit {
                Some(s) => format!("{} {}", t("Connection of", "Verbindung von"), html_escape(&s.name)),
                None => t("Set up an import", "Import einrichten"),
            },
            t(
                "Server, query and user are kept per user in the app's settings; passwords and tokens only in the secret store of the operating system.",
                "Server, Abfrage und Benutzer stehen je Benutzer in den Einstellungen der Anwendung; Passwörter und Tokens nur im Secret-Store des Betriebssystems."
            ),
        );
        Self::page(&t("Imports – VisualDocDir", "Importe – VisualDocDir"), &lang, &theme, &format!("{refresh}<style>{START_CSS}</style>"), &body)
    }

    /// Source editor of a file (PLT-007); the script loads and edits it via `/src`.
    fn source_page(&self, req: &Request) -> Response {
        let path = PathBuf::from(req.query.get("path").cloned().unwrap_or_default());
        let line = req.query.get("line").and_then(|l| l.parse::<u32>().ok()).unwrap_or(0);
        let host = self.host.lock().unwrap();
        let lang = host.settings.lang();
        let theme = host.settings.theme.clone();
        let de = lang.starts_with("de");
        let t = |en: &str, german: &str| if de { german.to_string() } else { en.to_string() };
        if !host.inside(&path) || !crate::source::is_text(&path) {
            return Response::new(404, "text/plain; charset=utf-8", t("No text file of the workspace.", "Keine Textdatei des Arbeitsbereichs."));
        }
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let head = format!(
            "<meta name=\"vdd-path\" content=\"{}\">\n<meta name=\"vdd-line\" content=\"{line}\">\n<style>{SOURCE_CSS}</style>",
            html_escape(&path.to_string_lossy())
        );
        let body = format!(
            "<nav class=\"src-bar\"><a href=\"/\">◂ {}</a><span id=\"src-doc\"></span><span id=\"src-tabs\"></span><span class=\"space\"></span><span id=\"src-state\"></span>{}<button id=\"src-visual\" hidden>{}</button><button id=\"src-save\" class=\"primary\" title=\"Strg+S\">{}</button></nav>\n<div id=\"src-path\" class=\"src-path\"></div>\n<div id=\"src-edit\" class=\"src-edit\"></div>\n<div id=\"src-hover\" class=\"src-hover\" role=\"status\"></div>\n<ul id=\"src-diags\" class=\"src-diags\"></ul>\n<footer class=\"src-help\">{}</footer>\n<script src=\"/media/source.js\"></script>",
            t("Documents", "Dokumente"),
            crate::theme::switch(&theme, de),
            t("Visual view", "Visuelle Ansicht"),
            t("Save", "Speichern"),
            t(
                "Ctrl+S save · Ctrl+F find and replace · Ctrl+Space complete (e.g. after dd:) · F12 or Ctrl+click go to the target · Alt+click or Ctrl+D more cursors",
                "Strg+S speichern · Strg+F suchen und ersetzen · Strg+Leertaste vervollständigen (z. B. nach dd:) · F12 oder Strg+Klick zum Ziel · Alt+Klick oder Strg+D weitere Schreibmarken"
            ),
        );
        Self::page(&format!("{name} – VisualDocDir"), &lang, &theme, &head, &body)
    }

    fn page(title: &str, lang: &str, theme: &str, head: &str, body: &str) -> Response {
        let csp = "default-src 'none'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src 'self'; form-action 'self'; base-uri 'none'";
        let html = format!(
            "<!DOCTYPE html>\n<html lang=\"{lang}\"{}>\n<head>\n<meta charset=\"UTF-8\">\n<meta http-equiv=\"Content-Security-Policy\" content=\"{csp}\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n<title>{}</title>\n<style>{}</style>\n{head}\n</head>\n<body>\n{body}\n<script src=\"/theme.js\"></script>\n</body>\n</html>\n",
            crate::theme::root_attribute(theme),
            html_escape(title),
            crate::theme::css()
        );
        Response::new(200, "text/html; charset=utf-8", html)
    }

    /// Start page: documents of the open folder, open another folder, recent folders.
    fn start_page(&self) -> Response {
        let host = self.host.lock().unwrap();
        let lang = host.settings.lang();
        let theme = host.settings.theme.clone();
        let de = lang.starts_with("de");
        let t = |en: &str, german: &str| if de { german.to_string() } else { en.to_string() };
        let mut docs = host.state.articles();
        docs.retain(|a| !a.external || a.imported);
        docs.sort_by(|a, b| a.dir.cmp(&b.dir));
        let mut list = String::new();
        for a in &docs {
            let mark = if a.imported { format!(" <span class=\"tag\">{}</span>", t("imported", "importiert")) } else { String::new() };
            list.push_str(&format!(
                "<li><a href=\"{}\"><strong>{}</strong> <span class=\"alias\">{}</span>{mark}</a><div class=\"path\">{}</div></li>\n",
                html_escape(&edit_url(&a.dir, None)),
                html_escape(&a.name),
                html_escape(&a.alias),
                html_escape(&a.dir.to_string_lossy())
            ));
        }
        if docs.is_empty() {
            list = format!("<li class=\"empty\">{}</li>", t("No DocDir documents in this folder.", "Keine DocDir-Dokumente in diesem Ordner."));
        }
        let folders: Vec<String> = host.state.folders().iter().map(|f| f.to_string_lossy().to_string()).collect();
        let mut recent = String::new();
        for r in host.settings.recent.iter().filter(|r| !folders.contains(&r.to_string_lossy().to_string())) {
            recent.push_str(&format!(
                "<form method=\"post\" action=\"/open\"><input type=\"hidden\" name=\"folder\" value=\"{0}\"><button>{0}</button></form>\n",
                html_escape(&r.to_string_lossy())
            ));
        }
        let notice = match self.notice.lock().ok().and_then(|mut n| n.take()) {
            Some(n) => format!("<p class=\"notice\" role=\"alert\">{}</p>\n", html_escape(&n)),
            None => String::new(),
        };
        let notice = notice + &offline_note(host.isolation.as_ref(), de);
        let first = folders.first().cloned().unwrap_or_default();
        let base = Path::new(&first).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        let browse = t("Browse…", "Durchsuchen…");
        let pick = |input: &str, title: &str| format!("<button type=\"button\" data-pick=\"{input}\" data-title=\"{}\">{browse}</button>", html_escape(title));
        // New document from a template (STR-008, SCH-005, PLT-006).
        let templates = host.state.templates();
        let new_doc = if templates.is_empty() {
            format!("<p class=\"empty\">{}</p>", t("No templates found (templates folder next to the program).", "Keine Vorlagen gefunden (Ordner templates neben dem Programm)."))
        } else {
            let mut options = String::new();
            for tpl in &templates {
                let origin = if tpl.builtin { t("shipped", "mitgeliefert") } else { t("project template", "Projektvorlage") };
                options.push_str(&format!(
                    "<option value=\"{}\" title=\"{}\">{} ({origin})</option>",
                    html_escape(&tpl.dir.to_string_lossy()),
                    html_escape(&tpl.description),
                    html_escape(&tpl.name)
                ));
            }
            format!(
                "<form method=\"post\" action=\"/new-document\" class=\"grid\">\n<label for=\"nd-template\">{}</label><select id=\"nd-template\" name=\"template\">{options}</select>\n<label for=\"nd-title\">{}</label><input id=\"nd-title\" name=\"title\" required>\n<label for=\"nd-alias\">{}</label><input id=\"nd-alias\" name=\"alias\" pattern=\"[A-Za-z0-9][A-Za-z0-9_\\-]*\" placeholder=\"{}\">\n<label for=\"nd-parent\">{}</label><span class=\"row\"><input id=\"nd-parent\" name=\"parent\" value=\"{}\" required>{}</span>\n<span></span><span><button class=\"primary\">{}</button></span>\n</form>",
                t("Template", "Vorlage"),
                t("Title", "Titel"),
                t("Directory name", "Verzeichnisname"),
                t("from the title", "aus dem Titel"),
                t("Create in folder", "Anlegen im Ordner"),
                html_escape(&first),
                pick("nd-parent", &t("Folder for the new document", "Ordner für das neue Dokument")),
                t("Create document", "Dokument anlegen"),
            )
        };
        let new_coll = format!(
            "<p class=\"hint\">{}</p>\n<form method=\"post\" action=\"/new-collection\" class=\"grid\">\n<label for=\"nc-name\">{}</label><input id=\"nc-name\" name=\"name\" required>\n<label for=\"nc-base\">{}</label><span class=\"row\"><input id=\"nc-base\" name=\"base\" value=\"{}\" required>{}</span>\n<span></span><span><button class=\"primary\">{}</button></span>\n</form>",
            t(
                "A collection is a folder with a flake.nix maintained by VisualDocDir: DocDir builds its documents, imports belong to it.",
                "Eine Collection ist ein Ordner mit einer von VisualDocDir gepflegten flake.nix: DocDir baut ihre Dokumente, Importe gehören zu ihr."
            ),
            t("Name", "Name"),
            t("Create in folder", "Anlegen im Ordner"),
            html_escape(&base),
            pick("nc-base", &t("Folder for the new collection", "Ordner für die neue Collection")),
            t("Create collection", "Collection anlegen"),
        );
        let open_new = if docs.is_empty() { " open" } else { "" };
        let body = format!(
            "<main class=\"vdd-start\">\n{}\n<h1>VisualDocDir</h1>\n<p class=\"folder\">{}: <code>{}</code></p>\n{notice}<h2>{}</h2>\n<ul class=\"docs\">\n{list}</ul>\n<details{open_new}><summary>{}</summary>\n{new_doc}\n</details>\n<details><summary>{}</summary>\n{new_coll}\n</details>\n<p class=\"imports-link\"><a href=\"/imports\">{}</a></p>\n<h2>{}</h2>\n<form method=\"post\" action=\"/open\" class=\"open\" id=\"open-form\"><input id=\"open-folder\" name=\"folder\" placeholder=\"{}\" size=\"60\">{}<button class=\"primary\">{}</button></form>\n{}\n<p class=\"about\">VisualDocDir {} · GPL-3.0-or-later · <a href=\"/programs\" target=\"_blank\">{}</a></p>\n</main>\n<script src=\"/start.js\"></script>",
            crate::theme::corner(&theme, de),
            t("Folder", "Ordner"),
            html_escape(&folders.join(", ")),
            t("Documents", "Dokumente"),
            t("New document…", "Neues Dokument …"),
            t("New collection…", "Neue Collection …"),
            t("Jira and DOORS imports …", "Jira- und DOORS-Importe …"),
            t("Open folder", "Ordner öffnen"),
            t("Path of a folder with DocDir documents (e.g. a Git repository)", "Pfad eines Ordners mit DocDir-Dokumenten (z. B. ein Git-Repository)"),
            pick("open-folder", &t("Folder with DocDir documents", "Ordner mit DocDir-Dokumenten")),
            t("Open", "Öffnen"),
            if recent.is_empty() { String::new() } else { format!("<h3>{}</h3>\n<div class=\"recent\">{recent}</div>", t("Recently opened", "Zuletzt geöffnet")) },
            env!("CARGO_PKG_VERSION"),
            t("Program log", "Programm-Protokoll"),
        );
        Self::page("VisualDocDir", &lang, &theme, &format!("<style>{START_CSS}</style>"), &body)
    }

    /// Editor page of a document: the web editor with the page script.
    fn editor_page(&self, req: &Request) -> Response {
        let doc = PathBuf::from(req.query.get("doc").cloned().unwrap_or_default());
        let focus = req.query.get("focus").map(PathBuf::from);
        let mut host = self.host.lock().unwrap();
        let lang = host.settings.lang();
        let theme = host.settings.theme.clone();
        let Some(sid) = host.new_session(&doc, focus) else { return Response::redirect("/") };
        let name = host.state.document(&doc).map(|m| m.name).unwrap_or_default();
        let (back, log) = if lang.starts_with("de") { ("Dokumente", "Build-Protokoll") } else { ("Documents", "Build log") };
        let doc_dir = host.state.document(&doc).map(|m| m.dir).unwrap_or_default();
        let head = format!("<meta name=\"vdd-session\" content=\"{sid}\">\n<link rel=\"stylesheet\" href=\"/media/editor.css\">\n<style>{APP_CSS}</style>");
        let de = lang.starts_with("de");
        // Twice: views in full screen (comparison, preview) cover the bar.
        let (class, note) = programs_note(&proc_log::summary(), de);
        let programs = format!(
            "<a href=\"/programs\" target=\"_blank\" class=\"vdd-app-programs\" title=\"{}\"><code></code><span class=\"{class}\">{}: {note}</span></a>",
            if de { "Externe Programme, die VisualDocDir ausführt – öffnet das Programm-Protokoll" } else { "External programs VisualDocDir runs – opens the program log" },
            if de { "Programme" } else { "Programs" }
        );
        let body = format!(
            "<nav class=\"vdd-app-bar\"><a href=\"/\">◂ {back}</a><span class=\"vdd-app-title\">{}</span><span class=\"vdd-app-space\"></span><a href=\"/build-log?doc={}\" target=\"_blank\">{log}</a>{programs}{}</nav>\n<div class=\"vdd-app-status\">{programs}</div>\n<div id=\"header\"></div>\n<div id=\"editor\"></div>\n<script src=\"/app.js\"></script>\n<script src=\"/media/editor.js\"></script>",
            html_escape(&name),
            html_escape(&url_encode(&doc_dir.to_string_lossy())),
            crate::theme::switch(&theme, lang.starts_with("de"))
        );
        Self::page(&format!("{name} – VisualDocDir"), &lang, &theme, &head, &body)
    }
}

/// Style of the start page (colours: theme.rs).
const START_CSS: &str = "
body { margin: 0; font-family: system-ui, 'Segoe UI', sans-serif; color: var(--fg); background: var(--bg); }
.vdd-start { max-width: 56rem; margin: 2rem auto; padding: 0 1.5rem; }
h1 { font-weight: 600; margin-bottom: 0.2rem; }
.folder, .path, .about { color: var(--muted); font-size: 0.85rem; }
.docs { list-style: none; padding: 0; }
.docs li { border: 1px solid var(--border); border-radius: 6px; margin: 0.4rem 0; padding: 0.5rem 0.8rem; }
.docs a { color: var(--accent); text-decoration: none; font-size: 1.05rem; }
.docs a:hover strong { text-decoration: underline; }
.alias { color: var(--muted); font-size: 0.85rem; margin-left: 0.3rem; }
.tag { font-size: 0.7rem; border: 1px solid var(--border); border-radius: 8px; padding: 0 0.4rem; color: var(--muted); }
.open input { padding: 0.35rem; font: inherit; }
button { font: inherit; padding: 0.3rem 0.8rem; cursor: pointer; }
.recent form { display: inline; }
.notice { border: 1px solid var(--err); border-radius: 6px; padding: 0.5rem 0.8rem; color: var(--err); }
details { margin: 0.6rem 0; border: 1px solid var(--border); border-radius: 6px; padding: 0.4rem 0.8rem; }
summary { cursor: pointer; color: var(--accent); font-weight: 600; }
.grid { display: grid; grid-template-columns: max-content minmax(0, 1fr); gap: 0.45rem 0.8rem; align-items: center; margin: 0.7rem 0 0.3rem; }
.grid input, .grid select, .grid textarea { font: inherit; padding: 0.3rem; width: 100%; box-sizing: border-box; min-width: 0; }
.row { display: flex; gap: 0.4rem; } .row input { flex: 1; }
.hint { color: var(--muted); font-size: 0.85rem; }
.open { display: flex; gap: 0.4rem; } .open input { flex: 1; }
[hidden] { display: none !important; }
.warn { color: var(--warn); }
.state { font-size: 0.85rem; margin-top: 0.2rem; } .state.failed { color: var(--err); } .state.finished { color: var(--ok); }
.actions { display: flex; gap: 0.8rem; align-items: center; margin-top: 0.4rem; font-size: 0.9rem; flex-wrap: wrap; }
.actions form { display: inline; } .actions a { color: var(--accent); }
fieldset.sub { display: contents; }
.full { grid-column: 1 / -1; margin: 0.3rem 0 0; }
.imports-link a { color: var(--accent); font-weight: 600; text-decoration: none; }
textarea { font: inherit; padding: 0.3rem; }
button.primary { background: var(--btn); color: #fff; border: 1px solid var(--btn); border-radius: 4px; }
.recent button { margin: 0.2rem; background: none; border: 1px solid var(--border); border-radius: 4px; color: var(--fg); }
";

/// Style of the build log page.
const LOG_CSS: &str = "
.vdd-log { margin: 1rem 1.5rem; }
.vdd-log h1 { font-size: 1.2rem; }
pre { font: 0.8rem/1.35 ui-monospace, Consolas, monospace; white-space: pre-wrap; word-break: break-all; border: 1px solid var(--border); border-radius: 6px; padding: 0.6rem; }
.programs { width: 100%; border-collapse: collapse; font-size: 0.8rem; }
.programs th, .programs td { text-align: left; vertical-align: top; padding: 0.15rem 0.8rem 0.15rem 0; border-bottom: 1px solid var(--border); }
.programs td:first-child { white-space: nowrap; font-variant-numeric: tabular-nums; }
.programs td:last-child { width: 25%; }
.programs code { white-space: pre-wrap; overflow-wrap: anywhere; }
.programs td:nth-child(3) { white-space: nowrap; }
.programs .net { color: var(--warn); font-weight: 600; }
.programs .other td:last-child { color: var(--muted); }
.programs .failed td:last-child { color: var(--err); }
";

/// Style of the app bar above the editor.
const APP_CSS: &str = "
.vdd-app-bar { display: flex; gap: 1rem; align-items: center; padding: 0.25rem 0.8rem; font: 0.8rem system-ui, 'Segoe UI', sans-serif; border-bottom: 1px solid var(--vdd-border, #ccc); }
.vdd-app-bar a { color: inherit; text-decoration: none; opacity: 0.8; }
.vdd-app-bar a:hover { opacity: 1; text-decoration: underline; }
.vdd-app-title { font-weight: 600; }
.vdd-app-space { flex: 1; }
.vdd-app-bar > * { white-space: nowrap; }
.vdd-app-bar > .vdd-app-title { overflow: hidden; text-overflow: ellipsis; }
.vdd-app-programs { display: flex; gap: 0.5rem; color: inherit; text-decoration: none; }
.vdd-app-programs code { max-width: 12rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; opacity: 0.7; }
.vdd-app-programs .net { color: var(--warn); font-weight: 600; }
@container (max-width: 34rem) { .vdd-app-programs code { display: none; } }
.vdd-app-status { display: none; }
.vdd-preview-open .vdd-app-status { display: flex; justify-content: flex-end; position: fixed; inset: auto 0 0 0; height: 1.5rem; align-items: center; padding: 0 1rem; box-sizing: border-box; z-index: 28; font: 0.8rem system-ui, 'Segoe UI', sans-serif; background: var(--vdd-ui-bg, #f6f8fa); border-top: 1px solid var(--vdd-border, #ccc); }
.vdd-preview-open .vdd-compare, .vdd-preview-open .vdd-preview { bottom: 1.5rem; }
";

/// Answer for requests without the app's token (e.g. an old window after the
/// app was restarted, or another program).
const DENIED_PAGE: &str = "<!DOCTYPE html><html lang=\"de\"><head><meta charset=\"utf-8\"><meta name=\"color-scheme\" content=\"light dark\"><title>VisualDocDir</title></head><body style=\"font-family:system-ui,sans-serif;max-width:40rem;margin:3rem auto\"><h1>Kein Zugang</h1><p>Diese Seite gehört zu einer anderen oder beendeten Sitzung von VisualDocDir. Bitte dieses Fenster schließen und VisualDocDir neu starten.</p><p lang=\"en\">This page belongs to another or a finished VisualDocDir session. Please close this window and start VisualDocDir again.</p></body></html>";

/// Job key and log URL of a log request: `?import=<alias>` or `?doc=<dir>`.
fn log_key(req: &Request) -> (String, String) {
    match req.query.get("import") {
        Some(a) => (format!("import:{a}"), format!("/build-log?import={}", url_encode(a))),
        None => {
            let doc = PathBuf::from(req.query.get("doc").cloned().unwrap_or_default());
            (vdd_core::path_key(&doc), format!("/build-log?doc={}", url_encode(&doc.to_string_lossy())))
        }
    }
}
