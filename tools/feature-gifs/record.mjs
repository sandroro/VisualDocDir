// Records the animated GIFs of the feature documentation (DOC-004).
//
//   node tools/feature-gifs/record.mjs [<scene>...]
//
// Starts the standalone app (target/debug or release `vdd-app`) on a sample
// collection in a temporary Git repository, drives the editor in headless
// Edge/Chromium over the DevTools protocol (with a drawn mouse pointer and
// captions) and writes `editors/vscode/images/features/<scene>.gif` plus
// the poster `object.png` next to every `animation.txt` in doc/ that
// names the GIF. No network, no npm packages; reproducible after changes.

import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { launch } from './cdp.mjs';
import { decodePng, encodeGif, encodePng } from './gif.mjs';
import { makeSample } from './sample.mjs';
import { SCENES } from './scenes.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const OUT = path.join(ROOT, 'editors/vscode/images/features');
const W = 1000;
const H = 620;
/** Shortest time (ms) a step or caption stays before the next click or shortcut. */
const STEP = 1200;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function appBinary() {
  const exe = process.platform === 'win32' ? 'vdd-app.exe' : 'vdd-app';
  const c = [path.join(ROOT, 'target/release', exe), path.join(ROOT, 'target/debug', exe)].filter((p) => fs.existsSync(p));
  if (!c.length) throw new Error('vdd-app not built (cargo build -p vdd-app)');
  return c.sort((a, b) => fs.statSync(b).mtimeMs - fs.statSync(a).mtimeMs)[0];
}

/** Posters for the manual: every animation.txt naming `<scene>.gif`. */
function posterDirs(scene) {
  const out = [];
  const walk = (d) => {
    for (const e of fs.readdirSync(d, { withFileTypes: true })) {
      const p = path.join(d, e.name);
      if (e.isDirectory()) walk(p);
      else if (e.name === 'animation.txt' && fs.readFileSync(p, 'utf8').trim().endsWith(`/${scene}.gif`)) out.push(d);
    }
  };
  walk(path.join(ROOT, 'doc'));
  return out;
}

// Pointer and captions drawn into the page (headless screenshots have no cursor).
const OVERLAY = `(() => {
  if (document.getElementById('gif-cursor')) return;
  const s = document.createElement('style');
  s.textContent = '#gif-cursor{position:fixed;left:0;top:0;width:22px;height:22px;z-index:2147483647;pointer-events:none;transform:translate(-2px,-2px)}' +
    '#gif-ripple{position:fixed;width:28px;height:28px;margin:-14px 0 0 -14px;border-radius:50%;border:3px solid #e8590c;z-index:2147483646;pointer-events:none;opacity:0}' +
    '#gif-caption{position:fixed;left:50%;bottom:74px;transform:translateX(-50%);z-index:2147483645;pointer-events:none;background:rgba(20,24,31,.88);color:#fff;font:600 15px system-ui,Segoe UI,sans-serif;padding:7px 14px;border-radius:6px;max-width:80%;text-align:center;display:none}';
  document.head.append(s);
  const c = document.createElement('div');
  c.id = 'gif-cursor';
  c.innerHTML = '<svg viewBox="0 0 22 22" width="22" height="22"><path d="M2 1 L2 18 L6.5 14 L9.5 21 L12.5 19.8 L9.6 13 L15.5 13 Z" fill="#fff" stroke="#111" stroke-width="1.4" stroke-linejoin="round"/></svg>';
  const r = document.createElement('div');
  r.id = 'gif-ripple';
  const cap = document.createElement('div');
  cap.id = 'gif-caption';
  document.body.append(c, r, cap);
})()`;

class Recorder {
  constructor(page, base) {
    this.page = page;
    this.base = base;
    this.frames = [];
    this.pos = { x: W / 2, y: H / 2 };
    /** Frame after which the last click, shortcut or caption is visible. */
    this.stepAt = 0;
  }

  /**
   * Before a click, drag or shortcut: the result of the step before (and the
   * caption) stays for at least STEP, or nobody can follow the recording.
   */
  async settle() {
    const shown = this.frames.slice(this.stepAt).reduce((n, f) => n + f.delay, 0);
    if (shown < STEP) await this.hold(STEP - shown);
  }

  /** The last frame shows the result of a step. */
  stepDone() {
    this.stepAt = Math.max(0, this.frames.length - 1);
  }

  async frame(delay = 120) {
    await this.mask();
    const png = await this.page.screenshot();
    const img = decodePng(png);
    this.frames.push({ rgba: img.rgba, delay });
  }

  /** Last frame shown longer. */
  async hold(ms) {
    if (!this.frames.length) await this.frame(ms);
    else this.frames[this.frames.length - 1].delay += ms;
  }

  async overlay() {
    await this.page.eval(OVERLAY);
    await this.page.eval(`(() => { const c = document.getElementById('gif-cursor'); c.style.left = '${this.pos.x}px'; c.style.top = '${this.pos.y}px'; })()`);
  }

  async open(url) {
    await this.page.goto(new URL(url, this.base).href);
    await sleep(1200);
    await this.overlay();
    await this.mask();
  }

  /** The temporary sample path (with the user's name) is shown as C:\Projekte. */
  async mask() {
    const fn = () => {
      const re = /(?:[A-Za-z]:\\|\/)[^\s"'<>]*?vdd-gif-sample-[A-Za-z0-9]+/g;
      const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      for (let n = w.nextNode(); n; n = w.nextNode()) if (re.test(n.nodeValue)) n.nodeValue = n.nodeValue.replace(re, 'C:\\Projekte');
    };
    await this.page.eval(`(${fn.toString()})()`);
  }

  async caption(text) {
    await this.page.eval(`(() => { const c = document.getElementById('gif-caption'); c.textContent = ${JSON.stringify(text)}; c.style.display = ${JSON.stringify(text ? 'block' : 'none')}; })()`);
    if (this.frames.length) await this.frame(120);
    this.stepDone();
  }

  /** Center of the first element matching `sel` (and containing `text`). */
  async at(sel, text = null, where = 'center') {
    const p = await this.page.eval(`(() => {
      const els = [...document.querySelectorAll(${JSON.stringify(sel)})].filter((e) => ${JSON.stringify(text)} === null || e.textContent.includes(${JSON.stringify(text)}));
      const e = els.find((x) => x.getBoundingClientRect().width > 0);
      if (!e) return null;
      if (!e.closest('.vdd-menu, .vdd-overlay, .vdd-toolbar, header, nav')) e.scrollIntoView?.({ block: 'center' });
      const r = e.getBoundingClientRect();
      return { x: ${where === 'end' ? 'r.right - 3' : 'r.x + r.width / 2'}, y: r.y + r.height / 2 };
    })()`);
    if (!p) throw new Error(`not found: ${sel} ${text ?? ''}`);
    return p;
  }

  async move(to, steps = 10, frameEvery = 2, buttons = 0) {
    const from = { ...this.pos };
    for (let i = 1; i <= steps; i++) {
      const k = i / steps;
      const e = k < 0.5 ? 2 * k * k : 1 - (-2 * k + 2) ** 2 / 2;
      this.pos = { x: from.x + (to.x - from.x) * e, y: from.y + (to.y - from.y) * e };
      await this.page.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: this.pos.x, y: this.pos.y, button: buttons ? 'left' : 'none', buttons });
      await this.page.eval(`(() => { const c = document.getElementById('gif-cursor'); if (c) { c.style.left = '${this.pos.x}px'; c.style.top = '${this.pos.y}px'; } })()`);
      if (i % frameEvery === 0 || i === steps) await this.frame(40);
    }
  }

  async click(sel, text = null, opts = {}) {
    await this.settle();
    const p = await this.at(sel, text, opts.where);
    await this.move(p, opts.steps ?? 12);
    await this.page.eval(`(() => { const r = document.getElementById('gif-ripple'); r.style.left='${p.x}px'; r.style.top='${p.y}px'; r.style.opacity='1'; })()`);
    await this.page.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: p.x, y: p.y, button: 'left', buttons: 1, clickCount: opts.count ?? 1 });
    await this.page.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: p.x, y: p.y, button: 'left', buttons: 0, clickCount: opts.count ?? 1 });
    await sleep(opts.wait ?? 250);
    await this.frame(160);
    await this.page.eval(`document.getElementById('gif-ripple')?.style.setProperty('opacity', '0')`);
    this.stepDone();
  }

  async drag(fromSel, fromText, toSel, toText) {
    await this.settle();
    const a = await this.at(fromSel, fromText);
    const b = await this.at(toSel, toText);
    await this.move(a, 12);
    await this.page.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: a.x, y: a.y, button: 'left', buttons: 1, clickCount: 1 });
    await this.frame(150);
    await this.move(b, 18, 2, 1);
    await this.page.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: b.x, y: b.y, button: 'left', buttons: 0, clickCount: 1 });
    await sleep(300);
    await this.frame(200);
    this.stepDone();
  }

  async type(text, perChar = 45) {
    let n = 0;
    for (const ch of text) {
      await this.page.send('Input.insertText', { text: ch });
      if (++n % 3 === 0) await this.frame(perChar * 3);
    }
    await this.frame(150);
  }

  /** Key with modifiers, e.g. `Ctrl+b`, `Alt+ArrowUp`, `Enter`. */
  async key(combo, wait = 300) {
    const parts = combo.split('+');
    const key = parts.pop();
    // Moving the cursor is no step of its own.
    const step = !/^(End|Home|Arrow)/.test(key) || parts.includes('Alt') || parts.includes('Ctrl');
    if (step) await this.settle();
    const mods = (parts.includes('Alt') ? 1 : 0) | (parts.includes('Ctrl') ? 2 : 0) | (parts.includes('Shift') ? 8 : 0);
    const code = key.length === 1 ? `Key${key.toUpperCase()}` : key;
    const vk = key.length === 1 ? key.toUpperCase().charCodeAt(0) : { Enter: 13, ArrowUp: 38, ArrowDown: 40, ArrowLeft: 37, ArrowRight: 39, Escape: 27, Delete: 46, End: 35, Home: 36 }[key] ?? 0;
    const base = { modifiers: mods, key, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk };
    await this.page.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...base });
    await this.page.send('Input.dispatchKeyEvent', { type: 'keyUp', ...base });
    await sleep(wait);
    await this.frame(160);
    if (step) this.stepDone();
  }

  async wait(ms) {
    await sleep(ms);
  }
}

async function main() {
  const only = process.argv.slice(2);
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'vdd-gif-sample-'));
  const cfg = fs.mkdtempSync(path.join(os.tmpdir(), 'vdd-gif-config-'));
  let app;
  let page;
  try {
    const sample = makeSample(tmp);
    const port = 47000 + Math.floor(Math.random() * 2000);
    const token = 'gif' + Date.now().toString(36);
    app = spawn(appBinary(), [sample.root, '--no-window', '--port', String(port), '--token', token, '--lang', 'de'], {
      env: { ...process.env, VDD_APP_CONFIG: cfg },
      stdio: ['ignore', 'pipe', 'inherit'],
    });
    await new Promise((res, rej) => {
      app.stdout.on('data', (d) => String(d).includes('VisualDocDir:') && res());
      app.on('exit', (c) => rej(new Error(`vdd-app exited ${c}`)));
    });
    const base = `http://127.0.0.1:${port}/`;
    page = await launch({ width: W, height: H });
    await page.goto(`${base}?token=${token}`);
    fs.mkdirSync(OUT, { recursive: true });
    for (const scene of SCENES) {
      if (only.length && !only.includes(scene.id)) continue;
      // Every scene starts from the same files.
      execFileSync('git', ['checkout', '-q', '--', '.'], { cwd: sample.root });
      execFileSync('git', ['clean', '-qfd'], { cwd: sample.root });
      sample.prepare?.(scene.id);
      const r = new Recorder(page, base);
      r.tmp = tmp;
      // The app reads files changed outside when its window gets the focus.
      await r.open(`/edit?doc=${encodeURIComponent(sample.req)}`);
      await page.eval(`window.dispatchEvent(new Event('blur')); window.dispatchEvent(new Event('focus'))`);
      await sleep(800);
      process.stdout.write(`${scene.id}: `);
      await scene.run(r, sample);
      await r.hold(1800);
      if (page.errors.length) throw new Error(`errors in the page: ${page.errors.join('; ')}`);
      const gif = encodeGif(r.frames, W, H);
      fs.writeFileSync(path.join(OUT, `${scene.id}.gif`), gif);
      const poster = r.frames[scene.poster ?? r.frames.length - 1];
      for (const d of posterDirs(scene.id)) fs.writeFileSync(path.join(d, 'object.png'), encodePng({ width: W, height: H, rgba: poster.rgba }));
      console.log(`${r.frames.length} frames, ${(gif.length / 1024).toFixed(0)} KiB`);
    }
  } finally {
    await page?.close();
    app?.kill();
    await sleep(300);
    fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
    fs.rmSync(cfg, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
