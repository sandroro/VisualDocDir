// Source editor of the standalone app (PLT-007) on CodeMirror 6: fragment
// files and other text files with the language server's display names behind
// links (inlay hints), diagnostics, completion, hover and go to definition.
// The server (`vdd-app`, source.rs) computes them on the unsaved text (`/src`).
//
// dd:urn:uuid:8f3cd720-6d3d-4579-98a5-d3ea979962b4?rel=implement

import { acceptCompletion, autocompletion, Completion, CompletionContext, completionKeymap, CompletionResult, snippet } from '@codemirror/autocomplete';
import { defaultKeymap, history, historyKeymap, indentLess, indentMore } from '@codemirror/commands';
import { bracketMatching, foldGutter, foldKeymap, indentUnit, syntaxHighlighting } from '@codemirror/language';
import { lintGutter, nextDiagnostic, previousDiagnostic, setDiagnostics } from '@codemirror/lint';
import { highlightSelectionMatches, search, searchKeymap } from '@codemirror/search';
import { Compartment, EditorState, Prec, StateEffect, StateField, Text } from '@codemirror/state';
import {
  crosshairCursor,
  Decoration,
  DecorationSet,
  drawSelection,
  dropCursor,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  highlightSpecialChars,
  keymap,
  lineNumbers,
  MatchDecorator,
  rectangularSelection,
  ViewPlugin,
  ViewUpdate,
  WidgetType,
} from '@codemirror/view';

import { highlight, indentFor, languageFor } from './sourcelang';
import { fitting, Item, plainHover, Position, Range, snippetTemplate, withoutAltGr } from './sourcelib';

interface Diag {
  range: Range;
  severity: 'error' | 'warning' | 'info';
  message: string;
}
interface Hint extends Position {
  label: string;
}
interface Analysis {
  diagnostics: Diag[];
  hints: Hint[];
}
interface Info {
  text: string;
  crlf: boolean;
  file: string;
  dir: string;
  siblings: string[];
  readOnly: boolean;
  visual: string | null;
  document: string | null;
  analysis: Analysis;
}

const de = (document.documentElement.lang || 'de').startsWith('de');
const t = (en: string, german: string) => (de ? german : en);
const meta = (n: string) => document.querySelector(`meta[name="${n}"]`)?.getAttribute('content') ?? '';
const $ = (id: string) => document.getElementById(id)!;
const path = meta('vdd-path');
const stateLine = $('src-state');
const hoverBox = $('src-hover');

async function call<T>(op: string, extra: object = {}): Promise<T> {
  const r = await fetch('/src', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ op, path, ...extra }) });
  if (!r.ok) throw new Error(`${r.status}`);
  const v = await r.json();
  if (v.error) throw new Error(v.error);
  return v.result;
}

// ---- Positions (LSP: line and UTF-16 offset, as CodeMirror counts) -------
function offsetOf(doc: Text, p: Position): number {
  if (p.line >= doc.lines) return doc.length;
  const l = doc.line(p.line + 1);
  return Math.min(l.from + p.character, l.to);
}
function positionOf(doc: Text, pos: number): Position {
  const l = doc.lineAt(pos);
  return { line: l.number - 1, character: pos - l.from };
}
/** Text and caret of a server request. */
const atCaret = (s: EditorState) => ({ text: s.doc.toString(), ...positionOf(s.doc, s.selection.main.head) });

// ---- Display names behind links --------------------------------------------
class HintWidget extends WidgetType {
  constructor(readonly label: string) {
    super();
  }
  eq(o: HintWidget) {
    return o.label === this.label;
  }
  toDOM() {
    const s = document.createElement('span');
    s.className = 't-hint';
    s.textContent = ` ${this.label}`;
    return s;
  }
}
const setHints = StateEffect.define<Hint[]>();
const hintField = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(set, tr) {
    set = set.map(tr.changes);
    for (const e of tr.effects) {
      if (e.is(setHints)) {
        const deco = e.value.map((h) => Decoration.widget({ widget: new HintWidget(h.label), side: 1 }).range(offsetOf(tr.state.doc, h)));
        set = Decoration.set(deco, true);
      }
    }
    return set;
  },
  provide: (f) => EditorView.decorations.from(f),
});

/** DocDir links are marked in every language, comments included. */
const linkMatcher = new MatchDecorator({ regexp: /dd:[^\s)\]>"'`,;]+|urn:uuid:[0-9a-fA-F-]{36}/g, decoration: Decoration.mark({ class: 't-link' }) });
const links = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = linkMatcher.createDeco(view);
    }
    update(u: ViewUpdate) {
      this.decorations = linkMatcher.updateDeco(u, this.decorations);
    }
  },
  { decorations: (v) => v.decorations },
);

// ---- Diagnostics -------------------------------------------------------------
function show(view: EditorView, a: Analysis): void {
  const { doc } = view.state;
  view.dispatch(
    setDiagnostics(
      view.state,
      a.diagnostics.map((d) => ({ from: offsetOf(doc, d.range.start), to: Math.max(offsetOf(doc, d.range.start), offsetOf(doc, d.range.end)), severity: d.severity, message: d.message })),
    ),
    { effects: setHints.of(a.hints) },
  );
  $('src-diags').replaceChildren(
    ...a.diagnostics.map((d) => {
      const li = document.createElement('li');
      li.className = d.severity;
      li.textContent = `${d.range.start.line + 1}:${d.range.start.character + 1}  ${d.message}`;
      li.addEventListener('click', () => goTo(view, d.range.start));
      return li;
    }),
  );
}

async function analyze(view: EditorView): Promise<void> {
  const { doc } = view.state;
  try {
    const a = await call<Analysis>('analyze', { text: doc.toString() });
    // Meanwhile changed: the positions belong to the old text, the next analysis follows.
    if (view.state.doc === doc) show(view, a);
  } catch {
    // the next change tries again
  }
}

function goTo(view: EditorView, p: Position): void {
  const pos = offsetOf(view.state.doc, p);
  view.dispatch({ selection: { anchor: pos }, effects: EditorView.scrollIntoView(pos, { y: 'center' }) });
  view.focus();
}

// ---- Completion ----------------------------------------------------------------
/** Typing `dd:` (also with the first letters of a name) or `urn:uuid:`. */
const TRIGGER = /(?:\bdd:(?!urn:)[^\s)\]>"'`,;]*|urn:uuid:)$/;

async function complete(cx: CompletionContext): Promise<CompletionResult | null> {
  if (cx.state.readOnly || (!cx.explicit && !cx.matchBefore(TRIGGER))) return null;
  const { doc } = cx.state;
  let items: Item[];
  try {
    items = await call<Item[]>('complete', { text: doc.toString(), ...positionOf(doc, cx.pos) });
  } catch {
    return null;
  }
  if (!items.length) return null;
  const word = cx.matchBefore(/[\w.-]*$/)?.from ?? cx.pos;
  const start = (it: Item) => (it.edit ? offsetOf(doc, it.edit.range.start) : word);
  // Text after the caret that an item replaces as well.
  const tail = (it: Item) => (it.edit ? Math.max(0, offsetOf(doc, it.edit.range.end) - cx.pos) : 0);
  const from = Math.min(...items.map(start));
  const option = (it: Item): Completion => {
    const text = it.edit?.newText ?? it.insertText ?? it.label;
    const [shift, after] = [start(it) - from, tail(it)];
    return {
      label: it.label,
      detail: it.detail ?? undefined,
      apply: (view, c, a, b) => {
        const range = [a + shift, Math.min(b + after, view.state.doc.length)] as const;
        if (it.snippet) snippet(snippetTemplate(text))(view, c, ...range);
        else view.dispatch({ changes: { from: range[0], to: range[1], insert: text }, selection: { anchor: range[0] + text.length }, userEvent: 'input.complete' });
      },
    };
  };
  const result = (typed: string): CompletionResult | null => {
    const fit = fitting(items, typed);
    if (!fit.length) return null;
    return {
      from,
      options: fit.map(option),
      filter: false,
      // Further typing filters the same items; the server is not asked again.
      update: (_cur, a, b, next) => (next.state.doc.lineAt(a).to < b ? null : result(next.state.sliceDoc(a, b))),
    };
  };
  return result(cx.state.sliceDoc(from, cx.pos));
}

// ---- Hover and go to definition ----------------------------------------------
async function hover(view: EditorView): Promise<void> {
  const { state } = view;
  let text = '';
  try {
    text = plainHover(await call<string | null>('hover', atCaret(state)));
  } catch {
    // no description
  }
  if (view.state.doc === state.doc && view.state.selection.eq(state.selection)) hoverBox.textContent = text;
}

async function definition(view: EditorView, source: boolean): Promise<void> {
  let r: { visual: string | null; source: string | null } | null = null;
  try {
    r = await call('definition', atCaret(view.state));
  } catch {
    // as without a target
  }
  if (!r) {
    hoverBox.textContent = t('No link target at the cursor.', 'Kein Linkziel an der Schreibmarke.');
    return;
  }
  const url = source ? r.source ?? r.visual : r.visual ?? r.source;
  if (url) window.open(url, '_blank');
}

// ---- Texts of CodeMirror ------------------------------------------------------
const GERMAN = {
  Find: 'Suchen',
  Replace: 'Ersetzen',
  next: 'weiter',
  previous: 'zurück',
  all: 'alle',
  'match case': 'Groß/Klein',
  regexp: 'Regulärer Ausdruck',
  'by word': 'ganzes Wort',
  replace: 'ersetzen',
  'replace all': 'alle ersetzen',
  close: 'schließen',
  'current match': 'aktueller Treffer',
  'on line': 'in Zeile',
  'replaced match on line $': 'Treffer in Zeile $ ersetzt',
  'replaced $ matches': '$ Treffer ersetzt',
  'Go to line': 'Gehe zu Zeile',
  go: 'los',
  Completions: 'Vorschläge',
  Diagnostics: 'Diagnosen',
  'No diagnostics': 'Keine Diagnosen',
  'Control character': 'Steuerzeichen',
  'Selection deleted': 'Auswahl gelöscht',
  'Folded lines': 'Eingeklappte Zeilen',
  'Unfolded lines': 'Ausgeklappte Zeilen',
  to: 'bis',
  'folded code': 'eingeklappter Text',
  unfold: 'ausklappen',
  'Fold line': 'Zeile einklappen',
  'Unfold line': 'Zeile ausklappen',
};

// ---- Start -----------------------------------------------------------------------
function editor(info: Info): EditorView {
  let saved: Text;
  let analyzeTimer = 0;
  let hoverTimer = 0;
  const dirty = () => !view.state.doc.eq(saved);

  const showState = () => {
    const d = dirty();
    stateLine.textContent = info.readOnly ? t('read only (imported)', 'schreibgeschützt (importiert)') : d ? t('● unsaved', '● ungespeichert') : t('saved', 'gespeichert');
    document.title = `${d ? '● ' : ''}${info.file} – VisualDocDir`;
  };

  async function save(): Promise<void> {
    if (info.readOnly) return;
    const { doc } = view.state;
    try {
      const a = await call<Analysis>('save', { text: doc.toString(), crlf: info.crlf });
      saved = doc;
      if (view.state.doc === doc) show(view, a);
      showState();
    } catch (e) {
      stateLine.textContent = `${t('Saving failed', 'Speichern fehlgeschlagen')}: ${(e as Error).message}`;
    }
  }

  const darkMedia = window.matchMedia?.('(prefers-color-scheme: dark)');
  const theme = new Compartment();
  const themeNow = () => EditorView.theme({}, { dark: document.documentElement.dataset.theme ? document.documentElement.dataset.theme === 'dark' : (darkMedia?.matches ?? false) });

  const view: EditorView = new EditorView({
    parent: $('src-edit'),
    state: EditorState.create({
      doc: info.text,
      extensions: [
        // Only LF ends a line (the server converts CRLF files): a lone CR stays as it is.
        EditorState.lineSeparator.of('\n'),
        EditorView.clipboardInputFilter.of((text) => text.replace(/\r\n?/g, '\n')),
        EditorState.readOnly.of(info.readOnly),
        EditorView.contentAttributes.of({ 'aria-label': info.file }),
        de ? EditorState.phrases.of(GERMAN) : [],
        theme.of(themeNow()),
        lineNumbers(),
        foldGutter(),
        lintGutter(),
        highlightSpecialChars(),
        history(),
        drawSelection(),
        dropCursor(),
        bracketMatching(),
        highlightActiveLine(),
        highlightActiveLineGutter(),
        highlightSelectionMatches(),
        search({ top: true }),
        // Several cursors: Alt+click, as column Shift+Alt+drag (Ctrl+click goes to the target).
        EditorState.allowMultipleSelections.of(true),
        EditorView.clickAddsSelectionRange.of((e) => e.altKey && !e.shiftKey),
        rectangularSelection({ eventFilter: (e) => e.altKey && e.shiftKey && e.button === 0 }),
        crosshairCursor(),
        indentUnit.of(indentFor(info.file, info.text)),
        languageFor(info.file),
        syntaxHighlighting(highlight),
        links,
        hintField,
        autocompletion({ override: [complete], icons: false }),
        Prec.high(
          keymap.of([
            { key: 'F12', run: (v) => (void definition(v, false), true), shift: (v) => (void definition(v, true), true) },
            { key: 'F8', run: nextDiagnostic, shift: previousDiagnostic },
            {
              key: 'Tab',
              run: (v) => {
                if (acceptCompletion(v)) return true;
                if (v.state.readOnly) return false;
                if (v.state.selection.ranges.some((r) => !r.empty)) return indentMore(v);
                v.dispatch(v.state.update(v.state.replaceSelection(v.state.facet(indentUnit)), { scrollIntoView: true, userEvent: 'input' }));
                return true;
              },
              shift: indentLess,
            },
          ]),
        ),
        keymap.of(withoutAltGr([...completionKeymap, ...searchKeymap, ...historyKeymap, ...foldKeymap, ...defaultKeymap], /Win/.test(navigator.platform))),
        EditorView.domEventHandlers({
          mousedown(e, v) {
            if (e.button !== 0 || e.altKey || !(e.ctrlKey || e.metaKey)) return false;
            const pos = v.posAtCoords({ x: e.clientX, y: e.clientY });
            if (pos === null) return false;
            e.preventDefault();
            v.dispatch({ selection: { anchor: pos } });
            v.focus();
            void definition(v, e.shiftKey);
            return true;
          },
        }),
        EditorView.updateListener.of((u) => {
          if (u.docChanged) {
            showState();
            clearTimeout(analyzeTimer);
            analyzeTimer = window.setTimeout(() => void analyze(u.view), 500);
          }
          if (u.docChanged || u.selectionSet) {
            clearTimeout(hoverTimer);
            hoverTimer = window.setTimeout(() => void hover(u.view), 250);
          }
        }),
      ],
    }),
  });
  saved = view.state.doc;

  // The system's mode or the selection in the page (theme.js) changed.
  const retheme = () => view.dispatch({ effects: theme.reconfigure(themeNow()) });
  darkMedia?.addEventListener('change', retheme);
  window.addEventListener('vdd-theme', retheme);
  $('src-save').addEventListener('click', () => void save());
  // On the window: also from the search panel.
  window.addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 's') {
      e.preventDefault();
      void save();
    }
  });
  window.addEventListener('beforeunload', (e) => {
    if (dirty() && !info.readOnly) {
      e.preventDefault();
      e.returnValue = '';
    }
  });
  window.addEventListener('pagehide', () => navigator.sendBeacon?.('/src', new Blob([JSON.stringify({ op: 'close', path })], { type: 'application/json' })));
  showState();
  return view;
}

/** Tabs of the fragment's files, way back to the visual view. */
function frame(info: Info): void {
  $('src-save').hidden = info.readOnly;
  $('src-path').textContent = path;
  $('src-doc').textContent = info.document ?? '';
  for (const f of info.siblings) {
    const b = document.createElement('button');
    b.textContent = f;
    b.className = f === info.file ? 'on' : '';
    b.addEventListener('click', () => {
      if (f === info.file) return;
      const sep = path.includes('\\') ? '\\' : '/';
      location.assign(`/source?path=${encodeURIComponent(info.dir + sep + f)}`);
    });
    $('src-tabs').append(b);
  }
  if (info.visual) {
    const v = $('src-visual');
    v.hidden = false;
    v.addEventListener('click', () => location.assign(info.visual!));
  }
}

void (async () => {
  let info: Info;
  try {
    info = await call<Info>('load');
  } catch (e) {
    stateLine.textContent = (e as Error).message;
    return;
  }
  frame(info);
  const view = editor(info);
  show(view, info.analysis);
  goTo(view, { line: Number(meta('vdd-line') || 0), character: 0 });
})();
