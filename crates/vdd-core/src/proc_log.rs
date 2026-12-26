//! The external programs this process started last, for the log of the
//! standalone app (PLT-011). In memory only; outputs are not kept and
//! secrets in arguments are masked.
//!
//! dd:urn:uuid:126c511b-7a7d-421c-8042-ca3269afefd0?rel=implement

use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

/// Programs kept; the oldest are dropped.
const KEEP: usize = 500;
/// Longest text of an argument or message, e.g. for scripts.
const MAX: usize = 300;

#[derive(Debug, Clone)]
pub struct Entry {
    pub seq: u64,
    pub started: SystemTime,
    /// Command line, secrets masked.
    pub command: String,
    pub dir: Option<PathBuf>,
    pub access: Access,
    pub end: End,
}

/// Whether a program can leave the machine, judged by its command line
/// ([`crate::proc::access`]); the traffic itself is not measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Works on this machine.
    Local,
    /// Builds with Nix or Docker outside the offline mode: may download.
    Possible,
    /// Contacts another machine, e.g. an import or a web page.
    Network,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// Runs, or runs on its own (builds, windows): its end is not followed.
    Started,
    /// Exit code (none if a signal ended it) and the first error line.
    Exited { code: Option<i32>, took: Duration, message: String },
    /// Could not start.
    Failed(String),
    /// Not started: the offline mode forbids it.
    Refused(String),
}

/// State for a short note; the numbers count since the start of the process.
#[derive(Debug, Clone, Default)]
pub struct Summary {
    /// Changes with every program that starts or ends.
    pub version: u64,
    /// Command line of the program started last.
    pub last: String,
    pub network: u64,
    pub possible: u64,
    pub refused: u64,
}

struct Log {
    next: u64,
    entries: VecDeque<Entry>,
    summary: Summary,
}

static LOG: Mutex<Log> = Mutex::new(Log { next: 1, entries: VecDeque::new(), summary: Summary { version: 0, last: String::new(), network: 0, possible: 0, refused: 0 } });

pub fn summary() -> Summary {
    LOG.lock().map(|l| l.summary.clone()).unwrap_or_default()
}

/// The logged programs, oldest first.
pub fn entries() -> Vec<Entry> {
    LOG.lock().map(|l| l.entries.iter().cloned().collect()).unwrap_or_default()
}

pub(crate) fn started(program: &OsString, args: &[OsString], dir: Option<PathBuf>, access: Access) -> u64 {
    let entry = |seq| Entry { seq, started: SystemTime::now(), command: command_line(program, args), dir, access, end: End::Started };
    let Ok(mut l) = LOG.lock() else { return 0 };
    let seq = l.next;
    l.next += 1;
    if l.entries.len() == KEEP {
        l.entries.pop_front();
    }
    let e = entry(seq);
    l.summary.version += 1;
    l.summary.last = e.command.clone();
    match access {
        Access::Local => {}
        Access::Possible => l.summary.possible += 1,
        Access::Network => l.summary.network += 1,
    }
    l.entries.push_back(e);
    seq
}

pub(crate) fn ended(seq: u64, end: End) {
    let Ok(mut l) = LOG.lock() else { return };
    let l = &mut *l;
    l.summary.version += 1;
    if let Some(e) = l.entries.iter_mut().rev().find(|e| e.seq == seq) {
        if matches!(end, End::Refused(_)) {
            // It never ran, so it reached nothing.
            l.summary.refused += 1;
            match e.access {
                Access::Local => {}
                Access::Possible => l.summary.possible -= 1,
                Access::Network => l.summary.network -= 1,
            }
        }
        e.end = end;
    }
}

fn command_line(program: &OsString, args: &[OsString]) -> String {
    let mut out = program.to_string_lossy().into_owned();
    let mut secret_next = false;
    for a in args {
        let a = a.to_string_lossy();
        let shown = if secret_next && !a.starts_with('-') { "***".to_string() } else { mask(&a) };
        // `--password x`: the value is the next argument.
        secret_next = names_secret(&a) && !a.contains(['=', ' ', '/', '\\']);
        out.push(' ');
        if shown.is_empty() || shown.contains(' ') {
            out.push_str(&format!("\"{shown}\""));
        } else {
            out.push_str(&shown);
        }
    }
    out
}

fn names_secret(s: &str) -> bool {
    let s = s.to_lowercase();
    ["token", "passwor", "passwd", "passphrase", "secret", "apikey", "api-key", "api_key"].iter().any(|w| s.contains(w))
}

/// `text` in one line without control characters and secrets: credentials in
/// URLs and values of names like `token=…`.
pub(crate) fn mask(text: &str) -> String {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|w| {
            if let Some((name, _)) = w.split_once('=').filter(|(n, _)| names_secret(n)) {
                return format!("{name}=***");
            }
            // `access-tokens github.com=…` has the name in another word.
            let Some(at) = w.find("://") else { return w.to_string() };
            let rest = &w[at + 3..];
            let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
            match host.rfind('@') {
                Some(i) => format!("{}***{}", &w[..at + 3], &rest[i..]),
                None => w.to_string(),
            }
        })
        .collect();
    let line = words.join(" ");
    match line.char_indices().nth(MAX) {
        Some((i, _)) => format!("{}…", &line[..i]),
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_masked() {
        let line = |args: &[&str]| command_line(&"git".into(), &args.iter().map(OsString::from).collect::<Vec<_>>());
        assert_eq!(line(&["fetch", "https://me:pw@example.org/r.git"]), "git fetch https://***@example.org/r.git");
        assert_eq!(line(&["--password", "geheim", "x"]), "git --password *** x");
        assert_eq!(line(&["-e", "JIRA_TOKEN=abc"]), "git -e JIRA_TOKEN=***");
        assert_eq!(line(&["--option", "access-tokens", "github.com=ghp_1"]), "git --option access-tokens ***");
        // Ordinary arguments stay readable.
        assert_eq!(line(&["show", "HEAD:a b/text.md", ""]), "git show \"HEAD:a b/text.md\" \"\"");
        assert!(mask(&"x".repeat(1000)).chars().count() == MAX + 1);
    }

    #[test]
    fn programs_are_logged() {
        let run = |args: &[&str]| crate::proc::local("git").args(args).output();
        run(&["--version", "--proc-log-ok"]).unwrap();
        run(&["proc-log-unknown-command"]).unwrap();
        let _ = crate::proc::local("proc-log-no-such-program").output();
        let log = entries();
        let find = |s: &str| log.iter().find(|e| e.command.contains(s)).unwrap_or_else(|| panic!("{s} not logged")).end.clone();
        assert!(matches!(find("proc-log-unknown-command"), End::Exited { code: Some(1), message, .. } if message.contains("proc-log-unknown-command")));
        assert!(matches!(find("proc-log-ok"), End::Exited { .. }));
        assert!(matches!(find("no-such-program"), End::Failed(_)));
    }
}
