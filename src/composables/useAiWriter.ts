import { ref } from 'vue';
import { api, type WriteContext, type WriteRange } from '../lib/api';
import { couldNot } from '../lib/errors';
import { continuationClean, spliceClean } from '../lib/splice';
import { endsWhole, firstParagraph, wholeSentences } from '../lib/text';
import type { Chapter, WriteAction } from '../lib/types';
import { useApp } from '../stores/app';
import { useBook } from '../stores/book';
import { useTracked, type Tracked } from './useTracked';

export const ACTION_LABELS: Record<WriteAction, string> = {
  continue: 'Continuation',
  rewrite: 'Rewrite',
  expand: 'Expansion',
  describe: 'Description',
  revise: 'Revised with your notes',
};

const SPLICES = new Set<WriteAction>(['rewrite', 'expand', 'revise']);

export interface Suggestion {
  action: WriteAction;
  text: string;
  /** The passage being replaced, for rewrites and revisions. */
  selection: string;
  /** Where it goes: the passage, or the point to insert at, kept right as the text changes. */
  where: Tracked;
  streaming: boolean;
  /** No words yet after a few seconds: likely the model loading. */
  waiting?: boolean;
  /** The bible entries the server sent with it, once it says. */
  context?: WriteContext;
  /** The text before the author's last fix, to show what the fix changed. */
  fixedFrom?: string;
}

/** A suggestion that's been dealt with, for the panel's list of this session's. */
export interface Outcome {
  action: WriteAction;
  text: string;
  chapterId: string;
  kept: boolean;
  at: number;
}
const HISTORY = 20;
/** Kept for the whole session, across leaving the Write view and coming back. */
const history = ref<Outcome[]>([]);

/** Notes for a revision, with what the model made last time when it's another go. */
interface Revision {
  notes: string;
  previousAttempt: string | null;
}

/** A selection in the editor: UTF-16 offsets plus the text between them. */
export interface Selection {
  start: number;
  end: number;
  text: string;
}

/**
 * Generation for one chapter. The server reads the saved chapter and slices
 * it at the offsets sent; this streams the suggestion, cleans passage
 * rewrites so they drop into the gap without seams, and splices accepted
 * text back where its passage is by then, however the text around it has
 * changed. `edit` changes the open chapter the way typing would, so Ctrl+Z
 * can take an accepted suggestion back; false when it can't, and the text
 * is set.
 */
export function useAiWriter(chapter: () => Chapter | null, edit: (start: number, end: number, text: string) => boolean = () => false) {
  const app = useApp();
  const book = useBook();
  const suggestion = ref<Suggestion | null>(null);
  function record(s: Suggestion, kept: boolean) {
    if (!s.text) return;
    history.value = [{ action: s.action, text: s.text, chapterId: s.where.chapterId, kept, at: Date.now() }, ...history.value].slice(
      0,
      HISTORY,
    );
  }
  const { track, untrack } = useTracked(chapter);
  /** Let the suggestion go, and stop following its passage. */
  function drop() {
    untrack(suggestion.value?.where);
    suggestion.value = null;
  }
  let cancel: (() => void) | null = null;
  let last: Parameters<typeof run> | null = null;

  async function run(action: WriteAction, sel: Selection, instruction = '', revision?: Revision) {
    last = [action, sel, instruction, revision];
    const ch = chapter();
    if (!ch) return app.toast(`Add a ${book.unit('chapter')} first.`, 'err');
    const spliced = SPLICES.has(action);
    if (spliced && !sel.text) return app.toast('Select some text first.', 'err');
    // Continue appends at the end; describe inserts at the caret.
    const start = action === 'continue' ? ch.content.length : sel.start;
    const end = spliced ? sel.end : start;
    const range: WriteRange = spliced ? { start: sel.start, end: sel.end } : action === 'describe' ? { start: sel.start } : {};

    cancel?.();
    untrack(suggestion.value?.where);
    suggestion.value = { action, text: '', selection: spliced ? sel.text : '', where: track(ch, start, end), streaming: true };
    // Mutate through the reactive proxy, not the plain object, so the stream renders.
    const s = suggestion.value;
    await book.flushSaves();
    const stream = api.write(
      book.id,
      {
        model: app.model,
        chapterId: ch.id,
        action,
        instruction,
        ...range,
        notes: revision?.notes,
        previousAttempt: revision?.previousAttempt,
      },
      (t) => {
        s.text += t;
        s.waiting = false;
      },
      (c) => (s.context = c),
    );
    cancel = stream.cancel;
    // A model unloaded after a pause takes a while to come back, longest on a CPU.
    const slow = setTimeout(() => !s.text && (s.waiting = true), 4000);
    try {
      if ((await stream.done).cancelled) return;
      // A sentence revised or rewritten stays inside its paragraph: what a
      // model adds after a blank line is commentary or a story run on.
      let text = (action === 'revise' || action === 'rewrite') && !sel.text.includes('\n') ? firstParagraph(s.text) : s.text;
      const { start: a, end: b } = s.where;
      text = spliced
        ? spliceClean(text, ch.content.slice(0, a), ch.content.slice(b))
        : action === 'continue'
          ? continuationClean(text, ch.content.slice(0, a))
          : text.trim();
      // A model that ran out of room stops mid-sentence: end on the last
      // whole one (for a passage, only if the passage itself ended whole).
      if (!spliced || endsWhole(sel.text)) text = wholeSentences(text);
      s.text = text;
      s.streaming = false;
      if (!s.text) {
        app.toast('The model only gave back the text around the passage. Try again.', 'err');
        if (suggestion.value === s) drop();
      }
    } catch (e) {
      app.toast(couldNot('write that', e, 'Check the model in Settings, then try again.'), 'err', {
        label: 'Settings',
        run: () => (app.settingsOpen = true),
      });
      if (suggestion.value === s) drop();
    } finally {
      clearTimeout(slow);
      s.waiting = false;
      if (suggestion.value === s) cancel = null;
    }
  }

  function discard() {
    cancel?.();
    cancel = null;
    if (suggestion.value && !suggestion.value.streaming) record(suggestion.value, false);
    drop();
  }

  /**
   * Put the suggestion into the chapter where its passage is now; the range
   * it took, for marking. A continuation goes at the end, carrying on the
   * last sentence when it starts mid-sentence; a passage keeps the spaces
   * and line breaks around it.
   */
  async function accept(): Promise<[number, number] | null> {
    const s = suggestion.value;
    const ch = chapter();
    // A suggestion belongs to its own chapter; it waits there while another is open.
    if (!s?.text || !ch || ch.id !== s.where.chapterId) return null;
    // What was there before, kept as a draft to come back to.
    await book.keepDraft(ch, `Before accepting a ${ACTION_LABELS[s.action].split(' ')[0]!.toLowerCase()}`).catch(() => null);
    if (suggestion.value !== s) return null;
    const v = ch.content;
    const put = (start: number, end: number, text: string): [number, number] => {
      if (!edit(start, end, text)) ch.content = v.slice(0, start) + text + v.slice(end);
      return [start, start + text.length];
    };
    let at: [number, number];
    if (s.action === 'continue') {
      const head = v.trimEnd();
      const joined = /^[a-z,;:—–)]/.test(s.text) ? ' ' : head ? '\n\n' : '';
      at = put(head.length, v.length, joined + s.text);
      at = [at[0] + joined.length, at[1]];
    } else if (!s.selection) {
      const head = v.slice(0, s.where.start);
      const gap = head && !head.endsWith('\n') ? '\n\n' : '';
      at = put(s.where.start, s.where.start, gap + s.text);
      at = [at[0] + gap.length, at[1]];
    } else {
      const { start, end } = s.where;
      const lead = s.selection.match(/^\s*/)![0];
      const trail = s.selection.match(/\s*$/)![0];
      at = put(start, end, lead + s.text.trim() + trail);
      at = [at[0] + lead.length, at[1] - trail.length];
      if (s.where.touched) app.toast('You had changed that passage since; Ctrl+Z brings your version back.', 'err');
    }
    book.saveChapter(ch);
    record(s, true);
    drop();
    app.toast('Added to your draft. Ctrl+Z takes it back.', 'ok');
    return at;
  }

  /** Revise a passage with the author's notes. */
  function revise(sel: Selection, notes: string) {
    void run('revise', sel, '', { notes, previousAttempt: null });
  }

  /** Give notes on the last revision itself ("More notes"), keeping the original passage. */
  function reviseAgain(notes: string) {
    const s = suggestion.value;
    if (!s) return;
    void run('revise', { start: s.where.start, end: s.where.end, text: s.selection }, '', { notes, previousAttempt: s.text });
  }

  /**
   * Fix the suggestion with notes ("Laurie isn't here yet"): the model names
   * only what to change, so the rest stays word for word. It's still the
   * same suggestion, going where it went.
   */
  async function fix(notes: string) {
    const s = suggestion.value;
    const ch = chapter();
    if (!s?.text || !ch) return;
    const before = s.text;
    s.streaming = true;
    try {
      await book.flushSaves();
      const r = await api.fixDraft(book.id, ch.id, { model: app.model, draft: before, notes, start: s.where.start });
      if (suggestion.value !== s) return;
      if (r.text.trim() === before.trim()) {
        app.toast('The model found nothing to change. Try saying what’s wrong another way.', 'err');
        return;
      }
      s.fixedFrom = before;
      s.text = r.text;
      if (r.missed) app.toast(`${r.missed} of the model’s changes didn’t match the text and were left out.`, 'err');
    } catch (e) {
      app.toast(couldNot('make that change', e), 'err');
    } finally {
      s.streaming = false;
    }
  }

  /** Run the last generation again, notes and all. */
  const retry = () => last && void run(...last);

  return { suggestion, history, run, retry, discard, accept, revise, reviseAgain, fix };
}
