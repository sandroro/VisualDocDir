// Languages of the source editor (PLT-007): CodeMirror's modes by file name,
// small own modes for what it does not know (relations.list, PlantUML,
// Mermaid, Graphviz, Nix, RelaxNG compact).

import { json } from '@codemirror/lang-json';
import { markdown, markdownLanguage } from '@codemirror/lang-markdown';
import { yaml } from '@codemirror/lang-yaml';
import { HighlightStyle, StreamLanguage, StreamParser } from '@codemirror/language';
import { c, cpp, csharp, dart, java, kotlin, scala } from '@codemirror/legacy-modes/mode/clike';
import { go } from '@codemirror/legacy-modes/mode/go';
import { javascript, typescript } from '@codemirror/legacy-modes/mode/javascript';
import { perl } from '@codemirror/legacy-modes/mode/perl';
import { powerShell } from '@codemirror/legacy-modes/mode/powershell';
import { python } from '@codemirror/legacy-modes/mode/python';
import { r } from '@codemirror/legacy-modes/mode/r';
import { ruby } from '@codemirror/legacy-modes/mode/ruby';
import { rust } from '@codemirror/legacy-modes/mode/rust';
import { shell } from '@codemirror/legacy-modes/mode/shell';
import { simpleMode } from '@codemirror/legacy-modes/mode/simple-mode';
import { swift } from '@codemirror/legacy-modes/mode/swift';
import { toml } from '@codemirror/legacy-modes/mode/toml';
import { html, xml } from '@codemirror/legacy-modes/mode/xml';
import type { Extension } from '@codemirror/state';
import { tags } from '@lezer/highlight';

const words = (s: string, flags = '') => new RegExp(`(?:${s.trim().split(/\s+/).join('|')})\\b`, flags);
const STRING = { regex: /"(?:[^"\\]|\\.)*"?/, token: 'string' };
/** A whole word that is no keyword (so that `endpoint` does not match `end`). */
const WORD = { regex: /[\w$]+/, token: null };

const relations = simpleMode({
  start: [
    { regex: /\s*#.*/, sol: true, token: 'comment' },
    { regex: /([?&]rel=)([\w:-]+)/, token: [null, 'keyword'] as any },
  ],
  languageData: { commentTokens: { line: '#' } },
});

const plantuml = simpleMode({
  start: [
    { regex: /\s*'.*/, sol: true, token: 'comment' },
    { regex: /\/'/, token: 'comment', next: 'comment' },
    STRING,
    { regex: /@(?:start|end)\w+/, token: 'keyword' },
    { regex: /!\w+/, token: 'keyword' },
    {
      regex: words(
        `actor as participant boundary control entity database collections queue class interface abstract enum package namespace node
         component rectangle frame folder cloud usecase note end over of left right top bottom if then elseif else endif endwhile while
         repeat fork again start stop title skinparam legend endlegend header footer return activate deactivate alt opt loop group`,
        'i',
      ),
      token: 'keyword',
    },
    { regex: /<?[-.=]+(?:\[[^\]]*\])?[-.=]*>|<[-.=]+/, token: 'operator' },
    WORD,
  ],
  comment: [
    { regex: /.*?'\//, token: 'comment', next: 'start' },
    { regex: /.*/, token: 'comment' },
  ],
  languageData: { commentTokens: { line: "'" } },
});

const dot = simpleMode({
  start: [
    { regex: /\/\/.*/, token: 'comment' },
    { regex: /\s*#.*/, sol: true, token: 'comment' },
    { regex: /\/\*/, token: 'comment', next: 'comment' },
    STRING,
    { regex: words('digraph graph subgraph node edge strict', 'i'), token: 'keyword' },
    { regex: /->|--/, token: 'operator' },
    WORD,
  ],
  comment: [
    { regex: /.*?\*\//, token: 'comment', next: 'start' },
    { regex: /.*/, token: 'comment' },
  ],
  languageData: { commentTokens: { line: '//', block: { open: '/*', close: '*/' } } },
});

const nix = simpleMode({
  start: [
    { regex: /#.*/, token: 'comment' },
    { regex: /\/\*/, token: 'comment', next: 'comment' },
    { regex: /''/, token: 'string', next: 'text' },
    { regex: /"/, token: 'string', next: 'string' },
    { regex: words('if then else let in inherit with rec assert or import true false null'), token: 'keyword' },
    { regex: /\d+(?:\.\d+)?\b/, token: 'number' },
    { regex: /[A-Za-z_][\w'-]*(?=(?:\.[\w'-]+)*\s*=(?!=))/, token: 'propertyName' },
    { regex: /[A-Za-z_][\w'-]*/, token: null },
  ],
  comment: [
    { regex: /.*?\*\//, token: 'comment', next: 'start' },
    { regex: /.*/, token: 'comment' },
  ],
  string: [
    { regex: /(?:[^"\\]|\\.)*"/, token: 'string', next: 'start' },
    { regex: /.+/, token: 'string' },
  ],
  text: [
    { regex: /(?:[^']|'(?!')|''(?:[$']|\\.))*''(?![$'\\])/, token: 'string', next: 'start' },
    { regex: /.+/, token: 'string' },
  ],
  languageData: { commentTokens: { line: '#' } },
});

const rnc = simpleMode({
  start: [
    { regex: /#.*/, token: 'comment' },
    STRING,
    {
      regex: words('attribute datatypes default div element empty external grammar include inherit list mixed namespace notAllowed parent start string text token'),
      token: 'keyword',
    },
    { regex: /[\w.:-]+/, token: null },
  ],
  languageData: { commentTokens: { line: '#' } },
});

const mermaid = simpleMode({
  start: [
    { regex: /\s*%%.*/, sol: true, token: 'comment' },
    STRING,
    {
      regex: words(
        `flowchart graph subgraph end direction sequenceDiagram participant actor activate deactivate note over loop alt else opt par and
         critical option break rect autonumber classDiagram class namespace stateDiagram state erDiagram gantt title section dateFormat
         axisFormat pie journey mindmap timeline gitGraph commit branch checkout merge quadrantChart requirementDiagram classDef style
         linkStyle click`,
      ),
      token: 'keyword',
    },
    { regex: /<?[-.=]{2,}[>ox)]{0,2}|->>?/, token: 'operator' },
    WORD,
  ],
  languageData: { commentTokens: { line: '%%' } },
});

const MODES: [RegExp, StreamParser<any>][] = [
  [/^(relations|class)\.list$/, relations],
  [/\.(plantuml|puml|pu|iuml)$/, plantuml],
  [/\.(dot|gv)$/, dot],
  [/\.(mermaid|mmd)$/, mermaid],
  [/\.nix$/, nix],
  [/\.rnc$/, rnc],
  [/\.(xml|svg|rng|xsl|xslt)$/, xml],
  [/\.x?html$/, html],
  [/\.(sh|bash|do)$/, shell],
  [/\.py$/, python],
  [/\.toml$/, toml],
  [/\.rb$/, ruby],
  [/\.pl$/, perl],
  [/\.r$/, r],
  [/\.ps1$/, powerShell],
  [/\.rs$/, rust],
  [/\.(ts|tsx)$/, typescript],
  [/\.(js|mjs|cjs|jsx)$/, javascript],
  [/\.c$/, c],
  [/\.(h|cpp|hpp|cc)$/, cpp],
  [/\.cs$/, csharp],
  [/\.java$/, java],
  [/\.kt$/, kotlin],
  [/\.scala$/, scala],
  [/\.dart$/, dart],
  [/\.go$/, go],
  [/\.swift$/, swift],
];

/** Language support for a file; empty for plain text. */
export function languageFor(file: string): Extension {
  const name = file.toLowerCase();
  // Plain input as in the other files: a pasted URL stays a URL, no tag completion.
  if (/\.(md|markdown)$/.test(name)) return markdown({ base: markdownLanguage, pasteURLAsLink: false, completeHTMLTags: false });
  if (/\.ya?ml$/.test(name)) return yaml();
  if (/\.json$/.test(name)) return json();
  const mode = MODES.find(([re]) => re.test(name));
  return mode ? StreamLanguage.define(mode[1]) : [];
}

/** Indentation the Tab key inserts: that of the file, else by language. */
export function indentFor(file: string, text: string): string {
  if (/^\t/m.test(text)) return '\t';
  return /\.(ya?ml|md|markdown|nix|json)$/i.test(file) ? '  ' : '    ';
}

/** Classes of the page's style sheet (light and dark colours, `SOURCE_CSS`). */
export const highlight = HighlightStyle.define([
  { tag: [tags.keyword, tags.atom, tags.bool, tags.null, tags.number, tags.processingInstruction, tags.meta], class: 't-kw' },
  { tag: [tags.string, tags.special(tags.string), tags.monospace, tags.regexp], class: 't-str' },
  { tag: tags.comment, class: 't-com' },
  { tag: [tags.propertyName, tags.definition(tags.propertyName), tags.tagName, tags.attributeName, tags.operator, tags.typeName], class: 't-key' },
  { tag: [tags.link, tags.url], class: 't-link' },
  { tag: tags.heading, class: 't-head' },
  { tag: tags.emphasis, class: 't-em' },
  { tag: tags.strong, class: 't-strong' },
  { tag: tags.strikethrough, class: 't-strike' },
]);
