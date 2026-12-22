// Options for vsce's createVSIX from the arguments of scripts/package.mjs –
// without side effects, so test/package.test.mjs can check them.
// dd:urn:uuid:f70380de-c6bf-4139-a0f1-747c6440a2e0?rel=implement

export const OPTIONS = ['--store', '--pre-release', '--target', '--out'];

export function vsixOptions(args, manifest, cwd) {
  for (const a of args) {
    if (a.startsWith('--') && !OPTIONS.includes(a)) throw new Error(`unknown option ${a} (known: ${OPTIONS.join(', ')})`);
  }
  const value = (name) => {
    const i = args.indexOf(name);
    if (i < 0) return undefined;
    const v = args[i + 1];
    if (!v || v.startsWith('--')) throw new Error(`${name} needs a value`);
    return v;
  };
  const options = {
    cwd,
    skipLicense: true,
    target: value('--target'),
    preRelease: args.includes('--pre-release'),
    packagePath: value('--out'),
  };
  if (args.includes('--store')) {
    // Pinned to the release tag; the extension lives in editors/vscode.
    const repo = manifest.repository.url.replace(/\.git$/, '');
    const ref = `v${manifest.version}`;
    options.baseContentUrl = `${repo}/blob/${ref}/editors/vscode/`;
    options.baseImagesUrl = `${repo}/raw/${ref}/editors/vscode/`;
  } else {
    options.rewriteRelativeLinks = false;
  }
  return options;
}
