// Docker image of DocDir builds (PRV-002, ENV-002), without `vscode` so that it
// is unit-testable; as crates/vdd-app/src/image.rs – change both together.
//
// - An image with Nix (`nixos/nix`, or one of tools/offline/make-image.sh):
//   Nix gets DocDir and the tools from the network or the store volume.
// - DocDir's own image (`ghcr.io/sandroro/docdir`): DocDir, nixpkgs and all
//   tools are in the image, a build needs no network. Its entry point is
//   `docdir`, and a store volume would hide its tools.
// dd:urn:uuid:3ab2b1a6-e2a7-421a-97b0-f5e2bdc8b848?rel=implement

import { flakeImports } from './importlib';

/** DocDir's image of the supported version (ENV-004), as in vdd-core `lib.rs`. */
export const DOCDIR_IMAGE = 'ghcr.io/sandroro/docdir:v1.1.0';
export const DOCDIR_COMMIT = '15770bd50c6582e5e28bd1d0a35ad0d393e83622';
/** Setting: DocDir's image if it is on this machine and fits, else `NIX`. */
export const AUTO = 'auto';
export const NIX = 'nixos/nix';
/** Attribute of the documents; only with it `docdir.toml` can stand in for the flake. */
export const ATTRIBUTE = 'legacyPackages.x86_64-linux.doc.{alias}.{format}';

/** Single-quotes an argument for `sh -c`. */
export function sq(s: string): string {
  return `'${s.replace(/'/g, `'\\''`)}'`;
}

/** Whether `docdir.toml` has a table for the document. */
export function tomlLists(toml: string, alias: string): boolean {
  return toml.split(/\r?\n/).some((line) => {
    const l = line.split('#')[0].trim();
    return l === `[documents.${alias}]` || l === `[documents."${alias}"]`;
  });
}

/**
 * Whether the collection builds with what is in the pinned DocDir image: it
 * locks the same DocDir, and its flake has no inputs beyond DocDir, nixpkgs
 * and imported data – or `docdir.toml` describes the document.
 */
export function fits(lock: string, flake: string, byToml: boolean): boolean {
  let nodes: Record<string, { inputs?: Record<string, unknown>; locked?: { rev?: string } }>;
  let inputs: Record<string, unknown> | undefined;
  try {
    const v = JSON.parse(lock);
    nodes = v.nodes;
    inputs = nodes[v.root].inputs;
  } catch {
    return false;
  }
  const docdir = inputs?.docdir;
  if (!inputs || typeof docdir !== 'string' || nodes[docdir]?.locked?.rev !== DOCDIR_COMMIT) return false;
  const imports = flakeImports(flake).map((i) => i.input);
  return byToml || Object.keys(inputs).every((k) => k === 'docdir' || k === 'nixpkgs' || imports.includes(k));
}

/**
 * Whether an image is DocDir's: by its entry point (`docker image inspect`),
 * for an image that is not on this machine (`undefined`) by its name.
 */
export function isDocdir(image: string, entrypoint: string | undefined): boolean {
  if (entrypoint !== undefined) return entrypoint.includes('docdir-entrypoint');
  return image.split('/').pop()!.split(/[:@]/)[0] === 'docdir';
}

/** Image of a build; `entrypoint` asks Docker for the entry point of a local image. */
export async function choose(setting: string, fitting: boolean, entrypoint: (image: string) => Promise<string | undefined>): Promise<{ image: string; docdir: boolean }> {
  if (setting === '' || setting === AUTO) {
    const e = fitting ? await entrypoint(DOCDIR_IMAGE) : undefined;
    const docdir = e !== undefined && isDocdir(DOCDIR_IMAGE, e);
    return { image: docdir ? DOCDIR_IMAGE : NIX, docdir };
  }
  return { image: setting, docdir: isDocdir(setting, await entrypoint(setting)) };
}

/** Image of the import tools: they need Nix, `tar` and downloads, which DocDir's image does not provide. */
export function forImport(setting: string): string {
  return setting === '' || setting === AUTO || isDocdir(setting, undefined) ? NIX : setting;
}

/** Script lines for DocDir's image: where its DocDir and nixpkgs are. */
export const SETUP = `DOCDIR_FLAKE=$(grep -o "path:/nix/store/[^'\\" ]*" "$(command -v docdir)" | head -n 1)
NIXPKGS=path:$(readlink -f /share/docdir/nixpkgs)
[ -n "$DOCDIR_FLAKE" ] && [ -d /share/docdir/nixpkgs ] || { echo '[VisualDocDir] not a DocDir image'; exit 1; }
export DOCDIR_FLAKE NIXPKGS`;

/**
 * Arguments of `nix build` for a document of `docdir.toml`, as `docdir build`
 * evaluates it, with the outputs of tools/nix/modules/docs.nix.
 */
export function tomlTarget(alias: string, stage: string): string {
  const expr =
    'let docdir = (builtins.getFlake (builtins.getEnv "DOCDIR_FLAKE")).legacyPackages.${builtins.currentSystem}.docdir; ' +
    'config = builtins.fromTOML (builtins.readFile /work/docdir.toml); ' +
    'more = d: d // { outputs = (d.outputs or [ ]) ++ [ "pdf" "html" "html-one" "list" "log-annotations" ]; }; ' +
    `in (docdir.fromConfig { root = /work; config = config // { documents = builtins.mapAttrs (_: more) config.documents; }; }).documents."${alias}"."${stage}"`;
  return `--impure --expr ${sq(expr)}`;
}

/** Overrides for a flake: DocDir and nixpkgs of the image. */
export function flakeOverrides(submodule: boolean): string {
  const docdir = submodule ? 'path:/work/external/DocDir' : '$DOCDIR_FLAKE';
  return ` --override-input docdir "${docdir}" --override-input docdir/nixpkgs "$NIXPKGS"`;
}

/** Whether a build failed because something was not on this machine. */
export function missingOffline(log: string): boolean {
  return ['Could not resolve host', 'unable to download', 'Unable to find image', 'No such image'].some((m) => log.includes(m));
}
