// Read-only display of Jira wiki markup (`text.jira`, imported issues,
// IMP-004). DocDir converts it with Pandoc when building; this covers the
// common subset: headings, paragraphs, lists, tables, bold, italic,
// monospace and links. Built with DOM nodes only (no HTML parsing).

/** Appends `text` with inline markup to `parent`. */
function inline(parent: HTMLElement, text: string): void {
  const re = /\{\{(.+?)\}\}|\*([^*\s][^*]*?)\*|(?<![\w])_([^_\s][^_]*?)_(?![\w])|\[([^\]|]+)\|([^\]]+)\]|\[(https?:[^\]]+)\]/g;
  let last = 0;
  for (let m = re.exec(text); m; m = re.exec(text)) {
    if (m.index > last) parent.append(text.slice(last, m.index));
    let e: HTMLElement;
    if (m[1] !== undefined) {
      e = document.createElement('code');
      e.textContent = m[1];
    } else if (m[2] !== undefined) {
      e = document.createElement('strong');
      inline(e, m[2]);
    } else if (m[3] !== undefined) {
      e = document.createElement('em');
      inline(e, m[3]);
    } else {
      // Links are shown as text with the target as tooltip (no navigation in the editor).
      e = document.createElement('span');
      e.className = 'vdd-jira-link';
      e.textContent = m[4] ?? m[6];
      e.title = m[5] ?? m[6];
    }
    parent.append(e);
    last = m.index + m[0].length;
  }
  if (last < text.length) parent.append(text.slice(last));
}

/** Renders Jira wiki markup as DOM. */
export function jiraToDom(src: string): HTMLElement {
  const root = document.createElement('div');
  root.className = 'vdd-jira';
  let para: HTMLElement | null = null;
  let list: HTMLElement | null = null;
  let table: HTMLTableElement | null = null;
  const close = () => {
    para = null;
    list = null;
    table = null;
  };
  for (const raw of src.replace(/\r\n/g, '\n').split('\n')) {
    const line = raw.trimEnd();
    if (!line.trim()) {
      close();
      continue;
    }
    const h = /^h([1-6])\.\s+(.*)$/.exec(line);
    if (h) {
      close();
      const e = document.createElement(`h${Math.min(6, Number(h[1]) + 2)}`);
      inline(e, h[2]);
      root.append(e);
      continue;
    }
    const li = /^([*#-]+)\s+(.*)$/.exec(line);
    if (li) {
      const ordered = li[1].endsWith('#');
      if (!list || list.tagName !== (ordered ? 'OL' : 'UL')) {
        close();
        list = document.createElement(ordered ? 'ol' : 'ul');
        root.append(list);
      }
      const item = document.createElement('li');
      item.style.marginLeft = `${(li[1].length - 1) * 1.2}em`;
      inline(item, li[2]);
      list.append(item);
      continue;
    }
    if (line.startsWith('|')) {
      if (!table) {
        close();
        table = document.createElement('table');
        table.className = 'vdd-csv';
        root.append(table);
      }
      const header = line.startsWith('||');
      const cells = line.replace(/^\|\|?/, '').replace(/\|\|?$/, '').split(header ? '||' : '|');
      const tr = table.insertRow();
      for (const c of cells) {
        const cell = document.createElement(header ? 'th' : 'td');
        inline(cell, c.trim());
        tr.append(cell);
      }
      continue;
    }
    if (!para) {
      close();
      para = document.createElement('p');
      root.append(para);
    } else para.append(document.createElement('br'));
    inline(para, line);
  }
  return root;
}
