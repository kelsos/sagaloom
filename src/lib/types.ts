// Shapes of the on-disk book format, as the API returns them. Every object is
// open (`[key: string]: unknown`) because the format is a superset: fields
// this build doesn't know about must round-trip untouched.

// The book's own shapes are generated from the Rust types in
// crates/sagaloom-core/src/domain by `cargo test` (see src/lib/generated).
// Here they are opened up, as every shape in the format is.
import type { Act as GeneratedAct } from './generated/Act';
import type { Bible as GeneratedBible } from './generated/Bible';
import type { Change as GeneratedChange } from './generated/Change';
import type { Chapter as GeneratedChapter } from './generated/Chapter';
import type { Entry } from './generated/Entry';
import type { Meta as GeneratedMeta } from './generated/Meta';
import type { Settings as GeneratedSettings } from './generated/Settings';
import type { Relationship as GeneratedRelationship } from './generated/Relationship';
import type { Thread as GeneratedThread } from './generated/Thread';
import type { TimelineEvent as GeneratedTimelineEvent } from './generated/TimelineEvent';

type Open = { [key: string]: unknown };

/** A chapter as outline.json stores it; the prose lives in its own file. */
export type StoredChapter = Omit<GeneratedChapter, 'content'> &
  Open & {
    /** Comments on passages ("check this date"), found again by their quote as the text changes. */
    marginNotes?: MarginNote[];
  };

/** A character, a location or a named piece of lore. */
export type BibleEntry = Entry & Open;

/** What a chapter does with a thread: plants it, moves it on, or resolves it. */
export type ThreadRole = 'setup' | 'advance' | 'payoff';

/** A plot thread: a mystery, a promise, a relationship that changes. `chapters` maps chapter ids to roles. */
export type Thread = GeneratedThread;
export type Change = GeneratedChange;
export type Relationship = GeneratedRelationship;
export type TimelineEvent = GeneratedTimelineEvent & Open;

export type Bible = Omit<GeneratedBible, 'characters' | 'locations' | 'lore' | 'timeline' | 'threads'> &
  Open & {
    characters: BibleEntry[];
    locations: BibleEntry[];
    /** Rules of the world. Older books store plain strings. */
    lore?: (BibleEntry | string)[];
    timeline?: TimelineEvent[];
    threads?: Thread[];
  };

export type Kind = 'novel' | 'picture';
export type Role = 'user' | 'assistant';

/** book.json: what a book is rather than what's in it. */
export type BookMeta = GeneratedMeta & Open;

/** An act: a run of chapters with a heading on the board, and once its chapters are recapped, a recap of its own. */
export type Act = GeneratedAct & Open;

/** A comment on a passage of a chapter. Offsets are UTF-16, as the editor's. */
export interface MarginNote {
  id: string;
  quote: string;
  start: number;
  end: number;
  text: string;
  /** Kept from a first reader's note or a continuity issue, if it was. */
  from?: 'reader' | 'continuity';
  at: string;
}

export interface Chapter extends StoredChapter {
  content: string;
}
/** One thing an interview answer settled, filed under the area it belongs to. */
export interface Note {
  area: string;
  fact: string;
}

export interface PlanMessage {
  role: Role;
  content: string;
  /** On a question: the area it asks about. */
  probing?: string;
  /** On an answer: what it settled. Absent on answers from before notes were kept. */
  noted?: Note[];
  /** On a question: answers offered to pick from. */
  options?: string[];
  /** On a question: the answer before it, said back. */
  readBack?: string;
}

/** The interview's next turn, as the server sends it: what the latest answer settled, and the next question. */
export interface InterviewTurn extends Required<Suggested> {
  noted: Note[];
}

/** The next question, waiting for the author to ask or skip it. */
export interface Suggested {
  question: string;
  probing: string;
  /** Answers to pick instead of typing. */
  options?: string[];
  /** The latest answer, said back in a sentence. */
  readBack?: string;
}

/** A character drafted in conversation, kept with the book until it's added or let go. */
export interface CharacterChat {
  id: string;
  /** What's being drafted: a character (the default) or a place. */
  kind?: 'character' | 'location';
  /** The bible character being reworked, if it isn't a new one. */
  about?: string;
  messages: { role: 'user' | 'assistant'; content: string }[];
  updated: string;
}

/**
 * The whole story as a brief, version by version: each model reply in
 * `messages` is a version. `chosen` (an index among the versions) is the
 * one settled on when it isn't the latest; `built` is the brief the
 * outline was last built from.
 */
export interface StoryBrief {
  /** On a version (an assistant message): how many interview answers there were when it was written. */
  messages: { role: 'user' | 'assistant'; content: string; answers?: number }[];
  chosen?: number;
  built?: string;
}

export interface Plan {
  messages: PlanMessage[];
  suggested: Suggested | null;
  /** Characters being drafted in a chat. */
  characterChats?: CharacterChat[];
  /** The story brief: drafted from the interview and reworked in a chat before the outline is built. */
  brief?: StoryBrief;
  [key: string]: unknown;
}

export interface Book {
  meta: BookMeta;
  bible: Bible;
  plan: Plan;
  notes: string;
  design: Design;
  art: { placements: Placement[] };
  assets: Asset[];
  outline: { acts: Act[]; chapters: Chapter[] };
  versions: Versions;
  /** The last continuity check of each chapter, by chapter id. */
  continuity?: Record<string, ContinuityCheck>;
}

/** A chapter's last continuity check: what it found, and which draft it read. */
export interface ContinuityCheck {
  /** The version of the chapter's text it read: compare with `versions["chapters/<id>"]`. */
  version: string;
  issues: import('./api').ContinuityIssue[];
  /** Threads the outline says this chapter sets up or pays off, which its text doesn't touch. */
  threads?: { name: string; role: ThreadRole }[];
  /** When, as an ISO time. */
  checked: string;
  /** The check kept from last time: nothing it read has changed since. */
  cached?: true;
}

/** How the book's pages are set (design.json); see `crates/sagaloom-core/src/design.rs`. */
export interface Design {
  preset: string;
  /** The preset a custom design started from; '' when none. */
  basedOn: string;
  trim: { id: string; w: number; h: number };
  margins: { top: number; bottom: number; inner: number; outer: number };
  type: {
    fontId: string;
    stack: string;
    size: number;
    leading: number;
    align: 'justify' | 'left';
    hyphens: boolean;
    indent: number;
    spacing: number;
    tracking: number;
    firstLine: 'plain' | 'smallcaps' | 'dropcap' | 'raised';
    dropcapLines: number;
  };
  opener: {
    style: 'classic' | 'modern' | 'ornament' | 'rule' | 'plain';
    align: 'center' | 'left';
    numbering: 'arabic' | 'roman' | 'words' | 'none';
    label: string;
    ornament: string;
    drop: number;
    newPage: boolean;
  };
  furniture: {
    runningHead: 'none' | 'title' | 'chapter' | 'title-chapter' | 'author-title';
    folio: 'none' | 'bottom-center' | 'bottom-outer' | 'top-outer';
    sceneBreak: string;
  };
  paper: { tint: string; ink: string; accent: string; texture: 'none' | 'paper' | 'linen' | 'vignette'; vignette: number; edges: boolean };
  view: { spread: boolean };
}

/** An illustration placed at a paragraph of the text (art.json). */
export interface Placement {
  id: string;
  assetId: string;
  chapterId: string;
  /** The paragraph it sits before. */
  para: number;
  side: 'left' | 'right' | 'full' | 'center' | 'bleed';
  width: number;
  shape: 'rect' | 'circle' | 'ellipse' | 'alpha';
  gap: number;
  radius: number;
  rotate: number;
  caption: string;
  frame: boolean;
}

/** An image or font stored with the book (assets/index.json). */
export interface Asset {
  id: string;
  name: string;
  kind: 'image' | 'font';
  mime: string;
  w: number;
  h: number;
}

export interface DesignCatalog {
  trims: { id: string; label: string; w: number; h: number }[];
  /** `bundled` faces ship with the app, so they look the same on every computer. */
  fonts: { id: string; kind: string; label: string; stack: string; bundled: boolean }[];
  ornaments: string[];
  sceneBreaks: string[];
  presets: { id: string; label: string; hint: string; design: Design }[];
  defaults: Design;
}

/**
 * The version of each file the author edits, by key: `bible`, `outline`,
 * `plan`, `notes`, `design`, `art` and `chapters/<id>`. Saves send it back so
 * the server can refuse to overwrite a change made elsewhere.
 */
export type Versions = Record<string, string>;

export interface BookSummary {
  id: string;
  title: string;
  author: string;
  genre: string;
  premise: string;
  tags: string[];
  kind: Kind;
  updatedAt: string;
  chapterCount: number;
  /** Chapters with any text in them. */
  begunCount?: number;
  /** Chapters marked done. */
  doneCount?: number;
}

export interface ModelInfo {
  name: string;
  where: 'local' | 'cloud';
  size?: number;
  family?: string;
  parameterSize?: string;
  /** Its family's own sampling for prose, when the family is known. */
  tuning?: ModelTuning | null;
}

export interface ModelTuning {
  family: string;
  temperature: number;
  top_p: number;
  top_k: number;
  min_p: number;
  repeat_penalty: number;
  presence_penalty: number;
}

/** A kind of book, as the server's catalog describes it. */
export interface KindInfo {
  id: Kind;
  label: string;
  hint: string;
  illustrated: boolean;
  unit: string;
  units: string;
  targetUnits: number;
  unitWords: number;
  hasActs: boolean;
  hasPovTense: boolean;
  structureTitle: string;
  structureNav: string;
  buildLabel: string;
  rebuildLabel: string;
  emptyTitle: string;
  emptyHint: string;
  editorPlaceholder: string;
}

export interface AgeBand {
  id: string;
  label: string;
  spreads: number;
  words: number;
}

/** A language a book can be written in: a tag ("el") and its English name. */
export interface Language {
  code: string;
  name: string;
}

/** Something a plan needs from the interview. */
export interface Area {
  id: string;
  label: string;
  needs: string;
}

/** The interview's areas: a novel's, a picture book's, one more for some genres, and what older interviews called them. */
export interface Areas {
  novel: Area[];
  picture: Area[];
  genres: { words: string[]; area: Area }[];
  older: { old: string; novel: string; picture: string }[];
}

/** The server's catalog of book kinds, age bands, interview areas, act colours and languages. */
export interface Catalog {
  kinds: KindInfo[];
  ages: AgeBand[];
  areas: Areas;
  actColors: string[];
  languages: Language[];
}

export interface Status {
  health: Health;
  models: ModelInfo[];
}

export interface Health {
  ollama: boolean;
  reason: string;
  host: string;
  cloud: { enabled: boolean; service?: string; ok?: boolean; reason?: string };
}

/** settings.json, as the core reads it. Keys this build doesn't know are kept. */
export type Settings = GeneratedSettings & Open;

export interface CloudService {
  id: string;
  label: string;
  defaultBaseUrl: string;
  hint: string;
}

export interface Info {
  name: string;
  version: string;
  formatVersion: number;
  mode: 'server' | 'desktop';
}

export type WriteAction = 'continue' | 'rewrite' | 'expand' | 'describe' | 'revise';
