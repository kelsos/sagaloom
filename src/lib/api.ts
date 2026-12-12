// Typed wrappers over the API. AI calls are scoped to a book: the server reads the book itself
// and, for structure and memory, stores the result in one transaction.

import type { WriteBody } from './generated/WriteBody';
import { ApiError, mediaUrl, toApiError, transport, type Versioned } from './transport';
import type {
  ContinuityCheck,
  Act,
  Bible,
  BibleEntry,
  Book,
  BookMeta,
  BookSummary,
  Catalog,
  Chapter,
  CloudService,
  Asset,
  Design,
  DesignCatalog,
  Info,
  Plan,
  Settings,
  Status,
  StoredChapter,
  InterviewTurn,
  Thread,
  ThreadRole,
  Versions,
  WriteAction,
} from './types';
import type { PartRecap } from './generated/PartRecap';

export type { Versioned };

const get = <T>(p: string) => transport.request<T>('GET', p);
const post = <T>(p: string, b?: unknown) => transport.request<T>('POST', p, b ?? {});
const put = <T>(p: string, b: unknown) => transport.request<T>('PUT', p, b);
const patch = <T>(p: string, b: unknown) => transport.request<T>('PATCH', p, b);
const del = <T>(p: string) => transport.request<T>('DELETE', p);

/** Fetch once and share the answer; a failure is retried next time. */
function once<T>(load: () => Promise<T>) {
  let pending: Promise<T> | null = null;
  return () =>
    (pending ??= load().catch((e: unknown) => {
      pending = null;
      throw e;
    }));
}

export const stripContent = ({ content: _content, ...rest }: Chapter): StoredChapter => rest;

/** The book as it was before a structural change. */
export interface Snapshot {
  id: string;
  at: string;
  label: string;
  /** Chapters in the outline then. */
  chapters: number;
}

/** A chapter's summary and beats as the model reads them from its prose. */
/** A change to the bible read from a chapter; nothing is stored until accepted. */
export type BibleProposal =
  | {
      kind: 'character' | 'location' | 'lore';
      /** The bible's name for it, when `existing`. */
      name: string;
      existing: boolean;
      /** From a wiki, when not `existing`: an entry that may be the same one under a shorter name. */
      likely?: string;
      /** Its description now; the facts are added after it. */
      before: string;
      /**
       * What's new, each with where it came from (a sentence, or the infobox),
       * and whether `chapter` is where it becomes true (a change from then on).
       */
      facts: { fact: string; source: string; change?: boolean }[];
      /** From a chapter: which one. */
      chapter?: string;
      /** From a wiki: the page, kept on the entry for attribution. */
      link?: string;
      /** From a wiki: who they are to people in its Relationships section, with what it says. */
      relationships?: { with: string; is: string; source: string }[];
      /** From a wiki: lines the page shows them saying. */
      lines?: string[];
      /** From a wiki: how they speak, if the page says. */
      voice?: string;
      /** From a wiki's infobox: other names, not ones the entry has. */
      aliases?: string[];
      /** From a wiki's infobox: hair, eyes, height, added to their look. */
      look?: string;
      /** From a wiki's infobox: their one job, when the entry has no role. */
      role?: string;
      /** Fan fiction: how the entry already differs from canon, shown beside canon facts. */
      divergence?: string;
    }
  | { kind: 'event'; when: string; what: string; chapter: string }
  /** A plot thread the chapter touches in a way the board doesn't say yet: `was` is what it says now. */
  | { kind: 'thread'; id: string; name: string; role: ThreadRole; was: ThreadRole | null; source: string; chapter: string };

/** An earlier draft of a chapter, kept: when, how long, and why. */
export interface Draft {
  id: string;
  at: string;
  words: number;
  label: string;
}

/** What a rename touches: each chapter naming it, and the count in the bible, outline and notes. */
export interface RenamePreview {
  chapters: { id: string; title: string; count: number; sample: string }[];
  elsewhere: number;
  total: number;
  /** Once applied: the history snapshot to undo it. */
  snapshot?: string;
}

export interface ReplaceOptions {
  find: string;
  with: string;
  matchCase: boolean;
  wholeWords: boolean;
}

/** What a find and replace touches in the prose: each chapter with matches, a few passages from it. */
export interface ReplacePreview {
  chapters: { id: string; title: string; count: number; samples: string[] }[];
  total: number;
  snapshot?: string;
}

/** A page found on a wiki. */
export interface WikiResult {
  title: string;
  snippet: string;
}

/** A place where a chapter contradicts the bible: UTF-16 offsets into the saved text, and the words there. */
export interface ContinuityIssue {
  start: number;
  end: number;
  quote: string;
  problem: string;
  fact: string;
}

export type CritiqueKind = 'works' | 'pacing' | 'clarity' | 'interest' | 'dialogue' | 'character';

/** A first reader's note on one sentence; offsets are UTF-16, as the editor's. */
export interface CritiqueNote {
  kind: CritiqueKind;
  note: string;
  quote: string;
  start: number;
  end: number;
}

export interface Critique {
  notes: CritiqueNote[];
  ending: { pull: 'strong' | 'some' | 'weak'; why: string } | null;
  /** The reading kept from last time: nothing it read has changed since. */
  cached?: true;
}

/** A line of dialogue that doesn't sound like who says it; offsets are UTF-16. */
export interface VoiceSlip {
  speaker: string;
  why: string;
  quote: string;
  start: number;
  end: number;
}

export interface VoiceCheck {
  slips: VoiceSlip[];
  /** How many paragraphs with speech were read. */
  lines: number;
  cached?: true;
}

/** Somewhere the story could go from here. */
export interface Direction {
  title: string;
  what: string;
}

export type KitPieceName = 'synopsis' | 'blurb' | 'query';

/** A synopsis, blurb or query letter, with what the check found in it. */
export interface KitPiece {
  piece: KitPieceName;
  text: string;
  issues: ContinuityIssue[];
  /** Names it uses that the book never does. */
  strangers: string[];
}

/** The book as it was at a named point, to compare with now. */
export interface Milestone {
  id: string;
  name: string;
  at: string;
  words: number;
  chapters: { id: string; title: string; words: number }[];
}

export interface Kit {
  pieces: KitPiece[];
  words: number;
  cached?: true;
  /** Why the pieces couldn't be read against the bible, when they couldn't. */
  unchecked?: string;
}

/** The author's voice as read from their chapters: what was measured, and a style guide from it. */
export interface Voice {
  measures: string[];
  rules: { rule: string; example: string }[];
  guide: string;
}

/** Words added each day, oldest first, and the run of days with any. */
export interface WritingLog {
  days: { date: string; words: number }[];
  today: number;
  streak: number;
}

/** A deleted book, kept for a while in case it's wanted back. */
export interface TrashedBook {
  trashId: string;
  id: string;
  title: string;
  author: string;
  chapterCount: number;
  deletedAt: string;
}

export interface ReportTest {
  ok: boolean;
  note: string;
  wordsPerSecond?: number;
}

/** How a model did on what Sagaloom asks of it. */
export interface ModelReport {
  checking: ReportTest;
  reading: ReportTest;
  writing: ReportTest;
  at: string;
}

/** Where a character stands by a chapter's end, read from its text. */
export interface ArcStep {
  name: string;
  stands: string;
  quote: string;
}

export interface ChapterPlan {
  summary: string;
  beats: string[];
  /** The chapter's words when it was read. */
  words: number;
}

/** A structure the model proposed from refine notes, not yet stored. */
export interface Proposal {
  acts: { id: string; subtitle: string }[];
  chapters: { title: string; summary?: string; beats?: string[]; act?: number }[];
}

/** What went with a generation: the bible entries sent, of how many. */
export interface WriteContext {
  bible: string[];
  of: number;
  /** About how many tokens the request took, of the model's room here (when known). */
  tokens?: number;
  limit?: number | null;
  /** What was left out to make it fit. */
  leftOut?: string[];
}

/** Where in the saved chapter a generation applies (UTF-16 offsets). */
export type WriteRange = Pick<WriteBody, 'start' | 'end'>;

const book = (id: string) => `/books/${id}`;

/** A long model job the server streams (build, refine): its stages as they happen, then its result. */
export interface Job<T> {
  /** The result, or null if the job was cancelled. */
  result: Promise<T | null>;
  cancel: () => void;
}

/** A job's stage, and words for the author when it has them ("Reading 42 sentences…"). */
export type OnStage = (stage: string, detail?: string) => void;

function job<T>(path: string, body: unknown, onStage: OnStage): Job<T> {
  let failure: unknown = null;
  let done: { result: T } | null = null;
  const handle = transport.stream(path, body, (line) => {
    try {
      const j = JSON.parse(line) as { stage?: string; detail?: string; error?: string; done?: boolean; result?: T };
      if (j.error) failure = j;
      else if (j.stage) onStage(j.stage, j.detail);
      else if (j.done) done = { result: j.result as T };
    } catch {
      /* a non-JSON line */
    }
  });
  const result = handle.done.then(({ cancelled }) => {
    if (cancelled) return null;
    if (failure) throw toApiError(502, failure, 'The model call failed');
    if (!done) throw new ApiError('The server stopped before the job finished.', 502);
    return done.result;
  });
  return { result, cancel: handle.cancel };
}

/** A chat reply streamed as NDJSON lines; a mid-stream failure fails `done` with `failed` as its message. */
function chatStream(path: string, body: unknown, onText: (text: string) => void, failed: string) {
  let failure: unknown = null;
  const handle = transport.stream(path, body, (line) => {
    try {
      const j = JSON.parse(line) as { message?: { content?: string }; error?: string };
      if (j.error) failure = j;
      else if (j.message?.content) onText(j.message.content);
    } catch {
      /* a non-JSON line */
    }
  });
  const done = handle.done.then((r) => {
    if (failure) throw toApiError(502, failure, failed);
    return r;
  });
  return { done, cancel: handle.cancel };
}

export const api = {
  info: () => get<Info>('/info'),
  status: () => get<Status>('/status'),
  catalog: () => get<Catalog>('/catalog'),
  cloudServices: () => get<{ services: CloudService[] }>('/cloud/services'),

  settings: () => get<Settings>('/settings'),
  saveSettings: (s: Settings) => put<Settings>('/settings', s),
  resetSettings: () => post<Settings>('/settings/reset'),

  books: () => get<{ books: BookSummary[] }>('/books'),
  createBook: (b: Partial<BookMeta>) => post<BookMeta>('/books', b),
  book: (id: string) => get<Book>(book(id)),
  /** Moves the book to the trash; `trashId` brings it back. */
  deleteBook: (id: string) => del<{ trashId: string | null }>(book(id)),
  /** Words added each day across every book, the last 30 days. */
  writingLog: () => get<WritingLog>('/writing-log'),
  /** Back up every book changed since its last backup, now. */
  backUp: () => post<{ folder: string; written: { id: string; title: string; file: string }[] }>('/backup'),
  trash: () => get<{ books: TrashedBook[]; days: number }>('/trash'),
  restoreTrash: (trashId: string) => post<BookMeta>(`/trash/${encodeURIComponent(trashId)}/restore`),
  purgeTrash: (trashId: string) => del(`/trash/${encodeURIComponent(trashId)}`),
  patchMeta: (id: string, p: Partial<BookMeta>) => patch<BookMeta>(`${book(id)}/meta`, p),
  /** Snapshots taken before structural changes, newest first. */
  history: (id: string) => get<{ history: Snapshot[] }>(`${book(id)}/history`),
  /** Snapshot the outline before a change made here (removing an act). */
  snapshot: (id: string, label: string) => post<{ snapshot: string }>(`${book(id)}/history`, { label }),
  /**
   * Put the book back as a snapshot found it; `base` is the outline's version.
   * `kept` lists files left as they are because they were edited since.
   */
  restore: (id: string, snapshotId: string, base?: string) =>
    transport.save<{ book: Book; kept: string[]; snapshot: string }>('POST', `${book(id)}/history/${snapshotId}/restore`, {}, base),
  /** The current version of every file in the book (see `Book.versions`). */
  versions: (id: string) => get<Versions>(`${book(id)}/versions`),

  // Saves of what the author edits are based on the version last loaded
  // (`base`); the server refuses one that would overwrite a change made
  // elsewhere, with code `conflict`.
  /** Merge fields into the bible; fields not sent are left alone. */
  patchBible: (id: string, b: Partial<Bible>, base?: string) => transport.save<Bible>('PATCH', `${book(id)}/bible`, b, base),
  saveOutline: (id: string, acts: Act[], chapters: Partial<StoredChapter>[], base?: string) =>
    transport.save<{ acts: Act[]; chapters: StoredChapter[] }>('PUT', `${book(id)}/outline`, { acts, chapters }, base),
  savePlan: (id: string, p: Plan, base?: string) => transport.save<Plan>('PUT', `${book(id)}/plan`, p, base),
  saveNotes: (id: string, notes: string, base?: string) => transport.save('PUT', `${book(id)}/notes`, { notes }, base),
  /** Plot threads found in the outline. Not stored until the author adds them. */
  suggestThreads: (id: string, model: string) => post<{ threads: Omit<Thread, 'id'>[] }>(`${book(id)}/threads/suggest`, { model }),
  /** A chapter's summary and beats read from its saved prose. Not stored until accepted. */
  chapterPlan: (id: string, chapterId: string, model: string) => post<ChapterPlan>(`${book(id)}/chapters/${chapterId}/plan`, { model }),
  /** What a chapter adds to or changes in the bible. Not stored until accepted. */
  bibleUpdates: (id: string, chapterId: string, model: string, onStage: OnStage) =>
    job<{ proposals: BibleProposal[] }>(`${book(id)}/chapters/${chapterId}/bible-updates`, { model }, onStage),
  /** Pages on a MediaWiki wiki (Fandom, Wikipedia…) matching `q`. */
  wikiSearch: (wiki: string, q: string) =>
    get<{ results: WikiResult[] }>(`/wiki/search?wiki=${encodeURIComponent(wiki)}&q=${encodeURIComponent(q)}`),
  /** One wiki page read into a proposal for a character, location or lore entry. Not stored until accepted. */
  wikiRead: (id: string, body: { wiki: string; title: string; kind: 'character' | 'location' | 'lore'; model: string }, onStage: OnStage) =>
    job<{ proposal: BibleProposal | null; title: string; url: string }>(`${book(id)}/wiki/read`, body, onStage),
  /** One entry's description rewritten compactly, with any names or numbers it dropped. Not stored. */
  tidyEntry: (id: string, body: { kind: 'character' | 'location' | 'lore'; name: string; model: string }, onStage: OnStage) =>
    job<{ before: string; after: string; dropped: string[] }>(`${book(id)}/bible/tidy`, body, onStage),
  /** A chapter's kept drafts, newest first (without their text). */
  drafts: (id: string, chapterId: string) => get<{ drafts: Draft[] }>(`${book(id)}/chapters/${chapterId}/drafts`),
  /** One kept draft, with its text. */
  draft: (id: string, chapterId: string, draftId: string) =>
    get<Draft & { text: string }>(`${book(id)}/chapters/${chapterId}/drafts/${draftId}`),
  /** Keep the chapter's saved text as a draft now; null if there was nothing new to keep. */
  keepDraft: (id: string, chapterId: string, label: string) =>
    post<{ draft: Draft | null }>(`${book(id)}/chapters/${chapterId}/drafts`, { label }),
  /** Rename a name everywhere; without `apply`, only what would change. */
  rename: (id: string, body: { from: string; to: string; apply: boolean }) => post<RenamePreview>(`${book(id)}/rename`, body),
  replaceText: (id: string, body: ReplaceOptions & { apply: boolean; chapters?: string[] }) =>
    post<ReplacePreview>(`${book(id)}/replace`, body),
  /** Where a chapter contradicts the bible or the story so far. */
  modelReports: () => get<{ reports: Record<string, ModelReport> }>('/models/reports'),
  testModel: (model: string, onStage: OnStage) => job<{ model: string; report: ModelReport }>('/models/report', { model }, onStage),
  learnVoice: (id: string, model: string, onStage: OnStage) => job<Voice>(`${book(id)}/voice`, { model }, onStage),
  readArcs: (id: string, chapterId: string, model: string, onStage: OnStage) =>
    job<{ steps: ArcStep[] }>(`${book(id)}/chapters/${chapterId}/arcs`, { model }, onStage),
  // A reading of unchanged text comes back as it was last time (`cached`);
  // `fresh` asks for another reading anyway.
  critique: (id: string, chapterId: string, model: string, onStage: OnStage, fresh = false) =>
    job<Critique>(`${book(id)}/chapters/${chapterId}/critique`, { model, fresh }, onStage),
  continuity: (id: string, chapterId: string, model: string, onStage: OnStage, fresh = false) =>
    job<ContinuityCheck>(`${book(id)}/chapters/${chapterId}/continuity`, { model, fresh }, onStage),
  /** Lines of dialogue that don't sound like who says them, by the bible's voice notes. */
  voices: (id: string, chapterId: string, model: string, onStage: OnStage, fresh = false) =>
    job<VoiceCheck>(`${book(id)}/chapters/${chapterId}/voices`, { model, fresh }, onStage),
  /** Three directions the story could take from the end of the chapter's text. */
  whatIf: (id: string, body: { model: string; chapterId: string; instruction?: string }) =>
    post<{ directions: Direction[] }>(`${book(id)}/what-if`, body),
  /** A synopsis, blurb and query letter from the outline, checked against the bible. */
  kit: (id: string, model: string, onStage: OnStage, fresh = false) => job<Kit>(`${book(id)}/kit`, { model, fresh }, onStage),
  /** Names for a new character or place that fit the setting. */
  names: (id: string, body: { model: string; kind: 'character' | 'place'; for: string }) =>
    post<{ names: string[] }>(`${book(id)}/names`, body),
  /** Delete a chapter, its prose and its art; `base` is the outline's version. */
  deleteChapter: (id: string, chapterId: string, base?: string) =>
    transport.save<{ outline: { acts: Act[]; chapters: StoredChapter[] }; versions: Versions; snapshot: string }>(
      'DELETE',
      `${book(id)}/chapters/${chapterId}`,
      undefined,
      base,
    ),
  /** Split a chapter at a UTF-16 offset into its saved prose; `base` is the outline's version. */
  splitChapter: (id: string, chapterId: string, at: number, base?: string) =>
    transport.save<{ book: Book; created: string; snapshot: string }>('POST', `${book(id)}/chapters/${chapterId}/split`, { at }, base),
  /** Merge a chapter with the one after it. */
  mergeNext: (id: string, chapterId: string, base?: string) =>
    transport.save<{ book: Book; snapshot: string }>('POST', `${book(id)}/chapters/${chapterId}/merge-next`, {}, base),
  saveChapter: (id: string, chapterId: string, content: string, base?: string) =>
    transport.save('PUT', `${book(id)}/chapters/${chapterId}`, { content }, base),

  saveDesign: (id: string, d: Design, base?: string) => transport.save<Design>('PUT', `${book(id)}/design`, d, base),
  designCatalog: once(() => get<DesignCatalog>('/design/catalog')),
  designPreset: (presetId: string) => get<Design>(`/design/preset/${presetId}`),
  /** The model designs the pages from the book's genre, tone and themes; the server stores it. */
  suggestDesign: (id: string, model: string, brief: string) =>
    post<{ design: Design; rationale: string; versions: Versions }>(`${book(id)}/design/suggest`, { model, brief }),
  /** Pick a file and add it to the book's assets. Null if cancelled. */
  uploadAsset: (id: string, kind: Asset['kind'], extensions: string[]) =>
    transport.upload<Asset>(`${book(id)}/assets?kind=${kind}`, extensions),
  /** Where an asset's bytes load from, for `<img>` and `@font-face`. */
  assetUrl: (id: string, assetId: string) => mediaUrl(`${book(id)}/assets/${assetId}/raw`),

  exportEpub: (id: string) => transport.download(`${book(id)}/export.epub`),
  exportZip: (id: string) => transport.download(`${book(id)}/export.zip`),
  /** The manuscript in standard manuscript format, as a Word file. */
  exportDocx: (id: string) => transport.download(`${book(id)}/export.docx`),
  milestones: (id: string) => get<{ milestones: Milestone[] }>(`${book(id)}/milestones`),
  addMilestone: (id: string, name: string) => post<{ milestone: Milestone }>(`${book(id)}/milestones`, { name }),
  removeMilestone: (id: string, milestoneId: string) => del(`${book(id)}/milestones/${milestoneId}`),
  /** Load the writing model and read this chapter's prompt ahead, so Continue starts sooner. */
  warm: (id: string, model: string, chapterId: string) => post<{ ok: boolean; ms: number }>(`${book(id)}/warm`, { model, chapterId }),
  /** Install a model into Ollama, its download reported as it goes. */
  pullModel: (model: string, onStage: OnStage) => job<{ model: string }>('/models/pull', { model }, onStage),
  /** Three ways to write a selected passage. */
  passageVersions: (id: string, body: { model: string; chapterId: string; start: number; end: number; instruction: string }) =>
    post<{ versions: string[] }>(`${book(id)}/write/versions`, body),
  /** A book zip, or a manuscript (Word, Markdown, plain text) made into a new book. */
  importBooks: () => transport.upload<{ books: BookMeta[]; chapters?: number }>('/import', ['zip', 'docx', 'md', 'markdown', 'txt']),

  nextQuestion: (id: string, model: string) => post<InterviewTurn>(`${book(id)}/plan/next-question`, { model }),
  /** Build the structure from the interview and store it; the result is the updated book. */
  buildStructure: (id: string, model: string, onStage: (stage: string) => void) =>
    job<{ book: Book; kept: number; refrain: string; snapshot: string }>(`${book(id)}/plan/build`, { model }, onStage),
  refineOutline: (id: string, model: string, notes: string, targetChapters: number | undefined, onStage: (stage: string) => void) =>
    job<Proposal>(`${book(id)}/plan/refine-outline`, { model, notes, targetChapters }, onStage),
  applyStructure: (id: string, proposal: Proposal) =>
    post<{ book: Book; kept: number; snapshot: string }>(`${book(id)}/plan/apply`, proposal),
  visual: (id: string, model: string, characters: { name: string }[]) =>
    post<{ style: string; palette: string[]; characters: { name: string; look: string }[] }>(`${book(id)}/plan/visual`, {
      model,
      characters,
    }),
  /** Recap a chapter for the story so far; the server stores it on the chapter and rebuilds the book's summary. */
  fold: (id: string, model: string, chapterId: string) =>
    post<{
      recap: string;
      runningSummary: string;
      summarizedWords: number;
      summarizedPrint: string[];
      recapParts: PartRecap[];
      acts: { id: string; recap: string; recapPrint: string }[];
      versions: Versions;
    }>(`${book(id)}/summary`, {
      model,
      chapterId,
    }),

  /** What a generation would carry (bible entries, tokens of room, what would be left out), without running it. */
  writePreview: (id: string, body: WriteBody & { action: WriteAction }) => post<WriteContext>(`${book(id)}/write/preview`, body),

  /** A character or place chat's next draft, streamed; `onText` gets each piece. `about` names one to rework. */
  characterChat: (
    id: string,
    body: { model: string; kind?: 'character' | 'location'; about?: string; messages: { role: string; content: string }[] },
    onText: (text: string) => void,
  ) => chatStream(`${book(id)}/character/chat`, body, onText, 'The character chat failed'),

  /** The story brief's next version, streamed; `onText` gets each piece. */
  briefChat: (id: string, body: { model: string; messages: { role: string; content: string }[] }, onText: (text: string) => void) =>
    chatStream(`${book(id)}/brief/chat`, body, onText, 'The story brief failed'),

  /** A character draft read into bible fields; nothing is stored. */
  characterFields: (id: string, body: { model: string; kind?: 'character' | 'location'; drafts: string[] }) =>
    post<{ entry: BibleEntry }>(`${book(id)}/character/fields`, body),

  /** A suggestion fixed with notes, the rest kept word for word; `missed` counts changes not found in it. */
  fixDraft: (id: string, chapterId: string, body: { model: string; draft: string; notes: string; start: number }) =>
    post<{ text: string; missed: number }>(`${book(id)}/chapters/${chapterId}/fix`, body),

  /** Stream a generation for a saved chapter; `onText` gets each piece. */
  write(
    id: string,
    body: WriteBody & { action: WriteAction; instruction: string },
    onText: (text: string) => void,
    onContext?: (c: WriteContext) => void,
  ) {
    let failure: unknown = null;
    const handle = transport.stream(`${book(id)}/write`, body, (line) => {
      try {
        const j = JSON.parse(line) as { message?: { content?: string }; error?: string; context?: WriteContext };
        if (j.error) failure = j;
        else if (j.context) onContext?.(j.context);
        else if (j.message?.content) onText(j.message.content);
      } catch {
        /* a non-JSON line */
      }
    });
    // A mid-stream failure carries the same error code as any other call.
    const done = handle.done.then((r) => {
      if (failure) throw toApiError(502, failure, 'The model stopped partway');
      return r;
    });
    return { done, cancel: handle.cancel };
  },
};
