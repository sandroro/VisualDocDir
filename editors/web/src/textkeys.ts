// Keymap for editing text (EDT-019): shortcuts of the action table and fixed
// editing keys; used by the document and by the comparison (COL-004).

import { baseKeymap, chainCommands, toggleMark } from 'prosemirror-commands';
import { redo } from 'prosemirror-history';
import { keymap } from 'prosemirror-keymap';
import { liftListItem, sinkListItem, splitListItem } from 'prosemirror-schema-list';
import type { Command, Plugin } from 'prosemirror-state';

import * as keyTable from './keys';
import { toggleList } from './lists';
import { schema } from './schema';

/** `own`: commands by action id; `save` runs on Mod-s. */
export function textKeymap(own: Record<string, Command>, save: () => void): Plugin {
  const m: Record<string, Command> = {};
  const commands: Record<string, Command> = {
    ...own,
    redo,
    'mark.bold': toggleMark(schema.marks.strong),
    'mark.italic': toggleMark(schema.marks.em),
    'mark.code': toggleMark(schema.marks.code),
    'mark.strike': toggleMark(schema.marks.strike),
    'list.bullet': toggleList(schema.nodes.bullet_list),
    'list.ordered': toggleList(schema.nodes.ordered_list),
  };
  for (const [id, cmd] of Object.entries(commands)) {
    const k = keyTable.keyOf(id);
    if (k) m[k] = cmd;
  }
  m['Shift-Mod-z'] ??= redo;
  m['Shift-Enter'] ??= (state, dispatch) => {
    dispatch?.(state.tr.replaceSelectionWith(schema.nodes.softbreak.create()).scrollIntoView());
    return true;
  };
  m['Enter'] ??= chainCommands(splitListItem(schema.nodes.list_item), baseKeymap['Enter']);
  m['Tab'] ??= sinkListItem(schema.nodes.list_item);
  m['Shift-Tab'] ??= liftListItem(schema.nodes.list_item);
  m['Mod-s'] ??= () => {
    save();
    return true;
  };
  return keymap(m);
}
