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
// linux-x64, win32-x64), --pre-release, --out <file>. The options are built
// in vsixoptions.mjs (tested in test/package.test.mjs).
// dd:urn:uuid:f70380de-c6bf-4139-a0f1-747c6440a2e0?rel=implement
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

import { vsixOptions } from './vsixoptions.mjs';

const require = createRequire(import.meta.url);
const { createVSIX } = require('@vscode/vsce');

const dir = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const manifest = require(path.join(dir, 'package.json'));

await createVSIX(vsixOptions(process.argv.slice(2), manifest, dir));
