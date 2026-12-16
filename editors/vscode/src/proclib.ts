// Offline rules for external programs (ENV-006), without `vscode` so that
// they are unit-testable; the same rules as vdd-core `proc.rs`. proc.ts
// applies them to every program the extension starts (ENV-005).
// dd:urn:uuid:b851028e-b685-4e83-bb0e-826b25333da8?rel=implement

/** Whether an environment variable configures a proxy (`HTTPS_PROXY`, `npm_config_https_proxy`, `NO_PROXY` …). */
export function isProxyVar(name: string): boolean {
  return name.toUpperCase().endsWith('PROXY');
}

/** Programs whose only purpose is network access. */
const NETWORK_TOOLS = ['curl', 'wget', 'ssh', 'scp', 'sftp', 'rsync', 'ftp', 'nc', 'ncat', 'telnet', 'nix-channel', 'nix-prefetch-url'];

/** Git commands that contact a remote repository. */
const GIT_REMOTE = ['fetch', 'pull', 'push', 'clone', 'ls-remote', 'fetch-pack', 'send-pack', 'http-fetch', 'http-push', 'lfs', 'svn', 'p4', 'maintenance'];

/** Docker commands that stay on this machine (`run`/`create` checked separately). */
const DOCKER_LOCAL = ['run', 'create', 'kill', 'rm', 'volume', 'info', 'version', 'ps', 'inspect', 'wait', 'logs', 'cp', 'start', 'stop', 'exec', 'images', 'container'];

/**
 * Whether a program may need the network: `network` is refused offline;
 * `import` is a DocDir import the user started – it runs as given, also
 * offline, and outside the network isolation (ENV-006, as in proc.rs).
 */
export type Net = 'local' | 'network' | 'import';

/** A command refused by the offline mode. */
export class OfflineError extends Error {
  constructor(reason: string) {
    super(`offline mode: ${reason}`);
    this.name = 'OfflineError';
  }
}

/** Name of a program without directory and `.exe`, lower case. */
export function programName(program: string): string {
  const name = program.split(/[\\/]/).pop()!.toLowerCase();
  return name.endsWith('.exe') ? name.slice(0, -4) : name;
}

/** Index of the subcommand after global options with a separate value. */
function subcommand(args: string[], withValue: string[]): number {
  for (let i = 0; i < args.length; ) {
    if (withValue.includes(args[i])) i += 2;
    else if (args[i].startsWith('-')) i += 1;
    else return i;
  }
  return -1;
}

function gitRules(args: string[]): void {
  const i = subcommand(args, ['-C', '-c', '--git-dir', '--work-tree', '--namespace', '--config-env', '--super-prefix']);
  if (i < 0) return;
  const sub = args[i];
  const next = args[i + 1] ?? '';
  const remote =
    sub === 'remote'
      ? ['update', 'prune', 'show', 'set-head'].includes(next)
      : sub === 'submodule'
        ? ['update', 'add', 'foreach'].includes(next)
        : sub === 'archive'
          ? args.slice(i).some((a) => a.startsWith('--remote'))
          : GIT_REMOTE.includes(sub);
  if (remote) throw new OfflineError(`git ${sub} contacts a remote repository`);
}

function dockerRules(name: string, args: string[], dockerHost: string | undefined): string[] {
  if (args.some((a) => a === '-H' || a.startsWith('--host') || a === '--context' || a.startsWith('--context='))) {
    throw new OfflineError(`${name}: other Docker daemons are not allowed`);
  }
  if (dockerHost && !/^(unix|npipe):\/\/|^tcp:\/\/(localhost|127\.0\.0\.1|\[::1\])/.test(dockerHost)) {
    throw new OfflineError(`${name}: DOCKER_HOST ${dockerHost} is not on this machine`);
  }
  const i = subcommand(args, ['--config', '-l', '--log-level', '--tlscacert', '--tlscert', '--tlskey']);
  if (i < 0) return args;
  const sub = args[i];
  const next = args[i + 1] ?? '';
  if (!DOCKER_LOCAL.includes(sub) && !(sub === 'image' && ['inspect', 'ls', 'rm'].includes(next))) {
    throw new OfflineError(`${name} ${sub} may use the network`);
  }
  if (sub !== 'run' && sub !== 'create') return args;
  const opts = args.slice(i + 1);
  const valueOf = (names: string[]): string | undefined => {
    for (let k = 0; k < opts.length; k++) {
      for (const n of names) {
        if (opts[k] === n) return opts[k + 1] ?? '';
        if (opts[k].startsWith(`${n}=`)) return opts[k].slice(n.length + 1);
      }
    }
    return undefined;
  };
  const add: string[] = [];
  const network = valueOf(['--network', '--net']);
  if (network === undefined) add.push('--network', 'none');
  else if (network !== 'none') throw new OfflineError(`${name} ${sub} --network ${network}`);
  const pull = valueOf(['--pull']);
  if (pull === undefined) add.push('--pull', 'never');
  else if (pull !== 'never') throw new OfflineError(`${name} ${sub} --pull ${pull}`);
  return [...args.slice(0, i + 1), ...add, ...args.slice(i + 1)];
}

/**
 * The offline rules: the arguments to run with (Docker and Nix get their
 * offline options); throws OfflineError if the command is refused. Without
 * the offline mode every command runs as given.
 */
export function check(program: string, args: string[], net: Net, offline: boolean, dockerHost?: string): string[] {
  if (!offline || net === 'import') return args;
  const name = programName(program);
  if (net === 'network') throw new OfflineError(`${name} needs the network`);
  if (NETWORK_TOOLS.includes(name)) throw new OfflineError(`${name} is a network tool`);
  switch (name) {
    case 'git':
      gitRules(args);
      return args;
    case 'docker':
    case 'podman':
    case 'nerdctl':
      return dockerRules(name, args, dockerHost);
    case 'nix':
      // No substituters, no remote builders, no downloads.
      return ['--offline', '--option', 'substituters', '', '--option', 'builders', '', ...args];
    default:
      return args;
  }
}

/** Environment of a program in the offline mode: no proxies, Git only local. */
export function offlineEnv(env: Record<string, string | undefined>): Record<string, string | undefined> {
  const out: Record<string, string | undefined> = { ...env };
  for (const k of Object.keys(out)) if (isProxyVar(k)) delete out[k];
  out.GIT_ALLOW_PROTOCOL = 'file';
  out.GIT_TERMINAL_PROMPT = '0';
  return out;
}

/** Whether `target` is a URL (other than `file:`) rather than a file path. */
export function isUrl(target: string): boolean {
  const m = /^([A-Za-z][A-Za-z0-9+.-]+):/.exec(target);
  return !!m && m[1].toLowerCase() !== 'file';
}
