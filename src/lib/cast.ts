// When each character comes into the story, worked out as the server does
// (relevance::entrance in crates/sagaloom-core/src/writing/relevance.rs), so
// what the outline and bible show is what writing holds to: a character is
// left out of chapters before their entrance unless the scene names them.
import { proseTerms } from './bible';
import type { BibleEntry, Chapter } from './types';

type Planned = Pick<Chapter, 'id' | 'title' | 'summary' | 'beats' | 'pov'>;

/** What the outline plans for a chapter: its title, summary, beats and point of view. */
const planOf = (c: Planned) => [c.title, c.summary, ...(c.beats ?? []), c.pov ?? ''].join('\n');

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** Whether `text` names the entry, as whole words in any case, as the server matches a plan. */
function names(e: BibleEntry): (text: string) => boolean {
  const terms = proseTerms(e).filter((t) => t.trim());
  if (!terms.length) return () => false;
  const re = new RegExp(`(?<![\\p{L}\\p{N}])(?:${terms.map(escape).join('|')})(?![\\p{L}\\p{N}])`, 'iu');
  return (text) => re.test(text);
}

/** The first chapter whose plan names the character, as a position in the outline; -1 if none does. */
export function plannedEntrance(e: BibleEntry, chapters: Planned[]): number {
  if (!e.name.trim()) return -1;
  const named = names(e);
  return chapters.findIndex((c) => named(planOf(c)));
}

/** Where the character comes in: the chapter set as their entrance, or else as planned. -1: neither says. */
export function entranceOf(e: BibleEntry, chapters: Planned[]): number {
  const set = e.enters ? chapters.findIndex((c) => c.id === e.enters) : -1;
  return set >= 0 ? set : plannedEntrance(e, chapters);
}

/** The characters who first come into the story in each chapter, by chapter id, in bible order. */
export function arrivals(characters: BibleEntry[], chapters: Planned[]): Map<string, string[]> {
  const out = new Map<string, string[]>();
  for (const e of characters) {
    const at = entranceOf(e, chapters);
    if (at < 0) continue;
    const id = chapters[at]!.id;
    out.set(id, [...(out.get(id) ?? []), e.name]);
  }
  return out;
}
