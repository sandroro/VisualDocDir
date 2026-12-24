//! DocDir builds in the standalone app (PRV-002, CHK-002, EDT-015, PLT-006)
//! – the Rust port of `editors/vscode/src/build.ts`: the working tree of the
//! collection is copied to a staging directory (CRLF → LF), DocDir's
//! pipeline runs through Nix – natively or in a Docker container with Nix –
//! with imported data as flake inputs, and the result, the log and the
//! messages at the elements are kept per document for the editor windows.
//!
//! dd:urn:uuid:3ab2b1a6-e2a7-421a-97b0-f5e2bdc8b848?rel=implement

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use vdd_core::proc::{self, Cmd};
use vdd_lsp::state::BuildDiagnostic;

use crate::buildlog;
use crate::image;
use crate::settings::BuildSettings;

/// Docker volume with imported data (as `IMPORT_VOLUME` in importer.ts).
pub const IMPORT_VOLUME: &str = "vdd-import";

/// Stages offered for building (as `formats()` in build.ts).
pub const STAGES: &[&str] = &["html", "html-one", "pdf", "full", "list", "log-annotations"];

/// Largest log kept in memory; older output is dropped.
const LOG_LIMIT: usize = 4 * 1024 * 1024;

/// One build of a document (the last one is kept until the next).
#[derive(Debug)]
pub struct Job {
    pub doc: PathBuf,
    pub alias: String,
    pub stage: String,
    /// `running`, `finished`, `failed`, `cancelled`.
    pub state: &'static str,
    /// Shown in the editor: `<alias> (<stage>)` or why the build did not start.
    pub what: String,
    pub log: String,
    pub started: Instant,
    pub seconds: u64,
    /// Main output of a successful build.
    pub file: Option<PathBuf>,
    pub diagnostics: Vec<BuildDiagnostic>,
    /// Increases with every change of `state` (editor windows compare it).
    pub seq: u64,
    /// Open the DocDir view (at this URN) after a successful build.
    pub open_view: Option<Option<String>>,
    /// Messages handed to the language server state.
    pub applied: bool,
    cancel: Arc<AtomicBool>,
}

impl Job {
    pub fn running(&self) -> bool {
        self.state == "running"
    }

    /// Asks the running build to stop (process and container are ended).
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

/// Builds by document (`path_key` of the article directory).
pub type Jobs = Arc<Mutex<HashMap<String, Job>>>;

pub fn stamp() -> String {
    let s = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) % 86400;
    format!("{:02}:{:02}:{:02} UTC", s / 3600, s / 60 % 60, s % 60)
}

fn append(jobs: &Jobs, key: &str, text: &str) {
    if let Ok(mut j) = jobs.lock() {
        if let Some(job) = j.get_mut(key) {
            job.log.push_str(text);
            if job.log.len() > LOG_LIMIT {
                let mut cut = job.log.len() - LOG_LIMIT / 2;
                while !job.log.is_char_boundary(cut) {
                    cut += 1;
                }
                job.log.replace_range(..cut, "[…]\n");
            }
        }
    }
}

/// DocDir's stage log-annotations fails with this jq error when the document
/// has no build message at all (`.annos.an` is null): no error of the document.
const NO_MESSAGES: &str = "Cannot iterate over null";

pub fn no_build_messages(log: &str) -> bool {
    log.contains(NO_MESSAGES) && log.contains("log-annotations")
}

fn no_messages_line(de: bool) -> String {
    if de {
        "[VisualDocDir] Keine Build-Meldungen: Das Dokument baut ohne Warnungen.\n".into()
    } else {
        "[VisualDocDir] No build messages: the document builds without warnings.\n".into()
    }
}

/// Flake attribute name of a document: imported content lives in
/// `.vdd/import/<name>/workdir/…` and is built as the import `<name>`, not
/// under the alias of its display copy (IMP-004).
pub fn build_alias(doc: &Path, alias: &str) -> String {
    let parts: Vec<String> = doc.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    for i in 0..parts.len().saturating_sub(3) {
        if parts[i] == ".vdd" && parts[i + 1] == "import" && parts[i + 3] == "workdir" {
            return parts[i + 2].clone();
        }
    }
    alias.to_string()
}

/// Nearest directory at or above `dir` with a `flake.nix`.
pub fn flake_dir(dir: &Path) -> Option<PathBuf> {
    dir.ancestors().find(|d| d.join("flake.nix").is_file()).map(Path::to_path_buf)
}

/// The HTML export of the last build of a document: (directory, file).
pub fn html_build(doc: &Path, alias: &str) -> Option<(PathBuf, PathBuf)> {
    let root = flake_dir(doc)?;
    for stage in ["html", "html-one"] {
        let out = root.join(".vdd").join("build").join(format!("{alias}-{stage}"));
        for base in [out.clone(), out.join("result")] {
            let file = base.join(format!("{alias}.html"));
            if file.is_file() {
                return Some((base, file));
            }
        }
    }
    None
}

/// State of the sources a build shows, in milliseconds since 1970: its start,
/// written by a successful build (`<alias>-<stage>.time`, as in build.ts).
/// Changes during the build are newer. Without the file: time of the result –
/// of Nix's link, files in the store are from 1970.
pub fn build_time(base: &Path, file: &Path) -> Option<u64> {
    let link = base.file_name().is_some_and(|n| n == "result");
    let out = if link { base.parent()? } else { base };
    let started = fs::read_to_string(time_file(out)).ok().and_then(|s| s.trim().parse().ok());
    started.or_else(|| modified_ms(&if link { fs::symlink_metadata(base) } else { fs::metadata(file) }.ok()?))
}

fn time_file(out: &Path) -> PathBuf {
    out.with_file_name(format!("{}.time", out.file_name().unwrap_or_default().to_string_lossy()))
}

fn unix_ms(t: SystemTime) -> Option<u64> {
    t.duration_since(SystemTime::UNIX_EPOCH).ok().map(|d| d.as_millis() as u64)
}

pub fn modified_ms(m: &fs::Metadata) -> Option<u64> {
    m.modified().ok().and_then(unix_ms)
}

fn skip(name: &str) -> bool {
    [".git", "node_modules", "target", ".direnv", "out", "server"].contains(&name) || name.starts_with("result") || name.ends_with(".vsix")
}

/// Copies the working tree for the build (without Git, build output and tools).
pub fn copy_tree(src: &Path, dst: &Path, top: bool) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for e in fs::read_dir(src)?.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if skip(&name) {
            continue;
        }
        let p = e.path();
        if top && name == ".vdd" {
            // Earlier build output is not part of the input.
            fs::create_dir_all(dst.join(".vdd"))?;
            for i in fs::read_dir(&p)?.flatten().filter(|i| i.file_name() != "build") {
                let to = dst.join(".vdd").join(i.file_name());
                if i.path().is_dir() {
                    copy_tree(&i.path(), &to, false)?;
                } else {
                    fs::copy(i.path(), to)?;
                }
            }
            continue;
        }
        let ft = e.file_type()?;
        if ft.is_dir() || (ft.is_symlink() && p.is_dir()) {
            copy_tree(&p, &dst.join(&name), false)?;
        } else if p.is_file() {
            fs::copy(&p, dst.join(&name))?;
        }
    }
    Ok(())
}

/// CRLF → LF in the text files of the staging copy (DocDir's shell scripts
/// break under Linux otherwise); files with NUL bytes are binary.
pub fn normalize_line_endings(dir: &Path) -> usize {
    let mut changed = 0;
    let Ok(entries) = fs::read_dir(dir) else { return 0 };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            changed += normalize_line_endings(&p);
            continue;
        }
        if fs::metadata(&p).map(|m| m.len() > 20 * 1024 * 1024).unwrap_or(true) {
            continue;
        }
        let Ok(buf) = fs::read(&p) else { continue };
        if buf.contains(&0) || !buf.windows(2).any(|w| w == b"\r\n") {
            continue;
        }
        let mut out = Vec::with_capacity(buf.len());
        for (i, &b) in buf.iter().enumerate() {
            if !(b == b'\r' && buf.get(i + 1) == Some(&b'\n')) {
                out.push(b);
            }
        }
        if fs::write(&p, out).is_ok() {
            changed += 1;
        }
    }
    changed
}

/// An import input of a collection flake (IMP-005).
#[derive(Debug, Clone, PartialEq)]
pub struct FlakeImport {
    pub input: String,
    pub kind: String,
    pub alias: String,
    pub url: String,
    /// `branch`, `local` or `volume`.
    pub storage: String,
}

/// `  jira-Name = { url = "…"; flake = false; }; # vdd:import branch` lines.
pub fn flake_imports(flake: &str) -> Vec<FlakeImport> {
    let mut out = Vec::new();
    for line in flake.lines() {
        let l = line.trim();
        let Some((input, rest)) = l.split_once(" = { url = \"") else { continue };
        let Some((url, rest)) = rest.split_once("\"; flake = false; }; # vdd:import ") else { continue };
        let storage = rest.trim();
        let Some((kind, alias)) = input.split_once('-') else { continue };
        let ok_kind = !kind.is_empty() && kind.chars().all(|c| c.is_ascii_lowercase());
        let ok_alias = !alias.is_empty() && alias.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-');
        if ok_kind && ok_alias && ["branch", "local", "volume"].contains(&storage) {
            out.push(FlakeImport { input: input.into(), kind: kind.into(), alias: alias.into(), url: url.into(), storage: storage.into() });
        }
    }
    out
}

/// `flake.nix` for a build in a container: data branches of a collection
/// without remote are referenced as `git+file://<host path>` (on Windows
/// `C:/…`), which Nix in the Linux container cannot even parse – although
/// every import input is overridden. Such inputs get the local data path
/// instead (it is overridden as well); everything else stays as it is.
pub fn container_flake(flake: &str) -> String {
    let imports = flake_imports(flake);
    let mut out = String::with_capacity(flake.len());
    for line in flake.split_inclusive('\n') {
        let host_path = imports.iter().find(|i| i.url.starts_with("git+file:") && line.trim_start().starts_with(&format!("{} = {{ url = \"{}\";", i.input, i.url)));
        match host_path {
            Some(i) => out.push_str(&line.replacen(&format!("url = \"{}\"", i.url), &format!("url = \"path:./.vdd/import/{}/data\"", i.alias), 1)),
            None => out.push_str(line),
        }
    }
    out
}

fn git(root: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let mut c = proc::local("git");
    c.args(args).current_dir(root).stdin(Stdio::null()).stderr(Stdio::null()).hidden();
    let out = c.output().ok()?;
    out.status.success().then_some(out.stdout)
}

/// Copies the data branch `data/<input>` of the repository into `dir`.
pub fn extract_branch(root: &Path, input: &str, dir: &Path) -> bool {
    let r#ref = format!("refs/heads/data/{input}");
    if git(root, &["rev-parse", "--verify", "-q", &r#ref]).is_none() {
        return false;
    }
    let Some(list) = git(root, &["ls-tree", "-r", "--name-only", &r#ref]) else { return false };
    for f in String::from_utf8_lossy(&list).lines().filter(|f| !f.is_empty() && !f.split('/').any(|c| c == "..")) {
        let Some(content) = git(root, &["cat-file", "blob", &format!("{}:{f}", r#ref)]) else { return false };
        let to = dir.join(f);
        if let Some(p) = to.parent() {
            let _ = fs::create_dir_all(p);
        }
        if fs::write(&to, content).is_err() {
            return false;
        }
    }
    true
}

/// Main output of a stage below `dir` (the document's own file first).
pub fn find_output(dir: &Path, stage: &str, alias: &str) -> Option<PathBuf> {
    let want = match stage {
        "pdf" => ".pdf",
        "full" => ".xml",
        "list" | "log-annotations" => ".xlsx",
        _ => ".html",
    };
    fn walk(d: &Path, depth: u32, want: &str, files: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(d) else { return };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                if depth < 3 && name != "annotations" && name != ".annotations" {
                    walk(&p, depth + 1, want, files);
                }
            } else if name.ends_with(want) {
                files.push(p);
            }
        }
    }
    let mut files = Vec::new();
    walk(dir, 0, want, &mut files);
    for name in [format!("{alias}{want}"), "index.html".into(), "fragment.full.xml".into()] {
        if let Some(f) = files.iter().find(|f| f.file_name().is_some_and(|n| n.to_string_lossy() == name)) {
            return Some(f.clone());
        }
    }
    files.into_iter().next()
}

pub fn available(cmd: &str) -> bool {
    let mut c = proc::local(cmd);
    if cmd == "docker" {
        c.args(["info", "--format", "{{.ServerVersion}}"]);
    } else {
        c.arg("--version");
    }
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).hidden();
    let Ok(mut child) = c.spawn() else { return false };
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return s.success(),
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = child.kill();
                return false;
            }
        }
    }
}

/// Entry point of an image as JSON; none if it is not on this machine.
fn image_entrypoint(image: &str) -> Option<String> {
    let mut c = proc::local("docker");
    c.args(["image", "inspect", "--format", "{{json .Config.Entrypoint}}", image]).stdin(Stdio::null()).stderr(Stdio::null()).hidden();
    let out = c.output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Single-quotes an argument for `sh -c`.
pub fn sq(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Starts building `stage` of the document `doc` (alias `alias`) in the
/// background. Returns `false` if a build of the document is running.
pub fn start(jobs: &Jobs, cfg: &BuildSettings, doc: &Path, alias: &str, stage: &str, de: bool, open_view: Option<Option<String>>) -> bool {
    let cfg = cfg.clone();
    let (d, a, st) = (doc.to_path_buf(), alias.to_string(), stage.to_string());
    let key = vdd_core::path_key(doc);
    spawn_job(jobs, &key, doc, alias, stage, format!("{alias} ({stage})"), open_view, move |jobs, key| run(jobs, key, &cfg, &d, &a, &st, de))
}

/// Runs `work` in the background as job `key` (build or import); `false`
/// if the job is running already.
#[allow(clippy::too_many_arguments)]
pub fn spawn_job(
    jobs: &Jobs,
    key: &str,
    doc: &Path,
    alias: &str,
    stage: &str,
    what: String,
    open_view: Option<Option<String>>,
    work: impl FnOnce(&Jobs, &str) -> Outcome + Send + 'static,
) -> bool {
    let key = key.to_string();
    {
        let mut j = jobs.lock().unwrap();
        if j.get(&key).is_some_and(Job::running) {
            return false;
        }
        let seq = j.get(&key).map(|o| o.seq + 1).unwrap_or(1);
        j.insert(
            key.clone(),
            Job {
                doc: doc.to_path_buf(),
                alias: alias.into(),
                stage: stage.into(),
                state: "running",
                what,
                log: String::new(),
                started: Instant::now(),
                seconds: 0,
                file: None,
                diagnostics: Vec::new(),
                seq,
                open_view,
                applied: false,
                cancel: Arc::new(AtomicBool::new(false)),
            },
        );
    }
    let jobs = Arc::clone(jobs);
    std::thread::spawn(move || {
        let outcome = work(&jobs, &key);
        let mut j = jobs.lock().unwrap();
        if let Some(job) = j.get_mut(&key) {
            job.seconds = job.started.elapsed().as_secs();
            match outcome {
                Outcome::Ok(file, diags) => {
                    job.state = "finished";
                    job.file = Some(file);
                    job.diagnostics = diags;
                }
                Outcome::Done(what) => {
                    job.state = "finished";
                    job.what = what;
                }
                Outcome::Failed(diags) => {
                    job.state = "failed";
                    job.diagnostics = diags;
                }
                Outcome::FailedWith(why) => {
                    job.state = "failed";
                    job.log.push_str(&format!("[VisualDocDir] {why}
"));
                    job.what = why;
                }
                Outcome::NotStarted(why) => {
                    job.state = "failed";
                    job.log.push_str(&format!("[VisualDocDir] {why}\n"));
                    job.what = why;
                }
                Outcome::Cancelled => job.state = "cancelled",
            }
            job.seq += 1;
        }
    });
    true
}

/// Result of a background job.
pub enum Outcome {
    /// Build finished: main output and messages.
    Ok(PathBuf, Vec<BuildDiagnostic>),
    /// Job finished; the text replaces `what`.
    Done(String),
    Failed(Vec<BuildDiagnostic>),
    /// Failed after running; the reason replaces `what`.
    FailedWith(String),
    NotStarted(String),
    Cancelled,
}

/// The cancel flag of job `key`.
pub fn cancel_flag(jobs: &Jobs, key: &str) -> Arc<AtomicBool> {
    jobs.lock().unwrap().get(key).map(|j| Arc::clone(&j.cancel)).unwrap_or_default()
}

/// Appends to the log of job `key`.
pub fn log_to(jobs: &Jobs, key: &str, text: &str) {
    append(jobs, key, text);
}

/// Runs a process, streams its output into the log; exit code (-1: not started or killed).
pub fn run_process(jobs: &Jobs, key: &str, cmd: &mut Cmd, cancel: &AtomicBool, on_cancel: &dyn Fn()) -> (i32, String) {
    run_masked(jobs, key, cmd, cancel, on_cancel, &[], Arc::new(|_: &str| {}))
}

/// Line handler for progress of a process.
pub type OnLine = Arc<dyn Fn(&str) + Send + Sync>;

/// Like [`run_process`]; the strings in `mask` never reach the log
/// (secrets), and each output line also goes to `on_line` (progress).
pub fn run_masked(jobs: &Jobs, key: &str, cmd: &mut Cmd, cancel: &AtomicBool, on_cancel: &dyn Fn(), mask: &[String], on_line: OnLine) -> (i32, String) {
    let mask: Arc<Vec<String>> = Arc::new(mask.iter().filter(|m| !m.is_empty()).cloned().collect());
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).hidden();
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            append(jobs, key, &format!("[VisualDocDir] {e}\n"));
            return (-1, String::new());
        }
    };
    let text = Arc::new(Mutex::new(String::new()));
    let readers: Vec<_> = [child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>)]
        .into_iter()
        .flatten()
        .map(|mut r| {
            let (jobs, key, text) = (Arc::clone(jobs), key.to_string(), Arc::clone(&text));
            let (mask, on_line) = (Arc::clone(&mask), Arc::clone(&on_line));
            std::thread::spawn(move || {
                let mut buf = [0u8; 8192];
                while let Ok(n) = r.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    let mut s = String::from_utf8_lossy(&buf[..n]).to_string();
                    // Secrets never reach the log: the tools print none, but be safe.
                    for m in mask.iter() {
                        s = s.replace(m.as_str(), "***");
                    }
                    if let Ok(mut t) = text.lock() {
                        t.push_str(&s);
                    }
                    append(&jobs, &key, &s);
                    for line in s.lines() {
                        on_line(line);
                    }
                }
            })
        })
        .collect();
    let code = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s.code().unwrap_or(-1),
            Ok(None) if cancel.load(Ordering::SeqCst) => {
                on_cancel();
                let _ = child.kill();
                let _ = child.wait();
                break -1;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Err(_) => break -1,
        }
    };
    for r in readers {
        let _ = r.join();
    }
    let t = text.lock().map(|t| t.clone()).unwrap_or_default();
    (code, t)
}

fn run(jobs: &Jobs, key: &str, cfg: &BuildSettings, doc: &Path, alias: &str, stage: &str, de: bool) -> Outcome {
    let t = |en: String, german: String| if de { german } else { en };
    let log = |s: &str| append(jobs, key, s);
    let cancel = jobs.lock().unwrap().get(key).map(|j| Arc::clone(&j.cancel)).unwrap_or_default();
    let Some(root) = flake_dir(doc) else {
        return Outcome::NotStarted(t(
            format!("no flake.nix found above {} – DocDir builds documents of a collection", doc.display()),
            format!("keine flake.nix über {} – DocDir baut Dokumente einer Collection", doc.display()),
        ));
    };
    // A document copied into a collection is missing in its flake.nix; Nix
    // would only report a missing attribute (STR-017).
    if let Some(r) = vdd_core::ops::registration(doc, alias).filter(|r| !r.registered) {
        return Outcome::NotStarted(t(
            format!("the document {alias} is not registered in the collection ({}) – build from the editor to register it, or use the quick fix", r.flake.display()),
            format!("das Dokument {alias} ist nicht in der Collection ({}) eingetragen – beim Bauen im Editor eintragen lassen oder Schnellkorrektur", r.flake.display()),
        ));
    }
    let attr_of = |format: &str| cfg.attribute.replace("{alias}", alias).replace("{format}", format);
    let attr = attr_of(stage);
    if attr.is_empty() || !attr.chars().all(|c| c.is_alphanumeric() || "_.-".contains(c)) {
        return Outcome::NotStarted(t(format!("invalid build attribute {attr}"), format!("ungültiges Build-Attribut {attr}")));
    }
    let backend = match cfg.backend.as_str() {
        "nix" | "docker" => cfg.backend.clone(),
        _ if available("nix") => "nix".into(),
        _ if available("docker") => "docker".into(),
        _ => {
            return Outcome::NotStarted(t(
                "neither Nix nor a running Docker was found – start Docker (e.g. Rancher Desktop) or install Nix".into(),
                "weder Nix noch ein laufendes Docker gefunden – bitte Docker starten (z. B. Rancher Desktop) oder Nix installieren".into(),
            ))
        }
    };
    if backend == "docker" && !available("docker") {
        return Outcome::NotStarted(t(
            "Docker is not running – please start Docker (e.g. Rancher Desktop) and build again".into(),
            "Docker läuft nicht – bitte Docker starten (z. B. Rancher Desktop) und erneut bauen".into(),
        ));
    }
    let out_dir = root.join(".vdd").join("build").join(format!("{alias}-{stage}"));
    let annotations = cfg.collect_annotations && stage != "log-annotations";
    let ann_attr = attr_of("log-annotations");
    let staging = std::env::temp_dir().join(format!("vdd-build-{alias}-{}-{}", std::process::id(), crate::server::random_u64() % 100000));
    let mut extra = cfg.extra_args.clone();
    // Offline (ENV-001, ENV-006): only what is in the store or image.
    if cfg.offline || proc::offline() {
        extra.push("--offline".into());
    }
    let use_submodule = cfg.use_doc_dir_submodule && root.join("external").join("DocDir").join("flake.nix").is_file();
    log(&format!("[VisualDocDir {}] start: {alias} – {stage} ({backend})\n[VisualDocDir] {} → {}\n", stamp(), root.display(), out_dir.display()));

    let started = unix_ms(SystemTime::now());
    let _ = fs::remove_dir_all(&staging);
    if let Err(e) = copy_tree(&root, &staging, true) {
        let _ = fs::remove_dir_all(&staging);
        return Outcome::NotStarted(format!("{}: {e}", staging.display()));
    }
    let converted = normalize_line_endings(&staging);
    if converted > 0 {
        log(&format!("[VisualDocDir] {converted} files converted from CRLF to LF for the build\n"));
    }
    let _ = fs::create_dir_all(&out_dir);

    // Imported data (IMP-005): local copy, data branch or Docker volume.
    let docker = backend == "docker";
    if docker {
        let f = staging.join("flake.nix");
        if let Ok(text) = fs::read_to_string(&f) {
            let portable = container_flake(&text);
            if portable != text {
                let _ = fs::write(&f, portable);
            }
        }
    }
    let mut import_args: Vec<String> = Vec::new();
    let mut import_volume = false;
    let flake = fs::read_to_string(root.join("flake.nix")).unwrap_or_default();
    for imp in flake_imports(&flake) {
        let rel = format!(".vdd/import/{}/data", imp.alias);
        let local = staging.join(&rel);
        let inside = |r: &str| if docker { format!("path:/work/{r}") } else { format!("path:{}", staging.join(r).display()) };
        let source = if local.join("inputs.json").is_file() {
            Some(inside(&rel))
        } else if imp.storage == "volume" && docker {
            import_volume = true;
            Some(format!("path:/import/{}", imp.alias))
        } else if extract_branch(&root, &imp.input, &local) {
            Some(inside(&rel))
        } else {
            None
        };
        let source = match source {
            Some(s) => s,
            None if imp.alias == alias => {
                let _ = fs::remove_dir_all(&staging);
                return Outcome::NotStarted(t(
                    format!("{alias} has no imported data yet – run the import first"),
                    format!("{alias} hat noch keine importierten Daten – bitte zuerst den Import abrufen"),
                ));
            }
            None => {
                // Other documents of the collection still build.
                let _ = fs::create_dir_all(staging.join(".vdd/import-empty"));
                inside(".vdd/import-empty")
            }
        };
        log(&format!("[VisualDocDir] import {}: {source}\n", imp.input));
        import_args.extend(["--override-input".to_string(), imp.input.clone(), source]);
    }

    let ann_dir = if docker { out_dir.join(".annotations") } else { out_dir.join("annotations") };
    let container = format!("vdd-build-{}-{}", std::process::id(), crate::server::random_u64() % 1_000_000);
    let kill_container = || {
        if docker {
            let mut c = proc::local("docker");
            c.args(["kill", &container]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).hidden();
            let _ = c.status();
        }
    };
    let mut text = String::new();
    let code = if !docker {
        let nix_args = |a: &str, link: &Path| {
            let mut args: Vec<String> = vec!["--extra-experimental-features".into(), "nix-command flakes".into(), "build".into()];
            args.push(format!("path:{}#{a}", staging.display()));
            args.extend(["-L".into(), "--out-link".into(), link.display().to_string()]);
            if use_submodule {
                args.extend(["--override-input".into(), "docdir".into(), format!("path:{}", staging.join("external/DocDir").display())]);
            }
            args.extend(import_args.iter().cloned());
            args.extend(extra.iter().cloned());
            args
        };
        let (code, out) = run_process(jobs, key, proc::local("nix").args(nix_args(&attr, &out_dir.join("result"))).current_dir(&staging), &cancel, &|| {});
        text.push_str(&out);
        if code == 0 && annotations && !cancel.load(Ordering::SeqCst) {
            // Built quietly (no job under this key): DocDir's stage fails on a
            // document without any build message, which is no error (CHK-002).
            let quiet = format!("{key}#annotations");
            let (c, out) = run_process(jobs, &quiet, proc::local("nix").args(nix_args(&ann_attr, &ann_dir)).current_dir(&staging), &cancel, &|| {});
            if c != 0 {
                if no_build_messages(&out) {
                    log(&no_messages_line(de));
                } else {
                    text.push_str(&out);
                    log(&out);
                    log("[VisualDocDir] build annotations are not available (stage log-annotations)\n");
                }
            }
        }
        code
    } else {
        // DocDir's own image has everything but another layout (image.rs).
        let by_toml = image::by_toml(&root, alias, &cfg.attribute);
        let lock = fs::read_to_string(root.join("flake.lock")).unwrap_or_default();
        let (image, docdir_image) = image::choose(&cfg.docker_image, !use_submodule && image::fits(&lock, &flake, by_toml), image_entrypoint);
        let mut overrides = String::new();
        if use_submodule && !docdir_image {
            overrides.push_str(" --override-input docdir path:/work/external/DocDir");
        }
        for a in &import_args {
            overrides.push(' ');
            overrides.push_str(&sq(a));
        }
        let extra_sh = extra.iter().map(|a| sq(a)).collect::<Vec<_>>().join(" ");
        let nix = |format: &str, link: &str| {
            let target = if docdir_image && by_toml {
                image::toml_target(alias, format)
            } else {
                let own = if docdir_image { image::flake_overrides(use_submodule) } else { String::new() };
                format!("{}{own}{overrides}", sq(&format!("path:/work#{}", attr_of(format))))
            };
            format!("nix --extra-experimental-features 'nix-command flakes' --option sandbox false build {target} -L --out-link {link} {extra_sh}")
        };
        let ann = if annotations {
            format!(
                "if {} >/tmp/ann.log 2>&1; then mkdir -p /out/.annotations && cp -rL annotations/. /out/.annotations/; elif grep -q {} /tmp/ann.log; then echo {}; else cat /tmp/ann.log; echo '[VisualDocDir] build annotations are not available (stage log-annotations)'; fi",
                nix("log-annotations", "annotations"),
                sq(NO_MESSAGES),
                sq(no_messages_line(de).trim_end())
            )
        } else {
            "true".into()
        };
        let script = [
            "set -e".to_string(),
            // DocDir's image has an empty /work already.
            "mkdir -p /work && cp -r /src/. /work/".into(),
            // Windows bind mounts mark every file executable; redo would then
            // run `.do` files directly instead of with sh.
            "find /work -type f -perm -u+x | while IFS= read -r f; do head -c 2 \"$f\" | grep -q '^#!' || chmod a-x \"$f\"; done".into(),
            "cd /work".into(),
            if docdir_image { image::SETUP.into() } else { "true".into() },
            nix(stage, "result"),
            "rm -rf /out/* /out/.[!.]* 2>/dev/null || true".into(),
            "cp -rL result/. /out/".into(),
            ann,
        ]
        .join("\n");
        let mut args: Vec<String> = vec!["run".into(), "--rm".into(), "--name".into(), container.clone()];
        // A store volume would hide the tools of DocDir's image.
        if !cfg.nix_store_volume.is_empty() && !docdir_image {
            args.extend(["-v".into(), format!("{}:/nix", cfg.nix_store_volume)]);
        }
        if import_volume {
            args.extend(["-v".into(), format!("{IMPORT_VOLUME}:/import:ro")]);
        }
        args.extend(["-v".into(), format!("{}:/src:ro", staging.display()), "-v".into(), format!("{}:/out", out_dir.display())]);
        args.extend(["--entrypoint".into(), "sh".into(), image.clone(), "-c".into(), script]);
        log(&format!("[VisualDocDir] Docker image {image}{}\n", if docdir_image { " (DocDir with all tools, without the store volume)" } else { "" }));
        if proc::offline() {
            log(&format!("[VisualDocDir] offline mode: container without network, image {image} must be available locally (docker load)\n"));
        }
        let (code, out) = run_process(jobs, key, proc::local("docker").args(&args), &cancel, &kill_container);
        text.push_str(&out);
        if code != 0 && (cfg.offline || proc::offline()) && image::missing_offline(&out) {
            log(&image::offline_hint(de));
        }
        code
    };
    let _ = fs::remove_dir_all(&staging);
    if cancel.load(Ordering::SeqCst) {
        log(&format!("[VisualDocDir {}] cancelled\n", stamp()));
        return Outcome::Cancelled;
    }

    // Errors of the log and build annotations at the fragments (CHK-002).
    let mut diags = buildlog::parse_build_log(&text, &root);
    let csv = if stage == "log-annotations" { if docker { out_dir.join("out.csv") } else { out_dir.join("result").join("out.csv") } } else { ann_dir.join("out.csv") };
    if code == 0 {
        if let Ok(c) = fs::read_to_string(&csv) {
            diags.extend(buildlog::parse_annotations(&c));
        }
    }
    if !diags.is_empty() {
        log(&format!("[VisualDocDir] {} messages assigned to elements\n", diags.len()));
    }
    if code != 0 {
        log(&format!("[VisualDocDir {}] failed (exit code {code})\n", stamp()));
        return Outcome::Failed(diags);
    }
    let out = if docker { out_dir.clone() } else { out_dir.join("result") };
    let main = find_output(&out, stage, alias).unwrap_or(out);
    // Read by build_time: objects changed after this are outdated (EDT-008).
    if let Some(ms) = started {
        let _ = fs::write(time_file(&out_dir), format!("{ms}\n"));
    }
    log(&format!("[VisualDocDir {}] finished: {}\n", stamp(), main.display()));
    Outcome::Ok(main, diags)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DocDir's log-annotations stage on a document without build messages (CHK-002).
    #[test]
    fn no_build_messages_is_recognized() {
        let log = "error: Cannot build '/nix/store/9vxz-dd-log-annotations-Best-Practice.drv'.\n       > jq: error (at <stdin>:1): Cannot iterate over null (null)\n       > SyntaxError: Unexpected end of JSON input\n";
        assert!(no_build_messages(log));
        assert!(!no_build_messages("error: Cannot build '/nix/store/x-dd-log-annotations-A.drv'.\n> saxonb: out of memory\n"));
        assert!(!no_build_messages("jq: error: Cannot iterate over null (null) in dd-pdf-A"));
    }

    #[test]
    fn host_paths_of_data_branches_are_replaced_for_containers() {
        let flake = "  inputs = {\n    # vdd:imports:begin\n    jira-Tickets = { url = \"path:./.vdd/import/Tickets/data\"; flake = false; }; # vdd:import local\n    doors-LH = { url = \"git+file://C:/Projekte/Coll?ref=data/doors-LH\"; flake = false; }; # vdd:import branch\n    jira-Ops = { url = \"git+https://git.example/coll?ref=data/jira-Ops\"; flake = false; }; # vdd:import branch\n    # vdd:imports:end\n  };\n";
        let out = container_flake(flake);
        assert!(out.contains("doors-LH = { url = \"path:./.vdd/import/LH/data\"; flake = false; }; # vdd:import branch\n"));
        assert!(out.contains("git+https://git.example/coll?ref=data/jira-Ops"));
        assert!(!out.contains("C:/Projekte"));
        assert_eq!(out.lines().count(), flake.lines().count());
        assert_eq!(container_flake("x = 1;\n"), "x = 1;\n");
    }

    #[test]
    fn imported_documents_build_as_their_import() {
        let doc = Path::new("C:/Projekte/Coll/.vdd/import/Tickets/workdir/DEMO");
        assert_eq!(build_alias(doc, "DEMO"), "Tickets");
        assert_eq!(build_alias(Path::new("C:/Projekte/Coll/Anfrdrngn"), "Anfrdrngn"), "Anfrdrngn");
        assert_eq!(build_alias(Path::new("C:/Projekte/Coll/.vdd/import/Tickets"), "X"), "X");
    }

    #[test]
    fn imports_of_a_flake() {
        let flake = "    # vdd:imports:begin\n    jira-Tickets = { url = \"git+file:.?ref=data/jira-Tickets\"; flake = false; }; # vdd:import branch\n    doors-Lastenheft = { url = \"path:./.vdd/import/Lastenheft/data\"; flake = false; }; # vdd:import local\n    x = 1;\n";
        let i = flake_imports(flake);
        assert_eq!(i.len(), 2);
        assert_eq!((i[0].kind.as_str(), i[0].alias.as_str(), i[0].storage.as_str()), ("jira", "Tickets", "branch"));
        assert_eq!(i[1].input, "doors-Lastenheft");
    }

    #[test]
    fn staging_copy_and_outputs() {
        let base = std::env::temp_dir().join(format!("vdd-app-stage-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src = base.join("src");
        fs::create_dir_all(src.join("Doc/10_A")).unwrap();
        fs::create_dir_all(src.join(".git")).unwrap();
        fs::create_dir_all(src.join(".vdd/build/x")).unwrap();
        fs::create_dir_all(src.join(".vdd/import/J/data")).unwrap();
        fs::write(src.join("Doc/10_A/text.md"), "a\r\nb\r\n").unwrap();
        fs::write(src.join("Doc/bin.png"), b"\x89PNG\r\n\x00").unwrap();
        fs::write(src.join(".vdd/import/J/data/inputs.json"), "{}").unwrap();
        let dst = base.join("dst");
        copy_tree(&src, &dst, true).unwrap();
        assert!(!dst.join(".git").exists() && !dst.join(".vdd/build").exists());
        assert!(dst.join(".vdd/import/J/data/inputs.json").is_file());
        assert_eq!(normalize_line_endings(&dst), 1);
        assert_eq!(fs::read_to_string(dst.join("Doc/10_A/text.md")).unwrap(), "a\nb\n");
        assert_eq!(fs::read(dst.join("Doc/bin.png")).unwrap(), b"\x89PNG\r\n\x00");

        let out = base.join("out");
        fs::create_dir_all(out.join("sub")).unwrap();
        fs::write(out.join("sub/other.html"), "").unwrap();
        fs::write(out.join("Doc.html"), "").unwrap();
        assert_eq!(find_output(&out, "html", "Doc").unwrap(), out.join("Doc.html"));
        assert!(find_output(&out, "pdf", "Doc").is_none());
        let _ = fs::remove_dir_all(&base);
    }
}
