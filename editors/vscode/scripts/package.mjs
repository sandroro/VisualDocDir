// Packages the extension as VSIX (npm run package / package:store).
//
// Default: relative links in README.md stay relative, so the extension page
// shows the images from the installed extension – also without network
// (air-gapped target network, VSIX from the GitHub release).
//
// --store: links become absolute, pinned to the release tag v<version>
// (https://github.com/sandroro/VisualDocDir/raw/v<version>/editors/vscode/…).
// The VS Code Marketplace and Open VSX show the README from the VSIX, where
// relative links break, and vsce's own guess (…/raw/HEAD/images/…) misses
// the subdirectory editors/vscode.
//
// Further options: --target <platform> (platform-specific VSIX, e.g.
// linux-x64, win32-x64), --pre-release, --out <file>.
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const require = createRequire(import.meta.url);
const { createVSIX } = require('@vscode/vsce');

const dir = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const manifest = require(path.join(dir, 'package.json'));
const args = process.argv.slice(2);

function value(name) {
  const i = args.indexOf(name);
  if (i < 0) return undefined;
  const v = args[i + 1];
  if (!v || v.startsWith('--')) throw new Error(`${name} needs a value`);
  return v;
}

const known = ['--store', '--pre-release', '--target', '--out'];
for (const a of args) {
  if (a.startsWith('--') && !known.includes(a)) throw new Error(`unknown option ${a} (known: ${known.join(', ')})`);
}

const store = args.includes('--store');
const options = {
  cwd: dir,
  skipLicense: true,
  target: value('--target'),
  preRelease: args.includes('--pre-release'),
  packagePath: value('--out'),
};
if (store) {
  const repo = manifest.repository.url.replace(/\.git$/, '');
  const ref = `v${manifest.version}`;
  options.baseContentUrl = `${repo}/blob/${ref}/editors/vscode/`;
  options.baseImagesUrl = `${repo}/raw/${ref}/editors/vscode/`;
} else {
  options.rewriteRelativeLinks = false;
}

await createVSIX(options);
