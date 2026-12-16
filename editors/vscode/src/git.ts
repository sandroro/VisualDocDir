// Git queries for the visual editor: state of fragments (COL-002), history
// (LIN-005) and file versions (COL-004). Git is optional: without it the
// functions return empty results.

import * as path from 'path';

import * as proc from './proc';

function git(cwd: string, args: string[]): Promise<string | null> {
  return new Promise((resolve) => {
    proc.execFile('git', args, { cwd, maxBuffer: 32 * 1024 * 1024 }, (err, stdout) => resolve(err ? null : stdout));
  });
}

/** Root of the repository containing `dir`. */
export async function repoRoot(dir: string): Promise<string | null> {
  const out = await git(dir, ['rev-parse', '--show-toplevel']);
  return out ? path.normalize(out.trim()) : null;
}

const norm = (p: string) => (process.platform === 'win32' ? path.normalize(p).toLowerCase() : path.normalize(p));

/**
 * State of the fragments `dirs` relative to HEAD: a fragment is new if its
 * `name.txt` is new, modified if any of its own files changed. Deleted
 * fragments are reported by their path relative to `docDir`.
 */
export async function fragmentStatus(
  docDir: string,
  dirs: string[],
): Promise<{ fragments: Record<string, 'new' | 'modified'>; deleted: string[] }> {
  const result = { fragments: {} as Record<string, 'new' | 'modified'>, deleted: [] as string[] };
  const root = await repoRoot(docDir);
  if (!root) return result;
  const out = await git(root, ['status', '--porcelain=v1', '-z', '--untracked-files=all', '--', docDir]);
  if (!out) return result;
  const byDir = new Map(dirs.map((d) => [norm(d), d]));
  const entries = out.split('\0').filter(Boolean);
  for (let i = 0; i < entries.length; i++) {
    const e = entries[i];
    const code = e.slice(0, 2);
    const file = path.join(root, e.slice(3));
    if (code.startsWith('R')) i++; // the next entry is the old name
    const dir = path.dirname(file);
    const frag = byDir.get(norm(dir));
    if (!frag) {
      if (code.includes('D') && path.basename(file) === 'name.txt') result.deleted.push(path.relative(docDir, dir).replace(/\\/g, '/'));
      continue;
    }
    const isNew = path.basename(file) === 'name.txt' && (code === '??' || code.includes('A'));
    if (isNew) result.fragments[frag] = 'new';
    else if (!result.fragments[frag]) result.fragments[frag] = 'modified';
  }
  return result;
}

export interface Commit {
  hash: string;
  author: string;
  date: string;
  subject: string;
}

/** Commits touching the files of a fragment directory (not its subfragments). */
export async function history(dir: string): Promise<Commit[]> {
  const root = await repoRoot(dir);
  if (!root) return [];
  const out = await git(root, ['log', '-n', '50', '--date=short', '--format=%h%x1f%an%x1f%ad%x1f%s', '--', path.join(dir, '*.*')]);
  if (!out) return [];
  return out
    .split('\n')
    .filter(Boolean)
    .map((l) => {
      const [hash, author, date, subject] = l.split('\x1f');
      return { hash, author, date, subject };
    });
}

/** Content of `file` in commit `ref`; null if it does not exist there. */
export async function fileAt(file: string, ref: string): Promise<string | null> {
  const root = await repoRoot(path.dirname(file));
  if (!root || !/^[\w^~./-]+$/.test(ref)) return null;
  const rel = path.relative(root, file).replace(/\\/g, '/');
  return git(root, ['show', `${ref}:${rel}`]);
}
