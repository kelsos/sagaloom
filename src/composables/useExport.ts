import { ref } from 'vue';
import { api } from '../lib/api';
import type { ExportFormat } from '../lib/preflight';
import { useApp } from '../stores/app';
import { useTask } from './useTask';

const KINDS = {
  epub: { run: api.exportEpub, done: 'EPUB exported.' },
  zip: { run: api.exportZip, done: 'Book folder exported.' },
  docx: { run: api.exportDocx, done: 'Manuscript exported.' },
};

/** One export, as remembered on this computer. */
export interface Exported {
  format: ExportFormat;
  at: string;
  words: number;
  chapters: number;
}

const KEY = 'sagaloom.exports';
const KEEP = 8;
const read = (): Record<string, Exported[]> => {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? '{}') as Record<string, Exported[]>;
  } catch {
    return {};
  }
};
/** Each book's latest exports, newest first. Shared by every caller. */
const history = ref<Record<string, Exported[]>>(read());

export const exportsOf = (id: string) => history.value[id] ?? [];

/** Download a book as EPUB, its folder zip or a manuscript, with feedback, and remember it. */
export function useExport() {
  const app = useApp();
  const task = useTask();
  return (id: string, kind: ExportFormat, size?: { words: number; chapters: number }) =>
    task.run(async () => {
      if (!(await KINDS[kind].run(id))) return;
      app.toast(KINDS[kind].done, 'ok');
      const entry: Exported = { format: kind, at: new Date().toISOString(), words: size?.words ?? 0, chapters: size?.chapters ?? 0 };
      history.value = { ...history.value, [id]: [entry, ...exportsOf(id)].slice(0, KEEP) };
      localStorage.setItem(KEY, JSON.stringify(history.value));
    });
}
