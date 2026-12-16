//! Imports in the isolated offline process (ENV-006, ENV-007): a normal
//! command sees only `lo`, an import command runs outside the network
//! namespace through the helper and the relay, with the caller's streams,
//! exit code and environment; cancelling the relay kills the program.
//! Linux only; skipped where network namespaces are not available.
//!
//! dd:urn:uuid:73264fe1-a348-45a1-b236-7b19f0eb3525?rel=verify
//! dd:urn:uuid:b851028e-b685-4e83-bb0e-826b25333da8?rel=verify

#[cfg(target_os = "linux")]
fn main() {
    use std::io::{Read, Write};
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    use vdd_core::proc::{self, Isolation};

    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.get(1).is_some_and(|a| a == proc::RELAY_ARG) {
        std::process::exit(proc::import_relay(&args[2..]));
    }
    if args.iter().any(|a| a == "--list") {
        println!("import_helper: test");
        return;
    }
    // Real interfaces before the namespace (the test needs one besides lo).
    let outside = std::fs::read_to_string("/proc/self/net/dev").unwrap();
    if !outside.lines().skip(2).any(|l| l.split(':').next().is_some_and(|n| n.trim() != "lo")) {
        println!("import_helper: no interface besides lo here; skipped");
        return;
    }
    proc::set_offline(true);
    proc::start_import_helper().expect("helper");
    if let Isolation::Unavailable(e) = proc::isolate_network() {
        println!("import_helper: no network namespace ({e}); skipped");
        return;
    }
    let ifaces = "tail -n +3 /proc/self/net/dev | cut -d: -f1 | tr -d ' ' | sort | tr '\\n' ' '; echo";

    // A normal command: only lo.
    let local = proc::local("sh").args(["-c", ifaces]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&local.stdout).trim(), "lo");

    // An import: the real network, stdin/stdout/stderr, exit code, environment, cwd.
    let dir = std::env::temp_dir();
    let mut c = proc::import("sh");
    c.args(["-c", &format!("{ifaces}; read x; echo \"in:$x $VDD_T\"; pwd; echo err >&2; exit 7")])
        .env("VDD_T", "env-ok")
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"hello\n").unwrap();
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines = text.lines();
    let seen = lines.next().unwrap_or_default().trim().to_string();
    assert!(seen != "lo" && seen.split(' ').any(|n| n == "lo"), "import should see the real interfaces, got {seen:?}");
    assert_eq!(lines.next(), Some("in:hello env-ok"));
    assert_eq!(lines.next().map(std::path::PathBuf::from), Some(std::fs::canonicalize(&dir).unwrap()));
    assert_eq!(String::from_utf8_lossy(&out.stderr).trim(), "err");
    assert_eq!(out.status.code(), Some(7));

    // Only import programs: anything else is refused by the helper.
    let refused = proc::import("python3").arg("-c").arg("1").output().unwrap();
    assert_eq!(refused.status.code(), Some(127));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("not an import program"));

    // Cancel: killing the relay kills the program (no output after the kill).
    let marker = dir.join(format!("vdd-import-helper-{}", std::process::id()));
    let _ = std::fs::remove_file(&marker);
    let mut c = proc::import("sh");
    c.args(["-c", &format!("echo started; sleep 2; touch '{}'", marker.display())]).stdout(Stdio::piped());
    let mut child = c.spawn().unwrap();
    let mut first = [0u8; 8];
    child.stdout.as_mut().unwrap().read_exact(&mut first).unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    let until = Instant::now() + Duration::from_secs(4);
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(200));
    }
    assert!(!marker.exists(), "the cancelled import kept running");
    println!("import_helper: ok");
}

#[cfg(not(target_os = "linux"))]
fn main() {}
