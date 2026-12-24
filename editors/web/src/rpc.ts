// Requests from the editor to its host, answered asynchronously.

import { objectTypes } from './objects';
import type { Host } from './types';

let host: Host | null = null;
let nextId = 1;
const pending = new Map<number, { resolve: (v: any) => void; reject: (e: Error) => void }>();

export function init(h: Host): void {
  host = h;
}

/** Called for `response` messages of the host. */
export function resolve(id: number, result: unknown, error?: string): void {
  const p = pending.get(id);
  if (!p) return;
  pending.delete(id);
  if (error) p.reject(new Error(error));
  else p.resolve(result);
}

function send<T>(msg: Record<string, unknown>): Promise<T> {
  const id = nextId++;
  return new Promise<T>((res, rej) => {
    pending.set(id, { resolve: res, reject: rej });
    host!.post({ ...msg, id } as any);
  });
}

/** Calls a language server method through the host. */
export function call<T>(method: string, params: unknown): Promise<T> {
  return send<T>({ type: 'rpc', method, params });
}

/** Watches executed and undone plans, for undo in the order of the input (EDT-013). */
export interface PlanWatch {
  /** Called when a plan is sent; the result is called if it fails. */
  executing(): () => void;
  undoing(): void;
}

let watch: PlanWatch | null = null;

export function watchPlans(w: PlanWatch): void {
  watch = w;
}

/** Lets the host execute a structure plan; resolves after the reload. */
export async function execute(plan: unknown): Promise<boolean> {
  const failed = watch?.executing();
  try {
    return await send<boolean>({ type: 'execute', plan });
  } catch (e) {
    failed?.();
    throw e;
  }
}

/** Undoes the last structure operation; false if there was none. */
export function undoStructure(): Promise<boolean> {
  watch?.undoing();
  return send<boolean>({ type: 'undo' });
}

/** Git history of a fragment directory, newest first. */
export function history(dir: string): Promise<{ hash: string; author: string; date: string; subject: string }[]> {
  return send({ type: 'history', dir });
}

/** Content of a file in a commit (default: HEAD); null if it is not there. */
export function headVersion(path: string, ref = 'HEAD'): Promise<string | null> {
  return send({ type: 'diff', path, ref });
}

/** Lets the host save an HTML export; false if cancelled. */
export function saveHtml(name: string, html: string): Promise<boolean> {
  return send({ type: 'saveHtml', name, html });
}

/** Asks the host for an image file; null if cancelled. */
export function pickImage(): Promise<{ name: string; ext: string; data: string } | null> {
  return send({ type: 'pickImage', extensions: objectTypes().flatMap((o) => o.files) });
}
