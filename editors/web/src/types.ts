// Types of the document model (vdd-core `document.rs`) and host messages.

export type FragmentNumber =
  | { kind: 'section'; number: string }
  | { kind: 'prelim' }
  | { kind: 'figure'; number: number }
  | { kind: 'table'; number: number };

export interface Pos {
  line: number;
  col_utf16: number;
  byte: number;
}

export interface DocLink {
  kind: 'text' | 'relation' | 'reference' | 'implicit';
  file: string;
  start: Pos;
  end: Pos;
  raw: string;
  label: string | null;
  rel: string | null;
  targetUrn: string;
  resolved: boolean;
  targetName: string | null;
  targetLabel: string | null;
  targetKind: string | null;
}

export type Content =
  | { kind: 'markdown' | 'html' | 'csv' | 'csv-row' | 'list-item' | 'reference' | 'jira' | 'generated' | 'missing' }
  | { kind: 'object'; ext: string };

export interface DocFragment {
  urn: string | null;
  dir: string;
  relPath: string;
  depth: number;
  alias: string;
  aliasPath: string;
  kind: string;
  name: string;
  number: FragmentNumber | null;
  content: Content;
  contentFile: string | null;
  source: string | null;
  objectPath: string | null;
  /** Source of diagram objects. */
  objectSource: string | null;
  /** Set by the host: URI under which the webview can load the object. */
  objectUri?: string;
  itemType: string | null;
  classes: string[];
  meta: Record<string, unknown>;
  links: DocLink[];
  incoming: number;
  /** Sources of links pointing to this fragment. */
  incomingLinks: {
    kind: 'text' | 'relation' | 'reference' | 'implicit';
    rel: string | null;
    fromUrn: string | null;
    fromName: string;
    fromAliasPath: string;
    fromDir: string;
    file: string;
    line: number;
    sameArticle: boolean;
    /** Kind, meta data type and document of the source (REF-012). */
    fromKind: string;
    fromType: string | null;
    fromDocument: string | null;
    /** Views of the source; empty = all views. */
    fromViews: string[];
  }[];
  generated: boolean;
  /** Views of the fragment; empty = all views (EDT-014). */
  views: string[];
  /** Comments and build annotations (EDT-011). */
  annotations: DocAnnotation[];
  /** Included content of a reference fragment (REF-007). */
  reference: DocReference | null;
  /** Expected content of DocDir placeholders (EDT-010). */
  placeholders: { kind: string; rows: string[][] }[];
  /** `fragment.yaml` the fragment is defined in (STR-009); read only. */
  yamlSource: string | null;
  /** Source code comments linking to the fragment (TRC-006). */
  codeRefs: { path: string; line: number; rel: string | null; text: string }[];
  /** Relations per type at the element (TRC-007). */
  relationCounts: { rel: string; incoming: number; outgoing: number }[];
  /** Source of imported content (Jira issue, IMP-004). */
  origin: string | null;
  /** Tables DocDir refuses or reads differently (CHK-004). */
  textProblems?: { code: string; severity: 'error' | 'warning' | 'info'; message: string }[];
  /** Whether `vdd/planRepairText` can repair some of them. */
  textRepair?: boolean;
  /** Hints that can be switched off (CHK-007). */
  suggestions?: { code: string; message: string; fix: boolean }[];
  /** The DocDir of the document may not draw this diagram (CHK-005). */
  docdirProblem?: { severity: 'error' | 'warning' | 'info'; message: string } | null;
  /** Part of an imported WorkingDir: read only (IMP-004). */
  imported: boolean;
}

export interface DocAnnotation {
  dirName: string;
  dir: string;
  itemLevel: boolean;
  file: string | null;
  text: string;
  severity: string | null;
  /** Missing in comments without them (older ones, build annotations). */
  author?: string | null;
  /** Day or UTC time (`2026-12-24T09:14:40Z`). */
  date?: string | null;
}

export interface DocReference {
  targetUrn: string;
  resolved: boolean;
  targetName: string | null;
  targetDir: string | null;
  targetFile: string | null;
  text: string | null;
  view: string | null;
}

/** Git state of fragments relative to HEAD (COL-002). */
export interface GitStatus {
  /** Fragment directory → `new` or `modified`. */
  fragments: Record<string, 'new' | 'modified'>;
  /** Deleted fragment directories (relative to the document). */
  deleted: string[];
}

export interface DocumentModel {
  urn: string | null;
  alias: string;
  name: string;
  dir: string;
  fragments: DocFragment[];
  /** In a collection whose flake.nix does not list it: not buildable (STR-017). */
  unregistered?: boolean;
  /** Object formats of DocDir (NFR-010). */
  objectTypes?: ObjectType[];
  /** Diagram formats the DocDir of the document does not draw: extension → reason (CHK-005). */
  docdirLacks?: Record<string, string>;
}

/** Format of `object.<ext>`, from `vdd_core::objects`. */
export interface ObjectType {
  ext: string;
  name: string;
  class: 'image' | 'diagram';
  /** File extensions to pick (`jpeg`, `jpg`). */
  files: string[];
  /** Languages of code blocks (`dot`, `graphviz`). */
  languages: string[];
  mime: string;
  template: string;
  /** First DocDir that draws it; null: every supported one (CHK-005). */
  since?: string | null;
}

/** Messages from the host to the editor. */
export type HostMessage =
  | { type: 'load'; model: DocumentModel; lang: string; keybindings?: Record<string, string>; /** Stored layout of the areas (EDT-024). */ layout?: unknown; /** Stored display of the comparison (COL-004). */ compare?: unknown }
  /** Own shortcuts changed (EDT-019, setting visualdocdir.editor.keybindings). */
  | { type: 'keybindings'; map: Record<string, string> }
  | { type: 'update'; model: DocumentModel; focus?: string }
  | { type: 'response'; id: number; result?: unknown; error?: string }
  | { type: 'flush' }
  | { type: 'gitStatus'; status: GitStatus }
  /** State of a DocDir build of this document (PRV-002). */
  | { type: 'buildState'; state: 'running' | 'finished' | 'failed' | 'cancelled'; what: string }
  /** Rendered objects of the last HTML build by URN (EDT-008); `outdated`: sources changed since. */
  | { type: 'buildOutput'; available: boolean; time: string | number | null; objects: Record<string, string>; outdated?: string[] }
  /** Errors and annotations of the last build by URN (CHK-002). */
  | { type: 'buildMessages'; messages: Record<string, { message: string; severity: string }[]> }
  /** A web link was not opened in the offline mode (ENV-006). */
  | { type: 'offlineLink'; url: string }
  /** Scroll to a fragment, e.g. after opening from another document. */
  | { type: 'focus'; dir: string };

/** Messages from the editor to the host. */
export type EditorMessage =
  | { type: 'ready' }
  | { type: 'save'; dir: string; file: string; text: string }
  | { type: 'openFile'; dir: string; file: string; line?: number }
  | { type: 'openUrn'; urn: string }
  | { type: 'openOrigin'; url: string }
  /** Open the visual editor of another document at this fragment. */
  | { type: 'openFragment'; dir: string }
  | { type: 'rpc'; id: number; method: string; params: unknown }
  | { type: 'execute'; id: number; plan: unknown }
  | { type: 'pickImage'; id: number; extensions: string[] }
  | { type: 'undo'; id: number }
  /** Git history of a fragment (LIN-005). */
  | { type: 'history'; id: number; dir: string }
  /** Saves an exported HTML preview (PRV-001). */
  | { type: 'saveHtml'; id: number; name: string; html: string }
  /** Runs the DocDir build of the document (PRV-002). */
  | { type: 'build'; stage: string }
  /** Shows the DocDir HTML export, at fragment `urn` (EDT-015). */
  | { type: 'showDocDir'; urn: string | null }
  /** Opens the setting of the shortcuts (EDT-019). */
  | { type: 'customizeKeys' }
  /** Stores the layout of the areas per user (EDT-024). */
  | { type: 'layout'; layout: unknown }
  /** Stores the display of the comparison per user (COL-004). */
  | { type: 'compareView'; view: unknown };

export interface Host {
  post(msg: EditorMessage): void;
  onMessage(cb: (msg: HostMessage) => void): void;
}
