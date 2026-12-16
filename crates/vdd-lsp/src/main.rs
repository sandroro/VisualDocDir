//! `vdd-lsp` – language server for DocDir WorkingDirs over stdio.
//!
//! The server needs no network: it runs in the offline mode (ENV-006) and on
//! Linux in an own network namespace with only `lo` (ENV-007).
//!
//! `vdd-lsp --isolated <program> [args…]` starts a program in such a
//! namespace (Linux; launcher for the build and import processes of the
//! VS Code extension in the offline mode). `vdd-lsp --check-isolation`
//! reports whether that is possible here (exit code 0) or why not.
//!
//! dd:urn:uuid:8d36c7ae-ec26-4db9-b91d-fadfe02c9eeb?rel=implement

use std::process::ExitCode;

use lsp_server::Connection;
use vdd_core::proc::{self, Isolation};

/// Exit code of `--isolated` when the namespace cannot be created.
const NO_ISOLATION: u8 = 125;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--check-isolation") => {
            return match proc::isolate_network() {
                Isolation::Isolated => {
                    println!("isolated: only lo");
                    ExitCode::SUCCESS
                }
                Isolation::Unavailable(e) => {
                    println!("not available: {e}");
                    ExitCode::from(NO_ISOLATION)
                }
            };
        }
        Some("--isolated") => return isolated(&args[1..]),
        Some("--version") => {
            println!("vdd-lsp {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    proc::set_offline(true);
    // Before the first thread: unshare needs a single-threaded process.
    if let Isolation::Unavailable(e) = proc::isolate_network() {
        if cfg!(target_os = "linux") {
            eprintln!("vdd-lsp: network isolation not available ({e}); the server needs no network anyway");
        }
    }
    let (conn, io_threads) = Connection::stdio();
    let result = vdd_lsp::run(&conn);
    drop(conn);
    let joined = io_threads.join();
    match (result, joined) {
        (Ok(()), Ok(())) => ExitCode::SUCCESS,
        (Err(e), _) => {
            eprintln!("vdd-lsp: {e}");
            ExitCode::FAILURE
        }
        (_, Err(e)) => {
            eprintln!("vdd-lsp: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Runs `args` (program and arguments) without network; never runs it
/// unisolated.
fn isolated(args: &[String]) -> ExitCode {
    let Some((program, rest)) = args.split_first() else {
        eprintln!("usage: vdd-lsp --isolated <program> [args…]");
        return ExitCode::FAILURE;
    };
    if let Isolation::Unavailable(e) = proc::isolate_network() {
        eprintln!("vdd-lsp: network isolation not available: {e}");
        return ExitCode::from(NO_ISOLATION);
    }
    #[cfg(unix)]
    {
        // The caller (VS Code extension) has applied the offline rules already;
        // they hold here as well.
        proc::set_offline(true);
        let e = proc::local(program).args(rest).exec();
        eprintln!("vdd-lsp: {program}: {e}");
        ExitCode::from(127)
    }
    #[cfg(not(unix))]
    {
        let _ = (program, rest);
        ExitCode::from(NO_ISOLATION)
    }
}
