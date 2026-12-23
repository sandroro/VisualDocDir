// Pure helpers of the source editor (PLT-007), free of CodeMirror and DOM so
// that they can be tested in Node: completion filter, LSP snippets, hover text.

/** Completion item of the server (`/src`, op `complete`). */
export interface Item {
  label: string;
  detail?: string | null;
  insertText?: string | null;
  filterText?: string | null;
  snippet?: boolean;
  edit?: { range: Range; newText: string } | null;
}
export interface Position {
  line: number;
  character: number;
}
export interface Range {
  start: Position;
  end: Position;
}

/**
 * Items that contain what was typed (`dd:Brems` → "brems"); several words
 * must all occur, so names with spaces are found by their parts.
 */
export function fitting(items: Item[], typed: string): Item[] {
  const words = typed
    .toLowerCase()
    .replace(/^dd:/, '')
    .replace(/^urn:uuid:/, '')
    .split(/\s+/)
    .filter(Boolean);
  if (!words.length) return items;
  return items.filter((it) => {
    const f = (it.filterText ?? it.label).toLowerCase();
    return words.every((w) => f.includes(w));
  });
}

/**
 * LSP snippet → template of CodeMirror's `snippet()`: `$1` and `$0` become
 * fields, a choice `${1|a,b|}` offers its first value, other braces after
 * `$`/`#` stay text. `$0` (final cursor) comes last.
 */
export function snippetTemplate(s: string): string {
  let out = '';
  const text = (c: string) => (out += c.replace(/[{}]/g, '\\$&'));
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === '\\' && i + 1 < s.length) {
      text(s[++i]);
      continue;
    }
    const m = c === '$' ? /^\$(?:(\d+)|\{(\d+)(?::([^{}]*)|\|([^,|]*)[^|]*\|)?\})/.exec(s.slice(i)) : null;
    if (!m) {
      text(c);
      continue;
    }
    const n = Number(m[1] ?? m[2]) || 999;
    out += `\${${n}:${m[3] ?? m[4] ?? ''}}`;
    i += m[0].length - 1;
  }
  return out;
}

/** Markdown of the language server as plain text. */
export function plainHover(md: string | null): string {
  return (md ?? '')
    .replace(/\*\*/g, '')
    .replace(/`/g, '')
    .replace(/(^|\s)_([^_\n]+)_(?=\s|$)/g, '$1$2')
    .replace(/^> ?/gm, '')
    .replace(/\n{2,}/g, '\n');
}

/** Key binding as far as `withoutAltGr` looks at it (CodeMirror `KeyBinding`). */
export interface Binding {
  key?: string;
  win?: string;
}

/**
 * Bindings without Ctrl+Alt+<character> on Windows. There Ctrl+Alt is AltGr:
 * on a German keyboard Ctrl+Alt+8 types "[" and Ctrl+Alt+ß "\" – the default
 * keymaps (fold all, indent selection) would swallow these characters.
 */
export function withoutAltGr<T extends Binding>(bindings: readonly T[], windows: boolean): T[] {
  if (!windows) return [...bindings];
  const typing = (key: string | undefined) => {
    if (!key) return false;
    const parts = key.split(/-(?!$)/);
    const mods = parts.slice(0, -1);
    return parts[parts.length - 1].length === 1 && mods.includes('Alt') && mods.some((m) => m === 'Ctrl' || m === 'Mod');
  };
  return bindings.filter((b) => !typing(b.win ?? b.key));
}
