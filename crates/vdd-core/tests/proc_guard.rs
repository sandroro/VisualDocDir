//! Network access only through one place (ENV-005): external programs start
//! only in `vdd_core::proc` (Rust) and `editors/vscode/src/proc.ts`
//! (extension); the offline mode refuses network commands (ENV-006).
//!
//! dd:urn:uuid:73264fe1-a348-45a1-b236-7b19f0eb3525?rel=verify
//! dd:urn:uuid:b851028e-b685-4e83-bb0e-826b25333da8?rel=verify

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use vdd_core::proc;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, ext, out);
        } else if p.extension().is_some_and(|x| x == ext) {
            out.push(p);
        }
    }
}

/// `file:line` of every line containing one of `patterns`, except in `allowed`.
fn offenders(root: &Path, ext: &str, patterns: &[&str], allowed: &str) -> Vec<String> {
    let mut list = Vec::new();
    files(root, ext, &mut list);
    let mut found = Vec::new();
    for f in list {
        if f.ends_with(allowed) {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap();
        for (i, line) in text.lines().enumerate() {
            if patterns.iter().any(|p| line.contains(p)) {
                found.push(format!("{}:{}: {}", f.display(), i + 1, line.trim()));
            }
        }
    }
    found
}

#[test]
fn rust_starts_programs_only_in_proc() {
    let crates = repo().join("crates");
    let mut found = Vec::new();
    for c in std::fs::read_dir(&crates).unwrap().flatten() {
        // Production code only; tests may run git directly.
        found.extend(offenders(&c.path().join("src"), "rs", &["Command::new", "process::Command", "CommandExt", "libc::exec", "libc::fork", "libc::posix_spawn"], "vdd-core/src/proc.rs"));
    }
    assert!(found.is_empty(), "start programs through vdd_core::proc (ENV-005):\n{}", found.join("\n"));
}

#[test]
fn extension_starts_programs_only_in_proc_ts() {
    let src = repo().join("editors/vscode/src");
    let found: Vec<String> = offenders(&src, "ts", &["child_process", "env.openExternal", "require('net')", "from 'net'", "from 'http'", "from 'https'", "fetch("], "vscode/src/proc.ts")
        .into_iter()
        // Types only (`import type { ChildProcess }`) start nothing.
        .filter(|l| !l.contains(": import type {"))
        .collect();
    assert!(found.is_empty(), "start programs and open URLs through proc.ts (ENV-005):\n{}", found.join("\n"));
}

#[test]
fn offline_mode_refuses_network_commands() {
    // The only test of this binary that switches the mode.
    proc::set_offline(true);
    let refused = proc::network("git").arg("--version").output().unwrap_err();
    assert_eq!(refused.kind(), ErrorKind::PermissionDenied);
    assert!(refused.to_string().contains("offline mode"), "{refused}");
    assert_eq!(proc::local("git").args(["ls-remote", "https://example.org/r.git"]).output().unwrap_err().kind(), ErrorKind::PermissionDenied);
    assert!(proc::open("https://example.org").is_err());
    // Refused programs are logged as such and do not count as network access (PLT-011).
    let s = vdd_core::proc_log::summary();
    assert_eq!((s.refused, s.network), (3, 0));
    assert!(vdd_core::proc_log::entries().iter().all(|e| matches!(e.end, vdd_core::proc_log::End::Refused(_))));
    // Local Git works, and Git itself refuses other transports.
    let out = proc::local("git").arg("--version").output().unwrap();
    assert!(out.status.success());
    proc::set_offline(false);
    assert!(proc::network("git").arg("--version").output().unwrap().status.success());
}
