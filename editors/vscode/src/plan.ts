// Executes structure plans of the language server (vdd-core `structure.rs`).
// Atomic (NFR-002): the server checks the plan first (`vdd/checkPlan`); if a
// step fails, everything done so far is rolled back from the snapshot. New
// files are written through a temporary file and a rename.

import * as fs from 'fs';
import * as path from 'path';
import * as vscode from 'vscode';

import * as proc from './proc';

/**
 * Renames with `git mv` so Git records the move (STR-011). Returns false if
 * Git is unavailable or the source is not tracked yet (then the caller
 * renames normally).
 */
function gitMv(from: string, to: string): Promise<boolean> {
  return new Promise((resolve) => {
    proc.execFile('git', ['mv', from, to], { cwd: path.dirname(from) }, (err) => resolve(!err));
  });
}

interface Pos {
  line: number;
  col_utf16: number;
  byte: number;
}

export interface Plan {
  edits: { path: string; start: Pos; end: Pos; newText: string }[];
  renames: [string, string][];
  creates: { path: string; text: string | null; data: string | null }[];
  deletes: string[];
  lineage: string[];
  lineageFile: string | null;
  focus: string | null;
}

/**
 * Runs the plan: edits of existing files (through the editor, saved
 * afterwards), renames (`git mv` where possible), new files (written directly as UTF-8 with LF –
 * documents created through the editor would get CRLF on Windows),
 * deletions (to the trash, so they can be restored) and the lineage log.
 */
export async function executePlan(plan: Plan, before?: Undo): Promise<void> {
  const renamed: [string, string][] = [];
  try {
    await run(plan, renamed);
  } catch (e) {
    if (before) await rollback(before, renamed);
    throw e;
  }
}

/** Writes a file through a temporary file in the same directory and a rename. */
export async function writeAtomic(file: string, data: Uint8Array): Promise<void> {
  await fs.promises.mkdir(path.dirname(file), { recursive: true });
  const tmp = path.join(path.dirname(file), `.${path.basename(file)}.vdd-tmp-${process.pid}`);
  await fs.promises.writeFile(tmp, data);
  try {
    await fs.promises.rename(tmp, file);
  } catch (e) {
    await fs.promises.rm(tmp, { force: true });
    throw e;
  }
}

async function run(plan: Plan, renamed: [string, string][]): Promise<void> {
  if (plan.edits.length) {
    const edit = new vscode.WorkspaceEdit();
    for (const e of plan.edits) {
      edit.replace(
        vscode.Uri.file(e.path),
        new vscode.Range(e.start.line, e.start.col_utf16, e.end.line, e.end.col_utf16),
        e.newText,
      );
    }
    if (!(await vscode.workspace.applyEdit(edit))) throw new Error('edits could not be applied');
    for (const file of new Set(plan.edits.map((e) => e.path))) {
      const doc = vscode.workspace.textDocuments.find((d) => d.uri.fsPath === vscode.Uri.file(file).fsPath);
      await doc?.save();
    }
  }
  // In order: later renames may move what earlier ones produced.
  for (const [from, to] of plan.renames) {
    if (!(await gitMv(from, to))) {
      const edit = new vscode.WorkspaceEdit();
      edit.renameFile(vscode.Uri.file(from), vscode.Uri.file(to));
      if (!(await vscode.workspace.applyEdit(edit))) throw new Error(`renaming failed: ${from}`);
    }
    renamed.push([from, to]);
  }
  for (const c of plan.creates) {
    const bytes = c.data !== null ? Buffer.from(c.data, 'base64') : Buffer.from((c.text ?? '').replace(/\r\n/g, '\n'), 'utf8');
    await writeAtomic(c.path, bytes);
  }
  for (const d of plan.deletes) {
    await vscode.workspace.fs.delete(vscode.Uri.file(d), { recursive: true, useTrash: true });
  }
  if (plan.lineageFile && plan.lineage.length) {
    const uri = vscode.Uri.file(plan.lineageFile);
    let old = '';
    try {
      old = Buffer.from(await vscode.workspace.fs.readFile(uri)).toString('utf8');
    } catch {
      // new log
    }
    const sep = old && !old.endsWith('\n') ? '\n' : '';
    await writeAtomic(uri.fsPath, Buffer.from(old + sep + plan.lineage.map((l) => l + '\n').join(''), 'utf8'));
  }
}

/**
 * Undoes a partly executed plan: only the renames that happened, created
 * files and directories, previous contents. Continues after errors so as
 * much as possible is restored.
 */
async function rollback(u: Undo, renamed: [string, string][]): Promise<void> {
  const attempt = async (f: () => Promise<unknown>) => {
    try {
      await f();
    } catch {
      // keep restoring the rest
    }
  };
  for (const [from, to] of [...renamed].reverse()) {
    await attempt(async () => {
      if (!(await gitMv(to, from))) await fs.promises.rename(to, from);
    });
  }
  for (const c of u.created) await attempt(() => fs.promises.rm(c, { recursive: true, force: true }));
  for (const [p, content] of u.files) await attempt(() => writeAtomic(p, content));
}

// -------------------------------------------------------------------- undo

/** State before a plan was executed, sufficient to restore it (EDT-013). */
export interface Undo {
  /** Previous content of files the plan changes or deletes. */
  files: Map<string, Uint8Array>;
  /** Files and the outermost directories the plan creates. */
  created: string[];
  renames: [string, string][];
}

async function exists(p: string): Promise<boolean> {
  try {
    await vscode.workspace.fs.stat(vscode.Uri.file(p));
    return true;
  } catch {
    return false;
  }
}

async function readTree(dir: string, into: Map<string, Uint8Array>): Promise<void> {
  for (const [name, type] of await vscode.workspace.fs.readDirectory(vscode.Uri.file(dir))) {
    const p = path.join(dir, name);
    if (type & vscode.FileType.Directory) await readTree(p, into);
    else into.set(p, await vscode.workspace.fs.readFile(vscode.Uri.file(p)));
  }
}

/** Records everything needed to undo `plan`; call before executing it. */
export async function snapshot(plan: Plan): Promise<Undo> {
  const files = new Map<string, Uint8Array>();
  const read = async (p: string) => {
    if (!files.has(p) && (await exists(p))) files.set(p, await vscode.workspace.fs.readFile(vscode.Uri.file(p)));
  };
  for (const e of plan.edits) await read(e.path);
  if (plan.lineageFile) await read(plan.lineageFile);
  for (const d of plan.deletes) {
    if (!(await exists(d))) continue;
    const stat = await vscode.workspace.fs.stat(vscode.Uri.file(d));
    if (stat.type & vscode.FileType.Directory) await readTree(d, files);
    else await read(d);
  }
  // Outermost new directory of each created file (or the file itself);
  // files that are overwritten are restored instead.
  const created = new Set<string>();
  for (const c of plan.creates) {
    if (await exists(c.path)) {
      await read(c.path);
      continue;
    }
    let top = c.path;
    let dir = path.dirname(c.path);
    while (!(await exists(dir)) && path.dirname(dir) !== dir) {
      top = dir;
      dir = path.dirname(dir);
    }
    created.add(top);
  }
  if (plan.lineageFile && !(await exists(plan.lineageFile))) created.add(plan.lineageFile);
  return { files, created: [...created], renames: plan.renames };
}

/** Restores the state recorded by `snapshot`. */
export async function undo(u: Undo): Promise<void> {
  for (const [from, to] of [...u.renames].reverse()) {
    if (!(await gitMv(to, from))) await vscode.workspace.fs.rename(vscode.Uri.file(to), vscode.Uri.file(from));
  }
  for (const c of u.created) {
    if (await exists(c)) await vscode.workspace.fs.delete(vscode.Uri.file(c), { recursive: true, useTrash: false });
  }
  for (const [p, content] of u.files) {
    await vscode.workspace.fs.writeFile(vscode.Uri.file(p), content);
  }
}
