// Minimal Chrome DevTools Protocol client: starts Edge/Chromium headless
// with an own temporary profile and talks to one page over WebSocket
// (Node >= 22, no dependencies).

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

/** Edge, Chromium or Chrome; `BROWSER` overrides. */
export function findBrowser() {
  if (process.env.BROWSER) return process.env.BROWSER;
  const c = [];
  if (process.platform === 'win32') {
    for (const base of [process.env['ProgramFiles(x86)'], process.env.ProgramFiles, process.env.LOCALAPPDATA].filter(Boolean)) {
      c.push(path.join(base, 'Microsoft/Edge/Application/msedge.exe'), path.join(base, 'Google/Chrome/Application/chrome.exe'));
    }
  } else {
    for (const d of (process.env.PATH ?? '').split(':')) for (const n of ['chromium', 'chromium-browser', 'google-chrome', 'microsoft-edge']) c.push(path.join(d, n));
  }
  const found = c.find((p) => fs.existsSync(p));
  if (!found) throw new Error('no Chromium-based browser found (set BROWSER)');
  return found;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function launch({ width = 1000, height = 640 } = {}) {
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'vdd-gif-profile-'));
  const proc = spawn(
    findBrowser(),
    [
      '--headless=new',
      '--remote-debugging-port=0',
      `--user-data-dir=${profile}`,
      `--window-size=${width},${height}`,
      '--no-first-run',
      '--no-default-browser-check',
      '--disable-extensions',
      '--disable-sync',
      '--hide-scrollbars',
      '--force-device-scale-factor=1',
      '--lang=de-DE',
      'about:blank',
    ],
    { stdio: ['ignore', 'ignore', 'pipe'] },
  );
  let stderr = '';
  let exited = null;
  proc.stderr.on('data', (d) => (stderr = (stderr + d).slice(-4000)));
  proc.on('exit', (code, signal) => (exited = signal ?? code));
  // A cold first start (CI runners) can take well over 10 s.
  const portFile = path.join(profile, 'DevToolsActivePort');
  for (let i = 0; i < 600 && !fs.existsSync(portFile) && exited === null; i++) await sleep(100);
  if (!fs.existsSync(portFile)) {
    proc.kill();
    throw new Error(`browser did not start (${exited === null ? 'no DevTools port after 60 s' : `exited: ${exited}`}): ${findBrowser()}\n${stderr}`);
  }
  const port = fs.readFileSync(portFile, 'utf8').split('\n')[0].trim();
  const pages = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = pages.find((p) => p.type === 'page');
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((res, rej) => {
    ws.onopen = res;
    ws.onerror = rej;
  });
  let next = 1;
  const pending = new Map();
  const listeners = [];
  ws.onmessage = (ev) => {
    const m = JSON.parse(ev.data);
    if (m.id && pending.has(m.id)) {
      const { resolve, reject } = pending.get(m.id);
      pending.delete(m.id);
      if (m.error) reject(new Error(`${m.error.message} ${m.error.data ?? ''}`));
      else resolve(m.result);
    } else if (m.method) {
      for (const l of listeners) l(m);
    }
  };
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = next++;
      pending.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params }));
    });
  await send('Page.enable');
  await send('Runtime.enable');
  await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
  const errors = [];
  listeners.push((m) => {
    if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails?.exception?.description ?? m.params.exceptionDetails?.text);
    if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') errors.push(m.params.args.map((a) => a.value ?? a.description).join(' '));
  });
  return {
    send,
    errors,
    /** Evaluates an expression in the page (awaits promises); returns its value. */
    async eval(expr) {
      const r = await send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
      if (r.exceptionDetails) throw new Error(`page: ${r.exceptionDetails.exception?.description ?? r.exceptionDetails.text}`);
      return r.result.value;
    },
    async goto(url) {
      const loaded = new Promise((res) => listeners.push((m) => m.method === 'Page.loadEventFired' && res()));
      await send('Page.navigate', { url });
      await loaded;
    },
    async screenshot() {
      const r = await send('Page.captureScreenshot', { format: 'png' });
      return Buffer.from(r.data, 'base64');
    },
    async close() {
      try {
        await send('Browser.close');
      } catch {
        /* closed */
      }
      ws.close();
      for (let i = 0; i < 50 && proc.exitCode === null; i++) await sleep(100);
      proc.kill();
      fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
    },
  };
}
