// Table editor (EDT-006): a grid for CSV tables, Markdown pipe tables and
// the rows of split tables, plus parsing and serialization of the formats.

import { h, modal } from './dialog';

export interface Table {
  header: string[];
  rows: string[][];
  caption: string | null;
}

export interface TableEditorOptions {
  t(en: string, de: string): string;
  title: string;
  /** Rows and columns may be added and removed. */
  shape: boolean;
  /** The caption can be edited (CSV tables). */
  caption: boolean;
  /** The header can be edited. */
  header?: boolean;
  /** Extra buttons, e.g. conversions. */
  extra?: { label: string; run: () => void }[];
}

// ------------------------------------------------------------------ CSV

interface CsvRecord {
  cells: string[];
  /** An empty line precedes the record. */
  gap: boolean;
}

/** Records of a CSV text; quoted cells may span lines (as `vdd_core::table_check`). */
function csvRecords(text: string): CsvRecord[] {
  const out: CsvRecord[] = [];
  let i = 0;
  while (i < text.length) {
    if (/[\n\r\ufeff]/.test(text[i])) {
      i++;
      continue;
    }
    const cells = [''];
    const gap = /\n\r?\n$/.test(text.slice(0, i));
    let quoted = false;
    let fresh = true;
    for (; i < text.length; i++) {
      const c = text[i];
      const last = cells.length - 1;
      if (quoted) {
        if (c === '"' && text[i + 1] === '"') {
          cells[last] += '"';
          i++;
        } else if (c === '"') quoted = false;
        else cells[last] += c;
      } else if (c === '"' && fresh) {
        cells[last] = '';
        quoted = true;
        fresh = false;
      } else if (c === ',') {
        cells.push('');
        fresh = true;
      } else if (c === '\n' || c === '\r') break;
      else {
        fresh = fresh && c === ' ';
        cells[last] += c;
      }
    }
    out.push({ cells, gap });
  }
  return out;
}

export function csvLine(cells: string[]): string {
  return cells.map((c) => (/[,"\n]/.test(c) || c.trim() !== c ? `"${c.replace(/"/g, '""')}"` : c)).join(',');
}

/**
 * `text.csv`: header and rows; the last record is the caption if a row of
 * empty cells precedes it (or an empty line, which DocDir does not accept).
 */
export function parseCsv(text: string): Table {
  const all = csvRecords(text);
  const blank = (cells: string[]) => cells.every((c) => c.trim() === '');
  const last = all[all.length - 1];
  let caption: string | null = null;
  if (all.length > 2 && (blank(all[all.length - 2].cells) || (last.gap && blank(last.cells.slice(1))))) {
    caption = last.cells[0].trim() ? last.cells[0] : null;
    all.pop();
    if (blank(all[all.length - 1].cells)) all.pop();
  }
  const rows = all.map((r) => r.cells);
  return { header: rows[0] ?? [], rows: rows.slice(1), caption };
}

/**
 * DocDir's CSV format: the caption follows a row of empty fields and has as
 * many fields as the header (`,,` / `Caption,,`); DocDir's CSV reader
 * rejects rows of a different length.
 */
export function serializeCsv(t: Table): string {
  let s = [t.header, ...t.rows].map(csvLine).join('\n') + '\n';
  if (t.caption?.trim()) {
    const n = Math.max(1, t.header.length);
    const empty = Array<string>(n - 1).fill('');
    // One column: `""`, as DocDir skips blank lines.
    s += `${n === 1 ? '""' : csvLine(['', ...empty])}\n${csvLine([t.caption.trim(), ...empty])}\n`;
  }
  return s;
}

// ------------------------------------------------------------- Markdown

// Rows as DocDir (Pandoc) reads them: code spans keep their `|`, `\|` does not
// protect one, `&#124;` does. Same as `vdd_core::md_table`, tests included.

type Part = { kind: 'code' | 'open' | 'escape' | 'text'; text: string };

function mdParts(s: string): Part[] {
  const out: Part[] = [];
  let i = 0;
  while (i < s.length) {
    let kind: Part['kind'];
    let end: number;
    if (s[i] === '`') {
      const run = /^`+/.exec(s.slice(i))![0];
      // The span ends at a run of the same length.
      const close = [...s.slice(i + run.length).matchAll(/`+/g)].find((m) => m[0].length === run.length);
      kind = close ? 'code' : 'open';
      end = i + run.length + (close ? close.index! + run.length : 0);
    } else if (s[i] === '\\') {
      kind = 'escape';
      end = i + 2;
    } else {
      kind = 'text';
      end = i + /^[^`\\]+/.exec(s.slice(i))![0].length;
    }
    out.push({ kind, text: s.slice(i, end) });
    i = end;
  }
  return out;
}

/** Cells of a row, with a plain `|` for `&#124;` (and the `\|` of earlier versions). */
export function mdCells(line: string): string[] {
  const out = [''];
  for (const { kind, text } of mdParts(line.trim().replace(/^\|/, ''))) {
    if (kind === 'text') {
      text.split('|').forEach((cell, i) => {
        if (i) out.push('');
        out[out.length - 1] += cell.replace(/&#124;/g, '|');
      });
    } else out[out.length - 1] += kind === 'escape' && text === '\\|' ? '|' : text;
  }
  // The `|` at the end of the row opens no cell.
  if (out.length > 1 && out[out.length - 1] === '') out.pop();
  return out.map((c) => c.trim());
}

/** Source of a cell with the content `s`; users never see the escaping. */
export function mdCell(s: string): string {
  return mdParts(s.replace(/\n/g, ' '))
    .map(({ kind, text }) => (kind === 'code' ? text : kind === 'open' ? text.replace(/`/g, '\\`') : text.replace(/\|/g, '&#124;')))
    .join('');
}

/** A Markdown pipe table; null if `text` is not one. */
export function parseMarkdownTable(text: string): Table | null {
  const lines = text.split('\n').map((l) => l.trim()).filter(Boolean);
  if (lines.length < 2 || !lines.every((l) => l.startsWith('|'))) return null;
  if (!mdCells(lines[1]).every((c) => /^:?-+:?$/.test(c))) return null;
  return { header: mdCells(lines[0]), rows: lines.slice(2).map(mdCells), caption: null };
}

export function serializeMarkdownTable(t: Table): string {
  const line = (cells: string[]) => `| ${cells.map(mdCell).join(' | ')} |`;
  return [line(t.header), line(t.header.map(() => '---')), ...t.rows.map(line)].join('\n');
}

// ---------------------------------------------------------------- editor

/** Opens the grid editor; resolves with the edited table or null. */
export function editTable(table: Table, o: TableEditorOptions): Promise<Table | null> {
  const { t } = o;
  const data: Table = { header: [...table.header], rows: table.rows.map((r) => [...r]), caption: table.caption };
  const width = () => Math.max(data.header.length, ...data.rows.map((r) => r.length), 1);
  return new Promise((resolve) => {
    modal((close) => {
      const finish = (v: Table | null) => {
        close();
        resolve(v);
      };
      const grid = h('table', { class: 'vdd-grid' });
      const captionInput = h('input', { type: 'text', placeholder: t('Caption (optional)', 'Beschriftung (optional)') });
      captionInput.value = data.caption ?? '';

      const cell = (value: string, set: (v: string) => void, th = false) => {
        const input = h('input', { type: 'text', class: th ? 'vdd-grid-head' : '' });
        input.value = value;
        input.addEventListener('input', () => set(input.value));
        if (th && o.header === false) input.readOnly = true;
        return h(th ? 'th' : 'td', {}, input);
      };
      const button = (label: string, title: string, run: () => void) => {
        const b = h('button', { class: 'vdd-grid-btn', title }, label);
        b.addEventListener('click', () => {
          run();
          draw();
        });
        return b;
      };
      const draw = () => {
        grid.textContent = '';
        const w = width();
        const head = h('tr');
        for (let c = 0; c < w; c++) head.append(cell(data.header[c] ?? '', (v) => (data.header[c] = v), true));
        if (o.shape) head.append(h('th', {}, button('+', t('Add column', 'Spalte hinzufügen'), () => data.header.push(''))));
        grid.append(h('thead', {}, head));
        const body = h('tbody');
        data.rows.forEach((r, ri) => {
          const tr = h('tr');
          for (let c = 0; c < w; c++) tr.append(cell(r[c] ?? '', (v) => (r[c] = v)));
          if (o.shape) {
            tr.append(
              h(
                'td',
                { class: 'vdd-grid-actions' },
                button('↑', t('Move row up', 'Zeile nach oben'), () => ri > 0 && data.rows.splice(ri - 1, 0, ...data.rows.splice(ri, 1))),
                button('✕', t('Delete row', 'Zeile löschen'), () => data.rows.splice(ri, 1)),
              ),
            );
          }
          body.append(tr);
        });
        if (o.shape) {
          const foot = h('tr');
          foot.append(h('td', { colspan: String(w) }, button('+', t('Add row', 'Zeile hinzufügen'), () => data.rows.push(Array(w).fill('')))));
          if (w > 1) {
            const del = h('td', {});
            del.append(button('−', t('Delete last column', 'Letzte Spalte löschen'), () => {
              data.header.splice(w - 1, 1);
              data.rows.forEach((r) => r.splice(w - 1, 1));
            }));
            foot.append(del);
          }
          body.append(foot);
        }
        grid.append(body);
      };
      draw();

      const ok = h('button', { class: 'vdd-primary' }, t('Save', 'Speichern'));
      ok.addEventListener('click', () => {
        const w = width();
        const pad = (r: string[]) => Array.from({ length: w }, (_, i) => r[i] ?? '');
        finish({ header: pad(data.header), rows: data.rows.map(pad), caption: o.caption ? captionInput.value.trim() || null : data.caption });
      });
      const cancel = h('button', {}, t('Cancel', 'Abbrechen'));
      cancel.addEventListener('click', () => finish(null));
      const extras = (o.extra ?? []).map((x) => {
        const b = h('button', {}, x.label);
        b.addEventListener('click', () => {
          finish(null);
          x.run();
        });
        return b;
      });
      return h(
        'div',
        { class: 'vdd-table-editor' },
        h('h2', {}, o.title),
        o.caption ? h('div', { class: 'vdd-row' }, captionInput) : null,
        h('div', { class: 'vdd-grid-wrap' }, grid),
        h('div', { class: 'vdd-buttons' }, ...extras, cancel, ok),
      );
    });
  });
}

// ------------------------------------------------- HTML tables (EDT-006)

/** Start and end (exclusive) of the first `<table>…</table>` in `src`. */
export function findHtmlTable(src: string): [number, number] | null {
  const start = src.search(/<table[\s>]/i);
  if (start < 0) return null;
  // Nested tables: count opening and closing tags.
  const re = /<(\/?)table[\s>]/gi;
  re.lastIndex = start;
  let depth = 0;
  for (let m = re.exec(src); m; m = re.exec(src)) {
    depth += m[1] ? -1 : 1;
    if (depth === 0) {
      const end = src.indexOf('>', m.index) + 1;
      return end > 0 ? [start, end] : null;
    }
  }
  return null;
}

/**
 * Edits the first HTML table of `src` in a grid that keeps row and column
 * spans; resolves with the new source or null. Cell contents are edited as
 * HTML; only the table part of `src` is replaced.
 */
export function editHtmlTable(src: string, o: { t(en: string, de: string): string; title: string }): Promise<string | null> {
  const { t } = o;
  const range = findHtmlTable(src);
  if (!range) return Promise.resolve(null);
  const tpl = document.createElement('template');
  tpl.innerHTML = src.slice(range[0], range[1]);
  const table = tpl.content.querySelector('table');
  if (!table) return Promise.resolve(null);
  // Columns of the widest row.
  const cols = Math.max(1, ...Array.from(table.rows).map((r) => Array.from(r.cells).reduce((n, c) => n + (c.colSpan || 1), 0)));

  return new Promise((resolve) => {
    modal((close) => {
      const finish = (v: string | null) => {
        close();
        resolve(v);
      };
      const grid = h('table', { class: 'vdd-grid vdd-html-grid' });
      const draw = () => {
        grid.textContent = '';
        for (const row of Array.from(table.rows)) {
          const tr = h('tr');
          for (const cell of Array.from(row.cells)) {
            const input = h('textarea', { rows: '1', class: cell.tagName === 'TH' ? 'vdd-grid-head' : '' });
            input.value = cell.innerHTML.trim();
            input.addEventListener('input', () => (cell.innerHTML = input.value));
            const td = h(cell.tagName === 'TH' ? 'th' : 'td', {}, input);
            if (cell.rowSpan > 1) td.rowSpan = cell.rowSpan;
            if (cell.colSpan > 1) td.colSpan = cell.colSpan;
            td.title = cell.rowSpan > 1 || cell.colSpan > 1 ? t(`merged cell ${cell.rowSpan}×${cell.colSpan}`, `verbundene Zelle ${cell.rowSpan}×${cell.colSpan}`) : '';
            tr.append(td);
          }
          grid.append(tr);
        }
      };
      draw();
      /** Rows covered by a row span from an earlier row cannot be removed. */
      const lastRowFree = () => {
        const rows = Array.from(table.rows);
        const last = rows.length - 1;
        if (last < 1) return false;
        return rows.every((r, i) => Array.from(r.cells).every((c) => i + (c.rowSpan || 1) - 1 < last || (i === last && (c.rowSpan || 1) === 1)));
      };
      const addRow = h('button', {}, t('+ row', '+ Zeile'));
      addRow.addEventListener('click', () => {
        const body = table.tBodies[table.tBodies.length - 1] ?? table;
        const tr = document.createElement('tr');
        for (let i = 0; i < cols; i++) tr.append(document.createElement('td'));
        body.append(tr);
        draw();
      });
      const delRow = h('button', {}, t('− last row', '− letzte Zeile'));
      delRow.addEventListener('click', () => {
        if (!lastRowFree()) {
          delRow.title = t('The last row is part of a merged cell.', 'Die letzte Zeile gehört zu einer verbundenen Zelle.');
          return;
        }
        table.rows[table.rows.length - 1].remove();
        draw();
      });
      const ok = h('button', { class: 'vdd-primary' }, t('Save', 'Speichern'));
      ok.addEventListener('click', () => finish(src.slice(0, range[0]) + table.outerHTML + src.slice(range[1])));
      const cancel = h('button', {}, t('Cancel', 'Abbrechen'));
      cancel.addEventListener('click', () => finish(null));
      return h(
        'div',
        { class: 'vdd-table-editor' },
        h('h2', {}, o.title),
        h('p', { class: 'vdd-hint' }, t('Cells contain HTML; merged cells keep their spans.', 'Zellen enthalten HTML; verbundene Zellen behalten ihren Verbund.')),
        h('div', { class: 'vdd-grid-wrap' }, grid),
        h('div', { class: 'vdd-buttons' }, addRow, delRow, cancel, ok),
      );
    });
  });
}
