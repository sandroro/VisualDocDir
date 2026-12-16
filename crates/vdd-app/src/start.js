// Start page of the standalone app (PLT-006): native folder dialogs for the
// path fields and a directory name proposed from the title (as the VS Code
// command "New document").
(() => {
  'use strict';
  const umlauts = { ä: 'ae', ö: 'oe', ü: 'ue', Ä: 'Ae', Ö: 'Oe', Ü: 'Ue', ß: 'ss' };
  const aliasFromTitle = (title) => {
    let out = '';
    for (const word of title.split(/[^\p{L}\p{N}]+/u)) {
      const w = [...word].map((c) => umlauts[c] ?? (/[A-Za-z0-9]/.test(c) ? c : '')).join('');
      if (!w) continue;
      const cap = w[0].toUpperCase() + w.slice(1);
      if (out && out.length + cap.length > 24) break;
      out += cap;
    }
    return out.slice(0, 24);
  };

  const title = document.getElementById('nd-title');
  const alias = document.getElementById('nd-alias');
  if (title && alias) {
    let own = false;
    alias.addEventListener('input', () => (own = alias.value !== ''));
    title.addEventListener('input', () => {
      if (!own) alias.value = aliasFromTitle(title.value);
    });
  }

  // Import form: only the fields of the chosen source (Jira or DOORS).
  const kind = document.getElementById('im-kind');
  if (kind) {
    const show = () => {
      for (const f of document.querySelectorAll('fieldset[data-kind]')) {
        const on = f.dataset.kind === kind.value;
        f.hidden = !on;
        f.disabled = !on;
      }
    };
    kind.addEventListener('change', show);
    show();
  }

  for (const button of document.querySelectorAll('button[data-pick]')) {
    button.addEventListener('click', async () => {
      const input = document.getElementById(button.dataset.pick);
      if (!input) return;
      button.disabled = true;
      try {
        const r = await fetch('/pick', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ title: button.dataset.title ?? '', start: input.value }),
        });
        const { path } = await r.json();
        if (path) {
          input.value = path;
          // Opening a folder needs no further input.
          if (input.id === 'open-folder') input.form?.submit();
        }
      } finally {
        button.disabled = false;
      }
    });
  }
})();
