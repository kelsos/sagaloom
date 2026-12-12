// The open book: loading, saving and structure, with the interview, the
// checks and the running memory in book/. Structure
// building, refinement and memory folding run on the server in one
// transaction each; this store sends the request and adopts the result.

import { bookLangAttrs } from '../lib/language';
import { defineStore } from 'pinia';
import { computed, ref, watch } from 'vue';
import { useAutosave } from '../composables/useAutosave';
import { useConflicts } from '../composables/useConflicts';
import { readStored, writeStored } from '../composables/useStoredRef';
import { useTask, type Task } from '../composables/useTask';
import { api, stripContent, type ChapterPlan, type Proposal, type ReplaceOptions, type Versioned } from '../lib/api';
import { mentionCounter } from '../lib/bible';
import { statusOf as statusFor, type Status } from '../lib/status';
import { nameKey, nf, wordCounter } from '../lib/text';
import type { Act, Bible, BibleEntry, Book, Chapter, MarginNote, Design, StoredChapter, Thread, ThreadRole } from '../lib/types';
import { ApiError } from '../lib/transport';
import { useApp } from './app';
import { useChecks } from './book/checks';
import type { Core } from './book/core';
import { useInterview } from './book/interview';
import { FOLD_MIN_WORDS, useMemory } from './book/memory';

export { EDITED_BY_HAND } from './book/interview';

const LAST_BOOK = 'sagaloom.lastBook';
/** Per book: the chapter last open in the editor, and the page last open. */
const lastChapterKey = (bookId: string) => `sagaloom.chapter.${bookId}`;
export const lastPlaceKey = (bookId: string) => `sagaloom.place.${bookId}`;

export interface PlanError {
  scope: 'interview' | 'outline';
  error: unknown;
  retry: () => void;
}

export const useBook = defineStore('book', () => {
  const app = useApp();
  const book = ref<Book | null>(null);
  /** The chapter last open in the editor. Only the router sets it. */
  const chapterId = ref<string | null>(null);
  const planError = ref<PlanError | null>(null);

  const id = computed(() => book.value?.meta.id ?? '');
  const chapters = computed<Chapter[]>(() => book.value?.outline.chapters ?? []);
  const acts = computed(() => book.value?.outline.acts ?? []);
  const kind = computed(() => app.kindInfo(book.value?.meta.kind ?? 'novel'));
  /** The book's language on the elements holding its text, so the browser's spellcheck and hyphens follow it. */
  const langAttrs = computed(() => bookLangAttrs(book.value?.meta.language));
  const band = computed(() => app.catalog.ages.find((a) => a.id === book.value?.meta.ageBand) ?? app.catalog.ages[1]);
  const chapter = (chId: string | null | undefined) => chapters.value.find((c) => c.id === chId) ?? null;

  const count = wordCounter();
  /** Word count per chapter id, recounting only chapters whose text changed. */
  const words = computed(() => new Map(chapters.value.map((c) => [c.id, count(c.id, c.content)])));
  const wordsOf = (c: Chapter) => words.value.get(c.id) ?? 0;
  const writtenChapters = computed(() => chapters.value.filter((c) => wordsOf(c) > 0));

  /** The kind's unit word, keeping the caller's case and number: unit('Chapters') → 'Spreads'. */
  function unit(word: 'chapter' | 'chapters' | 'Chapter' | 'Chapters' = 'chapter') {
    const w = app.unitsOf(book.value?.meta.kind ?? 'novel', word.endsWith('s') ? 2 : 1);
    return /^[A-Z]/.test(word) ? w[0]!.toUpperCase() + w.slice(1) : w;
  }
  const units = (n: number) => app.unitsOf(book.value?.meta.kind ?? 'novel', n);

  // ---------- loading ----------
  /** Adopt a book the server returned. */
  function adopt(b: Book) {
    book.value = b;
    seeBible(b.bible);
    if (!chapter(chapterId.value)) {
      const kept = readStored(lastChapterKey(b.meta.id));
      chapterId.value = chapter(kept) ? kept : (b.outline.chapters[0]?.id ?? null);
    }
  }
  watch(chapterId, (c) => id.value && c && writeStored(lastChapterKey(id.value), c));

  /** The book being opened, while it loads. */
  const opening = ref<string | null>(null);
  async function open(bookId: string) {
    if (book.value?.meta.id === bookId) return;
    opening.value = bookId;
    try {
      await flushSaves();
      count.clear();
      chapterId.value = null;
      planError.value = null;
      forgetSession();
      adopt(await api.book(bookId));
      writeStored(LAST_BOOK, bookId);
    } finally {
      if (opening.value === bookId) opening.value = null;
    }
  }

  async function close() {
    await flushSaves();
    count.clear();
    forgetSession();
    book.value = null;
    chapterId.value = null;
  }

  /** What this session found in the open book, let go when another is opened or it's closed. */
  function forgetSession() {
    checks.forget();
  }

  const lastBook = () => readStored(LAST_BOOK);
  const forgetLastBook = () => writeStored(LAST_BOOK, null);

  // ---------- saving ----------
  // Structure (titles, positions) saves as one outline; each chapter's prose
  // saves on its own timer, captured when the edit happened, so switching
  // chapters can't redirect a pending save. Every save is based on the
  // version of the file last loaded, so an edit made in another tab or on
  // another device is never silently overwritten (see `versioned`).
  type Autosave = ReturnType<typeof useAutosave<string>>;
  const outlineSave = useAutosave(
    (b: Book) =>
      versioned(b, 'outline', 'The outline', null, (base) =>
        api.saveOutline(b.meta.id, b.outline.acts, b.outline.chapters.map(stripContent), base),
      ),
    700,
    app.fail,
  );
  // Like the outline's, the notes' and design's saves carry their book from when the edit was made.
  const notesSave = useAutosave(
    ({ b, notes }: { b: Book; notes: string }) =>
      versioned(b, 'notes', 'Your notes', notes, (base) => api.saveNotes(b.meta.id, notes, base)),
    800,
    app.fail,
  );
  // Bible edits are sent as the fields that changed, so a fold writing the
  // running summary meanwhile is never overwritten. Edits made while a save
  // is waiting join it.
  let bibleFields: Partial<Bible> = {};
  /** Each bible field as the server last had it here, to tell a real clash from a change elsewhere in the file. */
  let bibleSeen: Record<string, string> = {};
  const seeBible = (bible: object) => (bibleSeen = Object.fromEntries(Object.entries(bible).map(([k, v]) => [k, JSON.stringify(v)])));
  const bibleSave = useAutosave(
    ({ b, fields }: { b: Book; fields: Partial<Bible> }) => {
      if (fields === bibleFields) bibleFields = {};
      const sent = (r: Versioned<Bible>) => {
        for (const [k, v] of Object.entries(fields)) bibleSeen[k] = JSON.stringify(v);
        return r;
      };
      return versioned(b, 'bible', 'The story bible', null, async (base) => {
        try {
          return sent(await api.patchBible(b.meta.id, fields, base));
        } catch (e) {
          // The file moved on (a fold wrote the running summary, say) but
          // not in the fields being saved: save them on the new version and
          // take the rest. A field changed both here and there is the
          // author's to choose, so that still asks.
          if (!(e instanceof ApiError) || e.code !== 'conflict') throw e;
          const { version, current } = e.detail as { version: string; current: Record<string, unknown> };
          const clash = Object.keys(fields).some((k) => JSON.stringify(current?.[k]) !== bibleSeen[k]);
          if (clash || !current) throw e;
          const r = await api.patchBible(b.meta.id, fields, version);
          const bible = b.bible as unknown as Record<string, unknown>;
          for (const [k, v] of Object.entries(current)) if (!(k in fields) && !(k in bibleFields)) bible[k] = v;
          seeBible({ ...current, ...fields });
          return r;
        }
      });
    },
    700,
    app.fail,
  );
  const bibleState = bibleSave.status;
  const chapterSaves = new Map<string, Autosave>();
  const lastChapterSave = ref<Autosave | null>(null);
  // Refs inside a ref are unwrapped, so `status` reads as a plain value here.
  const saveState = computed(() => lastChapterSave.value?.status ?? '');
  const notesState = notesSave.status;

  const saveOutline = () => book.value && outlineSave.schedule(book.value);

  function saveChapter(ch: Chapter) {
    let save = chapterSaves.get(ch.id);
    if (!save) {
      const b = book.value!;
      save = useAutosave(
        (text: string) =>
          versioned(b, `chapters/${ch.id}`, `“${ch.title}”`, text, (base) => api.saveChapter(b.meta.id, ch.id, text, base)).then((r) => {
            void app.refreshWriting();
            foldWhileWriting(ch);
            return r;
          }),
        900,
        app.fail,
      );
      chapterSaves.set(ch.id, save);
    }
    lastChapterSave.value = save;
    save.schedule(ch.content);
  }

  /** Save these bible fields (as they now are in the book) on the autosave timer. */
  function touchBible(...keys: (keyof Bible)[]) {
    const bible = book.value!.bible;
    bibleFields = { ...bibleFields, ...Object.fromEntries(keys.map((k) => [k, bible[k]])) };
    bibleSave.schedule({ b: book.value!, fields: bibleFields });
  }

  function saveNotes(notes: string) {
    book.value!.notes = notes;
    notesSave.schedule({ b: book.value!, notes });
  }

  /** The autosave for a file in `Book.versions`, if it has one. */
  function autosaveFor(key: string): { busy: () => boolean; cancel: () => void } | undefined {
    if (key === 'outline') return outlineSave;
    if (key === 'notes') return notesSave;
    if (key === 'design') return designSave;
    if (key === 'bible') return bibleSave;
    return chapterSaves.get(key.replace(/^chapters\//, ''));
  }

  /** Write everything pending now: before leaving, and before the server reads the book. */
  /** Whether any edit is waiting to be saved, or being saved. */
  const unsaved = () => [outlineSave, notesSave, bibleSave, designSave, ...chapterSaves.values()].some((s) => s.busy());

  async function flushSaves() {
    await Promise.all([
      outlineSave.flush(),
      notesSave.flush(),
      bibleSave.flush(),
      designSave.flush(),
      ...[...chapterSaves.values()].map((s) => s.flush()),
    ]);
  }

  // ---------- edits made elsewhere ----------
  const conflicts = useConflicts();
  const conflict = conflicts.current;

  /**
   * Save one file of book `b` on the version last loaded. If it changed
   * elsewhere the author chooses: keep theirs (saved over it) or take the
   * other version, which is loaded in place of their edits. Returns the
   * response, or null when the other version was taken.
   */
  async function versioned<T>(b: Book, key: string, label: string, mine: unknown, send: (base?: string) => Promise<Versioned<T>>) {
    const body = await conflicts.save(b.versions, key, label, mine, send);
    if (body === null && book.value === b) {
      autosaveFor(key)?.cancel();
      await sync([key]);
    }
    return body;
  }

  let syncing: Promise<void> | null = null;

  /**
   * Load what changed elsewhere since the book was opened: every file whose
   * version moved on and that has no unsaved edits here (or that is listed
   * in `take`). Runs when the window regains focus. A sync that must take
   * something waits for one under way rather than being folded into it.
   */
  function sync(take: string[] = []) {
    if (syncing && !take.length) return syncing;
    const run: Promise<void> = (syncing ?? Promise.resolve())
      .catch(() => {})
      .then(() => pull(take))
      .finally(() => {
        if (syncing === run) syncing = null;
      });
    syncing = run;
    return run;
  }

  async function pull(take: string[]) {
    const b = book.value;
    if (!b) return;
    const fresh = await api.book(b.meta.id);
    if (book.value !== b) return;
    const moved = (key: string) => fresh.versions[key] !== b.versions[key] && (take.includes(key) || !autosaveFor(key)?.busy());
    const caughtUp = (key: string) => (b.versions[key] = fresh.versions[key]!);
    if (moved('outline')) {
      const prose = new Map(b.outline.chapters.map((c) => [c.id, c.content]));
      b.outline = {
        acts: fresh.outline.acts,
        chapters: fresh.outline.chapters.map((c) => ({ ...c, content: prose.get(c.id) ?? c.content })),
      };
      caughtUp('outline');
    }
    const freshProse = new Map(fresh.outline.chapters.map((c) => [c.id, c.content]));
    for (const c of b.outline.chapters) {
      const key = `chapters/${c.id}`;
      if (freshProse.has(c.id) && moved(key)) {
        c.content = freshProse.get(c.id)!;
        caughtUp(key);
      }
    }
    for (const key of ['bible', 'plan', 'notes', 'design', 'art'] as const) {
      if (moved(key)) {
        (b as unknown as Record<string, unknown>)[key] = fresh[key];
        if (key === 'bible') seeBible(fresh.bible);
        caughtUp(key);
      }
    }
    b.meta = fresh.meta;
    b.continuity = fresh.continuity;
    b.assets = fresh.assets;
  }

  async function patchMeta(p: Partial<Book['meta']>) {
    if (!book.value) return;
    book.value.meta = await api.patchMeta(id.value, p);
  }

  /** Clear map positions; the map lays out chapters without one. */
  function autoLayout() {
    for (const c of chapters.value) c.x = c.y = null;
    saveOutline();
  }

  // ---------- a chapter's plan (summary and beats) ----------
  // Built before the chapter was written, so the text can move on from it.
  // They're what the model is told to hit when writing, so a stale plan
  // pulls new prose back towards the old one.

  /**
   * Whether the text has moved on since the summary was last set: changed
   * by 200 words, or by a third, since then. Spreads keep their art
   * direction and never drift.
   */
  function planDrifted(ch: Chapter) {
    if (!kind.value?.hasActs) return false;
    const at = ch.summaryWords ?? 0;
    return Math.abs(wordsOf(ch) - at) >= Math.max(200, at / 3);
  }

  /** Set a chapter's summary and beats, as matching its text as it is now. */
  function setPlan(ch: Chapter, summary: string, beats: string[]) {
    ch.summary = summary.trim();
    ch.beats = beats.map((b) => b.trim()).filter(Boolean);
    ch.summaryWords = wordsOf(ch);
    saveOutline();
  }

  /** Ask the model what the chapter now does. Nothing changes until `setPlan`. */
  async function readPlan(ch: Chapter): Promise<ChapterPlan | undefined> {
    return ai(planning, () => api.chapterPlan(id.value, ch.id, app.helper), 'Reading the chapter…');
  }

  // ---------- plot threads ----------
  // Kept in the bible; each maps chapter ids to what that chapter does with it.
  const threads = computed(() => book.value?.bible.threads ?? []);

  function addThread(t: Partial<Thread> = {}) {
    const bible = book.value!.bible;
    const thread: Thread = {
      id: `th-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`,
      name: '',
      note: '',
      chapters: {},
      ...t,
    };
    bible.threads = [...(bible.threads ?? []), thread];
    touchBible('threads');
    return thread;
  }
  function removeThread(t: Thread) {
    const bible = book.value!.bible;
    bible.threads = (bible.threads ?? []).filter((x) => x.id !== t.id);
    touchBible('threads');
  }
  function setThreadRole(t: Thread, chId: string, role: ThreadRole | undefined) {
    if (role) t.chapters[chId] = role;
    else delete t.chapters[chId];
    touchBible('threads');
  }
  /** Threads the model finds in the outline. Nothing changes until the author adds them. */
  function findThreads() {
    return ai(threadFinding, () => api.suggestThreads(id.value, app.helper).then((r) => r.threads), 'Reading the outline for threads…');
  }

  // ---------- model calls ----------
  // Each action has its own task, so its button can show progress. The
  // server reads the book, so pending saves go out first.
  const planFail = (scope: PlanError['scope'], retry: () => void) => (error: unknown) => (planError.value = { scope, error, retry });
  const interview = useTask((e) => planFail('interview', () => void askNext())(e));
  const building = useTask((e) => planFail('outline', () => void buildStructure())(e));
  const folding = useTask();
  const visual = useTask();
  const designing = useTask();
  const planning = useTask();
  const bibleReading = useTask();
  const wikiReading = useTask();
  const tidying = useTask();
  const threadFinding = useTask();
  const checking = useTask();
  const critiquing = useTask();
  const voicing = useTask();
  const arcReading = useTask();
  const voiceChecking = useTask();
  const wondering = useTask();
  const kitWriting = useTask();
  const naming = useTask();
  const versioning = useTask();

  async function ai<T>(task: ReturnType<typeof useTask>, fn: (setLabel: (l: string) => void) => Promise<T>, label = '') {
    planError.value = null;
    return task.run(async (setLabel) => {
      await flushSaves();
      return fn(setLabel);
    }, label);
  }

  // ---------- the parts in their own files ----------
  const core: Core = { book, id, app, chapters, ai, flushSaves, touchBible, units };
  const checks = useChecks(
    core,
    { bibleReading, wikiReading, tidying, checking, critiquing, voicing, arcReading, voiceChecking, wondering, kitWriting },
    writtenChapters,
    chapter,
    (task) => trayTitle(task),
  );
  const {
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
  } = checks;
  const {
    plan,
    pending,
    answeredCount,
    areas,
    settled,
    briefVersions,
    briefBehind,
    briefAt,
    briefText,
    briefMoved,
    briefChat,
    saveBrief,
    chooseBrief,
    clearBrief,
    editBrief,
    briefSection,
    useBriefPremise,
    characterChats,
    newCharacterChat,
    saveCharacterChats,
    dropCharacterChat,
    putCharacter,
    askNext,
    askThis,
    sendAnswer,
  } = useInterview(core, interview, versioned, patchMeta);
  const { memoryCoverage, foldOnLeave, foldWhileWriting, setRecap, foldEverything } = useMemory(
    core,
    folding,
    chapter,
    wordsOf,
    saveOutline,
    () => bibleSeen,
  );

  // ---------- what's running ----------
  // Every model job runs in this store, not in the panel that started it, so
  // it carries on while the author writes or moves around. The tray lists
  // them, says what each is doing, and stops the ones that can be stopped.
  const tray = (): { task: Task; title: string; stop?: () => void }[] => [
    { task: interview, title: 'Interview question' },
    { task: building, title: 'Building the structure', stop: stopBuild },
    { task: folding, title: 'Story so far' },
    { task: visual, title: 'Picture guide' },
    { task: designing, title: 'Page design' },
    { task: planning, title: 'Reading a plan' },
    { task: bibleReading, title: 'Bible changes from a chapter' },
    { task: wikiReading, title: 'Wiki page' },
    { task: tidying, title: 'Tidying an entry' },
    { task: threadFinding, title: 'Finding plot threads' },
    { task: checking, title: 'Continuity check' },
    { task: critiquing, title: 'First reader' },
    { task: voicing, title: 'Learning the voice' },
    { task: arcReading, title: 'Character arcs' },
    { task: voiceChecking, title: 'Listening to the dialogue' },
    { task: wondering, title: 'What if' },
    { task: kitWriting, title: 'Submission kit' },
    { task: naming, title: 'Names' },
    { task: versioning, title: 'Three versions' },
  ];
  const trayTitle = (task: Task) => tray().find((t) => t.task === task)?.title ?? 'A model job';

  /** The model jobs running now, with what each is doing and how to stop it. */
  const jobs = computed(() => {
    const running = tray()
      .filter((t) => t.task.running.value)
      .map((t) => ({
        title: t.title,
        label: t.task.label.value,
        stop: t.stop ?? (stops.has(t.task) ? () => stops.get(t.task)?.() : undefined),
      }));
    const s = sweep.value;
    if (s?.running) {
      running.push({ title: 'Checking the whole book', label: `${s.done + 1} of ${s.total}: “${s.current}”`, stop: stopSweep });
    }
    return running;
  });

  // ---------- margin notes ----------
  /** A note on a passage, kept with the chapter in the outline. */
  function addNote(ch: Chapter, note: Omit<MarginNote, 'id' | 'at'>) {
    const n: MarginNote = {
      ...note,
      id: `mn-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 5)}`,
      at: new Date().toISOString(),
    };
    ch.marginNotes = [...(ch.marginNotes ?? []), n];
    saveOutline();
    return n;
  }

  function removeNote(ch: Chapter, noteId: string) {
    ch.marginNotes = (ch.marginNotes ?? []).filter((n) => n.id !== noteId);
    saveOutline();
  }

  // ---------- warming ----------
  // Loading a model on a CPU can take half a minute, and reading a long
  // prompt as long again. So opening a chapter has the writing model load
  // and read what Continue would send, quietly, once per chapter and model.
  const warmed = new Set<string>();
  function warm(ch: Chapter) {
    const model = app.model;
    const key = `${id.value}\n${ch.id}\n${model}`;
    if (!model || model.startsWith('cloud:') || warmed.has(key)) return;
    warmed.add(key);
    void api.warm(id.value, model, ch.id).catch((e) => (warmed.delete(key), console.warn('Could not warm the model:', e)));
  }

  /** Three ways to write a passage of the saved chapter, from the writing model. */
  function versionsOf(ch: Chapter, range: { start: number; end: number }, instruction = '') {
    return ai(
      versioning,
      () => api.passageVersions(id.value, { model: app.model, chapterId: ch.id, ...range, instruction }).then((r) => r.versions),
      'Writing three versions…',
    );
  }

  // ---------- milestones and the deadline ----------
  const listMilestones = () => api.milestones(id.value).then((r) => r.milestones);
  async function addMilestone(name: string) {
    await flushSaves();
    return (await api.addMilestone(id.value, name)).milestone;
  }
  const removeMilestone = (milestoneId: string) => api.removeMilestone(id.value, milestoneId);

  /** A length to reach by a date, or none. */
  async function setDeadline(deadline: { words: number; by: string } | null) {
    const b = book.value!;
    const meta = await api.patchMeta(b.meta.id, { deadline });
    if (book.value === b) b.meta.deadline = meta.deadline;
  }

  /** Names for a new character or place, from the helper model. */
  function suggestNames(of: 'character' | 'place', what: string) {
    return ai(naming, () => api.names(id.value, { model: app.helper, kind: of, for: what }).then((r) => r.names), 'Thinking of names…');
  }

  /** Leaving a chapter that changed since its last check is when it's checked. */
  function checkOnLeave(chId: string | null) {
    const ch = chapter(chId);
    const last = ch && continuityOf(ch);
    const due = ch && wordsOf(ch) >= FOLD_MIN_WORDS && (!last || last.stale);
    if (!app.settings?.context.autoContinuity || !due || checking.running.value) return;
    const bookId = id.value;
    void checkContinuity(ch, true).then((r) => {
      const n = r?.issues.length ?? 0;
      if (!n) return;
      // It finished somewhere else in the book: say where, and offer to go.
      app.toast(`“${ch.title}”: ${n} possible continuity ${n === 1 ? 'issue' : 'issues'}.`, '', {
        label: 'Open',
        run: () => {
          app.writingTab = 'check';
          location.hash = `#/book/${bookId}/write/${ch.id}`;
        },
      });
    });
  }

  // ---------- history ----------
  // Structural changes are snapshotted by the server and can be undone.

  /** What a `versions` key is, for the author. */
  function describe(key: string) {
    if (key.startsWith('chapters/')) return `“${chapter(key.slice(9))?.title ?? 'a deleted chapter'}”`;
    return (
      (
        {
          bible: 'the story bible',
          art: 'picture placements',
          notes: 'your notes',
          plan: 'the interview',
          design: 'the page design',
        } as const
      )[key as 'bible'] ?? key
    );
  }

  /**
   * Put the book back as a snapshot found it. The outline goes back; other
   * files only if nothing changed them since, which the toast says.
   */
  async function restore(snapshotId: string) {
    await flushSaves();
    const b = book.value!;
    const r = await versioned(b, 'outline', 'The outline', null, (base) => api.restore(b.meta.id, snapshotId, base));
    if (!r) return;
    adopt(r.book);
    void app.loadBooks();
    const kept = r.kept.map(describe);
    app.toast(kept.length ? `Restored. Kept your later edits to ${kept.join(', ')}.` : 'Restored.', 'ok', undo(r.snapshot));
  }

  // ---------- drafts ----------
  // The server keeps earlier drafts of each chapter on its own (every so
  // often, and before big changes); these keep one on purpose and bring one
  // back.

  /** Keep the chapter as it's saved now (after anything pending), saying why. */
  async function keepDraft(ch: Chapter, label: string) {
    await flushSaves();
    return (await api.keepDraft(id.value, ch.id, label)).draft;
  }

  /** Put a kept draft back, keeping what's there now as a draft first. */
  async function restoreDraft(ch: Chapter, draftId: string) {
    const d = await api.draft(id.value, ch.id, draftId);
    await keepDraft(ch, 'Before bringing back a draft');
    ch.content = d.text;
    saveChapter(ch);
    await flushSaves();
    app.toast(`Brought back the draft from ${new Date(d.at).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' })}.`, 'ok');
  }

  // ---------- who appears where ----------
  // Worked out from the prose only when something asks (the Bible and
  // Outline views), so typing in a chapter doesn't pay for it.
  type Mention = { id: string; title: string; count: number };
  const index = computed(() => {
    const bible = book.value?.bible;
    const byEntry = new Map<string, Mention[]>();
    const byChapter = new Map<string, { name: string; count: number }[]>();
    if (!bible) return { byEntry, byChapter };
    for (const [list, entries] of [
      ['characters', bible.characters],
      ['locations', bible.locations],
      ['lore', bible.lore],
    ] as const) {
      for (const e of (entries ?? []) as (BibleEntry | string)[]) {
        if (typeof e === 'string' || !e.name?.trim()) continue;
        const countIn = mentionCounter(e);
        const rows: Mention[] = [];
        for (const c of chapters.value) {
          const n = countIn(c.content);
          if (!n) continue;
          rows.push({ id: c.id, title: c.title, count: n });
          if (list === 'characters') byChapter.set(c.id, [...(byChapter.get(c.id) ?? []), { name: e.name, count: n }]);
        }
        byEntry.set(`${list}\n${nameKey(e.name)}`, rows);
      }
    }
    for (const cast of byChapter.values()) cast.sort((a, b) => b.count - a.count);
    return { byEntry, byChapter };
  });

  /** The chapters naming an entry, in book order, with how often. */
  const mentionsOf = (list: 'characters' | 'locations' | 'lore', name: string) =>
    index.value.byEntry.get(`${list}\n${nameKey(name)}`) ?? [];

  /** The characters a chapter names, most-named first. */
  const castOf = (chId: string) => index.value.byChapter.get(chId) ?? [];

  /**
   * Rename `from` to `to` everywhere: prose, outline, bible and notes. Without
   * `apply`, only what would change. Applied, it can be undone from the toast.
   */
  async function renameEverywhere(from: string, to: string, apply: boolean) {
    await flushSaves();
    const r = await api.rename(id.value, { from, to, apply });
    if (apply && r.snapshot) {
      adopt(await api.book(id.value));
      app.toast(`Renamed “${from}” to “${to}” in ${r.total} ${r.total === 1 ? 'place' : 'places'}.`, 'ok', undo(r.snapshot));
    }
    return r;
  }

  /** Find (and with `apply`, replace) text in the prose; undoable. */
  async function replaceText(opts: ReplaceOptions, apply: boolean, only?: string[]) {
    await flushSaves();
    const r = await api.replaceText(id.value, { ...opts, apply, chapters: only });
    if (apply && r.snapshot) {
      adopt(await api.book(id.value));
      app.toast(`Replaced ${r.total} ${r.total === 1 ? 'match' : 'matches'} of “${opts.find}”.`, 'ok', undo(r.snapshot));
    }
    return r;
  }

  /** A toast's Undo, restoring `snapshotId`. */
  const undo = (snapshotId: string) => ({ label: 'Undo', run: () => restore(snapshotId).catch(app.fail) });

  // ---------- status and targets ----------
  const statusOf = (ch: Chapter): Status => statusFor(ch, wordsOf(ch));

  function setStatus(ch: Chapter, status: string) {
    ch.status = status;
    saveOutline();
  }

  /** A chapter's word target; 0 for none. */
  function setWordTarget(ch: Chapter, target: number) {
    ch.wordTarget = target;
    saveOutline();
  }

  // ---------- split and merge ----------

  /** Split a chapter at `at` (a UTF-16 offset); returns the new chapter's id. */
  async function splitChapter(chId: string, at: number) {
    const ch = chapter(chId);
    if (!ch) return null;
    await flushSaves();
    const b = book.value!;
    const r = await versioned(b, 'outline', 'The outline', null, (base) => api.splitChapter(b.meta.id, chId, at, base));
    if (!r) return null;
    adopt(r.book);
    app.toast(`Split “${ch.title || 'Untitled'}” in two.`, 'ok', undo(r.snapshot));
    return r.created;
  }

  /** Merge a chapter with the one after it, after asking. */
  async function mergeNext(chId: string) {
    const at = chapters.value.findIndex((c) => c.id === chId);
    const [a, b] = [chapters.value[at], chapters.value[at + 1]];
    if (!a || !b) return false;
    const yes = await app.confirm({
      title: `Merge “${a.title || 'Untitled'}” with “${b.title || 'Untitled'}”?`,
      message: `The text, summary, beats and pictures of “${b.title || 'Untitled'}” are added to the end of “${a.title || 'Untitled'}”, and it is removed. You can undo this.`,
      action: `Merge ${unit('chapters')}`,
    });
    if (!yes) return false;
    await flushSaves();
    const bk = book.value!;
    const r = await versioned(bk, 'outline', 'The outline', null, (base) => api.mergeNext(bk.meta.id, chId, base));
    if (!r) return false;
    adopt(r.book);
    app.toast(`Merged into “${a.title || 'Untitled'}”.`, 'ok', undo(r.snapshot));
    return true;
  }

  // ---------- acts ----------
  // Acts label runs of chapters; the chapter order is the book's order, so a
  // chapter changing act also moves to sit with that act's chapters.

  function updateAct(actId: string, change: Partial<Pick<Act, 'subtitle' | 'color'>>) {
    const act = acts.value.find((a) => a.id === actId);
    if (!act) return;
    Object.assign(act, change);
    saveOutline();
  }

  /** Acts are numbered by position; keep their stored titles in step. */
  function renumberActs() {
    acts.value.forEach((a, i) => (a.title = `Act ${i + 1}`));
  }

  /** Add an act at the end; returns its id. */
  function addAct() {
    const list = book.value!.outline.acts;
    const colors = app.catalog.actColors.length ? app.catalog.actColors : ['violet'];
    const act: Act = {
      id: `act-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 5)}`,
      title: '',
      subtitle: '',
      color: colors[list.length % colors.length]!,
    };
    list.push(act);
    renumberActs();
    saveOutline();
    return act.id;
  }

  /**
   * Remove an act after asking, when it has chapters: they join the act
   * before it (or after, for the first). A book keeps at least one act.
   */
  async function removeAct(actId: string) {
    const list = book.value!.outline.acts;
    const at = list.findIndex((a) => a.id === actId);
    if (at < 0 || list.length < 2) return false;
    const heir = list[at - 1] ?? list[at + 1]!;
    const members = chapters.value.filter((c) => c.actId === actId);
    const name = (a: Act, i: number) => (a.subtitle ? `“${a.subtitle}”` : `act ${i + 1}`);
    if (members.length) {
      const yes = await app.confirm({
        title: `Remove ${name(list[at]!, at)}?`,
        message: `Its ${members.length} ${units(members.length)} ${members.length === 1 ? 'moves' : 'move'} to ${name(heir, list.indexOf(heir))}. Nothing is deleted.`,
        action: 'Remove act',
      });
      if (!yes) return false;
    }
    await flushSaves();
    const removed = name(list[at]!, at);
    const snapshot = (await api.snapshot(id.value, `Remove ${removed}`)).snapshot;
    for (const c of members) c.actId = heir.id;
    list.splice(at, 1);
    renumberActs();
    saveOutline();
    app.toast(`Removed ${removed}.`, 'ok', undo(snapshot));
    return true;
  }

  /**
   * Put a chapter in an act at `slot` among that act's chapters (past the
   * end means last). An act with no chapters yet takes it where the act
   * falls in the book.
   */
  function placeInAct(chId: string, actId: string, slot: number) {
    const list = chapters.value;
    const from = list.findIndex((c) => c.id === chId);
    const order = acts.value.map((a) => a.id);
    if (from < 0 || !order.includes(actId)) return;
    const [ch] = list.splice(from, 1);
    ch!.actId = actId;
    const members = list.filter((c) => c.actId === actId);
    let to: number;
    if (slot < members.length) to = list.indexOf(members[Math.max(slot, 0)]!);
    else if (members.length) to = list.indexOf(members.at(-1)!) + 1;
    else {
      // After the last chapter of any act before this one.
      const target = order.indexOf(actId);
      to = 0;
      for (const [i, c] of list.entries()) if (order.indexOf(c.actId) <= target) to = i + 1;
    }
    list.splice(to, 0, ch!);
    saveOutline();
  }

  /** Put a chapter in another act, at the end of that act's chapters. */
  function setChapterAct(chId: string, actId: string) {
    if (chapter(chId)?.actId !== actId) placeInAct(chId, actId, Infinity);
  }

  /**
   * Move a chapter to position `to`. It joins the act of the chapter it now
   * follows (or, at the top, the one it now leads), so acts stay in order.
   */
  function moveChapter(chId: string, to: number) {
    const list = chapters.value;
    const from = list.findIndex((c) => c.id === chId);
    const target = Math.min(Math.max(to, 0), list.length - 1);
    if (from < 0 || target === from) return;
    const [ch] = list.splice(from, 1);
    list.splice(target, 0, ch!);
    const neighbour = list[target - 1] ?? list[target + 1];
    if (neighbour) ch!.actId = neighbour.actId;
    saveOutline();
  }

  /**
   * Delete a chapter after asking: out of the outline, with its prose and
   * art. Returns whether it was deleted.
   */
  async function deleteChapter(chId: string) {
    const ch = chapter(chId);
    if (!ch || !book.value) return false;
    const written = wordsOf(ch);
    const yes = await app.confirm({
      title: `Delete “${ch.title || 'Untitled'}”?`,
      message: written
        ? `Its ${nf(written)} words are deleted with it, along with any pictures placed in it. This can't be undone.`
        : `It has no words yet. Any pictures placed in it are removed too.`,
      action: `Delete ${unit('chapter')}`,
      danger: true,
    });
    if (!yes) return false;
    // A save still waiting for this chapter would write its file back.
    chapterSaves.get(chId)?.cancel();
    chapterSaves.delete(chId);
    await outlineSave.flush();
    const b = book.value;
    const r = await versioned(b, 'outline', 'The outline', null, (base) => api.deleteChapter(b.meta.id, chId, base));
    if (!r) return false;
    const prose = new Map(b.outline.chapters.map((c) => [c.id, c.content]));
    b.outline = { acts: r.outline.acts, chapters: r.outline.chapters.map((c) => ({ ...c, content: prose.get(c.id) ?? '' })) };
    delete b.versions[`chapters/${chId}`];
    Object.assign(b.versions, r.versions);
    b.art.placements = b.art.placements.filter((p) => p.chapterId !== chId);
    void app.loadBooks();
    app.toast(`Deleted “${ch.title || 'Untitled'}”.`, 'ok', undo(r.snapshot));
    return true;
  }

  /** Add a chapter at the end; returns its id, or null if the outline was taken from elsewhere instead. */
  async function addChapter() {
    await flushSaves();
    const b = book.value!;
    const list: Partial<StoredChapter>[] = chapters.value.map(stripContent);
    list.push({ title: `${unit('Chapter')} ${list.length + 1}`, actId: acts.value[0]?.id });
    const saved = await versioned(b, 'outline', 'The outline', null, (base) => api.saveOutline(b.meta.id, acts.value, list, base));
    if (!saved) return null;
    const prose = new Map(chapters.value.map((c) => [c.id, c.content]));
    book.value!.outline = { acts: saved.acts, chapters: saved.chapters.map((c) => ({ ...c, content: prose.get(c.id) ?? '' })) };
    void app.loadBooks();
    return chapters.value.at(-1)!.id;
  }

  // ---------- structure ----------
  const keptNote = (n: number) => (n ? ` · kept ${n} written ${units(n)}` : '');
  const STAGES = ['structure', 'bible', 'saving'];

  /** What a build is doing, for its progress line. */
  function stageLabel(stage: string) {
    const what =
      stage === 'bible'
        ? 'Writing the story bible…'
        : stage === 'saving'
          ? 'Saving…'
          : kind.value?.hasActs
            ? 'Building the outline…'
            : 'Laying out the spreads…';
    return `${what} (${STAGES.indexOf(stage) + 1} of ${STAGES.length})`;
  }

  let cancelBuild: (() => void) | null = null;

  /** Stop the build under way. Its model calls stop; nothing is changed unless it was already saving. */
  const stopBuild = () => cancelBuild?.();

  /** Build (or rebuild) the structure and seed the bible from the interview. */
  async function buildStructure(rebuild = false) {
    if (!book.value) return;
    if (rebuild && chapters.value.length && !(await confirmRebuild())) return;
    await ai(
      building,
      async (setLabel) => {
        let stage = '';
        const job = api.buildStructure(id.value, app.model, (s) => {
          stage = s;
          setLabel(stageLabel(s));
        });
        cancelBuild = job.cancel;
        const r = await job.result.finally(() => (cancelBuild = null));
        if (!r) {
          if (stage !== 'saving') return app.toast('Stopped. Nothing was changed.');
          // Saving can't be stopped halfway: pick up what was saved.
          await sync(['outline', 'bible']);
          return app.toast('Stopped while saving, so the new structure was kept.');
        }
        adopt(r.book);
        void app.loadBooks();
        // Remember which brief this was built from, to say when it moves on.
        if (briefText.value) {
          book.value!.plan.brief!.built = briefText.value;
          void saveBrief();
        }
        const n = chapters.value.length;
        const around = r.refrain ? ` around “${r.refrain}”` : '';
        app.toast(
          `${rebuild ? 'Rebuilt' : 'Built'} ${n} ${units(n)}${kind.value?.hasActs ? ` across ${acts.value.length} acts` : ''}${around}${keptNote(r.kept)}.`,
          'ok',
          rebuild ? undo(r.snapshot) : undefined,
        );
      },
      kind.value?.hasActs ? 'Building the outline…' : 'Laying out the spreads…',
    );
  }

  function confirmRebuild() {
    const written = writtenChapters.value.length;
    const kept = written
      ? `Your ${written} written ${units(written)} stay as they are, matched by title. The rest are planned again, and your story bible is added to, not replaced.`
      : `This replaces the ${chapters.value.length} ${units(chapters.value.length)} planned now. You haven't written any of them yet, so nothing is lost.`;
    const from = briefText.value ? 'your story brief and interview answers' : `your ${answeredCount.value} interview answers`;
    return app.confirm({ title: `Rebuild from ${from}?`, message: kept, action: 'Rebuild' });
  }

  /** Ask for a revised structure; nothing is stored until it's accepted. Can be cancelled. */
  async function refine(notes: string, targetChapters?: number) {
    await flushSaves();
    return api.refineOutline(id.value, app.model, notes, targetChapters, () => {});
  }

  async function acceptRefine(p: Proposal) {
    const r = await api.applyStructure(id.value, p);
    adopt(r.book);
    void app.loadBooks();
    app.toast(`Structure updated: ${chapters.value.length} ${units(chapters.value.length)}${keptNote(r.kept)}.`, 'ok', undo(r.snapshot));
  }

  // ---------- picture books ----------
  // ---------- page design ----------
  const designSave = useAutosave(
    ({ b, d }: { b: Book; d: Design }) => versioned(b, 'design', 'The page design', null, (base) => api.saveDesign(b.meta.id, d, base)),
    500,
    app.fail,
  );

  function setDesign(d: Design) {
    const b = book.value!;
    b.design = d;
    designSave.schedule({ b, d });
  }

  /** Let the model design the pages; returns its reasoning. The server stores the design. See also stores/design.ts. */
  async function suggestDesign(brief: string) {
    return ai(
      designing,
      async () => {
        const r = await api.suggestDesign(id.value, app.model, brief);
        book.value!.design = r.design;
        Object.assign(book.value!.versions, r.versions);
        return r.rationale;
      },
      'Designing…',
    );
  }

  async function buildVisualBible() {
    await ai(
      visual,
      async () => {
        const bible = book.value!.bible;
        const d = await api.visual(id.value, app.model, bible.characters);
        const looks = new Map(d.characters.map((c) => [nameKey(c.name), c.look]));
        for (const c of bible.characters) c.look ||= looks.get(nameKey(c.name)) || '';
        bible.characters.push(...d.characters.filter((c) => !bible.characters.some((k) => nameKey(k.name) === nameKey(c.name))));
        bible.visualStyle ||= d.style;
        if (!bible.palette?.length) bible.palette = d.palette;
        touchBible('characters', 'visualStyle', 'palette');
        await bibleSave.flush();
        app.toast('Picture guide set.', 'ok');
      },
      'Art-directing…',
    );
  }

  return {
    book,
    chapterId,
    planError,
    saveState,
    notesState,
    bibleState,
    conflict,
    sync,
    id,
    chapters,
    acts,
    kind,
    langAttrs,
    band,
    chapter,
    words,
    wordsOf,
    writtenChapters,
    unit,
    units,
    open,
    close,
    lastBook,
    opening,
    forgetLastBook,
    saveOutline,
    saveChapter,
    flushSaves,
    unsaved,
    patchMeta,
    touchBible,
    threads,
    addThread,
    removeThread,
    setThreadRole,
    findThreads,
    threadFinding,
    bibleReading,
    readBibleUpdates,
    wikiReading,
    searchWiki,
    readWiki,
    stop,
    tidying,
    tidyEntry,
    acceptProposal,
    checking,
    checkContinuity,
    critiquing,
    critique,
    voicing,
    learnVoice,
    arcReading,
    readArcs,
    addNote,
    removeNote,
    setArcStep,
    critiqueOf,
    saveNotes,
    autoLayout,
    addChapter,
    moveChapter,
    updateAct,
    addAct,
    removeAct,
    setChapterAct,
    placeInAct,
    restore,
    splitChapter,
    statusOf,
    setStatus,
    setWordTarget,
    mergeNext,
    planning,
    planDrifted,
    setPlan,
    readPlan,
    deleteChapter,
    interview,
    building,
    folding,
    visual,
    plan,
    pending,
    answeredCount,
    areas,
    settled,
    askNext,
    briefVersions,
    briefBehind,
    briefAt,
    briefText,
    briefMoved,
    briefChat,
    saveBrief,
    chooseBrief,
    clearBrief,
    editBrief,
    briefSection,
    useBriefPremise,
    characterChats,
    newCharacterChat,
    saveCharacterChats,
    dropCharacterChat,
    putCharacter,
    askThis,
    sendAnswer,
    buildStructure,
    stopBuild,
    refine,
    acceptRefine,
    memoryCoverage,
    setRecap,
    foldOnLeave,
    checkOnLeave,
    continuityOf,
    jobs,
    sweep,
    sweepShown,
    pendingRevise,
    checkBook,
    stopSweep,
    voiceChecking,
    checkVoices,
    voicesOf,
    wondering,
    whatIf,
    kit,
    kitWriting,
    writeKit,
    naming,
    suggestNames,
    warm,
    versioning,
    versionsOf,
    listMilestones,
    addMilestone,
    removeMilestone,
    setDeadline,
    renameEverywhere,
    replaceText,
    keepDraft,
    restoreDraft,
    mentionsOf,
    castOf,
    dismissIssue,
    foldEverything,
    buildVisualBible,
    designing,
    setDesign,
    suggestDesign,
  };
});
