// Pure helpers of the link search in source code (TRC-006), without `vscode`
// so they are unit-testable. Same rules as editors/vim/nvim/visualdocdir.lua.
// dd:urn:uuid:45809673-dc72-43b6-a0ba-791033bf8438?rel=implement

/** Characters before a link that end a word (like the server's token rule). */
const BOUNDARY = /[\s([<"'`]/;

/** Whether the text before the cursor ends with a link start `dd:`. */
export function endsWithLinkStart(before: string): boolean {
  if (!before.endsWith('dd:')) return false;
  const prev = before.slice(0, -3);
  return prev === '' || BOUNDARY.test(prev.slice(-1));
}

/** Text to insert before the cursor so that a link starts there. */
export function linkStartFor(before: string): string {
  return before === '' || BOUNDARY.test(before.slice(-1)) ? 'dd:' : ' dd:';
}

/**
 * Link text from the server's completion text (`dd:<urn>?rel=${1:implement}`)
 * with relation `rel` ('' drops `?rel=`). Null if it is no `dd:urn:` link.
 */
export function linkText(newText: string, rel: string): string | null {
  const plain = newText.replace(/\$\{\d+:([^}]*)\}/g, '$1').replace(/\$\d+/g, '');
  if (!plain.startsWith('dd:urn:')) return null;
  const base = plain.replace(/\?rel=\S*$/, '');
  return rel ? `${base}?rel=${rel}` : base;
}

/** Whether `rel` is usable as a relation (letters, digits, `-`, `_`). */
export function validRel(rel: string): boolean {
  return /^[\w-]*$/.test(rel);
}

/**
 * Detail line of a link target from the server's hover text (`describe`):
 * element kind and text snippet, e.g. `Anforderung · Das System muss …`.
 */
export function itemDetail(markdown: string): string {
  const paras = markdown.split(/\n\s*\n/).map((p) => p.trim());
  const kind = (paras[1] ?? '').split(' · ')[0].trim();
  const quote = paras.find((p) => p.startsWith('> '));
  const snippet = quote ? quote.slice(2).replace(/\\([\\`*_{}[\]()#+\-.!|<>~])/g, '$1').replace(/\s+/g, ' ').trim() : '';
  return [kind.startsWith('`') ? '' : kind, snippet].filter(Boolean).join(' · ');
}
