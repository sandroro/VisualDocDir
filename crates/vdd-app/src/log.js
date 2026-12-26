// Program log of the standalone app (PLT-011): local times, updated while
// the page is visible. Reading it starts no program.
(() => {
  'use strict';
  const log = document.getElementById('log');
  const times = (root) => {
    for (const e of root.querySelectorAll('time[data-ms]')) {
      const d = new Date(Number(e.dataset.ms));
      e.textContent = d.toLocaleTimeString(document.documentElement.lang);
      e.title = d.toLocaleString(document.documentElement.lang);
    }
  };
  times(log);
  let busy = false;
  setInterval(async () => {
    const selecting = !document.getSelection()?.isCollapsed;
    if (busy || document.hidden || selecting || !document.getElementById('follow').checked) return;
    busy = true;
    try {
      const r = await fetch(location.href);
      const next = r.ok && new DOMParser().parseFromString(await r.text(), 'text/html').getElementById('log');
      if (next) {
        times(next);
        if (next.innerHTML !== log.innerHTML) log.replaceChildren(...next.childNodes);
      }
    } catch {
      // The app was closed.
    }
    busy = false;
  }, 2000);
})();
