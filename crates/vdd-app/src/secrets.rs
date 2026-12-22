//! Secret store of the standalone app (IMP-003, PLT-006): passwords and
//! tokens of imports never go into settings, repository or logs.
//!
//! - Windows: DPAPI of the current user (`ConvertFrom-SecureString`), one
//!   encrypted file per secret in `<config>/secrets` – only this user on
//!   this machine can decrypt it.
//! - Linux: Secret Service via `secret-tool`; macOS: Keychain via `security`.
//!
//! Secrets travel to and from the helper processes only via stdin/stdout,
//! never as arguments or environment variables.
//!
//! dd:urn:uuid:3ab2b1a6-e2a7-421a-97b0-f5e2bdc8b848?rel=implement

use std::io::Write;
use std::path::PathBuf;
use std::process::Stdio;

use vdd_core::proc::{self, Cmd};

/// The secret store; keys are `[A-Za-z0-9._-]+`.
pub struct SecretStore {
    dir: PathBuf,
}

fn valid(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

/// Runs `cmd` with `input` on stdin; stdout if it succeeded.
fn run(mut cmd: Cmd, input: &str) -> Option<String> {
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).hidden();
    let mut child = cmd.spawn().ok()?;
    {
        let mut stdin = child.stdin.take()?;
        stdin.write_all(input.as_bytes()).ok()?;
    }
    let out = child.wait_with_output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).to_string())
}

fn powershell(script: &str) -> Cmd {
    let mut c = proc::local("powershell.exe");
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]);
    // Started from PowerShell 7, Windows PowerShell 5.1 would inherit its
    // module path and fail to load ConvertTo-SecureString.
    c.env_remove("PSModulePath");
    c
}

/// Strips the one line break the helper appends.
fn strip_newline(s: &str) -> String {
    s.strip_suffix("\r\n").or_else(|| s.strip_suffix('\n')).unwrap_or(s).to_string()
}

impl SecretStore {
    /// Store below the app's configuration directory (Windows).
    pub fn new(config: &std::path::Path) -> SecretStore {
        SecretStore { dir: config.join("secrets") }
    }

    fn file(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{key}.dpapi"))
    }

    pub fn set(&self, key: &str, value: &str) -> Result<(), String> {
        if !valid(key) {
            return Err(format!("invalid secret key {key}"));
        }
        if cfg!(windows) {
            const SCRIPT: &str = "[Console]::InputEncoding = [Text.Encoding]::UTF8; \
                $s = [Console]::In.ReadToEnd(); \
                ConvertTo-SecureString -String $s -AsPlainText -Force | ConvertFrom-SecureString";
            let enc = run(powershell(SCRIPT), value).ok_or("DPAPI: encryption failed")?;
            std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
            std::fs::write(self.file(key), enc.trim()).map_err(|e| e.to_string())
        } else if cfg!(target_os = "macos") {
            let mut c = proc::local("security");
            // -w without a value reads the password from the terminal/stdin.
            c.args(["add-generic-password", "-U", "-s", "VisualDocDir", "-a", key, "-w"]);
            run(c, &format!("{value}\n{value}\n")).map(|_| ()).ok_or_else(|| "Keychain: storing failed".into())
        } else {
            let mut c = proc::local("secret-tool");
            c.args(["store", "--label", &format!("VisualDocDir {key}"), "application", "visualdocdir", "key", key]);
            run(c, value).map(|_| ()).ok_or_else(|| "secret-tool: storing failed (Secret Service available?)".into())
        }
    }

    pub fn get(&self, key: &str) -> Option<String> {
        if !valid(key) {
            return None;
        }
        if cfg!(windows) {
            let enc = std::fs::read_to_string(self.file(key)).ok()?;
            const SCRIPT: &str = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
                $e = [Console]::In.ReadToEnd().Trim(); \
                $p = [Runtime.InteropServices.Marshal]::SecureStringToBSTR((ConvertTo-SecureString $e)); \
                try { [Console]::Out.Write([Runtime.InteropServices.Marshal]::PtrToStringBSTR($p)) } \
                finally { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($p) }";
            run(powershell(SCRIPT), &enc).map(|s| s.trim_start_matches('\u{feff}').to_string())
        } else if cfg!(target_os = "macos") {
            let mut c = proc::local("security");
            c.args(["find-generic-password", "-s", "VisualDocDir", "-a", key, "-w"]);
            run(c, "").map(|s| strip_newline(&s))
        } else {
            let mut c = proc::local("secret-tool");
            c.args(["lookup", "application", "visualdocdir", "key", key]);
            run(c, "").map(|s| strip_newline(&s))
        }
        .filter(|s| !s.is_empty())
    }

    pub fn has(&self, key: &str) -> bool {
        if cfg!(windows) {
            valid(key) && self.file(key).is_file()
        } else {
            self.get(key).is_some()
        }
    }

    pub fn delete(&self, key: &str) {
        if !valid(key) {
            return;
        }
        if cfg!(windows) {
            let _ = std::fs::remove_file(self.file(key));
        } else if cfg!(target_os = "macos") {
            let mut c = proc::local("security");
            c.args(["delete-generic-password", "-s", "VisualDocDir", "-a", key]);
            let _ = run(c, "");
        } else {
            let mut c = proc::local("secret-tool");
            c.args(["clear", "application", "visualdocdir", "key", key]);
            let _ = run(c, "");
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn dpapi_round_trip() {
        let dir = std::env::temp_dir().join(format!("vdd-app-secrets-{}", std::process::id()));
        let s = SecretStore::new(&dir);
        let secret = "pä$$w\"ord 'x' `y`";
        s.set("import.Test", secret).unwrap();
        let stored = std::fs::read_to_string(dir.join("secrets/import.Test.dpapi")).unwrap();
        assert!(!stored.contains("w\"ord"), "encrypted on disk");
        assert_eq!(s.get("import.Test").as_deref(), Some(secret));
        assert!(s.has("import.Test"));
        s.delete("import.Test");
        assert!(s.get("import.Test").is_none());
        assert!(s.set("../x", "y").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
