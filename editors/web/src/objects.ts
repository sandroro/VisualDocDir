// Object formats of DocDir (`object.*`). The list comes with the document
// model from `vdd_core::objects`; never name formats here (NFR-010).

import type { ObjectType } from './types';

let types: ObjectType[] = [];
let block: RegExp | null = null;

/** Takes over the formats of a loaded document model. */
export function setObjectTypes(list: ObjectType[] | undefined): void {
  types = list ?? [];
  const languages = types.flatMap((o) => o.languages);
  // ```dot, ``` {.dot …}, ``` {.include .dot …}
  block = languages.length ? new RegExp(`^ {0,3}(?:\`{3,}|~{3,})[ \\t]*(?:\\{[^}\\n]*[.=\\s])?\\.?(?:${languages.join('|')})(?=[\\s}]|$)`, 'i') : null;
}

export function objectTypes(): ObjectType[] {
  return types;
}

export function objectType(ext: string): ObjectType | undefined {
  return types.find((o) => o.ext === ext);
}

export function diagramTypes(): ObjectType[] {
  return types.filter((o) => o.class === 'diagram');
}

/** Whether the browser shows `object.<ext>` as an image (not e.g. PDF). */
export function isPicture(ext: string): boolean {
  return objectType(ext)?.mime.startsWith('image/') ?? false;
}

/** Whether a Markdown block is a code block with a diagram. */
export function isDiagramBlock(markdown: string): boolean {
  return block?.test(markdown) ?? false;
}
