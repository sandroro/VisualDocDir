// Light and dark mode of the standalone app (PLT-009): applies the selection
// at once, saves it and tells the other open windows. The root element's
// `data-theme` decides (theme.rs); without it the system does.
(() => {
  'use strict';
  const root = document.documentElement;
  const select = document.getElementById('vdd-theme');
  const channel = 'BroadcastChannel' in window ? new BroadcastChannel('vdd-theme') : undefined;

  const apply = (theme) => {
    if (theme === 'light' || theme === 'dark') root.dataset.theme = theme;
    else delete root.dataset.theme;
    if (select) select.value = theme;
    // The source editor adapts itself (source.ts).
    window.dispatchEvent(new Event('vdd-theme'));
  };

  select?.addEventListener('change', () => {
    const theme = select.value;
    apply(theme);
    channel?.postMessage(theme);
    void fetch('/theme', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ theme }),
    }).catch(() => {});
  });
  channel?.addEventListener('message', (e) => apply(e.data));
})();
