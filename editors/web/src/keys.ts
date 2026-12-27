// Keyboard shortcuts of the visual editor (EDT-019): one table of actions
// with sensible defaults, overridable in the VS Code setting
// `visualdocdir.editor.keybindings` (action id → key, "" disables).
// Keys use ProseMirror notation (`Mod-Shift-Enter`; Mod = Ctrl, on macOS Cmd);
// `Ctrl+Shift+Enter` is accepted as well.
//
// dd:urn:uuid:9cf7e58b-93ce-4fd2-b384-27f0613d7f12?rel=implement

export type Scope = 'text' | 'global' | 'outline';

export interface KeyAction {
  id: string;
  /** Default key; `''` = none. */
  key: string;
  scope: Scope;
  en: string;
  de: string;
}

/** All actions with a shortcut, in the order of the shortcut overview. */
export const ACTIONS: KeyAction[] = [
  // Text (inside a fragment).
  { id: 'undo', key: 'Mod-z', scope: 'text', en: 'Undo the last change', de: 'Letzte Änderung rückgängig' },
  { id: 'redo', key: 'Mod-y', scope: 'text', en: 'Redo text', de: 'Text wiederholen' },
  { id: 'mark.bold', key: 'Mod-b', scope: 'text', en: 'Bold', de: 'Fett' },
  { id: 'mark.italic', key: 'Mod-i', scope: 'text', en: 'Italic', de: 'Kursiv' },
  { id: 'mark.code', key: 'Mod-`', scope: 'text', en: 'Code', de: 'Code' },
  { id: 'mark.strike', key: 'Mod-Shift-x', scope: 'text', en: 'Strikethrough', de: 'Durchgestrichen' },
  { id: 'link.insert', key: 'Mod-k', scope: 'text', en: 'Insert link…', de: 'Link einfügen…' },
  { id: 'list.bullet', key: 'Mod-Shift-8', scope: 'text', en: 'Bulleted list', de: 'Aufzählung' },
  { id: 'list.ordered', key: 'Mod-Shift-7', scope: 'text', en: 'Numbered list', de: 'Nummerierung' },
  // Fragments (current element).
  { id: 'insert.textAfter', key: 'Mod-Enter', scope: 'global', en: 'Insert text fragment after', de: 'Text-Fragment danach einfügen' },
  { id: 'insert.sectionAfter', key: 'Mod-Shift-Enter', scope: 'global', en: 'Insert section after', de: 'Abschnitt danach einfügen' },
  { id: 'insert.menu', key: 'Alt-i', scope: 'global', en: 'Insert menu', de: 'Menü Einfügen' },
  { id: 'move.up', key: 'Alt-ArrowUp', scope: 'global', en: 'Move up', de: 'Nach oben' },
  { id: 'move.down', key: 'Alt-ArrowDown', scope: 'global', en: 'Move down', de: 'Nach unten' },
  { id: 'move.indent', key: 'Alt-ArrowRight', scope: 'global', en: 'Indent (into the previous fragment)', de: 'Einrücken (in das vorige Fragment)' },
  { id: 'move.outdent', key: 'Alt-ArrowLeft', scope: 'global', en: 'Outdent', de: 'Ausrücken' },
  { id: 'fragment.duplicate', key: 'Mod-d', scope: 'global', en: 'Duplicate fragment', de: 'Fragment duplizieren' },
  { id: 'fragment.promote', key: 'Alt-o', scope: 'global', en: 'Table, image or diagram into its own fragment…', de: 'Tabelle, Bild oder Diagramm in eigenes Fragment…' },
  { id: 'fragment.menu', key: 'Alt-e', scope: 'global', en: 'Fragment menu', de: 'Fragment-Menü' },
  { id: 'fragment.meta', key: 'Alt-m', scope: 'global', en: 'Meta data and relations of the fragment…', de: 'Meta und Relationen des Fragments…' },
  { id: 'fragment.annotate', key: 'Alt-a', scope: 'global', en: 'Add annotation (comment)…', de: 'Annotation (Kommentar) hinzufügen…' },
  { id: 'fragment.source', key: 'Alt-u', scope: 'global', en: 'Source / visual', de: 'Quelltext / visuell' },
  { id: 'comment.next', key: 'F8', scope: 'global', en: 'Next comment', de: 'Nächster Kommentar' },
  { id: 'comment.prev', key: 'Shift-F8', scope: 'global', en: 'Previous comment', de: 'Vorheriger Kommentar' },
  { id: 'comments.menu', key: 'Alt-c', scope: 'global', en: 'Comments menu', de: 'Menü Kommentare' },
  { id: 'fragment.delete', key: 'Delete', scope: 'outline', en: 'Delete fragment… (navigation pane)', de: 'Fragment löschen… (Navigationsleiste)' },
  // Document and views.
  { id: 'nav.toggle', key: 'Alt-n', scope: 'global', en: 'Navigation pane', de: 'Navigationsleiste' },
  { id: 'info.toggle', key: 'Alt-r', scope: 'global', en: 'Info panel (meta, relations, comments)', de: 'Info-Panel (Meta, Relationen, Kommentare)' },
  { id: 'layout.mode', key: 'Alt-l', scope: 'global', en: 'Customize layout', de: 'Layout anpassen' },
  { id: 'search', key: 'Mod-f', scope: 'global', en: 'Search all documents', de: 'In allen Dokumenten suchen' },
  { id: 'document.menu', key: 'Alt-d', scope: 'global', en: 'Document menu', de: 'Dokument-Menü' },
  { id: 'trace.menu', key: 'Alt-t', scope: 'global', en: 'Traceability menu', de: 'Menü Traceability' },
  { id: 'preview', key: 'Alt-p', scope: 'global', en: 'Preview', de: 'Vorschau' },
  { id: 'compare', key: 'Alt-g', scope: 'global', en: 'Compare changes (Git)…', de: 'Änderungen vergleichen (Git)…' },
  { id: 'compare.next', key: 'F7', scope: 'global', en: 'Comparison: next change', de: 'Vergleich: nächste Änderung' },
  { id: 'compare.prev', key: 'Shift-F7', scope: 'global', en: 'Comparison: previous change', de: 'Vergleich: vorherige Änderung' },
  { id: 'build.menu', key: 'Alt-b', scope: 'global', en: 'DocDir build', de: 'DocDir-Build' },
  { id: 'docdir.view', key: 'Alt-h', scope: 'global', en: 'DocDir HTML view at this fragment', de: 'DocDir-HTML-Ansicht an dieser Stelle' },
  { id: 'keys.help', key: 'Alt-k', scope: 'global', en: 'Keyboard shortcuts', de: 'Tastenkürzel' },
];

const byId = new Map(ACTIONS.map((a) => [a.id, a]));
let overrides: Record<string, string> = {};

/** Normalizes `Ctrl+Shift+Enter`, `shift-mod-enter` … to ProseMirror notation (`Mod-Shift-Enter`). */
export function normalizeKey(key: string): string {
  const k = key.trim();
  if (!k) return '';
  // Split on + or - but keep a trailing "-" / "+" as the key itself.
  const parts = k.split(/(?<=.)[+-](?=.)/);
  const last = parts.pop()!;
  const mods = parts.map((p) => {
    const l = p.toLowerCase();
    if (['ctrl', 'strg', 'control', 'mod', 'cmd', 'meta'].includes(l)) return 'Mod';
    if (['shift', 'umschalt'].includes(l)) return 'Shift';
    if (['alt', 'option'].includes(l)) return 'Alt';
    return p;
  });
  const names: Record<string, string> = { enter: 'Enter', entf: 'Delete', del: 'Delete', delete: 'Delete', up: 'ArrowUp', down: 'ArrowDown', left: 'ArrowLeft', right: 'ArrowRight' };
  const keyName = names[last.toLowerCase()] ?? (/^arrow/i.test(last) ? 'Arrow' + last.slice(5, 6).toUpperCase() + last.slice(6).toLowerCase() : last.length === 1 ? last.toLowerCase() : last);
  const order = ['Mod', 'Alt', 'Shift'];
  const unique = [...new Set(mods)].sort((a, b) => order.indexOf(a) - order.indexOf(b));
  return [...unique, keyName].join('-');
}

/** Sets the user's overrides (setting `visualdocdir.editor.keybindings`). */
export function setOverrides(o: Record<string, string> | null | undefined): void {
  overrides = {};
  for (const [id, key] of Object.entries(o ?? {})) if (byId.has(id) && typeof key === 'string') overrides[id] = normalizeKey(key);
}

/** Effective key of an action (`''` = none). */
export function keyOf(id: string): string {
  return id in overrides ? overrides[id] : (byId.get(id)?.key ?? '');
}

/** Effective key in ProseMirror's notation with Mod etc. ordered as ProseMirror expects (`Shift-Mod-…`). */
export function pmKey(id: string): string {
  const k = keyOf(id);
  if (!k) return '';
  const parts = k.split('-');
  const key = parts.pop()!;
  // prosemirror-keymap accepts any order; keep ours.
  return [...parts, key].join('-');
}

/** Actions whose key collides with another one in the same or the global scope. */
export function conflicts(): [string, string][] {
  const out: [string, string][] = [];
  const seen = new Map<string, string>();
  for (const a of ACTIONS) {
    const k = keyOf(a.id);
    if (!k) continue;
    const other = seen.get(k);
    if (other) out.push([other, a.id]);
    else seen.set(k, a.id);
  }
  return out;
}

const mac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform);

/** Whether a keyboard event matches a key in our notation. */
export function matches(e: KeyboardEvent, key: string): boolean {
  if (!key) return false;
  const parts = key.split('-');
  const name = parts.pop()!;
  const mod = parts.includes('Mod');
  const ctrl = mac ? e.ctrlKey : e.ctrlKey || e.metaKey;
  if (mod !== (mac ? e.metaKey : ctrl) || parts.includes('Alt') !== e.altKey || parts.includes('Shift') !== e.shiftKey) return false;
  if (name.length === 1) {
    // Alt+letter yields special characters on some layouts: use the physical key.
    const code = /^[a-z]$/.test(name) ? `Key${name.toUpperCase()}` : null;
    return e.key.toLowerCase() === name || (code !== null && e.code === code);
  }
  return e.key === name;
}

/** The action of a keyboard event in one scope (and the global scope). */
export function actionFor(e: KeyboardEvent, scopes: Scope[]): string | null {
  for (const a of ACTIONS) if (scopes.includes(a.scope) && matches(e, keyOf(a.id))) return a.id;
  return null;
}
