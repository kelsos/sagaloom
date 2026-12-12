// Reading the text back: the bible against a chapter, a first reader,
// continuity one chapter or the whole book at a time, the dialogue, ideas
// and the submission kit. What these find lasts for the session only, and
// `forget` lets it go when another book opens.

import { ref, type ComputedRef } from 'vue';
import type { Task } from '../../composables/useTask';
import {
  api,
  type BibleProposal,
  type ContinuityIssue,
  type Critique,
  type Direction,
  type Job,
  type Kit,
  type OnStage,
  type VoiceCheck,
} from '../../lib/api';
import { applyProposal } from '../../lib/bible';
import type { BibleEntry, Chapter } from '../../lib/types';
import type { Core } from './core';

export interface CheckTasks {
  bibleReading: Task;
  wikiReading: Task;
  tidying: Task;
  checking: Task;
  critiquing: Task;
  voicing: Task;
  arcReading: Task;
  voiceChecking: Task;
  wondering: Task;
  kitWriting: Task;
}

export function useChecks(
  { book, id, app, ai, flushSaves, touchBible, units }: Core,
  tasks: CheckTasks,
  writtenChapters: ComputedRef<Chapter[]>,
  chapter: (chId: string | null | undefined) => Chapter | null,
  /** What the tray calls a task, for the toast when it finishes elsewhere. */
  trayTitle: (task: Task) => string,
) {
  const { bibleReading, wikiReading, tidying, checking, critiquing, voicing, arcReading, voiceChecking, wondering, kitWriting } = tasks;

  // ---------- the bible against the text ----------
  // Reading a chapter or a wiki page, and checking continuity, are streamed
  // jobs: they say what they're doing, and the author can stop them.
  const stops = new Map<Task, () => void>();

  /** Run a streamed job under `task`, its stages as the task's label. Null if stopped. */
  function streamed<T>(task: Task, label: string, start: (onStage: OnStage) => Job<T>) {
    return ai(
      task,
      async (setLabel) => {
        const from = location.hash;
        const began = Date.now();
        // The same stage for a while usually means the model is loading.
        let shown = label;
        let quiet: ReturnType<typeof setTimeout> | undefined;
        const say = (text: string) => {
          shown = text;
          setLabel(text);
          clearTimeout(quiet);
          quiet = setTimeout(() => setLabel(`${shown} (the model may still be loading)`), 8000);
        };
        say(label);
        const job = start((_, detail) => detail && say(detail));
        stops.set(task, job.cancel);
        try {
          const r = await job.result;
          if (r === null) app.toast('Stopped.');
          else if (location.hash !== from && Date.now() - began > 3000) {
            // It ran while the author went elsewhere: say so, and offer the way back.
            app.toast(`Finished: ${trayTitle(task)}.`, 'ok', { label: 'Open', run: () => (location.hash = from) });
          }
          return r;
        } finally {
          clearTimeout(quiet);
          stops.delete(task);
        }
      },
      label,
    );
  }

  /** Stop a streamed job that's running, by the name of its task. */
  const stop = (which: 'bibleReading' | 'wikiReading' | 'checking' | 'tidying' | 'critiquing' | 'voiceChecking' | 'kitWriting') =>
    stops.get({ bibleReading, wikiReading, checking, tidying, critiquing, voiceChecking, kitWriting }[which])?.();

  /** The author's voice, read from their chapters. Nothing changes until it's put in the style guide. */
  const learnVoice = () => streamed(voicing, 'Reading your chapters…', (onStage) => api.learnVoice(id.value, app.model, onStage));

  // ---------- character arcs ----------
  /** Where each character the chapter names stands by its end. Nothing changes until `setArcStep`. */
  async function readArcs(ch: Chapter) {
    const r = await streamed(arcReading, 'Reading for the characters…', (onStage) => api.readArcs(id.value, ch.id, app.helper, onStage));
    return r?.steps;
  }

  function setArcStep(c: BibleEntry, chId: string, stands: string) {
    const steps = { ...c.arcSteps };
    if (stands.trim()) steps[chId] = stands;
    else delete steps[chId];
    c.arcSteps = steps;
    touchBible('characters');
  }

  // ---------- first reader ----------
  // Notes for this session only, by chapter, with the text version they read.
  const critiques = ref<Record<string, { result: Critique; version: string | undefined; at: string }>>({});

  /** How the chapter reads to a first reader. */
  async function critique(ch: Chapter, fresh = false) {
    const b = book.value!;
    const r = await streamed(critiquing, 'Reading as a first reader…', (onStage) =>
      api.critique(b.meta.id, ch.id, app.helper, onStage, fresh),
    );
    if (r && book.value === b) {
      critiques.value = {
        ...critiques.value,
        [ch.id]: { result: r, version: b.versions[`chapters/${ch.id}`], at: new Date().toISOString() },
      };
    }
    return r;
  }

  function critiqueOf(ch: Chapter) {
    const c = critiques.value[ch.id];
    return c && { ...c, stale: c.version !== book.value?.versions[`chapters/${ch.id}`] };
  }

  /** What a chapter adds to or changes in the bible. Nothing changes until `acceptProposal`. */
  async function readBibleUpdates(ch: Chapter) {
    const r = await streamed(bibleReading, 'Reading the chapter…', (onStage) => api.bibleUpdates(id.value, ch.id, app.helper, onStage));
    return r?.proposals;
  }

  function acceptProposal(p: BibleProposal) {
    touchBible(applyProposal(book.value!.bible, p));
  }

  /** Pages on the book's wiki matching `q`. */
  function searchWiki(q: string) {
    return api.wikiSearch(book.value!.bible.wiki ?? '', q).then((r) => r.results);
  }

  /** A wiki page read into a proposal. Nothing changes until `acceptProposal`. */
  function readWiki(title: string, as: 'character' | 'location' | 'lore') {
    return streamed(wikiReading, `Reading “${title}”…`, (onStage) =>
      api.wikiRead(id.value, { wiki: book.value!.bible.wiki ?? '', title, kind: as, model: app.helper }, onStage),
    );
  }

  /** An entry's description rewritten compactly. Nothing changes until the author takes it. */
  function tidyEntry(of: 'character' | 'location' | 'lore', name: string) {
    return streamed(tidying, `Tidying “${name}”…`, (onStage) => api.tidyEntry(id.value, { kind: of, name, model: app.helper }, onStage));
  }

  /** Where a chapter contradicts the bible or the story so far. The result is kept with the book. */
  async function checkContinuity(ch: Chapter, quiet = false, fresh = false) {
    const b = book.value!;
    const run = (onStage: OnStage) => api.continuity(b.meta.id, ch.id, app.helper, onStage, fresh);
    // A check run in the background saves what's pending first and keeps
    // quiet if it fails: the author didn't ask for it.
    const background = () =>
      checking.run(async () => {
        await flushSaves();
        return run(() => {}).result.catch((e) => (console.warn('Continuity check failed:', e), null));
      });
    const r = quiet ? await background() : await streamed(checking, 'Checking against the bible…', run);
    if (r && book.value === b) (b.continuity ??= {})[ch.id] = r;
    return r;
  }

  /** Issues the author dismissed this session, by chapter id and quote. */
  const dismissed = ref(new Set<string>());

  /** A chapter's last continuity check (less what was dismissed), and whether its text has changed since. */
  function continuityOf(ch: Chapter) {
    const check = book.value?.continuity?.[ch.id];
    if (!check) return null;
    const issues = check.issues.filter((i) => !dismissed.value.has(`${ch.id}\n${i.quote}`));
    return { ...check, issues, stale: check.version !== book.value!.versions[`chapters/${ch.id}`] };
  }

  function dismissIssue(ch: Chapter, i: ContinuityIssue) {
    dismissed.value = new Set(dismissed.value).add(`${ch.id}\n${i.quote}`);
  }

  // ---------- the whole book ----------
  // Continuity and point of view over every written chapter in order, one at
  // a time, so a continuation can still get in between. Chapters unchanged
  // since their last check come back at once. Each result is kept with its
  // chapter as a single check's would be.
  const sweep = ref<{ running: boolean; done: number; total: number; current: string; ids: string[]; failed: string[] } | null>(null);
  /** Whether the whole-book results are on screen. */
  const sweepShown = ref(false);
  /** A Revise asked for away from its chapter: the editor starts it once that chapter is open. */
  const pendingRevise = ref<{ chapterId: string; quote: string; start: number; end: number; notes: string } | null>(null);
  let sweepJob: Job<unknown> | null = null;
  let sweepStopped = false;

  async function checkBook() {
    if (sweep.value?.running) return;
    const b = book.value!;
    await flushSaves().catch(app.fail);
    const list = writtenChapters.value.slice();
    sweep.value = { running: true, done: 0, total: list.length, current: '', ids: list.map((c) => c.id), failed: [] };
    // Through the store's own (reactive) copy, so progress shows as it goes.
    const s = sweep.value;
    sweepStopped = false;
    for (const ch of list) {
      if (sweepStopped || book.value !== b) break;
      s.current = ch.title || 'Untitled';
      const job = api.continuity(b.meta.id, ch.id, app.helper, () => {});
      sweepJob = job;
      try {
        const r = await job.result;
        if (r) (b.continuity ??= {})[ch.id] = r;
      } catch (e) {
        // A model that's missing or a server that's gone fails every chapter: stop at the first.
        const code = (e as { code?: string })?.code;
        if (code === 'model_missing' || code === 'unreachable') {
          app.fail(e);
          break;
        }
        s.failed.push(ch.id);
      }
      if (!sweepStopped) s.done++;
    }
    s.running = false;
    sweepJob = null;
    if (book.value !== b) return;
    if (sweepStopped) return app.toast('Stopped.');
    const found = s.ids.map(chapter).filter((c): c is Chapter => !!c && !!continuityOf(c)?.issues.length).length;
    app.toast(
      found
        ? `Checked the book: possible issues in ${found} ${units(found)}.`
        : `Checked the book: nothing found in ${s.done} ${units(s.done)}.`,
      'ok',
      sweepShown.value ? undefined : { label: 'Show', run: () => (sweepShown.value = true) },
    );
  }

  function stopSweep() {
    sweepStopped = true;
    sweepJob?.cancel();
  }

  // ---------- dialogue ----------
  // Per chapter for this session, with the text version they read.
  const voiceChecks = ref<Record<string, { result: VoiceCheck; version: string | undefined }>>({});

  /** Lines of dialogue that don't sound like their speaker. */
  async function checkVoices(ch: Chapter, fresh = false) {
    const b = book.value!;
    const r = await streamed(voiceChecking, 'Listening to the dialogue…', (onStage) =>
      api.voices(b.meta.id, ch.id, app.helper, onStage, fresh),
    );
    if (r && book.value === b)
      voiceChecks.value = { ...voiceChecks.value, [ch.id]: { result: r, version: b.versions[`chapters/${ch.id}`] } };
    return r;
  }

  function voicesOf(ch: Chapter) {
    const c = voiceChecks.value[ch.id];
    return c && { ...c.result, stale: c.version !== book.value?.versions[`chapters/${ch.id}`] };
  }

  // ---------- ideas ----------
  /**
   * Three directions the story could take from the end of the chapter. Asked
   * of the writing model, which has just read the same prompt to continue.
   */
  function whatIf(ch: Chapter, instruction = ''): Promise<Direction[] | undefined> {
    return ai(
      wondering,
      () => api.whatIf(id.value, { model: app.model, chapterId: ch.id, instruction }).then((r) => r.directions),
      'Thinking where it could go…',
    );
  }

  /** The last submission kit this session. */
  const kit = ref<Kit | null>(null);

  async function writeKit(fresh = false) {
    const b = book.value!;
    const r = await streamed(kitWriting, 'Writing the synopsis…', (onStage) => api.kit(b.meta.id, app.model, onStage, fresh));
    if (r && book.value === b) kit.value = r;
    return r;
  }

  /** Let go of what this session found, as another book opens. */
  function forget() {
    if (sweep.value?.running) stopSweep();
    sweep.value = null;
    sweepShown.value = false;
    kit.value = null;
    critiques.value = {};
    voiceChecks.value = {};
    dismissed.value = new Set();
    pendingRevise.value = null;
  }

  return {
    forget,
    stops,
    stop,
    learnVoice,
    readArcs,
    setArcStep,
    critique,
    critiqueOf,
    readBibleUpdates,
    acceptProposal,
    searchWiki,
    readWiki,
    tidyEntry,
    checkContinuity,
    continuityOf,
    dismissIssue,
    sweep,
    sweepShown,
    pendingRevise,
    checkBook,
    stopSweep,
    checkVoices,
    voicesOf,
    whatIf,
    kit,
    writeKit,
  };
}
