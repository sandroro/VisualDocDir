// Toolbar of the visual editor: every command with its shortcut (EDT-017).

import { h } from './dialog';

export interface Tool {
  id: string;
  /** Short visible text or symbol. */
  icon: string;
  label: string;
  /** ProseMirror key name such as `Mod-Shift-Enter`. */
  key?: string;
  run(): void;
  active?(): boolean;
  enabled?(): boolean;
}

/** `null` separates groups. */
export type ToolList = (Tool | null)[];

const mac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform);

/** Displays a ProseMirror key name for the current platform and language. */
export function keyLabel(key: string, de: boolean): string {
  const names: Record<string, string> = mac
    ? { Mod: '⌘', Shift: '⇧', Alt: '⌥', Ctrl: '⌃' }
    : { Mod: de ? 'Strg' : 'Ctrl', Shift: de ? 'Umschalt' : 'Shift', Alt: 'Alt', Ctrl: de ? 'Strg' : 'Ctrl' };
  const keys: Record<string, string> = { ArrowUp: '↑', ArrowDown: '↓', ArrowLeft: '←', ArrowRight: '→', Enter: 'Enter' };
  const parts = key.split('-');
  const last = parts.pop()!;
  // Conventional order: Ctrl/Cmd, Alt, Shift, key.
  const order = ['Mod', 'Ctrl', 'Alt', 'Shift'];
  parts.sort((a, b) => order.indexOf(a) - order.indexOf(b));
  return [...parts.map((p) => names[p] ?? p), keys[last] ?? (last.length === 1 ? last.toUpperCase() : last)].join(mac ? '' : '+');
}

export class Toolbar {
  readonly dom: HTMLElement;
  private readonly buttons: { tool: Tool; button: HTMLButtonElement }[] = [];

  constructor(tools: ToolList, de: boolean) {
    this.dom = h('div', { class: 'vdd-toolbar', role: 'toolbar' });
    let group = h('div', { class: 'vdd-tool-group' });
    for (const tool of tools) {
      if (!tool) {
        this.dom.append(group);
        group = h('div', { class: 'vdd-tool-group' });
        continue;
      }
      const shortcut = tool.key ? keyLabel(tool.key, de) : '';
      const button = h('button', {
        class: `vdd-tool vdd-tool-${tool.id}`,
        title: shortcut ? `${tool.label} (${shortcut})` : tool.label,
        'aria-label': tool.label,
        'data-tool': tool.id,
      });
      button.textContent = tool.icon;
      // Keep the editor's selection when clicking.
      button.addEventListener('mousedown', (e) => e.preventDefault());
      button.addEventListener('click', () => tool.run());
      group.append(button);
      this.buttons.push({ tool, button });
    }
    this.dom.append(group);
  }

  /** Refreshes active and enabled states, e.g. after a selection change. */
  update(): void {
    for (const { tool, button } of this.buttons) {
      button.disabled = tool.enabled ? !tool.enabled() : false;
      const on = tool.active?.() ?? false;
      button.classList.toggle('vdd-on', on);
      if (tool.active) button.setAttribute('aria-pressed', String(on));
    }
  }
}
