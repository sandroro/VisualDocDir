// The real DocDir rendering (HTML export of the last build) next to the
// visual editor (EDT-015), and the rendered objects of that build for the
// diagram preview (EDT-008). The view loads nothing from outside: its content
// security policy allows only the build directory (ENV-006) – document
// content (raw HTML, imported Jira text) cannot call home.
// dd:urn:uuid:b851028e-b685-4e83-bb0e-826b25333da8?rel=implement

import * as fs from 'fs';
import * as path from 'path';
import * as vscode from 'vscode';

import { flakeDir } from './build';
import { indexHtml } from './buildlog';
import { buildAlias } from './importlib';

export interface HtmlBuild {
  file: string;
  dir: string;
  time: Date;
  anchors: string[];
  objects: Record<string, string>;
}

/**
 * State of the sources a build shows: its start, written by a successful build
 * (`<alias>-<stage>.time`, milliseconds since 1970). Changes during the build are newer. Without the
 * file: time of the result – of Nix's link, files in the store are from 1970.
 */
function buildTime(base: string, file: string): Date {
  const link = path.basename(base) === 'result';
  try {
    const started = Number(fs.readFileSync(`${link ? path.dirname(base) : base}.time`, 'utf8'));
    if (started > 0) return new Date(started);
  } catch {
    // built by an earlier version
  }
  return link ? fs.lstatSync(base).mtime : fs.statSync(file).mtime;
}

/** The HTML export of the last build of a document, if there is one. */
export function htmlBuild(docDir: string, docAlias: string): HtmlBuild | null {
  const alias = buildAlias(docDir, docAlias);
  const root = flakeDir(docDir);
  if (!root) return null;
  for (const stage of ['html', 'html-one']) {
    for (const base of [path.join(root, '.vdd', 'build', `${alias}-${stage}`), path.join(root, '.vdd', 'build', `${alias}-${stage}`, 'result')]) {
      const file = path.join(base, `${alias}.html`);
      if (!fs.existsSync(file)) continue;
      try {
        const { anchors, objects } = indexHtml(file);
        return { file, dir: base, time: buildTime(base, file), anchors, objects };
      } catch {
        return null;
      }
    }
  }
  return null;
}

/** An HTML build result as a view (offline mode: instead of the browser). */
export function showHtmlFile(file: string): void {
  try {
    const { anchors, objects } = indexHtml(file);
    DocDirView.show(path.basename(file, path.extname(file)), { file, dir: path.dirname(file), time: fs.statSync(file).mtime, anchors, objects });
  } catch (e) {
    void vscode.window.showErrorMessage(String(e));
  }
}

/** Content security policy of the view: only the build, nothing from outside. */
export function viewCsp(source: string): string {
  return [
    "default-src 'none'",
    `img-src ${source} data:`,
    `media-src ${source}`,
    `font-src ${source} data:`,
    `style-src ${source} 'unsafe-inline'`,
    `script-src ${source} 'unsafe-inline'`,
    `frame-src ${source}`,
    "connect-src 'none'",
    "form-action 'none'",
  ].join('; ');
}

/** One panel per document with the DocDir HTML export. */
export class DocDirView {
  private static views = new Map<string, DocDirView>();
  private readonly panel: vscode.WebviewPanel;

  private constructor(
    private readonly alias: string,
    private build: HtmlBuild,
  ) {
    const roots = [vscode.Uri.file(build.dir)];
    if (fs.existsSync('/nix/store')) roots.push(vscode.Uri.file('/nix/store'));
    this.panel = vscode.window.createWebviewPanel('visualdocdir.docdirView', `DocDir: ${alias}`, { viewColumn: vscode.ViewColumn.Beside, preserveFocus: true }, {
      enableScripts: true,
      localResourceRoots: roots,
    });
    this.panel.onDidDispose(() => DocDirView.views.delete(alias));
    this.render();
  }

  /** Shows the export of `alias`, scrolled to fragment `urn`. */
  static show(alias: string, build: HtmlBuild, urn?: string): void {
    let v = DocDirView.views.get(alias);
    if (!v) {
      v = new DocDirView(alias, build);
      DocDirView.views.set(alias, v);
    } else if (v.build.file !== build.file || v.build.time.getTime() !== build.time.getTime()) {
      v.build = build;
      v.render();
    }
    v.panel.reveal(vscode.ViewColumn.Beside, true);
    if (urn) void v.panel.webview.postMessage({ type: 'goto', urn });
  }

  /** Reloads open views after a new build. */
  static refresh(alias: string, build: HtmlBuild): void {
    const v = DocDirView.views.get(alias);
    if (!v) return;
    v.build = build;
    v.render();
  }

  private render(): void {
    const w = this.panel.webview;
    const base = w.asWebviewUri(vscode.Uri.file(this.build.dir)).toString() + '/';
    let html = fs.readFileSync(this.build.file, 'utf8');
    // Relative links (styles, scripts, objects) resolve against the build.
    const head = `<meta http-equiv="Content-Security-Policy" content="${viewCsp(w.cspSource)}">
<base href="${base}">
<style>.vdd-goto { outline: 3px solid #e3b341; outline-offset: 2px; transition: outline-color 1.5s; }</style>
<script>
window.addEventListener('message', (e) => {
  if (!e.data || e.data.type !== 'goto') return;
  const el = document.getElementById(e.data.urn);
  if (!el) return;
  el.scrollIntoView({ block: 'start' });
  el.classList.add('vdd-goto');
  setTimeout(() => el.classList.remove('vdd-goto'), 1800);
});
</script>
<!-- DocDir export of ${this.build.time.toISOString()} -->`;
    html = /<head[^>]*>/i.test(html) ? html.replace(/<head[^>]*>/i, (m) => `${m}\n${head}`) : head + html;
    w.html = html;
  }
}
