// Plot threads: what each chapter does with them, and what's wrong with a
// thread's course through the book.
import type { StoredChapter, Thread, ThreadRole } from './types';

export const ROLES: { id: ThreadRole; label: string }[] = [
  { id: 'setup', label: 'Sets it up' },
  { id: 'advance', label: 'Moves it on' },
  { id: 'payoff', label: 'Pays it off' },
];

/** The role after `role` when a cell is clicked: none, set up, moves on, pays off, none. */
export function nextRole(role: ThreadRole | undefined): ThreadRole | undefined {
  const at = ROLES.findIndex((r) => r.id === role);
  return ROLES[at + 1]?.id;
}

/**
 * What's wrong with a thread's course through `chapters` (in book order):
 * never set up, paid off before it's set up, not paid off, or quiet for
 * long stretches. Empty when it reads well, or touches no chapter yet.
 */
export function threadNotes(t: Thread, chapters: StoredChapter[]): string[] {
  const at = chapters.map((c, i) => ({ i, title: c.title || 'Untitled', role: t.chapters[c.id] })).filter((x) => x.role);
  if (!at.length) return [];
  const first = (role: ThreadRole) => at.find((x) => x.role === role);
  const setup = first('setup');
  const payoff = first('payoff');
  const notes: string[] = [];
  if (!setup) notes.push('Never set up');
  else if (payoff && payoff.i < setup.i) notes.push(`Paid off in “${payoff.title}” before it's set up`);
  if (!payoff) notes.push('Not paid off');
  // A long silence: more than a third of the book, and at least four chapters.
  const quiet = Math.max(4, Math.ceil(chapters.length / 3));
  for (const [a, b] of at.slice(0, -1).map((x, n) => [x, at[n + 1]!] as const)) {
    if (b.i - a.i - 1 >= quiet) notes.push(`Quiet for ${b.i - a.i - 1} chapters after “${a.title}”`);
  }
  return notes;
}
