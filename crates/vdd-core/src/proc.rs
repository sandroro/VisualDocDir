//! The only place that starts external programs (ENV-005). Every program of
//! VisualDocDir – Git, Nix, Docker, secret store, dialogs, browser windows,
//! "open with" – is started through [`local`], [`network`] or [`open`];
//! `tests/proc_guard.rs` fails if `std::process::Command` is used elsewhere.
//!
//! In the offline mode (ENV-006, [`set_offline`]) nothing may leave the
//! machine. The check runs when the process starts, on the final command line:
//!
//! - commands marked as [`network`] (imports) are refused;
//! - Git: commands that talk to a remote (`fetch`, `push`, `clone`, …) are
//!   refused, and `GIT_ALLOW_PROTOCOL=file` makes Git refuse every other
//!   transport itself;
//! - Docker: containers run with `--network none --pull never`; pulling,
//!   pushing, building and remote daemons are refused;
//! - Nix: `--offline` without substituters and remote builders;
//! - `curl`, `wget`, `ssh` and the like are refused, URLs are not opened;
//! - proxy variables are removed from the environment.
//!
//! On Linux [`isolate_network`] moves the calling process (and so all its
//! child processes) into an own network namespace with only `lo` (ENV-007).
//!
//! Imports are the one exception: DocDir fetches the data (Jira, DOORS, Git
//! data branch), VisualDocDir only starts it ([`import`]). Such a command runs
//! as given even in the offline mode; in an isolated process it is started by
//! a helper outside the namespace ([`start_import_helper`]), so that only this
//! one DocDir run reaches the network.
//!
//! dd:urn:uuid:73264fe1-a348-45a1-b236-7b19f0eb3525?rel=implement
//! dd:urn:uuid:b851028e-b685-4e83-bb0e-826b25333da8?rel=implement

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use crate::proc_log::{self, Access, End};

static OFFLINE: AtomicBool = AtomicBool::new(false);

/// Switches the offline mode of this process on or off.
pub fn set_offline(on: bool) {
    OFFLINE.store(on, Ordering::SeqCst);
}

/// Whether the offline mode is on.
pub fn offline() -> bool {
    OFFLINE.load(Ordering::SeqCst)
}

/// Whether an environment variable configures a proxy (`HTTPS_PROXY`,
/// `npm_config_https_proxy`, `NO_PROXY` …): removed in the offline mode.
pub fn is_proxy_var(name: &str) -> bool {
    name.to_ascii_uppercase().ends_with("PROXY")
}

/// Programs whose only purpose is network access.
const NETWORK_TOOLS: [&str; 12] = ["curl", "wget", "ssh", "scp", "sftp", "rsync", "ftp", "nc", "ncat", "telnet", "nix-channel", "nix-prefetch-url"];

/// Git commands that contact a remote repository.
const GIT_REMOTE: [&str; 13] = ["fetch", "pull", "push", "clone", "ls-remote", "fetch-pack", "send-pack", "http-fetch", "http-push", "lfs", "svn", "p4", "maintenance"];

/// Docker commands that stay on this machine (with `run`/`create` checked separately).
const DOCKER_LOCAL: [&str; 17] = ["run", "create", "kill", "rm", "volume", "info", "version", "ps", "inspect", "wait", "logs", "cp", "start", "stop", "exec", "images", "container"];

/// Whether an external program may need the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Net {
    /// Works on this machine (local Git, builds from the store, secret store).
    Local,
    /// Needs the network (Git remotes and the like): refused offline.
    Needed,
    /// A DocDir import the user started (Jira, DOORS, data branch): runs as
    /// given, also in the offline mode; outside the network namespace.
    Import,
}

/// An external program to start; like [`std::process::Command`], but the
/// offline rules are applied when it starts.
#[derive(Debug)]
pub struct Cmd {
    program: OsString,
    args: Vec<OsString>,
    net: Net,
    cwd: Option<PathBuf>,
    env: Vec<(OsString, Option<OsString>)>,
    stdin: Option<Stdio>,
    stdout: Option<Stdio>,
    stderr: Option<Stdio>,
    hidden: bool,
}

/// A program that works on this machine.
pub fn local(program: impl AsRef<OsStr>) -> Cmd {
    Cmd::new(program.as_ref(), Net::Local)
}

/// A program that needs the network; refused in the offline mode.
pub fn network(program: impl AsRef<OsStr>) -> Cmd {
    Cmd::new(program.as_ref(), Net::Needed)
}

/// A DocDir import run the user started: allowed in the offline mode, with
/// network access (see the module documentation).
pub fn import(program: impl AsRef<OsStr>) -> Cmd {
    Cmd::new(program.as_ref(), Net::Import)
}

impl Cmd {
    fn new(program: &OsStr, net: Net) -> Cmd {
        Cmd { program: program.to_os_string(), args: Vec::new(), net, cwd: None, env: Vec::new(), stdin: None, stdout: None, stderr: None, hidden: false }
    }

    pub fn arg(&mut self, a: impl AsRef<OsStr>) -> &mut Cmd {
        self.args.push(a.as_ref().to_os_string());
        self
    }

    pub fn args<I, S>(&mut self, args: I) -> &mut Cmd
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.args.extend(args.into_iter().map(|a| a.as_ref().to_os_string()));
        self
    }

    pub fn current_dir(&mut self, dir: impl AsRef<Path>) -> &mut Cmd {
        self.cwd = Some(dir.as_ref().to_path_buf());
        self
    }

    pub fn env(&mut self, k: impl AsRef<OsStr>, v: impl AsRef<OsStr>) -> &mut Cmd {
        self.env.push((k.as_ref().to_os_string(), Some(v.as_ref().to_os_string())));
        self
    }

    pub fn envs<I, K, V>(&mut self, vars: I) -> &mut Cmd
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<OsStr>,
        V: AsRef<OsStr>,
    {
        for (k, v) in vars {
            self.env(k, v);
        }
        self
    }

    pub fn env_remove(&mut self, k: impl AsRef<OsStr>) -> &mut Cmd {
        self.env.push((k.as_ref().to_os_string(), None));
        self
    }

    pub fn stdin(&mut self, s: Stdio) -> &mut Cmd {
        self.stdin = Some(s);
        self
    }

    pub fn stdout(&mut self, s: Stdio) -> &mut Cmd {
        self.stdout = Some(s);
        self
    }

    pub fn stderr(&mut self, s: Stdio) -> &mut Cmd {
        self.stderr = Some(s);
        self
    }

    /// Whether the program shows nothing in a console: then Windows must not
    /// open one. The GUI app has none, so each program would get a new window,
    /// which also takes the focus from the app.
    #[cfg(any(windows, test))]
    fn windowless(&self) -> bool {
        self.hidden || self.stdout.is_some()
    }

    /// No console window on Windows, although the output is not redirected.
    pub fn hidden(&mut self) -> &mut Cmd {
        self.hidden = true;
        self
    }

    /// The program as given.
    pub fn program(&self) -> &OsStr {
        &self.program
    }

    /// The `std` command after the offline rules; an error if they refuse it.
    fn build(&mut self) -> io::Result<Command> {
        let args = check(&self.program, &self.args, self.net, offline()).map_err(refused)?;
        #[cfg(windows)]
        let windowless = self.windowless();
        #[cfg(target_os = "linux")]
        let relay = self.net == Net::Import && linux::relay_ready();
        #[cfg(not(target_os = "linux"))]
        let relay = false;
        let mut c = if relay {
            // Started by the helper outside the network namespace.
            let mut c = Command::new(std::env::current_exe()?);
            c.arg(RELAY_ARG).arg(&self.program);
            c
        } else {
            Command::new(&self.program)
        };
        c.args(&args);
        #[cfg(target_os = "linux")]
        if relay {
            linux::pass_helper(&mut c);
        }
        if let Some(d) = &self.cwd {
            c.current_dir(d);
        }
        for (k, v) in &self.env {
            match v {
                Some(v) => c.env(k, v),
                None => c.env_remove(k),
            };
        }
        if offline() && self.net != Net::Import {
            let names = std::env::vars_os().map(|(k, _)| k).chain(self.env.iter().map(|(k, _)| k.clone()));
            for k in names.filter(|k| is_proxy_var(&k.to_string_lossy())).collect::<Vec<_>>() {
                c.env_remove(k);
            }
            c.env("GIT_ALLOW_PROTOCOL", "file").env("GIT_TERMINAL_PROMPT", "0");
        }
        if let Some(s) = self.stdin.take() {
            c.stdin(s);
        }
        if let Some(s) = self.stdout.take() {
            c.stdout(s);
        }
        if let Some(s) = self.stderr.take() {
            c.stderr(s);
        }
        #[cfg(windows)]
        if windowless {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            c.creation_flags(CREATE_NO_WINDOW);
        }
        Ok(c)
    }

    pub fn spawn(&mut self) -> io::Result<Child> {
        let seq = self.log();
        self.build().and_then(|mut c| c.spawn()).inspect_err(|e| proc_log::ended(seq, failed(e)))
    }

    fn log(&self) -> u64 {
        proc_log::started(&self.program, &self.args, self.cwd.clone(), access(&self.program, &self.args, self.net, offline()))
    }

    pub fn output(&mut self) -> io::Result<Output> {
        // The output is read here, never shown.
        self.hidden = true;
        let (seq, start) = (self.log(), Instant::now());
        let r = self.build().and_then(|mut c| c.output());
        proc_log::ended(
            seq,
            match &r {
                Ok(o) => {
                    let error = String::from_utf8_lossy(&o.stderr);
                    let message = if o.status.success() { "" } else { error.lines().find(|l| !l.trim().is_empty()).unwrap_or("") };
                    End::Exited { code: o.status.code(), took: start.elapsed(), message: proc_log::mask(message) }
                }
                Err(e) => failed(e),
            },
        );
        r
    }

    pub fn status(&mut self) -> io::Result<ExitStatus> {
        let (seq, start) = (self.log(), Instant::now());
        let r = self.build().and_then(|mut c| c.status());
        proc_log::ended(
            seq,
            match &r {
                Ok(s) => End::Exited { code: s.code(), took: start.elapsed(), message: String::new() },
                Err(e) => failed(e),
            },
        );
        r
    }

    /// Replaces the current process with the program (Unix; launcher of
    /// `vdd-lsp --isolated`). Returns only on an error.
    #[cfg(unix)]
    pub fn exec(&mut self) -> io::Error {
        use std::os::unix::process::CommandExt;
        match self.build() {
            Ok(mut c) => c.exec(),
            Err(e) => e,
        }
    }
}

const REFUSED: &str = "offline mode: ";

fn refused(reason: String) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, format!("{REFUSED}{reason}"))
}

fn failed(e: &io::Error) -> End {
    match e.to_string().strip_prefix(REFUSED) {
        Some(reason) => End::Refused(reason.to_string()),
        None => End::Failed(e.to_string()),
    }
}

/// Whether the command can leave the machine (for the program log): by its
/// marking and the offline rules. If in doubt it is not called local.
pub fn access(program: &OsStr, args: &[OsString], net: Net, offline: bool) -> Access {
    let web = |a: &OsString| {
        let a = text(a);
        let url = a.strip_prefix("--app=").unwrap_or(&a);
        is_url(url) && url.contains("://") && !["http://127.0.0.1", "http://localhost", "http://[::1]"].iter().any(|l| url.strip_prefix(l).is_some_and(|r| r.is_empty() || r.starts_with([':', '/'])))
    };
    if net != Net::Local || check(program, args, net, true).is_err() || args.iter().any(web) {
        return Access::Network;
    }
    if !offline && ["nix", "docker", "podman", "nerdctl"].contains(&program_name(program).as_str()) && !harmless(args) {
        return Access::Possible;
    }
    Access::Local
}

/// Questions to Nix and Docker that load nothing.
fn harmless(args: &[OsString]) -> bool {
    let a: Vec<String> = args.iter().map(|a| text(a)).collect();
    a.iter().any(|x| x == "--version") || a.first().is_some_and(|x| ["info", "kill"].contains(&x.as_str())) || (a.len() > 1 && a[0] == "image" && a[1] == "inspect")
}

/// Name of a program without directory and `.exe`, lower case.
fn program_name(program: &OsStr) -> String {
    // Both separators: a Windows path in settings must not hide the name.
    let full = program.to_string_lossy().to_lowercase();
    let name = full.rsplit(['/', '\\']).next().unwrap_or_default();
    name.strip_suffix(".exe").unwrap_or(name).to_string()
}

fn text(a: &OsStr) -> String {
    a.to_string_lossy().to_string()
}

/// The offline rules: the arguments to run with (Docker and Nix get their
/// offline options), or why the command is refused. Without the offline
/// mode every command runs as given.
pub fn check(program: &OsStr, args: &[OsString], net: Net, offline: bool) -> Result<Vec<OsString>, String> {
    if !offline || net == Net::Import {
        return Ok(args.to_vec());
    }
    let name = program_name(program);
    if net == Net::Needed {
        return Err(format!("{name} needs the network"));
    }
    if NETWORK_TOOLS.contains(&name.as_str()) {
        return Err(format!("{name} is a network tool"));
    }
    let a: Vec<String> = args.iter().map(|a| text(a)).collect();
    match name.as_str() {
        "git" => git_rules(&a).map(|_| args.to_vec()),
        "docker" | "podman" | "nerdctl" => docker_rules(&name, &a),
        "nix" => Ok(nix_offline(args)),
        _ => Ok(args.to_vec()),
    }
}

/// Index of the subcommand after global options with a separate value.
fn subcommand(a: &[String], with_value: &[&str]) -> Option<usize> {
    let mut i = 0;
    while i < a.len() {
        let s = a[i].as_str();
        if with_value.contains(&s) {
            i += 2;
        } else if s.starts_with('-') {
            i += 1;
        } else {
            return Some(i);
        }
    }
    None
}

fn git_rules(a: &[String]) -> Result<(), String> {
    let Some(i) = subcommand(a, &["-C", "-c", "--git-dir", "--work-tree", "--namespace", "--config-env", "--super-prefix"]) else { return Ok(()) };
    let sub = a[i].as_str();
    let next = a.get(i + 1).map(String::as_str).unwrap_or("");
    let remote_sub = match sub {
        "remote" => ["update", "prune", "show", "set-head"].contains(&next),
        "submodule" => ["update", "add", "foreach"].contains(&next),
        "archive" => a[i..].iter().any(|x| x.starts_with("--remote")),
        _ => GIT_REMOTE.contains(&sub),
    };
    if remote_sub {
        return Err(format!("git {sub} contacts a remote repository"));
    }
    Ok(())
}

fn docker_rules(name: &str, a: &[String]) -> Result<Vec<OsString>, String> {
    if a.iter().any(|x| x == "-H" || x.starts_with("--host") || x == "--context" || x.starts_with("--context=")) {
        return Err(format!("{name}: other Docker daemons are not allowed"));
    }
    if let Ok(h) = std::env::var("DOCKER_HOST") {
        let local = h.starts_with("unix://") || h.starts_with("npipe://") || ["tcp://localhost", "tcp://127.0.0.1", "tcp://[::1]"].iter().any(|p| h.starts_with(p));
        if !local {
            return Err(format!("{name}: DOCKER_HOST {h} is not on this machine"));
        }
    }
    let Some(i) = subcommand(a, &["--config", "-l", "--log-level", "--tlscacert", "--tlscert", "--tlskey"]) else { return Ok(a.iter().map(OsString::from).collect()) };
    let sub = a[i].as_str();
    let next = a.get(i + 1).map(String::as_str).unwrap_or("");
    let allowed = DOCKER_LOCAL.contains(&sub) || (sub == "image" && ["inspect", "ls", "rm"].contains(&next));
    if !allowed {
        return Err(format!("{name} {sub} may use the network"));
    }
    let mut out: Vec<OsString> = a.iter().map(OsString::from).collect();
    if sub == "run" || sub == "create" {
        // Options of `run` end at the image: the first argument that is no option.
        let opts = &a[i + 1..];
        let value_of = |names: &[&str]| -> Option<String> {
            for (k, x) in opts.iter().enumerate() {
                for n in names {
                    if x == n {
                        return Some(opts.get(k + 1).cloned().unwrap_or_default());
                    }
                    if let Some(v) = x.strip_prefix(&format!("{n}=")) {
                        return Some(v.to_string());
                    }
                }
            }
            None
        };
        let mut add: Vec<OsString> = Vec::new();
        match value_of(&["--network", "--net"]) {
            Some(v) if v == "none" => {}
            Some(v) => return Err(format!("{name} {sub} --network {v}")),
            None => add.extend(["--network".into(), "none".into()]),
        }
        match value_of(&["--pull"]) {
            Some(v) if v == "never" => {}
            Some(v) => return Err(format!("{name} {sub} --pull {v}")),
            None => add.extend(["--pull".into(), "never".into()]),
        }
        out.splice(i + 1..i + 1, add);
    }
    Ok(out)
}

/// Nix without substituters, remote builders and downloads.
fn nix_offline(args: &[OsString]) -> Vec<OsString> {
    let mut out: Vec<OsString> = ["--offline", "--option", "substituters", "", "--option", "builders", ""].iter().map(OsString::from).collect();
    out.extend(args.iter().cloned());
    out
}

/// Whether `target` is a URL (other than `file:`) rather than a file path.
pub fn is_url(target: &str) -> bool {
    let Some((scheme, _)) = target.split_once(':') else { return false };
    scheme.len() > 1 && scheme.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c)) && !scheme.eq_ignore_ascii_case("file")
}

/// Opens a file or URL with the default application. In the offline mode
/// only files are opened.
pub fn open(target: &str) -> io::Result<()> {
    if offline() && is_url(target) {
        let seq = proc_log::started(&"open".into(), &[target.into()], None, Access::Network);
        let e = refused(format!("{target} is not opened"));
        proc_log::ended(seq, failed(&e));
        return Err(e);
    }
    let program = if cfg!(windows) {
        // explorer.exe opens files with their application and URLs in the browser.
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    local(program).arg(target).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ())
}

/// Result of [`isolate_network`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Isolation {
    /// Own network namespace with only `lo`.
    Isolated,
    /// Not possible here; the reason.
    Unavailable(String),
}

/// Moves this process into an own user and network namespace that has only
/// the loopback interface (Linux, without root). Child processes started
/// afterwards inherit it: nothing they do reaches another machine, local
/// servers on 127.0.0.1 keep working. User and group ids stay the same
/// (files, D-Bus). Must be called while the process has a single thread.
pub fn isolate_network() -> Isolation {
    #[cfg(target_os = "linux")]
    {
        match linux::isolate() {
            Ok(()) => {
                ISOLATED.store(true, Ordering::SeqCst);
                Isolation::Isolated
            }
            Err(e) => Isolation::Unavailable(e),
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        Isolation::Unavailable("network namespaces exist only on Linux".into())
    }
}

/// Whether [`isolate_network`] succeeded in this process.
#[cfg(target_os = "linux")]
static ISOLATED: AtomicBool = AtomicBool::new(false);

/// First argument of `vdd-app` that makes it the relay of one import command
/// (see [`import_relay`]); handled before anything else in `main`.
pub const RELAY_ARG: &str = "--vdd-import-relay";

/// Starts the import helper: a child process that stays outside the network
/// namespace [`isolate_network`] creates afterwards and runs [`Net::Import`]
/// commands for this process (Linux). Call it right before
/// [`isolate_network`], while the process has a single thread. The helper
/// ends with this process.
pub fn start_import_helper() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        linux::start_helper()
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("only needed on Linux".into())
    }
}

/// The relay of one import command (`vdd-app --vdd-import-relay <program>
/// <args…>`), started by [`Cmd`] inside the namespace: hands its standard
/// streams, environment and working directory to the helper, waits for the
/// program and returns its exit code. When the relay is killed (cancel), the
/// helper kills the program.
pub fn import_relay(args: &[OsString]) -> i32 {
    #[cfg(target_os = "linux")]
    {
        linux::relay(args)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = args;
        eprintln!("import relay: only on Linux");
        125
    }
}

/// Whether this process can reach no other network interface than `lo`.
pub fn only_loopback() -> bool {
    #[cfg(target_os = "linux")]
    {
        linux::interfaces().is_some_and(|i| !i.is_empty() && i.iter().all(|n| n == "lo"))
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::ffi::{OsStr, OsString};
    use std::io;
    use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicI32, Ordering};

    use super::{program_name, ISOLATED};

    /// This process's end of the socket to the import helper (-1: none).
    static HELPER_FD: AtomicI32 = AtomicI32::new(-1);
    /// Environment variable telling the relay the inherited helper socket.
    const RELAY_FD_VAR: &str = "VDD_IMPORT_HELPER_FD";
    /// Programs DocDir imports are started with (`importer.rs`).
    const IMPORT_PROGRAMS: [&str; 6] = ["docker", "podman", "nerdctl", "sh", "git", "nix"];
    /// Largest request (program, arguments, environment).
    const MAX_REQUEST: usize = 1 << 20;

    pub fn relay_ready() -> bool {
        ISOLATED.load(Ordering::SeqCst) && HELPER_FD.load(Ordering::SeqCst) >= 0
    }

    /// Lets exactly this child inherit the helper socket.
    pub fn pass_helper(c: &mut Command) {
        let fd = HELPER_FD.load(Ordering::SeqCst);
        c.env(RELAY_FD_VAR, fd.to_string());
        // SAFETY: fcntl is async-signal-safe; it only changes the child's copy.
        unsafe {
            c.pre_exec(move || {
                if libc::fcntl(fd, libc::F_SETFD, 0) == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }

    fn socketpair() -> io::Result<(OwnedFd, OwnedFd)> {
        let mut fds = [0 as RawFd; 2];
        // SAFETY: fds is a valid array of two descriptors.
        if unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC, 0, fds.as_mut_ptr()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: both descriptors were just created and are owned by nobody else.
        Ok(unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) })
    }

    /// Sends one message with descriptors (SCM_RIGHTS).
    fn send(sock: RawFd, data: &[u8], fds: &[RawFd]) -> io::Result<()> {
        let mut iov = libc::iovec { iov_base: data.as_ptr() as *mut libc::c_void, iov_len: data.len() };
        let bytes = std::mem::size_of_val(fds) as u32;
        // SAFETY: CMSG_SPACE only computes a size.
        let space = unsafe { libc::CMSG_SPACE(bytes) } as usize;
        let mut cbuf = vec![0u64; space / 8 + 1];
        // SAFETY: zeroed msghdr is a valid empty header; the pointers set below
        // point into iov and cbuf, which outlive the sendmsg call.
        unsafe {
            let mut msg: libc::msghdr = std::mem::zeroed();
            msg.msg_iov = &mut iov;
            msg.msg_iovlen = 1;
            if !fds.is_empty() {
                msg.msg_control = cbuf.as_mut_ptr() as *mut libc::c_void;
                msg.msg_controllen = space as _;
                let c = libc::CMSG_FIRSTHDR(&msg);
                (*c).cmsg_level = libc::SOL_SOCKET;
                (*c).cmsg_type = libc::SCM_RIGHTS;
                (*c).cmsg_len = libc::CMSG_LEN(bytes) as _;
                std::ptr::copy_nonoverlapping(fds.as_ptr(), libc::CMSG_DATA(c) as *mut RawFd, fds.len());
            }
            if libc::sendmsg(sock, &msg, libc::MSG_NOSIGNAL) < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    /// Receives one message and its descriptors; (0, []) when the peer is gone.
    fn recv(sock: RawFd, buf: &mut [u8]) -> io::Result<(usize, Vec<OwnedFd>)> {
        let mut iov = libc::iovec { iov_base: buf.as_mut_ptr() as *mut libc::c_void, iov_len: buf.len() };
        // SAFETY: CMSG_SPACE only computes a size.
        let space = unsafe { libc::CMSG_SPACE(8 * std::mem::size_of::<RawFd>() as u32) } as usize;
        let mut cbuf = vec![0u64; space / 8 + 1];
        // SAFETY: as in `send`; descriptors from SCM_RIGHTS are new and owned here.
        unsafe {
            let mut msg: libc::msghdr = std::mem::zeroed();
            msg.msg_iov = &mut iov;
            msg.msg_iovlen = 1;
            msg.msg_control = cbuf.as_mut_ptr() as *mut libc::c_void;
            msg.msg_controllen = space as _;
            let n = loop {
                let n = libc::recvmsg(sock, &mut msg, libc::MSG_CMSG_CLOEXEC);
                if n >= 0 {
                    break n as usize;
                }
                let e = io::Error::last_os_error();
                if e.kind() != io::ErrorKind::Interrupted {
                    return Err(e);
                }
            };
            let mut fds = Vec::new();
            let mut c = libc::CMSG_FIRSTHDR(&msg);
            while !c.is_null() {
                if (*c).cmsg_level == libc::SOL_SOCKET && (*c).cmsg_type == libc::SCM_RIGHTS {
                    let count = ((*c).cmsg_len as usize - libc::CMSG_LEN(0) as usize) / std::mem::size_of::<RawFd>();
                    let data = libc::CMSG_DATA(c) as *const RawFd;
                    for k in 0..count {
                        fds.push(OwnedFd::from_raw_fd(std::ptr::read_unaligned(data.add(k))));
                    }
                }
                c = libc::CMSG_NXTHDR(&msg, c);
            }
            if msg.msg_flags & libc::MSG_TRUNC != 0 {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "import request too large"));
            }
            Ok((n, fds))
        }
    }

    pub fn start_helper() -> Result<(), String> {
        let (app, helper) = socketpair().map_err(|e| format!("socketpair: {e}"))?;
        // SAFETY: called while the process is single-threaded (before the
        // namespace, the server and the window), so the child may run Rust code.
        match unsafe { libc::fork() } {
            -1 => Err(format!("fork: {}", io::Error::last_os_error())),
            0 => {
                drop(app);
                // SAFETY: plain system calls; the helper ends with the app.
                unsafe {
                    libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                }
                serve(helper);
                // SAFETY: leave without running the app's exit handlers twice.
                unsafe { libc::_exit(0) }
            }
            _ => {
                drop(helper);
                HELPER_FD.store(app.into_raw_fd(), Ordering::SeqCst);
                Ok(())
            }
        }
    }

    /// The helper: one thread per request, until the app closes the socket.
    fn serve(sock: OwnedFd) {
        let mut buf = vec![0u8; MAX_REQUEST];
        loop {
            match recv(sock.as_raw_fd(), &mut buf) {
                Ok((0, fds)) if fds.is_empty() => return,
                Ok((n, fds)) => {
                    let req = buf[..n].to_vec();
                    std::thread::spawn(move || run(&req, fds));
                }
                Err(e) if e.kind() == io::ErrorKind::InvalidData => continue,
                Err(_) => return,
            }
        }
    }

    /// Runs one import command with the relay's streams; answers `exit:<code>`
    /// or `error:<message>` on the status socket, kills it when the relay ends.
    fn run(req: &[u8], fds: Vec<OwnedFd>) {
        let mut fds = fds.into_iter();
        let (Some(stdin), Some(stdout), Some(stderr), Some(status)) = (fds.next(), fds.next(), fds.next(), fds.next()) else { return };
        let reply = |s: String| {
            let _ = send(status.as_raw_fd(), s.as_bytes(), &[]);
        };
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(req) else { return reply("error:invalid request".into()) };
        let strings = |k: &str| -> Vec<String> { v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default() };
        let program = v["program"].as_str().unwrap_or_default().to_string();
        if !IMPORT_PROGRAMS.contains(&program_name(OsStr::new(&program)).as_str()) {
            return reply(format!("error:{program} is not an import program"));
        }
        let mut c = Command::new(&program);
        c.args(strings("args")).env_clear().stdin(Stdio::from(stdin)).stdout(Stdio::from(stdout)).stderr(Stdio::from(stderr)).process_group(0);
        if let Some(d) = v["cwd"].as_str() {
            c.current_dir(d);
        }
        for pair in v["env"].as_array().into_iter().flatten() {
            if let (Some(k), Some(val)) = (pair[0].as_str(), pair[1].as_str()) {
                c.env(k, val);
            }
        }
        let spawned = c.spawn();
        drop(c); // our copies of the streams: the reader sees EOF when the program ends
        let mut child = match spawned {
            Ok(ch) => ch,
            Err(e) => return reply(format!("error:{program}: {e}")),
        };
        let code = loop {
            match child.try_wait() {
                Ok(Some(s)) => break s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0)),
                Ok(None) => {}
                Err(_) => break -1,
            }
            // The relay never writes: readable means it is gone (cancelled).
            let mut p = libc::pollfd { fd: status.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            // SAFETY: p is a valid pollfd; kill targets the program's own process group.
            unsafe {
                if libc::poll(&mut p, 1, 200) > 0 {
                    libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL);
                    let _ = child.wait();
                    return;
                }
            }
        };
        reply(format!("exit:{code}"));
    }

    pub fn relay(args: &[OsString]) -> i32 {
        let Some((program, rest)) = args.split_first() else { return 2 };
        let Some(fd) = std::env::var(RELAY_FD_VAR).ok().and_then(|v| v.parse::<RawFd>().ok()) else {
            eprintln!("import relay: no helper");
            return 125;
        };
        let (mine, theirs) = match socketpair() {
            Ok(p) => p,
            Err(e) => {
                eprintln!("import relay: {e}");
                return 125;
            }
        };
        let lossy = |s: &OsStr| s.to_string_lossy().into_owned();
        let env: Vec<[String; 2]> = std::env::vars_os().filter(|(k, _)| k != RELAY_FD_VAR).map(|(k, v)| [lossy(&k), lossy(&v)]).collect();
        let req = serde_json::json!({
            "program": lossy(program),
            "args": rest.iter().map(|a| lossy(a)).collect::<Vec<_>>(),
            "cwd": std::env::current_dir().ok().map(|d| d.to_string_lossy().into_owned()),
            "env": env,
        });
        if let Err(e) = send(fd, req.to_string().as_bytes(), &[0, 1, 2, theirs.as_raw_fd()]) {
            eprintln!("import relay: {e}");
            return 125;
        }
        drop(theirs);
        let mut buf = [0u8; 4096];
        match recv(mine.as_raw_fd(), &mut buf) {
            Ok((n, _)) if n > 0 => {
                let answer = String::from_utf8_lossy(&buf[..n]).into_owned();
                if let Some(code) = answer.strip_prefix("exit:") {
                    code.parse().unwrap_or(255)
                } else {
                    eprintln!("import relay: {}", answer.strip_prefix("error:").unwrap_or(&answer));
                    127
                }
            }
            _ => 255,
        }
    }

    /// Network interfaces of the own namespace.
    pub fn interfaces() -> Option<Vec<String>> {
        let dev = std::fs::read_to_string("/proc/self/net/dev").ok()?;
        Some(dev.lines().skip(2).filter_map(|l| l.split(':').next()).map(|n| n.trim().to_string()).collect())
    }

    fn last_error(what: &str) -> String {
        format!("{what}: {}", io::Error::last_os_error())
    }

    pub fn isolate() -> Result<(), String> {
        // SAFETY: plain system calls without pointers into Rust memory except the
        // zero-initialised `ifreq`, which lives until the calls return.
        unsafe {
            let (uid, gid) = (libc::geteuid(), libc::getegid());
            if libc::unshare(libc::CLONE_NEWUSER | libc::CLONE_NEWNET) != 0 {
                return Err(last_error("unshare(CLONE_NEWUSER | CLONE_NEWNET)"));
            }
            // The same ids inside: files and the D-Bus session keep their owner.
            if let Err(e) = std::fs::write("/proc/self/setgroups", "deny") {
                if e.kind() != io::ErrorKind::NotFound {
                    return Err(format!("setgroups: {e}"));
                }
            }
            std::fs::write("/proc/self/uid_map", format!("{uid} {uid} 1")).map_err(|e| format!("uid_map: {e}"))?;
            std::fs::write("/proc/self/gid_map", format!("{gid} {gid} 1")).map_err(|e| format!("gid_map: {e}"))?;
            // Bring up lo: the app's own server listens on 127.0.0.1.
            let fd = libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0);
            if fd < 0 {
                return Err(last_error("socket"));
            }
            let mut ifr: libc::ifreq = std::mem::zeroed();
            for (d, s) in ifr.ifr_name.iter_mut().zip(b"lo\0") {
                *d = *s as libc::c_char;
            }
            let mut r = libc::ioctl(fd, libc::SIOCGIFFLAGS as _, &mut ifr);
            if r == 0 {
                ifr.ifr_ifru.ifru_flags |= (libc::IFF_UP | libc::IFF_RUNNING) as libc::c_short;
                r = libc::ioctl(fd, libc::SIOCSIFFLAGS as _, &ifr);
            }
            let err = (r != 0).then(|| last_error("loopback"));
            libc::close(fd);
            if let Some(e) = err {
                return Err(e);
            }
        }
        match interfaces() {
            Some(i) if i.iter().all(|n| n == "lo") => Ok(()),
            Some(i) => Err(format!("unexpected interfaces {i:?}")),
            None => Err("/proc/self/net/dev not readable".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(program: &str, args: &[&str]) -> Result<Vec<String>, String> {
        let a: Vec<OsString> = args.iter().map(OsString::from).collect();
        check(OsStr::new(program), &a, Net::Local, true).map(|v| v.iter().map(|x| x.to_string_lossy().to_string()).collect())
    }

    /// Without a console of its own (Windows app) every other program would
    /// open a window.
    #[test]
    fn programs_with_redirected_output_open_no_console() {
        assert!(!local("git").windowless(), "the console of `vdd` stays usable");
        assert!(local("git").stdout(Stdio::null()).windowless());
        let mut c = local("git");
        c.arg("--version").output().unwrap();
        assert!(c.windowless());
    }

    #[test]
    fn access_is_judged_by_the_command() {
        let of = |p: &str, args: &[&str], net, offline| access(OsStr::new(p), &args.iter().map(OsString::from).collect::<Vec<_>>(), net, offline);
        for offline in [true, false] {
            assert_eq!(of("git", &["status"], Net::Local, offline), Access::Local);
            assert_eq!(of("C:\\Git\\git.exe", &["fetch"], Net::Local, offline), Access::Network);
            assert_eq!(of("nix", &["build"], Net::Import, offline), Access::Network);
            assert_eq!(of("explorer.exe", &["https://example.org"], Net::Local, offline), Access::Network);
            assert_eq!(of("msedge", &["--app=http://127.0.0.1:80/?token=x"], Net::Local, offline), Access::Local);
            assert_eq!(of("msedge", &["--app=http://127.0.0.1.example.org/"], Net::Local, offline), Access::Network);
            assert_eq!(of("docker", &["info"], Net::Local, offline), Access::Local);
        }
        assert_eq!(of("docker", &["run", "x"], Net::Local, true), Access::Local);
        assert_eq!(of("docker", &["run", "x"], Net::Local, false), Access::Possible);
        assert_eq!(of("nix", &["build"], Net::Local, false), Access::Possible);
    }

    #[test]
    fn online_runs_everything() {
        let a = vec![OsString::from("fetch")];
        assert_eq!(check(OsStr::new("git"), &a, Net::Needed, false).unwrap(), a);
    }

    #[test]
    fn imports_run_as_given_offline() {
        let a: Vec<OsString> = ["run", "--rm", "nixos/nix", "sh", "-c", "gather"].iter().map(OsString::from).collect();
        assert_eq!(check(OsStr::new("docker"), &a, Net::Import, true).unwrap(), a);
        let f: Vec<OsString> = ["fetch", "origin", "x"].iter().map(OsString::from).collect();
        assert_eq!(check(OsStr::new("git"), &f, Net::Import, true).unwrap(), f);
    }

    #[test]
    fn network_commands_refused() {
        assert!(check(OsStr::new("sh"), &[], Net::Needed, true).is_err());
        assert!(run("curl", &["https://example.org"]).is_err());
        assert!(run("/usr/bin/wget", &["x"]).is_err());
        assert!(run("C:\\Tools\\ssh.exe", &["host"]).is_err());
    }

    #[test]
    fn git() {
        assert!(run("git", &["fetch", "origin"]).is_err());
        assert!(run("git", &["-C", "/x", "-c", "a=b", "push"]).is_err());
        assert!(run("git", &["--git-dir", "/x/.git", "pull"]).is_err());
        assert!(run("git", &["remote", "update"]).is_err());
        assert!(run("git", &["archive", "--remote=ssh://h/r", "HEAD"]).is_err());
        for ok in [&["mv", "a", "b"][..], &["remote", "get-url", "origin"], &["--git-dir", "/x", "commit-tree", "t", "-m", "m"], &["archive", "HEAD:doc"], &["-c", "core.autocrlf=false", "add", "-A"]] {
            assert_eq!(run("git", ok).unwrap(), ok.to_vec(), "{ok:?}");
        }
    }

    #[test]
    fn docker() {
        let r = run("docker", &["run", "--rm", "-v", "a:/b", "img", "sh", "-c", "x"]).unwrap();
        assert_eq!(r, ["run", "--network", "none", "--pull", "never", "--rm", "-v", "a:/b", "img", "sh", "-c", "x"]);
        assert_eq!(run("docker", &["run", "--network=none", "--pull", "never", "img"]).unwrap(), ["run", "--network=none", "--pull", "never", "img"]);
        assert!(run("docker", &["run", "--network", "host", "img"]).is_err());
        assert!(run("docker", &["run", "--pull=always", "img"]).is_err());
        assert!(run("docker", &["pull", "nixos/nix"]).is_err());
        assert!(run("docker", &["build", "."]).is_err());
        assert!(run("docker", &["-H", "tcp://build:2375", "run", "img"]).is_err());
        assert!(run("docker", &["image", "pull", "x"]).is_err());
        assert_eq!(run("docker.exe", &["kill", "c"]).unwrap(), ["kill", "c"]);
        assert_eq!(run("docker", &["info", "--format", "{{.ServerVersion}}"]).unwrap(), ["info", "--format", "{{.ServerVersion}}"]);
    }

    #[test]
    fn nix() {
        let r = run("nix", &["--extra-experimental-features", "nix-command flakes", "build", "path:/x#a"]).unwrap();
        assert_eq!(&r[..7], ["--offline", "--option", "substituters", "", "--option", "builders", ""]);
        assert_eq!(&r[7..], ["--extra-experimental-features", "nix-command flakes", "build", "path:/x#a"]);
        assert!(run("nix-channel", &["--update"]).is_err());
    }

    #[test]
    fn proxy_vars() {
        for k in ["HTTPS_PROXY", "http_proxy", "NO_PROXY", "npm_config_https_proxy", "GLOBAL_AGENT_HTTP_PROXY", "npm_config_noproxy"] {
            assert!(is_proxy_var(k), "{k}");
        }
        assert!(!is_proxy_var("PATH") && !is_proxy_var("CCR_AGENT_PROXY_ENABLED"));
    }

    #[test]
    fn urls() {
        assert!(is_url("https://example.org"));
        assert!(is_url("doors://server/x"));
        assert!(is_url("mailto:a@b"));
        assert!(!is_url("C:\\Docs\\a.pdf"));
        assert!(!is_url("/home/a/b.html"));
        assert!(!is_url("file:///home/a/b.html"));
    }
}
