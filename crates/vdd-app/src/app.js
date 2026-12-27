// Page script of the standalone app (PLT-004): provides `window.vddHost`
// for the web editor and passes its messages to the app's server, which
// answers like the VS Code panel. File selection and saving happen in the
// page (file input, download); `navigate` opens another document.
(() => {
  'use strict';
  const session = document.querySelector('meta[name="vdd-session"]')?.getAttribute('content') ?? '';
  let listener = () => {};
  const toEditor = (msg) => {
    if (msg.type === 'programs') {
      // External programs run since (PLT-011); the page itself asks for none.
      const [program, ...args] = msg.last.split(' ');
      // `git ls-files`; the whole command is in the tooltip.
      const short = [program.split(/[\\/]/).pop(), args.find((a) => /^[a-z][a-z-]*$/.test(a))].filter(Boolean).join(' ');
      for (const a of document.querySelectorAll('.vdd-app-programs')) {
        const [code, note] = [a.querySelector('code'), a.querySelector('span')];
        code.textContent = short;
        code.title = msg.last;
        note.className = msg.class;
        note.textContent = note.textContent.replace(/:.*/, `: ${msg.text}`);
      }
      return;
    }
    if (msg.type === 'navigate') {
      if (msg.newWindow) window.open(msg.url, '_blank');
      else location.assign(msg.url);
      return;
    }
    if ((msg.type === 'load' || msg.type === 'update') && msg.model) {
      document.title = `${msg.model.name} – VisualDocDir`;
      const title = document.querySelector('.vdd-app-title');
      if (title) title.textContent = msg.model.name;
    }
    listener(msg);
  };
  const respond = (id, result) => toEditor({ type: 'response', id, result });

  // Messages are processed in order: the server answers each with a list.
  let queue = Promise.resolve();
  const send = (msg) => {
    queue = queue.then(async () => {
      try {
        const r = await fetch(`/msg?s=${encodeURIComponent(session)}`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(msg),
        });
        if (!r.ok) throw new Error(`${r.status} ${await r.text()}`);
        for (const m of await r.json()) toEditor(m);
      } catch (e) {
        if (msg.id !== undefined) toEditor({ type: 'response', id: msg.id, error: String(e.message ?? e) });
      }
    });
  };

  /** Image or diagram file from the user's disk (as the VS Code file dialog). */
  const pickImage = (id, extensions) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = extensions.map((e) => `.${e}`).join(',');
    input.addEventListener('change', () => {
      const file = input.files?.[0];
      if (!file) return respond(id, null);
      const reader = new FileReader();
      reader.onload = () => {
        const data = String(reader.result).replace(/^data:[^,]*,/, '');
        respond(id, { name: file.name, ext: file.name.split('.').pop() ?? '', data });
      };
      reader.readAsDataURL(file);
    });
    input.addEventListener('cancel', () => respond(id, null));
    input.click();
  };

  /** HTML export as download. */
  const saveHtml = (id, name, html) => {
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([html], { type: 'text/html' }));
    a.download = name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 10000);
    respond(id, true);
  };

  window.vddHost = {
    post(msg) {
      if (msg.type === 'pickImage') return pickImage(msg.id, msg.extensions);
      if (msg.type === 'saveHtml') return saveHtml(msg.id, msg.name, msg.html);
      send(msg);
    },
    onMessage(cb) {
      listener = cb;
    },
  };

  // Changes outside the app (Git, other editors) when the window gets the focus.
  // Pending text edits are saved when the window loses the focus (as in VS Code).
  let blurred = false;
  let refreshing = false;
  window.addEventListener('blur', () => {
    blurred = true;
    listener({ type: 'flush' });
  });
  window.addEventListener('focus', () => {
    if (!blurred) return;
    blurred = false;
    // One is enough however often the window gets the focus meanwhile.
    if (refreshing) return;
    refreshing = true;
    queue = queue.then(() => {
      refreshing = false;
    });
    send({ type: 'refresh' });
  });
  // The app ends a while after its last window is closed.
  setInterval(() => void fetch('/ping', { method: 'POST' }).catch(() => {}), 20000);
  // News of DocDir builds running in the background (PLT-006): state,
  // messages at the elements, rendered objects.
  let polling = false;
  setInterval(() => {
    if (polling) return;
    polling = true;
    send({ type: 'poll' });
    queue = queue.then(() => (polling = false));
  }, 1500);
})();
