//! Jira and DOORS imports in the standalone app (IMP-001 … IMP-006,
//! PLT-006) – the Rust port of `editors/vscode/src/importer.ts` and
//! `importlib.ts`. DocDir's gather-jira/gather-doors and import-jira/
//! import-doors run through the build backend (Nix in Docker or native
//! Nix); credentials from the secret store reach the tools only as files in
//! a private temporary directory that is always removed; the data is kept
//! as DocDir does (data branch), locally or in a Docker volume.
//!
//! dd:urn:uuid:0f257263-43ba-42d8-a174-da473c0c29f2?rel=implement
//! dd:urn:uuid:b09c6827-8c26-42da-878e-03690fd3a2fe?rel=implement

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use vdd_core::import::{ImportFrame, Storage};
use vdd_core::proc::{self, Cmd};

use crate::docdir::{self, available, cancel_flag, flake_imports, log_to, run_masked, Jobs, Outcome, IMPORT_VOLUME};
use crate::settings::BuildSettings;

/// A configured import source (as `visualdocdir.import.sources` in VS Code);
/// never contains secrets.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ImportSource {
    /// Alias of the import document; also names secret and data.
    pub name: String,
    /// `jira` or `doors`.
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jql: Option<String>,
    /// `password`, `token` or `none`.
    pub auth: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ca_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_cert: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_proxy: Option<String>,
    /// DOORS: remote with the data branch of DocDir's gather service.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    /// DOORS: data server; with it gather-doors runs here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dataserver: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub licenseserver: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modules: Option<Vec<String>>,
}

/// Password/token and pass phrase of the client key.
#[derive(Debug, Default, Clone)]
pub struct Secrets {
    pub secret: Option<String>,
    pub key_passphrase: Option<String>,
}

/// Key of the password/token in the secret store.
pub fn secret_key(name: &str) -> String {
    format!("import.{name}")
}

/// Key of the client key's pass phrase in the secret store.
pub fn pass_key(name: &str) -> String {
    format!("import.{name}.keyPassphrase")
}

fn some(s: &Option<String>) -> Option<&str> {
    s.as_deref().filter(|s| !s.trim().is_empty())
}

/// gather-doors runs DOORS itself (instead of DocDir's gather service).
pub fn gathers_doors(src: &ImportSource) -> bool {
    src.kind == "doors" && some(&src.dataserver).is_some()
}

/// Whether the source needs a password or token from the secret store.
pub fn needs_secret(src: &ImportSource) -> bool {
    if src.kind == "jira" {
        src.auth != "none"
    } else {
        gathers_doors(src)
    }
}

fn valid_name(n: &str) -> bool {
    n.chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Module list of gather-doors (`mods.csv`): `<module id>,/<project>,<module name>`.
pub fn modules_csv(modules: &[String]) -> Result<String, String> {
    for m in modules {
        let parts: Vec<&str> = m.trim().splitn(3, ',').collect();
        let ok = parts.len() == 3
            && !parts[0].is_empty()
            && parts[0].chars().all(|c| c.is_ascii_hexdigit())
            && parts[1].starts_with('/')
            && parts[1].len() > 1
            && !parts[2].is_empty()
            && !parts[2].contains(',')
            && !m.contains(['\r', '\n']);
        if !ok {
            return Err(format!("DOORS module '{m}': expected <module id>,/<project>,<module name>"));
        }
    }
    Ok(modules.iter().map(|m| m.trim()).collect::<Vec<_>>().join("\n") + "\n")
}

/// Scheme and host of an http(s) URL.
pub fn parse_url(url: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = url.split_once("://")?;
    let scheme_ok = scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https");
    let authority = rest.split(['/', '?', '#']).next()?;
    let host_port = authority.rsplit_once('@').map(|(_, h)| h).unwrap_or(authority);
    let host = if let Some(v6) = host_port.strip_prefix('[') { v6.split(']').next()? } else { host_port.split(':').next()? };
    (scheme_ok && !host.is_empty() && !host.contains(char::is_whitespace)).then_some((scheme, host))
}

/// Problems of a source configuration; empty if usable.
pub fn validate_source(src: &ImportSource) -> Vec<String> {
    let mut out = Vec::new();
    if !valid_name(&src.name) {
        out.push("name: letters, digits, - and _".into());
    }
    if src.kind == "doors" {
        if gathers_doors(src) {
            if some(&src.licenseserver).is_none() {
                out.push("licenseserver: required with dataserver".into());
            }
            if some(&src.user).is_none() {
                out.push("user: required with dataserver".into());
            }
            match &src.modules {
                Some(m) if !m.is_empty() => {
                    if let Err(e) = modules_csv(m) {
                        out.push(format!("modules: {e}"));
                    }
                }
                _ => out.push("modules: required with dataserver".into()),
            }
        }
        return out;
    }
    if src.kind != "jira" {
        out.push("kind: jira or doors".into());
    }
    if parse_url(src.url.as_deref().unwrap_or("")).is_none() {
        out.push("url: http(s) URL expected".into());
    }
    if some(&src.jql).is_none() {
        out.push("jql: empty".into());
    }
    if !["password", "token", "none"].contains(&src.auth.as_str()) {
        out.push("auth: password, token or none".into());
    }
    if src.auth == "password" && some(&src.user).is_none() {
        out.push("user: required for auth password".into());
    }
    out
}

/// A netrc/curlrc value in double quotes (supported by curl since 7.84).
fn quoted(v: &str) -> String {
    format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Rejects control characters that would end a line in the files.
fn check_value<'a>(name: &str, v: &'a str) -> Result<&'a str, String> {
    if v.contains(['\r', '\n', '\0']) {
        Err(format!("{name} contains a line break"))
    } else {
        Ok(v)
    }
}

/// netrc for HTTP Basic (user + password or API token), or `None`.
pub fn netrc_for(src: &ImportSource, secrets: &Secrets) -> Result<Option<String>, String> {
    if src.kind != "jira" || src.auth != "password" {
        return Ok(None);
    }
    let Some((_, host)) = parse_url(src.url.as_deref().unwrap_or("")) else { return Ok(None) };
    let (Some(user), Some(secret)) = (some(&src.user), secrets.secret.as_deref().filter(|s| !s.is_empty())) else {
        return Err("user and password (or API token) are required".into());
    };
    Ok(Some(format!("machine {host}\nlogin {}\npassword {}\n", quoted(check_value("user", user)?), quoted(check_value("password", secret)?))))
}

/// curl configuration (`.curlrc`, read by the curl gather-jira calls):
/// bearer token, CA certificates, client certificate and proxy. `files`
/// maps a configured file to the path curl sees (e.g. inside the container).
pub fn curlrc_for(src: &ImportSource, secrets: &Secrets, files: &mut dyn FnMut(&str) -> Result<String, String>) -> Result<String, String> {
    let mut lines = vec!["# VisualDocDir import – temporary, deleted after the import".to_string(), "fail-with-body".into(), "show-error".into()];
    if src.auth == "token" {
        let Some(t) = secrets.secret.as_deref().filter(|s| !s.is_empty()) else { return Err("the personal access token is missing".into()) };
        lines.push(format!("header = {}", quoted(&format!("Authorization: Bearer {}", check_value("token", t)?))));
    }
    if let Some(f) = some(&src.ca_file) {
        lines.push(format!("cacert = {}", quoted(&files(f)?)));
    }
    if let Some(f) = some(&src.client_cert) {
        lines.push(format!("cert = {}", quoted(&files(f)?)));
    }
    if let Some(f) = some(&src.client_key) {
        lines.push(format!("key = {}", quoted(&files(f)?)));
    }
    if let Some(p) = secrets.key_passphrase.as_deref().filter(|s| !s.is_empty()) {
        lines.push(format!("pass = {}", quoted(check_value("pass phrase", p)?)));
    }
    if let Some(p) = some(&src.proxy) {
        lines.push(format!("proxy = {}", quoted(check_value("proxy", p)?)));
    }
    if let Some(p) = some(&src.no_proxy) {
        lines.push(format!("noproxy = {}", quoted(check_value("noProxy", p)?)));
    }
    Ok(lines.join("\n") + "\n")
}

/// Progress line of gather-jira: `Gather JIRA (<url>): page <start>/<total> (<max>)`.
pub fn parse_progress(line: &str) -> Option<(u64, u64, u64)> {
    let i = line.find("Gather JIRA (")?;
    let rest = &line[i..];
    let p = rest.find("): page ")?;
    let rest = &rest[p + "): page ".len()..];
    let (start, rest) = rest.split_once('/')?;
    let (total, rest) = rest.split_once(" (")?;
    let page = rest.split(')').next()?;
    Some((start.trim().parse().ok()?, total.trim().parse().ok()?, page.trim().parse().ok()?))
}

/// Messages for typical failures of gather-jira and gather-doors, from the log.
pub fn explain(log: &str, de: bool) -> Option<String> {
    let l = log.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| l.contains(&w.to_ascii_lowercase()));
    let t = |en: &str, german: &str| Some(if de { german.to_string() } else { en.to_string() });
    if has(&["returned error: 401", "status 401", "you are not authenticated"]) {
        return t("Authentication failed (HTTP 401): check user and password/token.", "Anmeldung fehlgeschlagen (HTTP 401): Benutzer und Passwort/Token prüfen.");
    }
    if has(&["returned error: 403"]) {
        return t(
            "Access denied (HTTP 403): the user may not read the issues or must solve a CAPTCHA in the browser first.",
            "Zugriff verweigert (HTTP 403): Der Benutzer darf die Vorgänge nicht lesen oder muss zuerst im Browser ein CAPTCHA lösen.",
        );
    }
    if has(&["returned error: 400"]) {
        return t("Jira rejected the query (HTTP 400): check the JQL.", "Jira hat die Abfrage abgelehnt (HTTP 400): JQL prüfen.");
    }
    if has(&["returned error: 404"]) {
        return t("Not found (HTTP 404): check the server URL (without /rest/api/2).", "Nicht gefunden (HTTP 404): Server-URL prüfen (ohne /rest/api/2).");
    }
    if has(&["ssl certificate problem", "unable to get local issuer", "self signed", "self-signed"]) {
        return t("The server certificate is not trusted: configure the CA certificates.", "Dem Server-Zertifikat wird nicht vertraut: CA-Zertifikate angeben.");
    }
    if has(&["could not resolve host", "failed to connect", "connection refused", "timed out"]) {
        return t("The server cannot be reached from the build backend: check URL and proxy.", "Der Server ist vom Build-Backend aus nicht erreichbar: URL und Proxy prüfen.");
    }
    if log.contains("VDD: no issues") {
        return t("The query returned no issues.", "Die Abfrage hat keine Vorgänge geliefert.");
    }
    if log.contains("VDD: module directory") {
        return t(
            "The module directory of the import is not in the DOORS data; check the module directory of the import.",
            "Das Modulverzeichnis des Imports ist nicht in den DOORS-Daten; Modulverzeichnis des Imports prüfen.",
        );
    }
    if has(&["win-doors-installer", "wine-doors", "requirefile"]) {
        return t(
            "The DOORS client is not in the Nix store (DocDir's wine-doors needs the DOORS installer). Use DocDir's gather service instead (no data server).",
            "Der DOORS-Client ist nicht im Nix-Store (DocDirs wine-doors braucht den DOORS-Installer). Stattdessen DocDirs Gather-Dienst verwenden (ohne Datenserver).",
        );
    }
    if has(&["xhost", "cannot open display"]) {
        return t("gather-doors found no X server (xvfb-run).", "gather-doors hat keinen X-Server gefunden (xvfb-run).");
    }
    None
}

/// Number of fragments (directories with `name.txt`) below `dir`.
pub fn count_fragments(dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .filter(|e| e.path().is_dir() && !e.file_name().to_string_lossy().starts_with('@'))
        .map(|e| usize::from(e.path().join("name.txt").is_file()) + count_fragments(&e.path()))
        .sum()
}

/// Display copy of an import-doors WorkingDir (never built): the module
/// gets the import name as alias, and the meta parts `meta.json.<n>` –
/// merged by DocDir's redo rule when building – are merged into `meta.json`.
pub fn prepare_doors_display(workdir: &Path, alias: &str) {
    if !workdir.join("alias.txt").exists() {
        let _ = fs::write(workdir.join("alias.txt"), alias);
    }
    fn walk(dir: &Path) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        let entries: Vec<_> = entries.flatten().collect();
        let mut parts: Vec<(u64, PathBuf)> = entries
            .iter()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                let n = name.strip_prefix("meta.json.")?.parse().ok()?;
                Some((n, e.path()))
            })
            .collect();
        parts.sort();
        if !parts.is_empty() && !dir.join("meta.json").exists() {
            let mut meta = serde_json::Map::new();
            for (_, p) in &parts {
                if let Some(Value::Object(m)) = fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()) {
                    meta.extend(m);
                }
            }
            let _ = fs::write(dir.join("meta.json"), Value::Object(meta).to_string());
            for (_, p) in &parts {
                let _ = fs::remove_file(p);
            }
            for f in ["redo.target", "default.json.do"] {
                let _ = fs::remove_file(dir.join(f));
            }
        }
        for e in entries {
            if e.path().is_dir() && !e.file_name().to_string_lossy().starts_with('@') {
                walk(&e.path());
            }
        }
    }
    walk(workdir);
}

/// The `docdir.url` of a flake.
pub fn docdir_url(flake: &str) -> Option<String> {
    let i = flake.find("docdir.url")?;
    let rest = &flake[i + "docdir.url".len()..];
    let rest = rest.trim_start().strip_prefix('=')?.trim_start().strip_prefix('"')?;
    rest.split('"').next().map(str::to_string)
}

/// Minimal flake with DocDir and nixpkgs; with the collection's flake.lock it runs DocDir's tools.
pub fn tool_flake(docdir: &str) -> String {
    format!("{{\n  inputs = {{\n    docdir.url = \"{docdir}\";\n    nixpkgs.follows = \"docdir/nixpkgs\";\n  }};\n  outputs = _: {{ }};\n}}\n")
}

fn exec(cmd: &str, args: &[&str], cwd: &Path, env: &[(&str, &Path)]) -> Result<String, String> {
    exec_cmd(proc::local(cmd), args, cwd, env)
}

/// Runs `c` with `args`; stdout if it succeeded, else stderr as the error.
fn exec_cmd(mut c: Cmd, args: &[&str], cwd: &Path, env: &[(&str, &Path)]) -> Result<String, String> {
    let cmd = c.program().to_string_lossy().to_string();
    c.args(args).current_dir(cwd).stdin(Stdio::null()).hidden();
    for (k, v) in env {
        c.env(k, v);
    }
    let out = c.output().map_err(|e| format!("{cmd}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(format!("{cmd} {}: {}", args.first().unwrap_or(&""), String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// Commits `data_dir` as the next commit of branch `data/<input>` (orphan
/// history of the data, DocDir workflow) without touching the working tree
/// or the index. Pushing is up to the user.
pub fn commit_data(root: &Path, input: &str, data_dir: &Path, message: &str) -> Result<String, String> {
    let git_dir = exec("git", &["rev-parse", "--absolute-git-dir"], root, &[])?;
    let branch = format!("data/{input}");
    let index = std::env::temp_dir().join(format!("vdd-import-index-{:x}", crate::server::random_u64()));
    let r = (|| {
        let env = [("GIT_INDEX_FILE", index.as_path())];
        let git = |args: &[&str]| {
            let mut a = vec!["--git-dir", git_dir.as_str(), "--work-tree"];
            let wt = data_dir.to_string_lossy().to_string();
            a.push(&wt);
            a.extend_from_slice(args);
            exec("git", &a, data_dir, &env)
        };
        // The data is stored as it is (JSON with LF), independent of core.autocrlf.
        git(&["-c", "core.autocrlf=false", "add", "-A", "."])?;
        let tree = git(&["write-tree"])?;
        let parent = exec("git", &["--git-dir", &git_dir, "rev-parse", "--verify", "-q", &format!("refs/heads/{branch}")], root, &[]).unwrap_or_default();
        if !parent.is_empty() && exec("git", &["--git-dir", &git_dir, "rev-parse", &format!("{parent}^{{tree}}")], root, &[])? == tree {
            return Ok(format!("{branch} (unchanged)"));
        }
        let mut args = vec!["--git-dir", git_dir.as_str(), "commit-tree", tree.as_str(), "-m", message];
        if !parent.is_empty() {
            args.extend(["-p", parent.as_str()]);
        }
        let commit = exec("git", &args, root, &[])?;
        let r#ref = format!("refs/heads/{branch}");
        let mut args = vec!["--git-dir", git_dir.as_str(), "update-ref", r#ref.as_str(), commit.as_str()];
        if !parent.is_empty() {
            args.push(parent.as_str());
        }
        exec("git", &args, root, &[])?;
        Ok(format!("{branch} ({})", &commit[..commit.len().min(8)]))
    })();
    let _ = fs::remove_file(&index);
    r
}

/// Copies the data into the Docker volume of imports (`/<alias>`).
fn copy_to_volume(image: &str, alias: &str, data_dir: &Path) -> Result<(), String> {
    let script = format!("rm -rf '/import/{alias}' && mkdir -p '/import/{alias}' && cp -r /d/. '/import/{alias}/'");
    exec(
        "docker",
        &["run", "--rm", "-v", &format!("{IMPORT_VOLUME}:/import"), "-v", &format!("{}:/d:ro", data_dir.display()), image, "sh", "-c", &script],
        data_dir,
        &[],
    )
    .map(|_| ())
}

/// Private temporary directory, removed when dropped (credentials, IMP-003).
struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> std::io::Result<TempDir> {
        let d = std::env::temp_dir().join(format!("{prefix}{:016x}", crate::server::random_u64()));
        fs::create_dir_all(&d)?;
        Ok(TempDir(d))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn set_what(jobs: &Jobs, key: &str, what: String) {
    if let Some(j) = jobs.lock().unwrap().get_mut(key) {
        j.what = what;
    }
}

/// Starts an import in the background (job key `import:<alias>`); `false`
/// if it is running already.
pub fn start(jobs: &Jobs, cfg: &BuildSettings, src: ImportSource, frame: ImportFrame, secrets: Secrets, de: bool) -> bool {
    let key = format!("import:{}", frame.info.alias);
    let what = format!("{} {}", if src.kind == "doors" { "DOORS" } else { "Jira" }, frame.info.alias);
    let cfg = cfg.clone();
    let (dir, alias) = (frame.dir.clone(), frame.info.alias.clone());
    docdir::spawn_job(jobs, &key, &dir, &alias, "import", what, None, move |jobs, key| run(jobs, key, &cfg, &src, &frame, &secrets, de))
}

/// Runs an import: DocDir's gather tool writes the data into
/// `.vdd/import/<alias>/data` – for DOORS usually DocDir's gather service
/// has pushed it to `data/doors-<alias>` and it is fetched –, DocDir's
/// converter creates the WorkingDir for display (`…/workdir`), and the data
/// is stored according to the frame.
fn run(jobs: &Jobs, key: &str, cfg: &BuildSettings, src: &ImportSource, frame: &ImportFrame, secrets: &Secrets, de: bool) -> Outcome {
    let t = |en: String, german: String| if de { german } else { en };
    let log = |s: &str| log_to(jobs, key, s);
    let problems = validate_source(src);
    if !problems.is_empty() {
        return Outcome::NotStarted(t(format!("import {} is incomplete: {}", src.name, problems.join("; ")), format!("Import {} ist unvollständig: {}", src.name, problems.join("; "))));
    }
    let Some(root) = frame.root.clone() else {
        return Outcome::NotStarted(t(format!("no flake.nix found above {}", frame.dir.display()), format!("keine flake.nix über {}", frame.dir.display())));
    };
    let alias = frame.info.alias.as_str();
    let input = frame.info.input.as_str();
    let jira = src.kind == "jira";
    let doors_service = src.kind == "doors" && !gathers_doors(src);
    let backend = match cfg.backend.as_str() {
        "nix" | "docker" => cfg.backend.clone(),
        _ if available("nix") => "nix".into(),
        _ if available("docker") => "docker".into(),
        _ => String::new(),
    };
    if backend.is_empty() || (backend == "docker" && !available("docker")) {
        return Outcome::NotStarted(t(
            "neither Nix nor a running Docker was found – start Docker (e.g. Rancher Desktop) or install Nix".into(),
            "weder Nix noch ein laufendes Docker gefunden – bitte Docker starten (z. B. Rancher Desktop) oder Nix installieren".into(),
        ));
    }
    let docker = backend == "docker";
    let base = root.join(".vdd").join("import").join(alias);
    let next = root.join(".vdd").join("import").join(format!("{alias}.new"));
    let _ = fs::remove_dir_all(&next);
    if let Err(e) = fs::create_dir_all(next.join("data")).and_then(|_| fs::create_dir_all(next.join("workdir"))) {
        return Outcome::NotStarted(format!("{}: {e}", next.display()));
    }
    let fail = |o: Outcome| {
        let _ = fs::remove_dir_all(&next);
        o
    };
    let what = if jira {
        format!("Jira import {}: {} – {}", src.name, src.url.as_deref().unwrap_or(""), src.jql.as_deref().unwrap_or(""))
    } else if doors_service {
        format!("DOORS import {}: data/{input} (DocDir gather service)", src.name)
    } else {
        format!("DOORS import {}: {}", src.name, src.dataserver.as_deref().unwrap_or(""))
    };
    log(&format!("[VisualDocDir {}] {what} ({backend})\n", docdir::stamp()));
    if proc::offline() {
        // ENV-006: the one exception of the offline mode, stated in the log.
        log(&t(
            "[VisualDocDir] offline mode: only this DocDir import runs with network\n".into(),
            "[VisualDocDir] Offline-Modus: nur dieser DocDir-Import läuft mit Netz\n".into(),
        ));
    }

    if doors_service {
        // The data branch of DocDir's gather service; a local branch is used as it is.
        let remote = some(&src.remote).unwrap_or("origin");
        let r#ref = format!("refs/heads/data/{input}");
        match exec_cmd(proc::import("git"), &["fetch", remote, &format!("+{}:{}", r#ref, r#ref)], &root, &[]) {
            Ok(_) => log(&format!("[VisualDocDir] fetched {remote} data/{input}\n")),
            Err(e) => log(&format!("[VisualDocDir] fetch of data/{input} from {remote} failed: {e}\n")),
        }
        if !docdir::extract_branch(&root, input, &next.join("data")) {
            return fail(Outcome::FailedWith(t(
                format!("branch data/{input} not found – it is written by DocDir's gather-doors service (or configure a data server to run gather-doors here)"),
                format!("Branch data/{input} nicht gefunden – ihn schreibt DocDirs gather-doors-Dienst (oder einen Datenserver angeben, um gather-doors hier auszuführen)"),
            )));
        }
    }

    // Credentials and tool flake: private temporary directory, always removed (IMP-003).
    let tmp = match TempDir::new("vdd-import-") {
        Ok(d) => d,
        Err(e) => return fail(Outcome::NotStarted(e.to_string())),
    };
    let flake_text = fs::read_to_string(root.join("flake.nix")).unwrap_or_default();
    let flake_dir = tmp.0.join("flake");
    let secret_dir = tmp.0.join("secrets");
    let prepared = (|| -> Result<(), String> {
        fs::create_dir_all(&flake_dir).map_err(|e| e.to_string())?;
        fs::create_dir_all(&secret_dir).map_err(|e| e.to_string())?;
        fs::write(flake_dir.join("flake.nix"), tool_flake(&docdir_url(&flake_text).unwrap_or_else(|| "github:sandroro/DocDir".into()))).map_err(|e| e.to_string())?;
        if root.join("flake.lock").is_file() {
            fs::copy(root.join("flake.lock"), flake_dir.join("flake.lock")).map_err(|e| e.to_string())?;
        }
        fs::write(secret_dir.join("collection-flake.nix"), docdir::container_flake(&flake_text)).map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(e) = prepared {
        return fail(Outcome::NotStarted(e));
    }
    let secret_path = if docker { "/secrets".to_string() } else { secret_dir.display().to_string() };
    let mut files: Vec<(PathBuf, String)> = Vec::new();
    let mut map_file = |f: &str| -> Result<String, String> {
        let abs = if Path::new(f).is_absolute() { PathBuf::from(f) } else { root.join(f) };
        if !docker {
            return Ok(abs.display().to_string());
        }
        if let Some((_, m)) = files.iter().find(|(p, _)| *p == abs) {
            return Ok(m.clone());
        }
        let name = format!("f{}-{}", files.len(), abs.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
        fs::copy(&abs, secret_dir.join(&name)).map_err(|e| format!("{}: {e}", abs.display()))?;
        files.push((abs, format!("/secrets/{name}")));
        Ok(format!("/secrets/{name}"))
    };

    const F: &str = "--extra-experimental-features 'nix-command flakes'";
    let shell = |pkgs: &str| format!("nix {F} shell --inputs-from \"path:$VDD_FLAKE\" {pkgs} -c");
    let mut env: Vec<(String, String)> = vec![("VDD_SECRETS".into(), secret_path.clone())];
    let mut lines: Vec<String> = vec!["set -eu".into()];
    let setup = (|| -> Result<(), String> {
        if jira {
            let netrc = netrc_for(src, secrets)?;
            if let Some(n) = &netrc {
                fs::write(secret_dir.join("netrc"), n).map_err(|e| e.to_string())?;
                env.push(("NETRC".into(), format!("{secret_path}/netrc")));
            }
            fs::write(secret_dir.join(".curlrc"), curlrc_for(src, secrets, &mut map_file)?).map_err(|e| e.to_string())?;
            env.push(("JIRA_URL".into(), src.url.as_deref().unwrap_or("").trim_end_matches('/').to_string()));
            env.push(("JIRA_JQL".into(), src.jql.clone().unwrap_or_default()));
            env.push(("CURL_HOME".into(), secret_path.clone()));
            lines.extend([
                "cd \"$VDD_OUT/data\"".to_string(),
                format!("{} gather-jira -s \"$JIRA_URL\" \"$JIRA_JQL\"", shell("docdir#docdir.gather-jira")),
                "set -- \"$VDD_OUT\"/data/*.json".into(),
                "[ -e \"$1\" ] || { echo 'VDD: no issues'; exit 3; }".into(),
                "echo \"VDD: converting $# issues\"".into(),
                "cd \"$VDD_OUT/workdir\"".into(),
                format!("{} docdir-import-jira \"$JIRA_JQL\" \"$JIRA_URL\" \"$@\"", shell("docdir#docdir.import-jira")),
            ]);
        } else {
            if !doors_service {
                // gather-doors as DocDir's service runs it: user, password file, modules, servers.
                fs::write(secret_dir.join("password"), secrets.secret.as_deref().unwrap_or("")).map_err(|e| e.to_string())?;
                fs::write(secret_dir.join("mods.csv"), modules_csv(src.modules.as_deref().unwrap_or(&[]))?).map_err(|e| e.to_string())?;
                env.push(("DOORS_USER".into(), src.user.clone().unwrap_or_default()));
                env.push(("DOORS_DATASERVER".into(), src.dataserver.clone().unwrap_or_default()));
                env.push(("DOORS_LICENSE".into(), src.licenseserver.clone().unwrap_or_default()));
                lines.extend([
                    "cd \"$VDD_OUT/data\"".to_string(),
                    "echo \"VDD: gathering DOORS modules\"".into(),
                    format!(
                        "{} xvfb-run -d gather-doors \"$DOORS_USER\" \"$VDD_SECRETS/password\" \"$VDD_SECRETS/mods.csv\" \"$DOORS_DATASERVER\" \"$DOORS_LICENSE\"",
                        shell("docdir#docdir.gather-doors nixpkgs#xvfb-run")
                    ),
                ]);
            }
            // Conversion as in the build: the collection's `doc.<alias>.workdir`;
            // other imports of the collection get an empty directory.
            let others: Vec<String> = flake_imports(&flake_text).into_iter().filter(|i| i.input != input).map(|i| format!("--override-input {} path:/tmp/vdd-empty", i.input)).collect();
            env.push(("DOORS_MODULE".into(), frame.info.module.clone().unwrap_or_default()));
            env.push(("VDD_ALIAS".into(), alias.to_string()));
            env.push(("VDD_INPUT".into(), input.to_string()));
            env.push(("VDD_OTHERS".into(), others.join(" ")));
            lines.extend([
                "M=\"$VDD_OUT/data/$DOORS_MODULE\"".to_string(),
                "[ -d \"$M\" ] || { echo \"VDD: module directory '$DOORS_MODULE' not in the data\"; exit 3; }".into(),
                "echo \"VDD: converting\"".into(),
                "mkdir -p /tmp/vdd-empty".into(),
                "C=\"$VDD_COLL\"".into(),
                // Docker: copy without .git/.vdd (Windows bind mounts are slow; the data comes from /out).
                // …with host paths of data branches replaced (docdir::container_flake).
                "if [ -n \"${VDD_COPY:-}\" ]; then mkdir -p /tmp/vdd-coll && tar -C \"$VDD_COLL\" --exclude=./.git --exclude=./.vdd --exclude='./result*' -cf - . | tar -C /tmp/vdd-coll -xf - && C=/tmp/vdd-coll && cp \"$VDD_SECRETS/collection-flake.nix\" \"$C/flake.nix\"; fi".into(),
                "E=$(mktemp -d)".into(),
                format!("nix {F} --option sandbox false build \"path:$C#legacyPackages.x86_64-linux.doc.$VDD_ALIAS.workdir\" --override-input \"$VDD_INPUT\" \"path:$VDD_OUT/data\" $VDD_OTHERS -L -o \"$E/wd\""),
                "cp -rL \"$E/wd/.\" \"$VDD_OUT/workdir/\"".into(),
                "chmod -R u+w \"$VDD_OUT/workdir\"".into(),
                "rm -rf \"$VDD_OUT/workdir/nix-support\"".into(),
            ]);
        }
        Ok(())
    })();
    if let Err(e) = setup {
        return fail(Outcome::NotStarted(e));
    }
    if docker {
        env.extend([("VDD_OUT".into(), "/out".into()), ("VDD_FLAKE".into(), "/flake".into()), ("VDD_COLL".into(), "/coll".into()), ("VDD_COPY".into(), "1".into())]);
    } else {
        env.extend([
            ("VDD_OUT".into(), next.display().to_string()),
            ("VDD_FLAKE".into(), flake_dir.display().to_string()),
            ("VDD_COLL".into(), root.display().to_string()),
        ]);
    }
    let script = lines.join("\n");
    let cancel = cancel_flag(jobs, key);
    let container = format!("vdd-import-{}-{}", std::process::id(), crate::server::random_u64() % 1_000_000);
    let mut cmd = if docker {
        let mut c = proc::import("docker");
        c.args(["run", "--rm", "--name", &container]);
        if !cfg.nix_store_volume.is_empty() {
            c.args(["-v", &format!("{}:/nix", cfg.nix_store_volume)]);
        }
        c.args(["-v", &format!("{}:/flake:ro", flake_dir.display()), "-v", &format!("{}:/secrets:ro", secret_dir.display()), "-v", &format!("{}:/out", next.display())]);
        if !jira {
            c.args(["-v", &format!("{}:/coll:ro", root.display())]);
        }
        for (k, v) in &env {
            c.args(["-e", &format!("{k}={v}")]);
        }
        for k in ["HTTP_PROXY", "HTTPS_PROXY", "NO_PROXY", "http_proxy", "https_proxy", "no_proxy"] {
            if let Ok(v) = std::env::var(k) {
                c.args(["-e", &format!("{k}={v}")]);
            }
        }
        c.args([crate::image::for_import(&cfg.docker_image), "sh", "-c", &script]);
        c
    } else {
        let mut c = proc::import("sh");
        c.args(["-c", &script]).envs(env.iter().map(|(k, v)| (k, v)));
        c
    };
    let kill = || {
        if docker {
            let _ = exec("docker", &["kill", &container], &root, &[]);
        }
    };
    let progress = {
        let (jobs, key, name) = (Arc::clone(jobs), key.to_string(), src.name.clone());
        Arc::new(move |line: &str| {
            let msg = if let Some((start, total, page)) = parse_progress(line) {
                if start == 0 && total == page + 1 {
                    Some(if de { "erste Seite …".to_string() } else { "first page…".to_string() })
                } else if de {
                    Some(format!("Vorgänge {}–{} von {total}", start + 1, (start + page).min(total)))
                } else {
                    Some(format!("issues {}–{} of {total}", start + 1, (start + page).min(total)))
                }
            } else if line.starts_with("VDD: gathering") {
                Some(if de { "DOORS-Module abrufen (DOORS-Client) …".into() } else { "gathering DOORS modules (DOORS client)…".into() })
            } else if line.starts_with("VDD: converting") {
                Some(if de { "in DocDir-WorkingDir umwandeln …".into() } else { "converting into a DocDir WorkingDir…".into() })
            } else {
                None
            };
            if let Some(m) = msg {
                set_what(&jobs, &key, format!("{name}: {m}"));
            }
        })
    };
    let mask: Vec<String> = [secrets.secret.clone(), secrets.key_passphrase.clone()].into_iter().flatten().collect();
    let (code, text) = run_masked(jobs, key, &mut cmd, &cancel, &kill, &mask, progress);
    drop(tmp);
    if cancel.load(Ordering::SeqCst) {
        return fail(Outcome::Cancelled);
    }
    if code != 0 {
        let why = explain(&text, de).unwrap_or_else(|| t(format!("import {} failed (exit code {code})", src.name), format!("Import {} fehlgeschlagen (Exit-Code {code})", src.name)));
        return fail(Outcome::FailedWith(why));
    }

    let count = if jira {
        // What was gathered, as DocDir's gather service records it (mergeIssues reads it).
        let inputs = serde_json::json!({ "url": src.url.as_deref().unwrap_or("").trim_end_matches('/'), "jql": src.jql });
        let _ = fs::write(next.join("data").join("inputs.json"), format!("{inputs}\n"));
        fs::read_dir(next.join("data"))
            .map(|d| d.flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".json") && e.file_name() != "inputs.json").count())
            .unwrap_or(0)
    } else {
        prepare_doors_display(&next.join("workdir"), alias);
        count_fragments(&next.join("workdir"))
    };
    let _ = fs::remove_dir_all(&base);
    if let Err(e) = fs::rename(&next, &base) {
        return fail(Outcome::FailedWith(format!("{}: {e}", base.display())));
    }
    let data = base.join("data");
    let stored = match frame.info.storage {
        Storage::Branch if doors_service => t(format!("branch data/{input} (DocDir gather service)"), format!("Branch data/{input} (DocDir-Gather-Dienst)")),
        Storage::Branch => {
            let msg = format!("update {input} {}", if jira { src.jql.as_deref().unwrap_or("") } else { "DOORS export" });
            match commit_data(&root, input, &data, &msg) {
                Ok(s) => t(format!("branch {s} – push it for others and the CI build"), format!("Branch {s} – für andere und den CI-Build pushen")),
                Err(e) => return Outcome::FailedWith(e),
            }
        }
        Storage::Volume => {
            if let Err(e) = copy_to_volume(crate::image::for_import(&cfg.docker_image), alias, &data) {
                return Outcome::FailedWith(e);
            }
            let _ = fs::remove_dir_all(&data);
            t(format!("Docker volume {IMPORT_VOLUME}:/{alias}"), format!("Docker-Volume {IMPORT_VOLUME}:/{alias}"))
        }
        Storage::Local => data.strip_prefix(&root).unwrap_or(&data).display().to_string(),
    };
    let done = match (jira, de) {
        (true, true) => format!("{count} Vorgänge in {alias} importiert ({stored})"),
        (true, false) => format!("{count} issues imported into {alias} ({stored})"),
        (false, true) => format!("{count} DOORS-Objekte in {alias} importiert ({stored})"),
        (false, false) => format!("{count} DOORS objects imported into {alias} ({stored})"),
    };
    log(&format!("[VisualDocDir] {done}\n"));
    Outcome::Done(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jira() -> ImportSource {
        ImportSource {
            name: "Tickets".into(),
            kind: "jira".into(),
            url: Some("https://jira.example.org/".into()),
            jql: Some("project = ABC".into()),
            auth: "password".into(),
            user: Some("anna".into()),
            ..Default::default()
        }
    }

    #[test]
    fn credentials_files() {
        let s = Secrets { secret: Some("ge\"heim\\".into()), key_passphrase: None };
        assert_eq!(netrc_for(&jira(), &s).unwrap().unwrap(), "machine jira.example.org\nlogin \"anna\"\npassword \"ge\\\"heim\\\\\"\n");
        assert!(netrc_for(&jira(), &Secrets::default()).is_err());
        let bad = Secrets { secret: Some("a\nb".into()), key_passphrase: None };
        assert!(netrc_for(&jira(), &bad).is_err());
        let mut tok = jira();
        tok.auth = "token".into();
        tok.ca_file = Some("ca.pem".into());
        tok.proxy = Some("http://proxy:3128".into());
        let rc = curlrc_for(&tok, &s, &mut |f| Ok(format!("/secrets/{f}"))).unwrap();
        assert!(rc.contains("header = \"Authorization: Bearer ge\\\"heim\\\\\"") && rc.contains("cacert = \"/secrets/ca.pem\"") && rc.contains("proxy = \"http://proxy:3128\""), "{rc}");
        assert_eq!(netrc_for(&tok, &s).unwrap(), None);
    }

    #[test]
    fn validation_and_parsing() {
        assert!(validate_source(&jira()).is_empty());
        let mut j = jira();
        j.url = Some("ftp://x".into());
        j.user = None;
        assert_eq!(validate_source(&j).len(), 2);
        let mut d = ImportSource { name: "Lh".into(), kind: "doors".into(), auth: "none".into(), ..Default::default() };
        assert!(validate_source(&d).is_empty() && !needs_secret(&d));
        d.dataserver = Some("36677@doors".into());
        assert_eq!(validate_source(&d).len(), 3);
        assert!(needs_secret(&d));
        assert!(modules_csv(&["00001234,/Proj,Lastenheft".into()]).is_ok());
        assert!(modules_csv(&["xyz,/Proj,L".into()]).is_err());
        assert_eq!(parse_url("https://user@[::1]:8443/jira"), Some(("https", "::1")));
        assert_eq!(parse_progress("Gather JIRA (https://j): page 50/120 (50)"), Some((50, 120, 50)));
        assert_eq!(docdir_url("  docdir.url = \"github:X/DocDir/abc\";").as_deref(), Some("github:X/DocDir/abc"));
        assert!(explain("curl: (22) The requested URL returned error: 401", true).unwrap().contains("401"));
    }

    #[test]
    fn doors_display_merges_meta_parts() {
        let d = std::env::temp_dir().join(format!("vdd-app-doors-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("M/10")).unwrap();
        fs::write(d.join("M/10/name.txt"), "urn:uuid:x").unwrap();
        fs::write(d.join("M/10/meta.json.2"), r#"{"b":2,"a":3}"#).unwrap();
        fs::write(d.join("M/10/meta.json.1"), r#"{"a":1}"#).unwrap();
        fs::write(d.join("M/10/redo.target"), "").unwrap();
        prepare_doors_display(&d.join("M"), "Lh");
        let meta: Value = serde_json::from_str(&fs::read_to_string(d.join("M/10/meta.json")).unwrap()).unwrap();
        assert_eq!((meta["a"].as_i64(), meta["b"].as_i64()), (Some(3), Some(2)));
        assert!(!d.join("M/10/redo.target").exists() && !d.join("M/10/meta.json.1").exists());
        assert_eq!(fs::read_to_string(d.join("M/alias.txt")).unwrap(), "Lh");
        assert_eq!(count_fragments(&d.join("M")), 1);
        let _ = fs::remove_dir_all(&d);
    }
}
