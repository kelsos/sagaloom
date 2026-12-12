// Small helpers for editing the story bible.
import { nextTick, toRaw } from 'vue';
import type { BibleProposal, ContinuityIssue } from './api';
import { nameKey } from './text';
import type { Bible, BibleEntry, TimelineEvent } from './types';

/** Focus the last field matching `selector` in `root` once Vue has drawn it: for a row just added. */
export async function focusLast(root: HTMLElement | undefined, selector: string) {
  await nextTick();
  const all = root?.querySelectorAll<HTMLElement>(selector);
  all?.[all.length - 1]?.focus();
}

/** "a, b , ,c" as ["a", "b", "c"]. */
export const splitList = (s: string) =>
  s
    .split(',')
    .map((x) => x.trim())
    .filter(Boolean);

// A stable key per entry object, for v-for: entries have no ids of their
// own, and keying by index reuses the wrong card's state after a removal.
const keys = new WeakMap<object, number>();
let next = 0;
export function entryKey(entry: object) {
  // The same key for an object and its reactive proxy.
  const e = toRaw(entry);
  let k = keys.get(e);
  if (k === undefined) keys.set(e, (k = ++next));
  return k;
}

/** Whether an entry or event mentions `query` in any of its text. */
export function matches(e: BibleEntry | TimelineEvent, query: string) {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  const hit = (v: unknown): boolean =>
    typeof v === 'string'
      ? v.toLowerCase().includes(q)
      : Array.isArray(v)
        ? v.some(hit)
        : !!v && typeof v === 'object' && Object.values(v).some(hit);
  return hit(e);
}

/** Fill in the lists a bible may lack, and turn older books' plain-string lore into entries. */
export function normalize(b: Bible) {
  b.characters ??= [];
  b.locations ??= [];
  b.timeline ??= [];
  b.themes ??= [];
  b.lore ??= [];
  for (const c of b.characters) c.relationships ??= [];
  // Only replace the list when there's something to convert, so a watcher
  // calling this doesn't trigger itself.
  if (b.lore.some((l) => typeof l === 'string')) b.lore = b.lore.map((l) => (typeof l === 'string' ? { name: '', description: l } : l));
  for (const e of [...b.characters, ...b.locations, ...(b.lore as BibleEntry[])]) e.changes ??= [];
}

/** A character renamed: relationships that named them follow. */
export function renameInRelationships(characters: BibleEntry[], from: string, to: string) {
  const key = nameKey(from);
  if (!key || from === to) return;
  for (const c of characters) for (const r of c.relationships ?? []) if (nameKey(r.with) === key) r.with = to;
}

/** A description with facts added after it. */
export const withFacts = (before: string, facts: string[]) => [before.trim(), ...facts].filter(Boolean).join(' ');

/**
 * Put an accepted proposal into the bible: an event on the timeline, or the
 * proposal's facts (the ones the author kept) after an entry's description.
 * Returns the field it changed, for saving. An entry that has gone (or been
 * renamed) since is added anew.
 */
export function applyProposal(b: Bible, p: BibleProposal): keyof Bible {
  normalize(b);
  if (p.kind === 'event') {
    b.timeline!.push({ when: p.when, what: p.what, chapter: p.chapter });
    return 'timeline';
  }
  if (p.kind === 'thread') {
    const t = b.threads?.find((x) => x.id === p.id);
    if (t) t.chapters[p.chapter] = p.role;
    return 'threads';
  }
  const key = ({ character: 'characters', location: 'locations', lore: 'lore' } as const)[p.kind];
  const list = b[key] as BibleEntry[];
  let e = p.existing ? list.find((x) => nameKey(x.name) === nameKey(p.name)) : undefined;
  if (!e) {
    e = p.kind === 'character' ? { name: p.name, description: '', relationships: [] } : { name: p.name, description: '' };
    list.push(e);
  }
  // A change holds from its chapter on; the rest was always so.
  const changing = p.chapter ? p.facts.filter((f) => f.change) : [];
  // A fact the entry already says word for word isn't added again: a card
  // added to an entry it wasn't matched to wasn't checked against it.
  const said = e.description ?? '';
  e.description = withFacts(
    said,
    p.facts.filter((f) => !changing.includes(f) && !said.includes(f.fact)).map((f) => f.fact),
  );
  if (changing.length) e.changes = [...(e.changes ?? []), ...changing.map((f) => ({ chapter: p.chapter!, fact: f.fact }))];
  if (p.link && !e.sources?.includes(p.link)) e.sources = [...(e.sources ?? []), p.link];
  for (const r of p.relationships ?? []) {
    const rels = (e.relationships ??= []);
    const same = rels.find((x) => nameKey(x.with) === nameKey(r.with));
    // What the author wrote stays; what's new goes after it.
    const had = same?.is?.trim() ?? '';
    if (same) same.is = !had ? r.is : had.includes(r.is) ? had : `${had}; ${r.is}`;
    else rels.push({ with: r.with, is: r.is });
  }
  const lines = (p.lines ?? []).filter((l) => !e.lines?.includes(l));
  if (lines.length) e.lines = [...(e.lines ?? []), ...lines];
  if (p.voice) e.voice = p.voice;
  const aliases = (p.aliases ?? []).filter((a) => ![e.name, ...(e.aliases ?? [])].some((x) => nameKey(x) === nameKey(a)));
  if (aliases.length) e.aliases = [...(e.aliases ?? []), ...aliases];
  if (p.look) e.look = withFacts(e.look ?? '', [p.look]);
  if (p.role && !e.role?.trim()) e.role = p.role;
  return key;
}

/**
 * Where a continuity issue's words are in `text` now: at its offsets if
 * they still hold them, else wherever the words have moved to. Null if
 * they've been edited away.
 */
export function issueAt(text: string, i: ContinuityIssue): [number, number] | null {
  return quoteAt(text, i);
}

/** Leading words that aren't a name on their own ("Old Laurence", "The Post Office"). */
const TITLES = new Set([
  'the',
  'old',
  'young',
  'little',
  'mr',
  'mrs',
  'ms',
  'dr',
  'sir',
  'lady',
  'lord',
  'king',
  'queen',
  'saint',
  'st',
  'captain',
  'aunt',
  'uncle',
  'professor',
]);

/** Two-letter words prose uses all the time: a first name like these ("An Nguyen") would match every "an". */
const SHORT_WORDS = new Set('a am an as at be by do go he hi if in is it me my no of oh ok on or so to up us we'.split(' '));

/** Whether a word of a name can stand for the whole: three letters or more, or two that aren't an everyday word ("Jo"). */
const namesAlone = (w: string) => w.length >= 3 || (w.length === 2 && !SHORT_WORDS.has(w.toLowerCase()));

/**
 * What prose may call an entry: its name, its aliases, a first name ("Jo"
 * for "Jo March"), the name after a title ("Laurence" for "Old Laurence") and a
 * surname ("Snape"). As the server's context filter matches them.
 */
export function proseTerms(e: BibleEntry): string[] {
  const name = e.name.trim();
  const out = new Set<string>([name, ...(e.aliases ?? []).map((a) => a.trim())]);
  const words = name.split(/\s+/);
  if (words.length > 1) {
    const [first, ...rest] = words;
    if (TITLES.has(first!.toLowerCase())) out.add(rest.join(' '));
    else if (namesAlone(first!)) out.add(first!);
    const last = words.at(-1)!;
    if (namesAlone(last) && !TITLES.has(last.toLowerCase())) out.add(last);
  }
  return [...out].filter(Boolean);
}

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/**
 * An entry's mentions in prose: whole words; capitalised names matched as
 * written (so "Will" isn't "will"), lower-case aliases ("the writer") in any
 * case.
 */
function mentionPatterns(e: BibleEntry): RegExp[] {
  const terms = proseTerms(e).toSorted((a, b) => b.length - a.length);
  const build = (ts: string[], flags: string) =>
    ts.length ? [new RegExp(`(?<![\\p{L}\\p{N}])(?:${ts.map(escape).join('|')})(?![\\p{L}\\p{N}])`, `gu${flags}`)] : [];
  return [
    ...build(
      terms.filter((t) => /^\p{Lu}/u.test(t)),
      '',
    ),
    ...build(
      terms.filter((t) => !/^\p{Lu}/u.test(t)),
      'i',
    ),
  ];
}

/** A counter of an entry's mentions in prose (see `mentionPatterns`). */
export function mentionCounter(e: BibleEntry): (text: string) => number {
  const patterns = mentionPatterns(e);
  return (text) => patterns.reduce((n, re) => n + (text.match(re)?.length ?? 0), 0);
}

/** Where `text` names any of `entries`: ranges, in order, the longest first where two overlap. */
export function mentionRanges<T extends { entry: BibleEntry }>(text: string, entries: T[]): (T & { start: number; end: number })[] {
  const found: (T & { start: number; end: number })[] = [];
  for (const item of entries)
    if (item.entry.name.trim())
      for (const re of mentionPatterns(item.entry))
        for (const m of text.matchAll(re)) found.push({ ...item, start: m.index, end: m.index + m[0].length });
  const sorted = found.toSorted((a, b) => a.start - b.start || b.end - a.end);
  const out: typeof found = [];
  for (const f of sorted) if (!out.length || f.start >= out.at(-1)!.end) out.push(f);
  return out;
}

/** What a highlight is: a search match (`found` is the current one), the passage a suggestion is for, the last change put in, a continuity issue, a margin note, a line out of voice, or something in the prose. */
export type MarkKind = 'find' | 'found' | 'target' | 'recent' | 'issue' | 'note' | 'voice' | import('./prose').ProseKind;

export interface MarkPart {
  text: string;
  /** Highlighted words. */
  mark?: MarkKind;
  /** What the highlight is about, shown on hover. */
  tip?: string;
  /** Index into the mentions given: a name to show the card of. */
  mention?: number;
}

/** Which highlight wins where two overlap: what's being searched for, the author's own findings, then the prose. */
const RANK: Record<MarkKind, number> = {
  found: -4,
  find: -3,
  target: -2,
  recent: -1,
  issue: 0,
  note: 1,
  voice: 2,
  name: 3,
  repeat: 4,
  speaker: 5,
  echo: 6,
  filter: 7,
  adverb: 8,
  pet: 9,
};

/**
 * The text cut into parts for the editor's mirror: highlights (issues, then
 * notes, then the rest, where they overlap), then names outside them. A
 * trailing zero-width space keeps a final newline's line.
 */
export function markParts(
  text: string,
  highlights: { start: number; end: number; mark: MarkKind; tip?: string }[],
  mentions: { start: number; end: number }[],
): MarkPart[] {
  const spans: { start: number; end: number; mark?: MarkKind; tip?: string; mention?: number }[] = [];
  const free = (s: number, e: number) => spans.every((x) => e <= x.start || s >= x.end);
  for (const h of highlights.toSorted((a, b) => RANK[a.mark] - RANK[b.mark] || a.start - b.start))
    if (h.end > h.start && free(h.start, h.end)) spans.push({ ...h });
  mentions.forEach((m, i) => free(m.start, m.end) && spans.push({ start: m.start, end: m.end, mention: i }));
  const parts: MarkPart[] = [];
  let at = 0;
  for (const s of spans.toSorted((a, b) => a.start - b.start)) {
    if (s.start > at) parts.push({ text: text.slice(at, s.start) });
    const part: MarkPart = { text: text.slice(s.start, s.end) };
    if (s.mark) part.mark = s.mark;
    else part.mention = s.mention;
    if (s.tip) part.tip = s.tip;
    parts.push(part);
    at = s.end;
  }
  parts.push({ text: `${text.slice(at)}\u200b` });
  return parts;
}

/** Where a quoted passage is now: at its offsets if they still hold, else wherever the quote moved. */
export function quoteAt(text: string, q: { quote: string; start: number; end: number }): [number, number] | null {
  if (q.quote && text.slice(q.start, q.end) === q.quote) return [q.start, q.end];
  const at = q.quote ? text.indexOf(q.quote) : -1;
  return at < 0 ? null : [at, at + q.quote.length];
}
