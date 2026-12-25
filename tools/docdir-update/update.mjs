// Raises DocDir (fork sandroro/DocDir) to its newest release, everywhere at
// once (NFR-009). Used by .github/workflows/docdir-update.yml in two jobs:
//
//   node update.mjs prepare <dir>   finds and checks the release, changes the
//                                   files, writes <dir>/update.{json,patch};
//                                   needs Nix, no write access
//   node update.mjs verify <dir>    checks release and patch again and applies
//                                   the patch to the index only
//   node update.mjs body <dir>      text of the pull request, after the commit
//
// No step runs code of the new DocDir: its files are read with git, Nix only
// reads the inputs of its flake.
// SKIP_WAIT=true: without the waiting period.
//
// dd:urn:uuid:620016cf-c942-4d23-8e1c-000f010b8cc7?rel=implement
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { isDeepStrictEqual } from 'node:util';

export const REPO = 'sandroro/DocDir';
export const WAIT_DAYS = 3;
const CLONE_URL = `https://github.com/${REPO}.git`;
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

const ACTION = '.github/actions/docdir/action.yml';
const LOCK = 'flake.lock';
const COLLECTION_LOCK = 'crates/vdd-core/src/collection.flake.lock';
const CHANGELOG = 'CHANGELOG.md';
/** Versions and commits of all releases, for the check of the version (CHK-005). */
const RELEASES = 'crates/vdd-core/src/docdir-releases.txt';
const SUBMODULE = 'external/DocDir';
/** Files that name version, commit or image; nothing else may change in them. */
export const PINS = [
  ACTION,
  'flake.nix',
  'crates/vdd-core/src/lib.rs',
  'editors/vscode/src/imagelib.ts',
  'doc/VDDMan/78_Offln/10_Txt/text.md',
  'doc/VDDManApp/40_Bauen/10_Txt/text.md',
  'crates/vdd-app/README.md',
  'editors/vscode/README.md',
  'doc/VDDReq/20_Anlys/00_Intr/text.md',
  'schemas/docdir/README.md',
  'editors/web/docdir/README.md',
  'tools/AGENT.md',
  'tools/offline/README.md',
];
const SCHEMAS = ['bib', 'glo', 'kdm'].map((n) => `${n}.meta.item.rnc`);
/** Stylesheet of the HTML export, used by the preview (PRV-001). */
const STYLE = 'editors/web/docdir/style.css';

const COMMIT = /^[0-9a-f]{40}$/;
const VERSION = /^\d{1,4}\.\d{1,4}\.\d{1,4}$/;
const DIGEST = /^sha256:[0-9a-f]{64}$/;

function run(cmd, args, opts = {}) {
  return execFileSync(cmd, args, { cwd: root, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024, stdio: ['ignore', 'pipe', 'inherit'], ...opts });
}
const git = (...args) => run('git', args);
const read = (f) => fs.readFileSync(path.join(root, f), 'utf8');

function need(ok, message) {
  if (!ok) throw new Error(message);
}

export function compareVersions(a, b) {
  const [x, y] = [a, b].map((v) => v.split('.').map(Number));
  for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] - y[i];
  return 0;
}

/** Highest `vX.Y.Z` of `git ls-remote --tags`; other tags are ignored. */
export function newestTag(lsRemote) {
  const tags = new Map();
  for (const line of lsRemote.split('\n')) {
    const m = /^([0-9a-f]{40})\trefs\/tags\/v(\d{1,4}\.\d{1,4}\.\d{1,4})(\^\{\})?$/.exec(line);
    // the peeled line (^{}) names the commit of an annotated tag
    if (m && (m[3] || !tags.has(m[2]))) tags.set(m[2], m[1]);
  }
  const version = [...tags.keys()].sort(compareVersions).pop();
  return version && { version, commit: tags.get(version) };
}

export function currentPin(action) {
  const m = new RegExp(`uses: ${REPO}@([0-9a-f]{40}) # v(\\S+)\\n[^]*image: ghcr\\.io/${REPO.toLowerCase()}@(sha256:[0-9a-f]{64})\\n`).exec(action);
  need(m && VERSION.test(m[2]), `${ACTION}: no pinned DocDir found`);
  return { commit: m[1], version: m[2], digest: m[3] };
}

/**
 * The successful run that published the image of the tag, oldest first: started
 * by the push of the tag or, since v1.2.0, by the workflow `release` of the fork
 * (workflow_dispatch). A branch could have the name of the tag; that the image
 * comes from the tag proves the attestation (`--source-ref refs/tags/…`).
 */
export function imageRun(runs, version, commit) {
  return runs
    .filter((r) => ['push', 'workflow_dispatch'].includes(r.event) && r.head_branch === `v${version}` && r.head_sha === commit && r.conclusion === 'success' && r.head_repository?.full_name === REPO)
    .sort((a, b) => a.updated_at.localeCompare(b.updated_at))[0];
}

async function imageDigest(commit) {
  const name = REPO.toLowerCase();
  const get = async (url, headers) => {
    const r = await fetch(url, { headers, signal: AbortSignal.timeout(30000) });
    need(r.ok, `${url}: HTTP ${r.status}`);
    return r;
  };
  const { token } = await (await get(`https://ghcr.io/token?scope=repository:${name}:pull`)).json();
  const accept = ['application/vnd.oci.image.index.v1+json', 'application/vnd.oci.image.manifest.v1+json', 'application/vnd.docker.distribution.manifest.v2+json'].join(', ');
  const r = await get(`https://ghcr.io/v2/${name}/manifests/sha-${commit}`, { authorization: `Bearer ${token}`, accept });
  const digest = r.headers.get('docker-content-digest') ?? '';
  need(DIGEST.test(digest), `no digest for the image sha-${commit}`);
  return digest;
}

/**
 * `gh` arguments: the image must be signed by the workflow `image` of the fork,
 * run for the tag of the release and its commit.
 */
export function attestationArgs(u) {
  return [
    ...['attestation', 'verify', `oci://ghcr.io/${REPO.toLowerCase()}@${u.digest}`, '--repo', REPO],
    ...['--signer-workflow', `${REPO}/.github/workflows/image.yml`, '--source-ref', `refs/tags/v${u.version}`],
    ...['--source-digest', u.commit, '--deny-self-hosted-runners'],
  ];
}

function checkAttestation(u) {
  try {
    run('gh', attestationArgs(u));
  } catch {
    throw new Error(`v${u.version}: no valid attestation for the image ${u.digest}`);
  }
}

/** Bare clone of the fork: only read with git, nothing of it is executed. */
function fetchDocDir() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'docdir-update-'));
  run('git', ['clone', '--quiet', '--bare', CLONE_URL, dir]);
  return dir;
}

function isAncestor(dir, a, b) {
  try {
    run('git', ['-C', dir, 'merge-base', '--is-ancestor', a, b], { stdio: 'ignore' });
    return true;
  } catch {
    return false;
  }
}

/** The release to update to, or undefined; throws if it looks wrong. */
async function discover(dir) {
  const old = currentPin(read(ACTION));
  const tag = newestTag(run('git', ['ls-remote', '--tags', CLONE_URL]));
  if (!tag || compareVersions(tag.version, old.version) <= 0) {
    need(!tag || tag.version !== old.version || tag.commit === old.commit, `tag v${old.version} was moved to ${tag?.commit}`);
    console.log(`DocDir ${old.version} is the newest release`);
    return undefined;
  }
  need(isAncestor(dir, tag.commit, 'refs/heads/main'), `v${tag.version} (${tag.commit}) is not on main of ${REPO}`);
  need(isAncestor(dir, old.commit, tag.commit), `v${tag.version} does not contain v${old.version}: rewritten history?`);
  const { workflow_runs: runs } = JSON.parse(run('gh', ['api', `repos/${REPO}/actions/workflows/image.yml/runs?head_sha=${tag.commit}&per_page=100`]));
  const published = imageRun(runs, tag.version, tag.commit);
  if (!published) {
    console.log(`v${tag.version}: no image published yet`);
    return undefined;
  }
  // time of the GitHub server, dates of commits and tags can be chosen freely
  const days = (Date.now() - Date.parse(published.updated_at)) / 86400000;
  if (days < WAIT_DAYS && process.env.SKIP_WAIT !== 'true') {
    console.log(`v${tag.version}: published ${days.toFixed(1)} days ago, waiting for ${WAIT_DAYS}`);
    return undefined;
  }
  const u = { version: tag.version, commit: tag.commit, digest: await imageDigest(tag.commit), old };
  checkAttestation(u);
  return u;
}

/** New text of a file of PINS. */
export function raisePins(text, u) {
  return text
    .replaceAll(u.old.commit, u.commit)
    .replaceAll(u.old.digest, u.digest)
    .replaceAll(`# v${u.old.version}\n`, `# v${u.version}\n`)
    .replaceAll(`\`${u.old.commit.slice(0, 7)}\`, Version ${u.old.version}`, `\`${u.commit.slice(0, 7)}\`, Version ${u.version}`)
    .replaceAll(`${u.old.commit.slice(0, 7)} = v${u.old.version}`, `${u.commit.slice(0, 7)} = v${u.version}`)
    .replaceAll(`ghcr.io/${REPO.toLowerCase()}:v${u.old.version}`, `ghcr.io/${REPO.toLowerCase()}:v${u.version}`);
}

export const changelogLine = (u) => `- DocDir ${u.version} (Commit \`${u.commit.slice(0, 7)}\`, ENV-004): Submodule, Flake, neue Collections, Schemas und die Action der CI.\n`;

export function addToChangelog(text, u) {
  const m = /^## Unveröffentlicht\n\n?/m.exec(text);
  // directly after a release there is no such section
  if (!m) return text.replace(/^## /m, () => `## Unveröffentlicht\n\n${changelogLine(u)}\n## `);
  const at = m.index + m[0].length;
  return text.slice(0, at) + changelogLine(u) + text.slice(at);
}

export const addRelease = (text, u) => `${text}${u.version} ${u.commit}\n`;

/** Hash of a directory as in flake.lock (narHash), without Nix. */
export function narHash(dir) {
  const hash = createHash('sha256');
  const str = (s) => {
    const b = Buffer.isBuffer(s) ? s : Buffer.from(s);
    const n = Buffer.alloc(8);
    n.writeBigUInt64LE(BigInt(b.length));
    hash.update(n).update(b).update(Buffer.alloc((8 - (b.length % 8)) % 8));
  };
  const node = (p) => {
    const st = fs.lstatSync(p);
    str('(');
    str('type');
    if (st.isSymbolicLink()) for (const s of ['symlink', 'target', fs.readlinkSync(p)]) str(s);
    else if (st.isDirectory()) {
      str('directory');
      const names = fs.readdirSync(p).sort((a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)));
      for (const name of names) {
        for (const s of ['entry', '(', 'name', name, 'node']) str(s);
        node(path.join(p, name));
        str(')');
      }
    } else {
      str('regular');
      if (st.mode & 0o100) for (const s of ['executable', '']) str(s);
      str('contents');
      str(fs.readFileSync(p));
    }
    str(')');
  };
  str('nix-archive-1');
  node(dir);
  return `sha256-${hash.digest('base64')}`;
}

/** What flake.lock must say about the commit: hash of its files, its nixpkgs. */
function lockFacts(dir, commit) {
  const tree = fs.mkdtempSync(path.join(os.tmpdir(), 'docdir-tree-'));
  // the same files as in the archive GitHub gives to Nix
  const tar = run('git', ['-C', dir, 'archive', commit], { encoding: 'buffer', maxBuffer: 1024 * 1024 * 1024 });
  run('tar', ['-x', '-C', tree], { input: tar, stdio: ['pipe', 'inherit', 'inherit'] });
  const own = JSON.parse(run('git', ['-C', dir, 'show', `${commit}:flake.lock`])).nodes;
  return { narHash: narHash(tree), nixpkgs: own[own.root.inputs.nixpkgs].locked };
}

/**
 * Checks flake.lock against the old one and the facts of the commit; returns
 * the lock of new collections. Nix trusts narHash more than the commit: with a
 * wrong one it could take other files from a cache.
 */
export function checkLocks(oldText, newText, u, facts) {
  const [before, after] = [oldText, newText].map((t) => JSON.parse(t).nodes);
  const docdir = after.root.inputs.docdir;
  const nixpkgs = after[docdir].inputs.nixpkgs;
  need(JSON.stringify(Object.keys(after[docdir].inputs)) === '["nixpkgs"]' && typeof nixpkgs === 'string' && !after[nixpkgs].inputs, 'DocDir has other inputs than nixpkgs: update by hand');
  const [d, n] = [after[docdir].locked, after[nixpkgs].locked];
  need(d.type === 'github' && `${d.owner}/${d.repo}` === REPO && d.rev === u.commit, 'flake.lock: another DocDir');
  need(n.type === 'github' && `${n.owner}/${n.repo}`.toLowerCase() === 'nixos/nixpkgs' && COMMIT.test(n.rev), "flake.lock: DocDir's nixpkgs is not NixOS/nixpkgs");
  need(d.narHash === facts.narHash, 'flake.lock: narHash does not belong to the commit of DocDir');
  need(isDeepStrictEqual(n, facts.nixpkgs), "flake.lock: nixpkgs is not the one of DocDir's own lock");
  for (const name of new Set([...Object.keys(before), ...Object.keys(after)])) {
    if (name === docdir || name === nixpkgs) continue;
    need(JSON.stringify(before[name]) === JSON.stringify(after[name]), `flake.lock: ${name} changed as well`);
  }
  const lock = {
    nodes: {
      docdir: { inputs: { nixpkgs: 'nixpkgs' }, locked: after[docdir].locked, original: after[docdir].original },
      nixpkgs: { locked: after[nixpkgs].locked, original: after[nixpkgs].original },
      root: { inputs: { docdir: 'docdir', nixpkgs: ['docdir', 'nixpkgs'] } },
    },
    root: 'root',
    version: 7,
  };
  return JSON.stringify(lock, null, 2) + '\n';
}

/** The content every changed file must have; flake.lock is checked separately. */
function expected(dir, u, base) {
  const files = new Map(PINS.map((f) => [f, raisePins(base(f), u)]));
  files.set(CHANGELOG, addToChangelog(base(CHANGELOG), u));
  files.set(RELEASES, addRelease(base(RELEASES), u));
  for (const f of SCHEMAS) files.set(`schemas/docdir/${f}`, run('git', ['-C', dir, 'show', `${u.commit}:pkgs/core/lib/${f}`]));
  files.set(STYLE, run('git', ['-C', dir, 'show', `${u.commit}:pkgs/export-html/style.css`]));
  return files;
}

async function prepare(out) {
  need(git('status', '--porcelain', '--untracked-files=no') === '', 'the working tree has changes');
  const dir = fetchDocDir();
  const u = await discover(dir);
  if (!u) return;
  for (const [f, text] of expected(dir, u, read)) fs.writeFileSync(path.join(root, f), text);
  const before = read(LOCK);
  run('nix', ['--extra-experimental-features', 'nix-command flakes', 'flake', 'lock']);
  fs.writeFileSync(path.join(root, COLLECTION_LOCK), checkLocks(before, read(LOCK), u, lockFacts(dir, u.commit)));
  git('add', '--update');
  git('update-index', '--cacheinfo', `160000,${u.commit},${SUBMODULE}`);
  fs.mkdirSync(out, { recursive: true });
  fs.writeFileSync(path.join(out, 'update.patch'), git('diff', '--cached', '--binary', '--full-index', '--no-ext-diff', '--submodule=short'));
  fs.writeFileSync(path.join(out, 'update.json'), JSON.stringify(u, null, 2) + '\n');
  setOutput(u);
  console.log(`DocDir ${u.old.version} -> ${u.version}`);
}

function setOutput(u) {
  if (process.env.GITHUB_OUTPUT) fs.appendFileSync(process.env.GITHUB_OUTPUT, `version=${u.version}\n`);
}

function load(out) {
  const u = JSON.parse(fs.readFileSync(path.join(out, 'update.json'), 'utf8'));
  for (const p of [u, u.old]) need(VERSION.test(p.version) && COMMIT.test(p.commit) && DIGEST.test(p.digest), 'update.json is not valid');
  return u;
}

/** Changes of the index: path → { modes, status, id }. */
export function parseRaw(raw) {
  const changes = new Map();
  const parts = raw.split('\0');
  for (let i = 0; i + 1 < parts.length; i += 2) {
    const m = /^:(\d+) (\d+) [0-9a-f]+ ([0-9a-f]+) (\w+)$/.exec(parts[i]);
    need(m, `unexpected change: ${parts[i]}`);
    changes.set(parts[i + 1], { from: m[1], to: m[2], id: m[3], status: m[4] });
  }
  return changes;
}

async function verify(out) {
  need(git('diff', '--cached', '--name-only') === '', 'the index has changes');
  const u = load(out);
  const dir = fetchDocDir();
  // the first job decided about the waiting period
  process.env.SKIP_WAIT = 'true';
  const again = await discover(dir);
  need(JSON.stringify(again) === JSON.stringify(u), 'the release changed since it was checked');

  git('apply', '--cached', path.resolve(out, 'update.patch'));
  const files = expected(dir, u, (f) => git('show', `HEAD:${f}`));
  const lock = git('show', `:${LOCK}`);
  files.set(COLLECTION_LOCK, checkLocks(git('show', `HEAD:${LOCK}`), lock, u, lockFacts(dir, u.commit)));
  files.set(LOCK, lock);
  const changes = parseRaw(git('diff', '--cached', '--raw', '-z', '--no-renames', '--no-abbrev'));
  for (const [f, c] of changes) {
    if (f === SUBMODULE) {
      need(c.from === '160000' && c.to === '160000' && c.id === u.commit, `${f}: another commit`);
      continue;
    }
    need(files.has(f) && c.status === 'M' && c.from === '100644' && c.to === '100644', `${f}: must not change`);
  }
  need(changes.has(SUBMODULE), `${SUBMODULE} did not change`);
  for (const [f, text] of files) need(git('show', `:${f}`) === text, `${f}: unexpected content`);
  setOutput(u);
  console.log(`patch to DocDir ${u.version} verified: ${changes.size} files`);
}

function body(out) {
  const u = load(out);
  const schemas = SCHEMAS.filter((f) => git('show', `HEAD~1:schemas/docdir/${f}`) !== git('show', `HEAD:schemas/docdir/${f}`));
  return `## What and why

DocDir ${u.old.version} → **${u.version}** (NFR-009), an allen Stellen gemeinsam.

- Änderungen in DocDir: https://github.com/${REPO}/compare/${u.old.commit}...${u.commit}
- Commit \`${u.commit}\`, liegt auf \`main\` und enthält die bisherige Version
- Image \`${u.digest}\`, Herkunft durch signierten Nachweis von DocDir bestätigt
- Schemas: ${schemas.length ? `geändert (${schemas.join(', ')}). Die Schema-Dokumente unter \`doc/VDDSchema*\` neu erzeugen, siehe doc/AGENT.md.` : 'unverändert'}
- Stylesheet des HTML-Exports (Vorschau): ${git('show', `HEAD~1:${STYLE}`) !== git('show', `HEAD:${STYLE}`) ? 'geändert, Vorschau im Editor ansehen' : 'unverändert'}

Automatisch erzeugt, wird nie automatisch übernommen. Vor dem Merge:

- [ ] Vergleich in DocDir durchgesehen, besonders \`action.yml\`, \`action/\`, \`pkgs/\` und \`flake.lock\`
- [ ] Release stammt von dir oder ist dir bekannt
- [ ] CI ist grün, PDF im Artefakt \`documents\` geprüft
`;
}

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [command, out] = process.argv.slice(2);
  try {
    need(out && ['prepare', 'verify', 'body'].includes(command), 'usage: update.mjs prepare|verify|body <dir>');
    if (command === 'prepare') await prepare(out);
    else if (command === 'verify') await verify(out);
    else process.stdout.write(body(out));
  } catch (e) {
    console.error(`${process.env.GITHUB_ACTIONS ? '::error::' : 'error: '}${e.message}`);
    process.exit(1);
  }
}
