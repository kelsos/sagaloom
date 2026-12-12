// Where a chapter is in the writing. Stored as the chapter's `status`
// (older books only ever set it to "planned").

import type { Chapter } from './types';

export const STATUSES = [
  { id: 'planned', label: 'Planned', dot: 'bg-line' },
  { id: 'drafting', label: 'Drafting', dot: 'bg-amber' },
  { id: 'revising', label: 'Revising', dot: 'bg-teal' },
  { id: 'done', label: 'Done', dot: 'bg-green' },
] as const;

export type Status = (typeof STATUSES)[number]['id'];

/**
 * A chapter's status: as set, except that a "planned" chapter with words in
 * it is being drafted, whether or not anyone said so.
 */
export function statusOf(ch: Chapter, words: number): Status {
  const set = STATUSES.find((s) => s.id === ch.status)?.id ?? 'planned';
  return set === 'planned' && words > 0 ? 'drafting' : set;
}

export const statusInfo = (s: Status) => STATUSES.find((x) => x.id === s)!;
