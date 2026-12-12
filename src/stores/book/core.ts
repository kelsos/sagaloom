// What every part of the book store shares: the open book and the few
// helpers each part writes through. The parts live in their own files so the
// store reads by area; `useBook` still hands out one flat set of members.

import type { ComputedRef, Ref } from 'vue';
import type { Task } from '../../composables/useTask';
import type { Bible, Book, Chapter } from '../../lib/types';
import type { useApp } from '../app';

export interface Core {
  book: Ref<Book | null>;
  id: ComputedRef<string>;
  app: ReturnType<typeof useApp>;
  chapters: ComputedRef<Chapter[]>;
  /** Run a model call under `task`, after pending saves go out. */
  ai: <T>(task: Task, fn: (setLabel: (l: string) => void) => Promise<T>, label?: string) => Promise<T | undefined>;
  flushSaves: () => Promise<void>;
  touchBible: (...keys: (keyof Bible)[]) => void;
  units: (n: number) => string;
}
