// Source editor of the standalone app (PLT-007): a textarea over a
// highlighted copy of the text, with the language server's display names
// behind links (inlay hints), diagnostics, completion, hover and go to
// definition. The server computes them on the unsaved text (`/src`).
(() => {
  'use strict';
  const de = (document.documentElement.lang || 'de').startsWith('de');
  const t = (en, german) => (de ? german : en);
  const meta = (n) => document.querySelector(`meta[name="${n}"]`)?.getAttribute('content') ?? '';
  const path = meta('vdd-path');
  const startLine = Number(meta('vdd-line') || 0);
  const $ = (id) => document.getElementById(id);
  const area = $('src-text');
  const view = $('src-view');
  const gutter = $('src-gutter');
  const wrap = document.querySelector('.src-wrap');
  const hoverBox = $('src-hover');
  const diagList = $('src-diags');
  const popup = $('src-complete');
  const state = $('src-state');

  let info = { lang: 'text', crlf: false, readOnly: false, siblings: [], dir: '', file: '' };
  let diags = [];
  let hints = [];
  let saved = '';
  let analyzeTimer = 0;
  let hoverTimer = 0;

  const call = async (op, extra = {}) => {
    const r = await fetch('/src', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ op, path, ...extra }) });
    if (!r.ok) throw new Error(`${r.status}`);
    const v = await r.json();
    if (v.error) throw new Error(v.error);
    return v.result;
  };

  // ---- Highlighting: one class per character, then spans ----------------
  const KEYWORDS = {
    code: 'as async await break case catch class const continue crate def default do else enum export extends false fn for from func function if impl import in interface let loop match mod module mut new null package private protected pub public return self static struct super switch this throw trait true try type use var void where while yield',
    hash: 'case do done elif else esac export fi for function if in inherit import let local rec return then while with true false null def class from',
    plantuml: 'actor as participant boundary control entity database collections queue class interface abstract enum package namespace node component rectangle frame folder cloud usecase note end over of left right top bottom if then else elseif endif while endwhile repeat fork again start stop title skinparam legend endlegend header footer return activate deactivate alt opt loop group',
    dot: 'digraph graph subgraph node edge strict',
  };
  const kwSets = Object.fromEntries(Object.entries(KEYWORDS).map(([k, v]) => [k, new Set(v.split(' '))]));

  const mark = (cls, from, to, c) => {
    for (let i = Math.max(0, from); i < Math.min(to, cls.length); i++) cls[i] = c;
  };
  const markRe = (cls, line, re, c, group = 0) => {
    re.lastIndex = 0;
    for (let m = re.exec(line); m; m = re.exec(line)) {
      const s = group ? m.index + m[0].indexOf(m[group]) : m.index;
      mark(cls, s, s + m[group].length, c);
      if (m[0].length === 0) re.lastIndex++;
    }
  };
  const strings = (cls, line, quotes) => markRe(cls, line, new RegExp(quotes.map((q) => `${q}(?:\\\\.|[^${q}\\\\])*${q}`).join('|'), 'g'), 't-str');
  const words = (cls, line, set) => {
    const re = /[A-Za-z_@][\w-]*/g;
    for (let m = re.exec(line); m; m = re.exec(line)) if (set.has(m[0].replace(/^@/, '')) && !cls[m.index]) mark(cls, m.index, m.index + m[0].length, 't-kw');
  };
  const numbers = (cls, line) => {
    const re = /\b\d+(?:\.\d+)?\b/g;
    for (let m = re.exec(line); m; m = re.exec(line)) if (!cls[m.index]) mark(cls, m.index, m.index + m[0].length, 't-kw');
  };

  /** Classes of the characters of a line; `st` carries block state between lines. */
  function tokenize(line, lang, st) {
    const cls = new Array(line.length).fill('');
    const block = (open, close) => {
      // Continues or starts block comments; returns the classes it set.
      let i = 0;
      while (i < line.length) {
        if (st.block) {
          const e = line.indexOf(close, i);
          const end = e < 0 ? line.length : e + close.length;
          mark(cls, i, end, 't-com');
          if (e < 0) return;
          st.block = false;
          i = end;
        } else {
          const s = line.indexOf(open, i);
          if (s < 0) return;
          st.block = true;
          i = s;
        }
      }
    };
    switch (lang) {
      case 'markdown': {
        if (/^\s*(```|~~~)/.test(line)) {
          st.fence = !st.fence;
          mark(cls, 0, line.length, 't-str');
          break;
        }
        if (st.fence) {
          mark(cls, 0, line.length, 't-str');
          break;
        }
        block('<!--', '-->');
        if (/^#{1,6}\s/.test(line)) mark(cls, 0, line.length, 't-head');
        markRe(cls, line, /\*\*[^*]+\*\*|__[^_]+__/g, 't-strong');
        markRe(cls, line, /(?<![*\w])\*[^*\s][^*]*\*(?!\*)|(?<![_\w])_[^_\s][^_]*_(?!_)/g, 't-em');
        markRe(cls, line, /\]\(([^)\s]+)\)/g, 't-link', 1);
        markRe(cls, line, /`[^`]+`/g, 't-str');
        markRe(cls, line, /^\s*([-*+]|\d+\.)\s/g, 't-kw');
        break;
      }
      case 'yaml': {
        markRe(cls, line, /^(\s*-?\s*)([^\s:#'"][^:#]*?)(?=\s*:(\s|$))/g, 't-key', 2);
        strings(cls, line, ['"', "'"]);
        markRe(cls, line, /:\s*(true|false|null|~|-?\d+(\.\d+)?)\s*$/g, 't-kw', 1);
        markRe(cls, line, /(^|\s)#.*$/g, 't-com');
        break;
      }
      case 'json': {
        strings(cls, line, ['"']);
        markRe(cls, line, /("(?:\\.|[^"\\])*")\s*:/g, 't-key', 1);
        markRe(cls, line, /\b(true|false|null)\b/g, 't-kw');
        numbers(cls, line);
        break;
      }
      case 'list':
        markRe(cls, line, /^\s*#.*$/g, 't-com');
        markRe(cls, line, /[?&]rel=([\w:-]+)/g, 't-kw', 1);
        break;
      case 'plantuml':
        block("/'", "'/");
        strings(cls, line, ['"']);
        words(cls, line, kwSets.plantuml);
        markRe(cls, line, /@(start|end)\w+/g, 't-kw');
        markRe(cls, line, /<?[-.=]+(\[[^\]]*\])?[-.=]*>|<[-.=]+/g, 't-key');
        markRe(cls, line, /^\s*'.*$/g, 't-com');
        break;
      case 'dot':
        block('/*', '*/');
        strings(cls, line, ['"']);
        words(cls, line, kwSets.dot);
        markRe(cls, line, /->|--/g, 't-key');
        markRe(cls, line, /(^|\s)(\/\/|#).*$/g, 't-com');
        break;
      case 'xml':
        block('<!--', '-->');
        markRe(cls, line, /<\/?[\w:.-]+|\/?>/g, 't-key');
        strings(cls, line, ['"', "'"]);
        break;
      case 'hash':
        strings(cls, line, ['"', "'"]);
        words(cls, line, kwSets.hash);
        markRe(cls, line, /(^|\s)#.*$/g, 't-com');
        break;
      case 'code':
        block('/*', '*/');
        strings(cls, line, ['"', "'", '`']);
        words(cls, line, kwSets.code);
        numbers(cls, line);
        markRe(cls, line, /\/\/.*$/g, 't-com');
        break;
      default:
        break;
    }
    // DocDir links in every language (comments included).
    markRe(cls, line, /dd:[^\s)\]>"'`,;]+|urn:uuid:[0-9a-fA-F-]{36}/g, 't-link');
    return cls;
  }

  const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

  function render() {
    const lines = area.value.split('\n');
    const st = { block: false, fence: false };
    const byLine = new Map();
    for (const d of diags) {
      for (let l = d.range.start.line; l <= d.range.end.line; l++) {
        if (!byLine.has(l)) byLine.set(l, []);
        byLine.get(l).push(d);
      }
    }
    const hintsByLine = new Map();
    for (const h of hints) {
      if (!hintsByLine.has(h.line)) hintsByLine.set(h.line, []);
      hintsByLine.get(h.line).push(h.label);
    }
    let html = '';
    let gut = '';
    lines.forEach((line, n) => {
      const cls = tokenize(line, info.lang, st);
      const extra = new Array(line.length).fill('');
      let worst = '';
      for (const d of byLine.get(n) ?? []) {
        const from = n === d.range.start.line ? d.range.start.character : 0;
        let to = n === d.range.end.line ? d.range.end.character : line.length;
        if (to <= from) to = from + 1;
        mark(extra, from, Math.min(to, line.length || 1), `d-${d.severity}`);
        if (d.severity === 'error' || (d.severity === 'warning' && worst !== 'error')) worst = d.severity;
      }
      let out = '';
      let run = '';
      let runCls = null;
      for (let i = 0; i < line.length; i++) {
        const c = [cls[i], extra[i]].filter(Boolean).join(' ');
        if (c !== runCls) {
          if (run) out += runCls ? `<span class="${runCls}">${esc(run)}</span>` : esc(run);
          run = '';
          runCls = c;
        }
        run += line[i];
      }
      if (run) out += runCls ? `<span class="${runCls}">${esc(run)}</span>` : esc(run);
      if (!line.length && extra.length === 0 && (byLine.get(n) ?? []).length) out = `<span class="d-${worst || 'info'}"> </span>`;
      const h = hintsByLine.get(n);
      if (h) out += `<span class="t-hint">  ${esc(h.join(' · '))}</span>`;
      html += out + '\n';
      gut += `<span class="${worst === 'error' ? 'err' : worst === 'warning' ? 'warn' : ''}">${n + 1}</span>\n`;
    });
    view.innerHTML = html + ' ';
    gutter.innerHTML = gut;
  }

  // ---- Diagnostics list, state ---------------------------------------
  function showDiags() {
    diagList.innerHTML = '';
    for (const d of diags) {
      const li = document.createElement('li');
      li.className = d.severity;
      li.textContent = `${d.range.start.line + 1}:${d.range.start.character + 1}  ${d.message}`;
      li.addEventListener('click', () => goTo(d.range.start.line, d.range.start.character));
      diagList.append(li);
    }
  }

  function setState() {
    const dirty = area.value !== saved;
    state.textContent = info.readOnly ? t('read only (imported)', 'schreibgeschützt (importiert)') : dirty ? t('● unsaved', '● ungespeichert') : t('saved', 'gespeichert');
    document.title = `${dirty ? '● ' : ''}${info.file} – VisualDocDir`;
  }

  async function analyze() {
    try {
      const r = await call('analyze', { text: area.value });
      diags = r.diagnostics;
      hints = r.hints;
      render();
      showDiags();
    } catch {
      // the next change tries again
    }
  }

  // ---- Positions ------------------------------------------------------
  function caret() {
    const before = area.value.slice(0, area.selectionStart);
    const line = before.split('\n').length - 1;
    return { line, character: before.length - before.lastIndexOf('\n') - 1 };
  }
  function offsetOf(line, character) {
    const lines = area.value.split('\n');
    let o = 0;
    for (let i = 0; i < Math.min(line, lines.length); i++) o += lines[i].length + 1;
    return o + Math.min(character, (lines[line] ?? '').length);
  }
  const lineHeight = () => parseFloat(getComputedStyle(area).lineHeight) || 19.5;
  let charWidth = 0;
  function measure() {
    const s = document.createElement('span');
    s.textContent = 'x'.repeat(100);
    s.style.cssText = `font:${getComputedStyle(area).font};position:absolute;visibility:hidden;white-space:pre`;
    document.body.append(s);
    charWidth = s.getBoundingClientRect().width / 100;
    s.remove();
  }
  /** Screen position of the caret (for the completion popup and scrolling). */
  function caretBox() {
    const { line, character } = caret();
    const r = area.getBoundingClientRect();
    const pad = parseFloat(getComputedStyle(area).paddingLeft);
    const prefix = area.value.split('\n')[line].slice(0, character).replace(/\t/g, '    ');
    return { x: r.left + pad + prefix.length * charWidth, y: r.top + parseFloat(getComputedStyle(area).paddingTop) + line * lineHeight(), h: lineHeight() };
  }
  function revealCaret() {
    const b = caretBox();
    const w = wrap.getBoundingClientRect();
    const gw = gutter.getBoundingClientRect().width;
    if (b.y < w.top) wrap.scrollTop -= w.top - b.y + 4;
    else if (b.y + b.h > w.bottom) wrap.scrollTop += b.y + b.h - w.bottom + 4;
    if (b.x < w.left + gw) wrap.scrollLeft -= w.left + gw - b.x + 20;
    else if (b.x > w.right - 20) wrap.scrollLeft += b.x - w.right + 40;
  }
  function goTo(line, character = 0) {
    const o = offsetOf(line, character);
    area.focus();
    area.setSelectionRange(o, o);
    revealCaret();
  }

  /** Replaces a text range keeping the native undo history. */
  function replaceRange(from, to, text) {
    area.focus();
    area.setSelectionRange(from, to);
    if (!document.execCommand('insertText', false, text)) {
      area.setRangeText(text, from, to, 'end');
      area.dispatchEvent(new Event('input'));
    }
  }

  // ---- Completion -----------------------------------------------------
  let items = [];
  let selected = 0;
  function closePopup() {
    popup.hidden = true;
    items = [];
  }
  function drawPopup() {
    popup.innerHTML = '';
    items.forEach((it, i) => {
      const li = document.createElement('li');
      li.className = i === selected ? 'on' : '';
      li.setAttribute('role', 'option');
      li.textContent = it.label;
      if (it.detail) {
        const d = document.createElement('span');
        d.className = 'detail';
        d.textContent = it.detail;
        li.append(d);
      }
      li.addEventListener('mousedown', (e) => {
        e.preventDefault();
        selected = i;
        accept();
      });
      popup.append(li);
    });
    popup.children[selected]?.scrollIntoView({ block: 'nearest' });
  }
  async function complete() {
    const pos = caret();
    let list;
    try {
      list = await call('complete', { text: area.value, ...pos });
    } catch {
      return closePopup();
    }
    if (!list.length) return closePopup();
    // Only what matches the word before the caret.
    const before = area.value.slice(0, area.selectionStart);
    const word = (/[\w.:-]*$/.exec(before)?.[0] ?? '').toLowerCase();
    const fitting = list.filter((it) => {
      const f = (it.filterText ?? it.label).toLowerCase();
      return !word || f.includes(word.replace(/^dd:/, '').replace(/^urn:uuid:/, '')) || f.startsWith(word);
    });
    items = fitting.length ? fitting : list;
    selected = 0;
    const b = caretBox();
    popup.style.left = `${Math.min(b.x, innerWidth - 320)}px`;
    popup.style.top = `${b.y + b.h + 2 > innerHeight - 200 ? b.y - 200 : b.y + b.h + 2}px`;
    popup.hidden = false;
    drawPopup();
  }
  /**
   * Resolves an LSP snippet to plain text: placeholders `${1:x}` become
   * their default text, tab stops `$1`/`$0` vanish. Returns the text and the
   * range of the first placeholder (selected after inserting, like VS Code).
   */
  function snippetText(s) {
    let out = '';
    let first = null;
    for (let i = 0; i < s.length; i++) {
      const c = s[i];
      if (c === '\\' && i + 1 < s.length) {
        out += s[++i];
        continue;
      }
      if (c === '$') {
        const m = /^\$\{(\d+):([^}]*)\}|^\$\{(\d+)\}|^\$(\d+)/.exec(s.slice(i));
        if (m) {
          const text = m[2] ?? '';
          // Lowest tab stop first; $0 (the final cursor) only if there is no other.
          const n = Number(m[1] ?? m[3] ?? m[4]) || Infinity;
          if (!first || n < first.n) first = { n, from: out.length, to: out.length + text.length };
          out += text;
          i += m[0].length - 1;
          continue;
        }
      }
      out += c;
    }
    return { text: out, select: first };
  }
  function accept() {
    const it = items[selected];
    closePopup();
    if (!it) return;
    let from;
    let to;
    let text;
    if (it.edit) {
      from = offsetOf(it.edit.range.start.line, it.edit.range.start.character);
      to = offsetOf(it.edit.range.end.line, it.edit.range.end.character);
      text = it.edit.newText;
    } else {
      const before = area.value.slice(0, area.selectionStart);
      const word = /[\w.-]*$/.exec(before)?.[0] ?? '';
      from = area.selectionStart - word.length;
      to = area.selectionEnd;
      text = it.insertText ?? it.label;
    }
    const snip = it.snippet ? snippetText(text) : { text, select: null };
    replaceRange(from, to, snip.text);
    if (snip.select) area.setSelectionRange(from + snip.select.from, from + snip.select.to);
  }

  // ---- Hover and go to definition --------------------------------------
  async function hover() {
    try {
      const h = await call('hover', { text: area.value, ...caret() });
      // Markdown of the language server as plain text.
      hoverBox.textContent = h
        ? h
            .replace(/\*\*/g, '')
            .replace(/`/g, '')
            .replace(/(^|\s)_([^_\n]+)_(?=\s|$)/g, '$1$2')
            .replace(/^> ?/gm, '')
            .replace(/\n{2,}/g, '\n')
        : '';
    } catch {
      hoverBox.textContent = '';
    }
  }
  async function definition(source) {
    let r;
    try {
      r = await call('definition', { text: area.value, ...caret() });
    } catch {
      r = null;
    }
    if (!r) {
      hoverBox.textContent = t('No link target at the cursor.', 'Kein Linkziel an der Schreibmarke.');
      return;
    }
    const url = source ? r.source ?? r.visual : r.visual ?? r.source;
    if (url) window.open(url, '_blank');
  }

  // ---- Saving -----------------------------------------------------------
  async function save() {
    if (info.readOnly) return;
    const text = area.value;
    try {
      const r = await call('save', { text, crlf: info.crlf });
      saved = text;
      diags = r.diagnostics;
      hints = r.hints;
      render();
      showDiags();
      setState();
    } catch (e) {
      state.textContent = `${t('Saving failed', 'Speichern fehlgeschlagen')}: ${e.message}`;
    }
  }

  // ---- Events -------------------------------------------------------------
  area.addEventListener('input', () => {
    render();
    setState();
    clearTimeout(analyzeTimer);
    analyzeTimer = setTimeout(analyze, 500);
    revealCaret();
    const before = area.value.slice(Math.max(0, area.selectionStart - 12), area.selectionStart);
    if (/dd:$|urn:uuid:$/.test(before)) void complete();
    else if (!popup.hidden) void complete();
  });
  area.addEventListener('keydown', (e) => {
    if (!popup.hidden) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        selected = (selected + (e.key === 'ArrowDown' ? 1 : items.length - 1)) % items.length;
        drawPopup();
        e.preventDefault();
        return;
      }
      if (e.key === 'Enter' || e.key === 'Tab') {
        accept();
        e.preventDefault();
        return;
      }
      if (e.key === 'Escape') {
        closePopup();
        e.preventDefault();
        return;
      }
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
      e.preventDefault();
      void save();
    } else if (e.ctrlKey && e.key === ' ') {
      e.preventDefault();
      void complete();
    } else if (e.key === 'F12') {
      e.preventDefault();
      void definition(e.shiftKey);
    } else if (e.key === 'Tab' && !e.ctrlKey && !e.altKey) {
      e.preventDefault();
      replaceRange(area.selectionStart, area.selectionEnd, info.lang === 'yaml' || info.lang === 'markdown' ? '  ' : '    ');
    }
  });
  area.addEventListener('click', (e) => {
    closePopup();
    if (e.ctrlKey || e.metaKey) void definition(e.shiftKey);
  });
  const caretMoved = () => {
    clearTimeout(hoverTimer);
    hoverTimer = setTimeout(hover, 250);
  };
  area.addEventListener('keyup', caretMoved);
  area.addEventListener('mouseup', caretMoved);
  area.addEventListener('blur', () => setTimeout(closePopup, 150));
  $('src-save').addEventListener('click', () => void save());
  window.addEventListener('beforeunload', (e) => {
    if (area.value !== saved && !info.readOnly) {
      e.preventDefault();
      e.returnValue = '';
    }
  });
  window.addEventListener('pagehide', () => navigator.sendBeacon?.('/src', new Blob([JSON.stringify({ op: 'close', path })], { type: 'application/json' })));

  // ---- Start ------------------------------------------------------------
  (async () => {
    try {
      info = await call('load');
    } catch (e) {
      state.textContent = e.message;
      return;
    }
    area.value = info.text;
    saved = info.text;
    area.readOnly = info.readOnly;
    $('src-save').hidden = info.readOnly;
    $('src-path').textContent = path;
    $('src-doc').textContent = info.document ?? '';
    const tabs = $('src-tabs');
    for (const f of info.siblings) {
      const b = document.createElement('button');
      b.textContent = f;
      b.className = f === info.file ? 'on' : '';
      b.addEventListener('click', () => {
        if (f === info.file) return;
        const sep = path.includes('\\') ? '\\' : '/';
        location.assign(`/source?path=${encodeURIComponent(info.dir + sep + f)}`);
      });
      tabs.append(b);
    }
    if (info.visual) {
      const v = $('src-visual');
      v.hidden = false;
      v.addEventListener('click', () => location.assign(info.visual));
    }
    diags = info.analysis.diagnostics;
    hints = info.analysis.hints;
    measure();
    render();
    showDiags();
    setState();
    goTo(startLine, 0);
    void hover();
  })();
})();
