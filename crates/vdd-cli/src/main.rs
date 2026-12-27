//! `vdd` – command line access to the VisualDocDir core.
//!
//! ```text
//! vdd check <path>...      DocDir-compatible structural checks
//! vdd tree <path>...       fragment tree with speaking names
//! vdd links <path>...      all links with resolved speaking names
//! vdd json <path>...       fragment index as JSON
//! vdd diff <from>[..<to>] <path>...  changes of documents between Git states (COL-004)
//! vdd schema-doc <dir>     (re)generate the schema documents (SCH-007)
//! ```

use std::path::PathBuf;
use std::process::ExitCode;

use vdd_core::docdir::DocdirSettings;
use vdd_core::{check, naming, CheckOptions, MetaSchema, Severity, Workspace};

fn usage() -> ExitCode {
    eprintln!("usage: vdd <check|tree|links|json|document> <path>...");
    eprintln!("       vdd check [--docdir <folder|version|flake reference>] <path>...");
    eprintln!("       vdd export-md <document dir> [-o <file>] [--context <dir>]...");
    eprintln!("       vdd schema-doc <output dir>");
    eprintln!("       vdd restyle <document dir> [--style short|words] [--apply]");
    eprintln!("       vdd code-links <dir> [<documents dir>]");
    eprintln!("       vdd trace-diff <git revision> <documents dir>... [--fail-on-check]");
    eprintln!("       vdd diff <from>[..<to>|...<to>] <documents dir>... [--format text|md|json] [-o <file>]");
    eprintln!("       vdd diff --since <date> [--until <date>] <documents dir>...");
    eprintln!("                [--merge-base] [--summary] [--no-comments] [--context <dir>]... [--exit-code]");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    // The CLI works on local files only (ENV-006).
    vdd_core::proc::set_offline(true);
    let mut args = std::env::args().skip(1);
    let Some(cmd) = args.next() else { return usage() };
    if cmd == "export-md" {
        return export_md(args.collect());
    }
    if cmd == "code-links" {
        return code_links(args.collect());
    }
    if cmd == "trace-diff" {
        return trace_diff(args.collect());
    }
    if cmd == "diff" {
        return doc_diff(args.collect());
    }
    if cmd == "restyle" {
        return restyle(args.collect());
    }
    if cmd == "schema-doc" {
        let Some(out) = args.next() else { return usage() };
        return match vdd_core::schema_doc::write_schema_docs(std::path::Path::new(&out)) {
            Ok(changed) => {
                for c in &changed {
                    println!("{}", c.display());
                }
                eprintln!("{} files written", changed.len());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("vdd: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let mut rest: Vec<String> = args.collect();
    // DocDir the documents are built with, instead of the flake.lock (CHK-005).
    let mut docdir = String::new();
    if cmd == "check" {
        if let Some(i) = rest.iter().position(|a| a == "--docdir") {
            if i + 1 >= rest.len() {
                return usage();
            }
            docdir = rest.remove(i + 1);
            rest.remove(i);
            // Relative to the current folder, not to the collection.
            if let Ok(p) = std::fs::canonicalize(&docdir) {
                docdir = p.display().to_string();
            }
        }
    }
    let paths: Vec<PathBuf> = rest.into_iter().map(PathBuf::from).collect();
    if paths.is_empty() {
        return usage();
    }
    let roots: Vec<PathBuf> = paths.iter().flat_map(|p| Workspace::discover(p)).collect();
    let ws = Workspace::load(&roots);

    match cmd.as_str() {
        "check" => {
            let lang = std::env::var("VDD_LANG").unwrap_or_else(|_| "en".into());
            let opts = CheckOptions { schema: Some(MetaSchema::with_project_schemas(&paths)), lang, docdir: DocdirSettings { docdir, ..Default::default() }, ..Default::default() };
            let diags = check(&ws, &opts);
            for d in &diags {
                let (line, col) = d.range.map(|(s, _)| (s.line + 1, s.col_utf16 + 1)).unwrap_or((1, 1));
                let sev = match d.severity {
                    Severity::Error => "error",
                    Severity::Warning => "warning",
                    Severity::Info => "info",
                };
                println!("{}:{line}:{col}: {sev}[{}]: {}", d.path.display(), d.code, d.message);
            }
            let count = |s: Severity| diags.iter().filter(|d| d.severity == s).count();
            let (errors, hints) = (count(Severity::Error), count(Severity::Info));
            let hints = if hints > 0 { format!(", {hints} hints") } else { String::new() };
            eprintln!("{} fragments, {errors} errors, {} warnings{hints}", ws.fragments.len(), count(Severity::Warning));
            if errors > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
        }
        "tree" => {
            for &root in &ws.root_fragments {
                for id in ws.walk(root) {
                    let depth = {
                        let mut d = 0;
                        let mut p = ws.get(id).parent;
                        while let Some(x) = p {
                            d += 1;
                            p = ws.get(x).parent;
                        }
                        d
                    };
                    let f = ws.get(id);
                    println!("{}{}  [{}]", "  ".repeat(depth), naming::display_name(f), f.alias);
                }
            }
            ExitCode::SUCCESS
        }
        "links" => {
            for f in &ws.fragments {
                for r in ws.outgoing(f.id) {
                    let l = ws.link(r);
                    let target = ws
                        .resolve(&l.uri)
                        .map(|t| naming::qualified_name(&ws, t, Some(f.id)))
                        .unwrap_or_else(|| format!("<unresolved {}>", l.uri.urn));
                    let rel = l.uri.rel().map(|r| format!(" ({r})")).unwrap_or_default();
                    println!("{} → {target}{rel}", ws.alias_path(f.id));
                }
            }
            ExitCode::SUCCESS
        }
        "document" => {
            // Model of the visual editor for the first article (vdd document <dir>).
            let lang = std::env::var("VDD_LANG").unwrap_or_else(|_| "en".into());
            let Some(&root) = ws.root_fragments.first() else { return usage() };
            let article = ws.article_of(root).unwrap_or(root);
            let m = vdd_core::document::document_model(&ws, article, &lang);
            println!("{}", serde_json::to_string(&m).expect("serializable"));
            ExitCode::SUCCESS
        }
        "json" => {
            println!("{}", serde_json::to_string_pretty(&ws.fragments).expect("serializable"));
            ExitCode::SUCCESS
        }
        _ => usage(),
    }
}

/// `vdd export-md <document dir> [-o <file>] [--context <dir>]...`
///
/// Writes the article as GitHub Markdown (DOC-002). `--context` adds further
/// WorkingDirs to resolve links into other documents (speaking names).
fn export_md(args: Vec<String>) -> ExitCode {
    let mut doc: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut context: Vec<PathBuf> = Vec::new();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" | "--out" => out = it.next().map(PathBuf::from),
            "--context" => context.extend(it.next().map(PathBuf::from)),
            _ => doc = Some(PathBuf::from(a)),
        }
    }
    let Some(doc) = doc else { return usage() };
    let mut roots = Workspace::discover(&doc);
    for c in &context {
        roots.extend(Workspace::discover(c));
    }
    let mut seen = std::collections::HashSet::new();
    roots.retain(|r| seen.insert(vdd_core::path_key(r)));
    let ws = Workspace::load(&roots);
    let Some(&root) = ws.root_fragments.first() else {
        eprintln!("no DocDir document in {}", doc.display());
        return ExitCode::FAILURE;
    };
    let article = ws.article_of(root).unwrap_or(root);
    let opts = vdd_core::export_md::MdOptions {
        out_dir: out.as_ref().and_then(|o| o.parent().map(|p| if p.as_os_str().is_empty() { PathBuf::from(".") } else { p.to_path_buf() })),
        header: Some(format!(
            "Generated from the DocDir document {} by `vdd export-md` – edit the document, not this file.",
            doc.display().to_string().replace('\\', "/")
        )),
    };
    let md = vdd_core::export_md::export_markdown(&ws, article, &opts);
    match out {
        Some(o) => match std::fs::write(&o, md) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{}: {e}", o.display());
                ExitCode::FAILURE
            }
        },
        None => {
            print!("{md}");
            ExitCode::SUCCESS
        }
    }
}

/// `vdd restyle <document dir> [--style short|words] [--apply]`
///
/// Lists (or with `--apply` performs with `git mv`) the renames that convert
/// the directory names of a document to one naming style (STR-013).
fn restyle(args: Vec<String>) -> ExitCode {
    use vdd_core::alias_style::{plan_restyle, AliasStyle};
    let mut dir = None;
    let mut style = None;
    let mut apply = false;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--apply" => apply = true,
            "--style" => {
                style = match it.next().as_deref() {
                    Some("short") => Some(AliasStyle::Short),
                    Some("words") => Some(AliasStyle::Words),
                    _ => return usage(),
                }
            }
            _ => dir = Some(PathBuf::from(a)),
        }
    }
    let Some(dir) = dir else { return usage() };
    // A document directory is loaded directly (templates are skipped by discovery).
    let ws = if dir.join("name.txt").is_file() { Workspace::load(std::slice::from_ref(&dir)) } else { Workspace::open(&dir) };
    let Some(article) = ws.fragment_by_dir(&dir).or_else(|| ws.root_fragments.first().copied()) else {
        eprintln!("vdd: no document in {}", dir.display());
        return ExitCode::FAILURE;
    };
    let (plan, style) = match plan_restyle(&ws, article, style) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("vdd: {e}");
            return ExitCode::FAILURE;
        }
    };
    for (from, to) in &plan.renames {
        println!("{} -> {}", from.display(), to.file_name().map(|n| n.to_string_lossy()).unwrap_or_default());
        if apply {
            let ok = vdd_core::proc::local("git").arg("mv").arg(from).arg(to).status().is_ok_and(|s| s.success());
            if !ok {
                eprintln!("vdd: git mv failed for {}", from.display());
                return ExitCode::FAILURE;
            }
        }
    }
    eprintln!("{} renames to {:?}{}", plan.renames.len(), style, if apply { "" } else { " (dry run; --apply renames with git mv)" });
    ExitCode::SUCCESS
}

/// `vdd code-links <dir> [<documents dir>]`: DocDir links in source code
/// comments (TRC-006) with their targets; exit code 1 if a well-formed link
/// does not resolve.
fn code_links(args: Vec<String>) -> ExitCode {
    let Some(dir) = args.first().map(PathBuf::from) else { return usage() };
    let docs = args.get(1).map(PathBuf::from).unwrap_or_else(|| dir.clone());
    let ws = Workspace::open(&docs);
    let ext: Vec<String> = vdd_core::code_links::DEFAULT_EXTENSIONS.iter().map(|s| s.to_string()).collect();
    let mut broken = 0;
    let links = vdd_core::code_links::scan(&dir, &ext);
    for c in &links {
        let target = ws.resolve(&c.link.uri).map(|t| naming::qualified_name(&ws, t, None));
        if target.is_none() && vdd_core::code_links::reportable(&c.link.uri.urn) {
            broken += 1;
        }
        println!(
            "{}:{}: {} {}",
            c.path.display(),
            c.link.start.line + 1,
            c.link.uri.rel().unwrap_or("-"),
            target.unwrap_or_else(|| format!("? {}", c.link.uri.urn))
        );
    }
    eprintln!("{} links in code, {broken} unresolved", links.len());
    if broken > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}


/// `vdd trace-diff <rev> <documents dir>... [--fail-on-check]`: relations
/// new, removed and to check compared with a Git revision (TRC-010), e.g.
/// in a pull request against `origin/main`.
fn trace_diff(args: Vec<String>) -> ExitCode {
    let fail = args.iter().any(|a| a == "--fail-on-check");
    let rest: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let Some((rev, dirs)) = rest.split_first() else { return usage() };
    if dirs.is_empty() {
        return usage();
    }
    let roots: Vec<PathBuf> = dirs.iter().flat_map(|p| Workspace::discover(std::path::Path::new(p.as_str()))).collect();
    let ws = Workspace::load(&roots);
    let d = match vdd_core::trace_diff::diff_rev(&ws, None, &Default::default(), rev) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("vdd: {e}");
            return ExitCode::FAILURE;
        }
    };
    let name = |n: &vdd_core::trace::TraceNode| match &n.short_name {
        Some(s) => format!("{s} {}", n.name),
        None => n.name.clone(),
    };
    for (sign, list) in [("+", &d.added), ("-", &d.removed), ("?", &d.check)] {
        for e in list.iter() {
            let why = if sign != "?" { String::new() } else if e.target_changed { " (target changed)".into() } else { " (rev outdated)".into() };
            println!("{sign} {} --{}--> {}{why}", name(&e.from), e.rel, name(&e.to));
        }
    }
    for r in &d.new_roots {
        println!("+ document {r} (new)");
    }
    eprintln!("compared with {}: {} new, {} removed, {} to check", d.base, d.added.len(), d.removed.len(), d.check.len());
    if fail && !d.check.is_empty() { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

/// `vdd diff <from>[..<to>] <path>...`, `vdd diff --since <date> [--until
/// <date>] <path>...`: elements new, deleted, changed or moved between two
/// Git states, or up to the working tree (COL-004). As `git diff`, it ends
/// with 1 on differences only with `--exit-code`; errors are always 2.
fn doc_diff(args: Vec<String>) -> ExitCode {
    use vdd_core::doc_diff::{diff, DiffOptions, Range};
    use vdd_core::doc_diff_report as report;
    let (mut since, mut until, mut out, mut format) = (None, None, None, "text".to_string());
    let (mut fork, mut summary, mut exit_code) = (false, false, false);
    let mut opts = DiffOptions::default();
    let mut context: Vec<PathBuf> = Vec::new();
    let mut rest: Vec<String> = Vec::new();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--since" | "--until" | "--format" | "-o" | "--out" | "--context" => {
                let Some(v) = it.next() else { return usage() };
                match a.as_str() {
                    "--since" => since = Some(v),
                    "--until" => until = Some(v),
                    "--format" => format = v,
                    "--context" => context.push(PathBuf::from(v)),
                    _ => out = Some(PathBuf::from(v)),
                }
            }
            "--merge-base" => fork = true,
            "--summary" => summary = true,
            "--no-comments" => opts.no_comments = true,
            "--exit-code" => exit_code = true,
            _ if a.starts_with('-') => return usage(),
            _ => rest.push(a),
        }
    }
    let mut range = match since {
        Some(since) => Range::days(&since, until.as_deref()),
        None if until.is_none() && !rest.is_empty() => Range::parse(&rest.remove(0)),
        _ => return usage(),
    };
    range.merge_base |= fork;
    if rest.is_empty() || !["text", "md", "json"].contains(&format.as_str()) {
        return usage();
    }
    let paths: Vec<PathBuf> = rest.into_iter().map(PathBuf::from).collect();
    let roots: Vec<PathBuf> = context.iter().flat_map(|c| Workspace::discover(c)).collect();
    let ws = Workspace::load(&roots);
    let fail = |e: String| {
        eprintln!("vdd: {e}");
        ExitCode::from(2)
    };
    let d = match diff(&paths, &range, Some(&ws), &opts) {
        Ok(d) => d,
        Err(e) => return fail(e),
    };
    let lang = std::env::var("VDD_LANG").unwrap_or_else(|_| "en".into());
    let text = match format.as_str() {
        "json" => serde_json::to_string_pretty(&d).expect("serializable") + "\n",
        "md" => report::markdown(&d, &lang, summary),
        _ => report::text(&d, &lang, summary),
    };
    match out {
        Some(o) => {
            if let Err(e) = std::fs::write(&o, text) {
                return fail(format!("{}: {e}", o.display()));
            }
        }
        None => print!("{text}"),
    }
    if exit_code && !d.is_empty() { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
