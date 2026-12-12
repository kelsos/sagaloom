import { reactive, watch } from 'vue';
import { editBetween, shiftRange } from '../lib/range';
import type { Chapter } from '../lib/types';

/** A passage of one chapter whose offsets follow the edits made to it. */
export interface Tracked {
  chapterId: string;
  start: number;
  end: number;
  /** Its own words were edited since it was marked. */
  touched: boolean;
  /** The text its offsets are measured against. */
  base: string;
}

/**
 * Passages kept in place as the chapter changes: each remembers the text
 * its offsets were measured in and is moved by whatever changed since, so
 * an edit the app made itself is never counted twice.
 */
export function useTracked(chapter: () => Chapter | null | undefined) {
  const all = new Set<Tracked>();

  watch(
    () => [chapter()?.id, chapter()?.content] as const,
    ([id, text]) => {
      if (id === undefined || text === undefined) return;
      for (const t of all) {
        if (t.chapterId !== id || t.base === text) continue;
        const e = editBetween(t.base, text);
        if (e) {
          const r = shiftRange([t.start, t.end], e);
          [t.start, t.end] = r.range;
          t.touched ||= r.touched;
        }
        t.base = text;
      }
    },
  );

  /** Follow `[start, end)` of the chapter's text as it is now. */
  function track(ch: Chapter, start: number, end: number): Tracked {
    const t = reactive({ chapterId: ch.id, start, end, touched: false, base: ch.content });
    all.add(t);
    return t;
  }

  const untrack = (t: Tracked | null | undefined) => t && all.delete(t);

  return { track, untrack };
}
