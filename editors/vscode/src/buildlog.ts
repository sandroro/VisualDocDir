// Evaluation of DocDir builds (CHK-002, EDT-008, EDT-015): errors of the
// build log and build annotations are assigned to fragments (by URN) or
// files; rendered objects and anchors of the HTML export are indexed.
// No dependency on VS Code, so that it can be tested with plain Node.

import * as fs from 'fs';
import * as path from 'path';

/** A build message for the language server (`vdd/buildDiagnostics`). */
export interface BuildDiagnostic {
  urn?: string;
  path?: string;
  /** Zero-based. */
  line?: number;
  message: string;
  severity: string;
}

/** Strips the `drv-name> ` prefix Nix puts in front of builder output. */
function body(line: string): string {
  const m = /^[\w.+-]+> ?(.*)$/.exec(line);
  return m ? m[1] : line;
}

/** Searches `root` for a file with this name (schemas etc.). */
function findFile(root: string, name: string, depth = 4): string | null {
  const skip = new Set(['.git', 'node_modules', 'target', '.vdd', 'external', 'out']);
  let entries: fs.Dirent[];
  try {
    entries = fs.readdirSync(root, { withFileTypes: true });
  } catch {
    return null;
  }
  for (const e of entries) if (e.isFile() && e.name === name) return path.join(root, e.name);
  if (depth === 0) return null;
  for (const e of entries) {
    if (!e.isDirectory() || skip.has(e.name)) continue;
    const f = findFile(path.join(root, e.name), name, depth - 1);
    if (f) return f;
  }
  return null;
}

/**
 * Errors in a DocDir build log:
 * - `>>> Error:  urn:uuid:… ./path:` blocks of the redo build (with the
 *   tool output before them as message), one per fragment;
 * - `/nix/store/<hash>-<file>:<line>:<col>: error: …` for files such as
 *   schemas, mapped to the file of the same name below `root`.
 */
export function parseBuildLog(log: string, root: string): BuildDiagnostic[] {
  const lines = log.split(/\r?\n/);
  const out: BuildDiagnostic[] = [];
  const seen = new Set<string>();
  for (let i = 0; i < lines.length; i++) {
    const text = body(lines[i]);
    const err = /^>>> Error:\s+(urn:uuid:[0-9a-fA-F-]+)\s+(\S*):?\s*$/.exec(text);
    if (err) {
      const urn = err[1];
      let cmd = '';
      let exit = '';
      for (let j = i + 1; j < Math.min(lines.length, i + 4); j++) {
        const b = body(lines[j]);
        const c = /^>>>\s+cmd:\s*(.*)$/.exec(b);
        const x = /^>>>\s+exit:\s*(.*)$/.exec(b);
        if (c) cmd = c[1];
        if (x) exit = x[1];
      }
      if (seen.has(urn)) continue;
      // The tool output around the blocks names the actual problem; redo
      // often prints it after the first block. Prefer a line with "error".
      const near: string[] = [];
      for (let j = i + 1; j < Math.min(lines.length, i + 40); j++) {
        const b = body(lines[j]).trim();
        if (/^>>> Error:/.test(b) && !b.includes(urn)) break;
        if (b && !b.startsWith('>>>') && !b.startsWith('redo ') && b !== '^') near.push(b);
      }
      for (let j = i - 1; j >= Math.max(0, i - 6); j--) {
        const b = body(lines[j]).trim();
        if (!b || b.startsWith('>>>') || b.startsWith('redo ') || b === '^') continue;
        near.push(b);
        break;
      }
      const detail = near.find((b) => /error|fail|invalid|not found/i.test(b)) ?? near[0] ?? '';
      seen.add(urn);
      out.push({ urn, message: `DocDir: ${detail || cmd}${exit ? ` (exit ${exit})` : ''}`, severity: 'err' });
      continue;
    }
    const file = /\/nix\/store\/[0-9a-z]{32}-([^:\s]+):(\d+):(\d+): error: (.*)$/.exec(text);
    if (file) {
      const local = findFile(root, file[1]);
      const key = `${file[1]}:${file[2]}`;
      if (seen.has(key)) continue;
      seen.add(key);
      out.push({ path: local ?? undefined, line: Number(file[2]) - 1, message: `DocDir: ${file[4]} (${file[1]}:${file[2]})`, severity: 'err' });
    }
  }
  return out.filter((d) => d.urn || d.path);
}

/** Cells of a CSV text (RFC 4180, quoted fields may span lines). */
export function parseCsv(text: string): string[][] {
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = '';
  let quoted = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quoted) {
      if (c === '"' && text[i + 1] === '"') {
        cell += '"';
        i++;
      } else if (c === '"') quoted = false;
      else cell += c;
    } else if (c === '"') quoted = true;
    else if (c === ',') {
      row.push(cell);
      cell = '';
    } else if (c === '\n' || c === '\r') {
      if (c === '\r' && text[i + 1] === '\n') i++;
      row.push(cell);
      rows.push(row);
      row = [];
      cell = '';
    } else cell += c;
  }
  if (cell || row.length) {
    row.push(cell);
    rows.push(row);
  }
  return rows.filter((r) => r.some((c) => c !== ''));
}

/** Build annotations (`log-annotations` stage, `out.csv`) as diagnostics. */
export function parseAnnotations(csv: string): BuildDiagnostic[] {
  const [head, ...rows] = parseCsv(csv.replace(/^﻿/, ''));
  if (!head) return [];
  const col = (n: string) => head.indexOf(n);
  const urn = col('item/name');
  const sev = col('logseverity');
  const text = col('text');
  const alias = col('alias');
  const fac = col('logfacility');
  if (urn < 0 || text < 0) return [];
  return rows
    .filter((r) => /^urn:/.test(r[urn] ?? ''))
    .map((r) => ({
      urn: r[urn],
      severity: (r[sev] ?? 'info') || 'info',
      message: `DocDir${r[fac] ? ` (${r[fac]})` : ''}: ${(r[text] ?? '').trim()}${r[alias] ? ` [${r[alias]}]` : ''}`,
    }));
}

/** Rendered objects (images, diagrams) of an HTML export by fragment URN. */
export function indexHtml(htmlFile: string): { anchors: string[]; objects: Record<string, string> } {
  const html = fs.readFileSync(htmlFile, 'utf8');
  const dir = path.dirname(htmlFile);
  const anchors: string[] = [];
  const objects: Record<string, string> = {};
  // Images belong to the fragment whose anchor (id="urn:…") precedes them.
  const re = /id="(urn:uuid:[0-9a-fA-F-]+)"|<img\b[^>]*\bsrc="([^"]+)"/g;
  let current: string | null = null;
  for (let m = re.exec(html); m; m = re.exec(html)) {
    if (m[1]) {
      current = m[1];
      anchors.push(current);
    } else if (current && m[2] && !/^(https?:|data:)/.test(m[2])) {
      const file = path.join(dir, decodeURIComponent(m[2]));
      if (fs.existsSync(file) && !objects[current]) objects[current] = file;
    }
  }
  return { anchors, objects };
}
