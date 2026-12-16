//! Atomic execution of plans (NFR-002): a plan is checked against the disk
//! before anything is touched, executed with a journal and rolled back
//! completely if a step fails. Single files are written through a temporary
//! file and a rename, deletions are first moved aside and only removed at
//! the very end.
//!
//! dd:urn:uuid:e22dcd69-0330-4180-b11c-c5ac0f5ec790?rel=implement

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::structure::{git_mv, Plan, TextEdit};
use crate::workspace::path_key;

/// File system state while a plan is simulated: what the earlier steps
/// created, moved or removed.
enum Change {
    Created(String),
    Removed(String),
    Moved { from: String, to: String },
}

struct Sim {
    changes: Vec<Change>,
}

fn under(p: &str, prefix: &str) -> bool {
    p == prefix || (p.starts_with(prefix) && p[prefix.len()..].starts_with('/'))
}

impl Sim {
    /// Whether `p` exists after the simulated steps.
    fn exists(&self, p: &Path) -> bool {
        let mut key = path_key(p);
        let mut real = p.to_path_buf();
        for c in self.changes.iter().rev() {
            match c {
                Change::Created(c) if *c == key => return true,
                Change::Removed(r) if under(&key, r) => return false,
                Change::Moved { from, .. } if under(&key, from) => return false,
                Change::Moved { from, to } if under(&key, to) => {
                    // Look for it at the old place.
                    let rest = key[to.len()..].to_string();
                    let mut old = PathBuf::from(from.as_str());
                    for part in rest.split('/').filter(|s| !s.is_empty()) {
                        old.push(part);
                    }
                    key = format!("{from}{rest}");
                    real = old;
                }
                _ => {}
            }
        }
        real.exists()
    }
}

/// Checks that the plan fits the files on disk; errors name the first
/// problem. Nothing is written.
pub fn check_plan(plan: &Plan) -> Result<(), String> {
    let mut sim = Sim { changes: Vec::new() };
    let mut by_file: Vec<(&Path, Vec<&TextEdit>)> = Vec::new();
    for e in &plan.edits {
        match by_file.iter_mut().find(|(p, _)| path_key(p) == path_key(&e.path)) {
            Some((_, v)) => v.push(e),
            None => by_file.push((&e.path, vec![e])),
        }
    }
    for (path, edits) in &by_file {
        let text = fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let mut ranges: Vec<(usize, usize)> = edits.iter().map(|e| (e.start.byte, e.end.byte)).collect();
        ranges.sort();
        for (i, (s, e)) in ranges.iter().enumerate() {
            if s > e || *e > text.len() || !text.is_char_boundary(*s) || !text.is_char_boundary(*e) {
                return Err(format!("the file has changed since the operation was planned: {}", path.display()));
            }
            if i > 0 && ranges[i - 1].1 > *s {
                return Err(format!("overlapping edits in {}", path.display()));
            }
        }
    }
    for (from, to) in &plan.renames {
        if !sim.exists(from) {
            return Err(format!("does not exist (any more): {}", from.display()));
        }
        if sim.exists(to) {
            return Err(format!("already exists: {}", to.display()));
        }
        sim.changes.push(Change::Moved { from: path_key(from), to: path_key(to) });
    }
    for c in &plan.creates {
        if sim.exists(&c.path) && c.path.is_dir() {
            return Err(format!("a directory is in the way: {}", c.path.display()));
        }
        sim.changes.push(Change::Created(path_key(&c.path)));
    }
    for d in &plan.deletes {
        sim.changes.push(Change::Removed(path_key(d)));
    }
    Ok(())
}

/// Writes a file through a temporary file in the same directory and a
/// rename, so it is never half written.
pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.vdd-tmp-{}", std::process::id()));
    fs::write(&tmp, data)?;
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// What has been done so far, in order, for the rollback.
enum Step {
    /// File content before an edit, or before a create overwrote it.
    Wrote { path: PathBuf, before: Option<Vec<u8>> },
    /// Directory created for a new file.
    MadeDir(PathBuf),
    Renamed { from: PathBuf, to: PathBuf, git: bool },
    /// Deleted path moved aside.
    Aside { path: PathBuf, aside: PathBuf },
}

fn rollback(journal: Vec<Step>) {
    for step in journal.into_iter().rev() {
        let _ = match step {
            Step::Wrote { path, before: Some(b) } => write_atomic(&path, &b),
            Step::Wrote { path, before: None } => fs::remove_file(&path),
            Step::MadeDir(d) => fs::remove_dir(&d),
            Step::Renamed { from, to, git } => {
                if git && git_mv(&to, &from) {
                    Ok(())
                } else {
                    fs::rename(&to, &from)
                }
            }
            Step::Aside { path, aside } => fs::rename(&aside, &path),
        };
    }
}

/// Fails the n-th step in tests (`VDD_FAIL_STEP=n`) to exercise the rollback.
fn injected_failure(step: &mut usize) -> io::Result<()> {
    *step += 1;
    if std::env::var("VDD_FAIL_STEP").ok().and_then(|v| v.parse::<usize>().ok()) == Some(*step) {
        return Err(io::Error::other(format!("injected failure at step {step}")));
    }
    Ok(())
}

/// Executes a plan atomically: checks it, runs it with a journal and rolls
/// everything back on the first error (NFR-002). Text is UTF-8 with LF.
pub fn apply(plan: &Plan) -> io::Result<()> {
    check_plan(plan).map_err(io::Error::other)?;
    let mut journal = Vec::new();
    match run(plan, &mut journal) {
        Ok(asides) => {
            // Point of no return: remove what was moved aside.
            for a in asides {
                let _ = if a.is_dir() { fs::remove_dir_all(&a) } else { fs::remove_file(&a) };
            }
            Ok(())
        }
        Err(e) => {
            rollback(journal);
            Err(e)
        }
    }
}

fn run(plan: &Plan, journal: &mut Vec<Step>) -> io::Result<Vec<PathBuf>> {
    let mut step = 0;
    // Edits: one write per file, positions of the original text.
    let mut files: Vec<(&Path, Vec<&TextEdit>)> = Vec::new();
    for e in &plan.edits {
        match files.iter_mut().find(|(p, _)| path_key(p) == path_key(&e.path)) {
            Some((_, v)) => v.push(e),
            None => files.push((&e.path, vec![e])),
        }
    }
    for (path, mut edits) in files {
        injected_failure(&mut step)?;
        let before = fs::read(path)?;
        let mut text = String::from_utf8(before.clone()).map_err(io::Error::other)?;
        edits.sort_by_key(|e| std::cmp::Reverse(e.start.byte));
        for e in edits {
            text.replace_range(e.start.byte..e.end.byte, &e.new_text);
        }
        write_atomic(path, text.as_bytes())?;
        journal.push(Step::Wrote { path: path.to_path_buf(), before: Some(before) });
    }
    for (from, to) in &plan.renames {
        injected_failure(&mut step)?;
        let git = git_mv(from, to);
        if !git {
            fs::rename(from, to)?;
        }
        journal.push(Step::Renamed { from: from.clone(), to: to.clone(), git });
    }
    for c in &plan.creates {
        injected_failure(&mut step)?;
        if let Some(parent) = c.path.parent() {
            // Record every directory that is new, outermost first.
            let mut missing: Vec<PathBuf> = parent.ancestors().take_while(|d| !d.as_os_str().is_empty() && !d.exists()).map(Path::to_path_buf).collect();
            missing.reverse();
            for d in missing {
                fs::create_dir(&d)?;
                journal.push(Step::MadeDir(d));
            }
        }
        let before = if c.path.is_file() { Some(fs::read(&c.path)?) } else { None };
        let data: Vec<u8> = match (&c.text, &c.data) {
            (Some(t), _) => t.replace("\r\n", "\n").into_bytes(),
            (None, Some(d)) => d.clone(),
            (None, None) => Vec::new(),
        };
        write_atomic(&c.path, &data)?;
        journal.push(Step::Wrote { path: c.path.clone(), before });
    }
    let mut asides = Vec::new();
    for (n, d) in plan.deletes.iter().enumerate() {
        injected_failure(&mut step)?;
        if !d.exists() {
            continue;
        }
        let name = d.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let aside = d.with_file_name(format!(".{name}.vdd-del-{}-{n}", std::process::id()));
        fs::rename(d, &aside)?;
        journal.push(Step::Aside { path: d.clone(), aside: aside.clone() });
        asides.push(aside);
    }
    if let (Some(file), false) = (&plan.lineage_file, plan.lineage.is_empty()) {
        injected_failure(&mut step)?;
        if let Some(parent) = file.parent() {
            let mut missing: Vec<PathBuf> = parent.ancestors().take_while(|d| !d.as_os_str().is_empty() && !d.exists()).map(Path::to_path_buf).collect();
            missing.reverse();
            for d in missing {
                fs::create_dir(&d)?;
                journal.push(Step::MadeDir(d));
            }
        }
        let before = if file.is_file() { Some(fs::read(file)?) } else { None };
        let mut data = before.clone().unwrap_or_default();
        if !data.is_empty() && !data.ends_with(b"\n") {
            data.push(b'\n');
        }
        for l in &plan.lineage {
            data.extend_from_slice(l.as_bytes());
            data.push(b'\n');
        }
        write_atomic(file, &data)?;
        journal.push(Step::Wrote { path: file.clone(), before });
    }
    Ok(asides)
}
