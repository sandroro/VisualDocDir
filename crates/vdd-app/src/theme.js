// Light and dark mode of the standalone app (PLT-009): applies the selection
// at once, saves it and tells the other open windows. The root element's
// `data-theme` decides (theme.rs); without it the system does.
(() => {
  'use strict';
  const root = document.documentElement;
  const buttons = [...document.querySelectorAll('.vdd-theme button[data-mode]')];
  const channel = 'BroadcastChannel' in window ? new BroadcastChannel('vdd-theme') : undefined;

  const apply = (theme) => {
    if (theme === 'light' || theme === 'dark') root.dataset.theme = theme;
    else delete root.dataset.theme;
    for (const b of buttons) b.setAttribute('aria-pressed', String(b.dataset.mode === theme));
    // The source editor adapts itself (source.ts).
    window.dispatchEvent(new Event('vdd-theme'));
  };

  for (const b of buttons) {
    b.addEventListener('click', () => {
      const theme = b.dataset.mode;
      apply(theme);
      channel?.postMessage(theme);
      void fetch('/theme', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ theme }),
      }).catch(() => {});
    });
  }
  channel?.addEventListener('message', (e) => apply(e.data));
})();
