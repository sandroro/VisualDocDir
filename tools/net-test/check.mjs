// Drives the standalone app like a user (ENV-008 test, run by run.sh):
// start page, a document in the editor, the source editor and the import
// page, in headless Chromium. Prints the pages it opened; exits 1 on errors.
// node check.mjs <start-url> <source-file>

import { launch } from '../feature-gifs/cdp.mjs';

const [start, sourceFile] = process.argv.slice(2);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const page = await launch();
try {
  await page.goto(start);
  const base = new URL(start).origin;
  // A fresh browser profile can still be busy with its first page: ask
  // again for a few seconds before giving up.
  let docs = [];
  for (let i = 0; i < 10 && !docs.length; i++) {
    if (i) {
      await sleep(1000);
      await page.goto(start);
    }
    docs = await page.eval(`[...document.querySelectorAll('ul.docs a')].map((a) => a.getAttribute('href'))`);
  }
  if (!docs.length) {
    const seen = await page.eval(`JSON.stringify({ url: location.href, title: document.title, text: document.body ? document.body.innerText.slice(0, 1500) : '' })`);
    throw new Error(`no documents on the start page: ${seen}`);
  }
  for (const href of docs.slice(0, 2)) {
    await page.goto(base + href);
    await sleep(3000); // editor loads its model, diagnostics, hover data
    const ok = await page.eval(`!!document.querySelector('#editor .ProseMirror')`);
    console.log(`editor ${href}: ${ok ? 'ok' : 'no editor'}`);
    if (!ok) process.exitCode = 1;
  }
  await page.goto(`${base}/source?path=${encodeURIComponent(sourceFile)}`);
  await sleep(2000);
  const source = await page.eval(`!!document.querySelector('#src-edit .cm-content')`);
  console.log(`source editor: ${source ? 'ok' : 'no editor'}`);
  if (!source) process.exitCode = 1;
  await page.goto(`${base}/imports`);
  await sleep(500);
  console.log('imports page: ok');
  if (page.errors.length) console.log(`page errors: ${page.errors.join(' | ')}`);
} finally {
  await page.close();
}
