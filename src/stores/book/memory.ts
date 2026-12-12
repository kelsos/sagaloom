// Running memory: chapters are folded into the "story so far" when you
// leave them, once they're long enough and have grown enough since last time.

import { computed } from 'vue';
import type { Task } from '../../composables/useTask';
import { api } from '../../lib/api';
import { changeCounter } from '../../lib/fingerprint';
import type { Chapter } from '../../lib/types';
import type { Core } from './core';

export const FOLD_MIN_WORDS = 120;
const FOLD_GROWTH = 200;
/** Words a recap reads at a time (memory::PART_WORDS on the server). */
const FOLD_STRETCH = 1500;
/** A recap is redone once this share of the chapter's words sit in paragraphs rewritten since. */
const FOLD_CHANGED = 0.25;

export function useMemory(
  { book, app, ai, chapters, units }: Core,
  folding: Task,
  chapter: (chId: string | null | undefined) => Chapter | null,
  wordsOf: (c: Chapter) => number,
  saveOutline: () => void,
  /** The bible's fields as the server last had them, which a fold's summary updates. */
  bibleSeen: () => Record<string, string>,
) {
  // ---------- running memory ----------
  const changed = changeCounter();
  const changedOf = (ch: Chapter) => changed(ch.id, ch.content, ch.summarizedPrint);
  /** Its recap no longer tells the chapter: it has grown, or been rewritten without growing. */
  const stale = (ch: Chapter) =>
    !ch.recap?.trim() || wordsOf(ch) - (ch.summarizedWords || 0) >= FOLD_GROWTH || changedOf(ch) >= FOLD_CHANGED;
  const foldable = (ch: Chapter) => wordsOf(ch) >= FOLD_MIN_WORDS && stale(ch);

  const memoryCoverage = computed(() => {
    const written = chapters.value.filter((c) => wordsOf(c) >= FOLD_MIN_WORDS);
    return { written: written.length, folded: written.filter((c) => !stale(c)).length };
  });

  /** Recap one chapter for the story so far; the server stores it and the book's summary. */
  async function foldChapter(ch: Chapter) {
    const b = book.value;
    if (!b) return;
    const r = await api.fold(b.meta.id, app.helper, ch.id);
    // Saved on the server either way; only the book it was for takes it in.
    if (book.value !== b) return;
    ch.recap = r.recap;
    b.bible.runningSummary = r.runningSummary;
    bibleSeen().runningSummary = JSON.stringify(r.runningSummary);
    ch.summarizedWords = r.summarizedWords;
    ch.summarizedPrint = r.summarizedPrint;
    // Kept here too, or the next outline save would write over them.
    ch.recapParts = r.recapParts;
    for (const a of r.acts) {
      const act = b.outline.acts.find((x) => x.id === a.id);
      if (act) Object.assign(act, { recap: a.recap, recapPrint: a.recapPrint });
    }
    Object.assign(b.versions, r.versions);
  }

  /** Leaving a chapter you've added to is when the memory catches up. */
  function foldOnLeave(chId: string | null) {
    const ch = chapter(chId);
    if (app.settings?.context.autoSummary && ch && foldable(ch) && !folding.running.value) {
      void ai(folding, () => foldChapter(ch).catch((e) => console.warn("Couldn't recap the chapter:", e)));
    }
  }

  /**
   * A chapter longer than the prose sent with a request is recapped as it's
   * written, a stretch at a time, so writing late in it is still told what
   * happened at its start. The server reads only the stretches that changed.
   */
  function foldWhileWriting(ch: Chapter) {
    const sent = app.settings?.context.proseWords ?? 2000;
    const w = wordsOf(ch);
    if (app.settings?.context.autoSummary && w > sent && w - (ch.summarizedWords || 0) >= FOLD_STRETCH && !folding.running.value) {
      void ai(folding, () => foldChapter(ch).catch((e) => console.warn('Could not recap the chapter so far:', e)));
    }
  }

  /** The author's own wording of a chapter's recap. */
  function setRecap(ch: Chapter, text: string) {
    ch.recap = text;
    saveOutline();
  }

  async function foldEverything() {
    const todo = chapters.value.filter(
      (c) => wordsOf(c) >= FOLD_MIN_WORDS && (!c.recap?.trim() || (c.summarizedWords || 0) < wordsOf(c) || changedOf(c) > 0),
    );
    if (!todo.length) return app.toast('The story so far is up to date.', 'ok');
    const done = await ai(folding, async (setLabel) => {
      for (const [i, ch] of todo.entries()) {
        setLabel(`Summarising ${i + 1} of ${todo.length}…`);
        await foldChapter(ch);
      }
      return todo.length;
    });
    if (done) app.toast(`Added ${done} ${units(done)} to the story so far.`, 'ok');
  }

  return { memoryCoverage, foldOnLeave, foldWhileWriting, setRecap, foldEverything };
}
