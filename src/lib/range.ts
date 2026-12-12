// Keeping a passage's offsets right while the author types elsewhere: a
// suggestion's passage, the last change made. Each edit is found as the
// span where the text before and after it differ.

/** Where an edit happened: `[at, at + removed)` in the old text became `added` characters. */
export interface Edit {
  at: number;
  removed: number;
  added: number;
}

/** The one span that differs between two versions of a text, or null if they're the same. */
export function editBetween(before: string, after: string): Edit | null {
  if (before === after) return null;
  let at = 0;
  const most = Math.min(before.length, after.length);
  while (at < most && before.charCodeAt(at) === after.charCodeAt(at)) at++;
  let tail = 0;
  while (tail < most - at && before.charCodeAt(before.length - 1 - tail) === after.charCodeAt(after.length - 1 - tail)) tail++;
  return { at, removed: before.length - at - tail, added: after.length - at - tail };
}

/**
 * A passage's offsets after an edit. An edit before it moves it, one after
 * it leaves it, one inside it stretches or shrinks it; `touched` says the
 * passage's own words changed.
 */
export function shiftRange(range: [number, number], e: Edit): { range: [number, number]; touched: boolean } {
  const [s, end] = range;
  const editEnd = e.at + e.removed;
  const by = e.added - e.removed;
  if (editEnd <= s) return { range: [s + by, end + by], touched: false };
  if (e.at >= end) return { range: [s, end], touched: false };
  // Overlapping: keep what's left of the passage, with the edit inside it.
  const start = Math.min(s, e.at);
  return { range: [start, Math.max(start, end + by, e.at + e.added)], touched: true };
}
