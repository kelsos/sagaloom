// Phrases the author keeps typing as directions or revision notes ("cut the
// adverbs", "more dread"), offered back as one-click chips once used twice.

export type Phrases = Record<string, { n: number; at: number }>;

/** At most this many are remembered; the least used, longest ago, go first. */
const LIMIT = 60;

const clean = (s: string) => s.trim().replace(/\s+/g, ' ');

/** `store` with each of `texts` counted once more. */
export function remember(store: Phrases, texts: string[], now = Date.now()): Phrases {
  const next = { ...store };
  for (const raw of texts) {
    const t = clean(raw);
    if (t.length < 3 || t.length > 120) continue;
    // The same phrase typed in another case counts as one.
    const key = Object.keys(next).find((k) => k.toLowerCase() === t.toLowerCase()) ?? t;
    next[key] = { n: (next[key]?.n ?? 0) + 1, at: now };
  }
  const keys = Object.keys(next);
  if (keys.length > LIMIT) {
    keys
      .toSorted((a, b) => next[a]!.n - next[b]!.n || next[a]!.at - next[b]!.at)
      .slice(0, keys.length - LIMIT)
      .forEach((k) => delete next[k]);
  }
  return next;
}

/** The phrases to offer: used at least twice, most used then most recent first. */
export function top(store: Phrases, count: number): string[] {
  return Object.entries(store)
    .filter(([, v]) => v.n >= 2)
    .toSorted(([, a], [, b]) => b.n - a.n || b.at - a.at)
    .slice(0, count)
    .map(([k]) => k);
}

/** Notes as separate phrases: one per line, and a list's items without their bullets. */
export function lines(notes: string): string[] {
  return notes
    .split('\n')
    .map((l) => l.replace(/^\s*(?:[-*•]|\d+[.)])\s*/, ''))
    .filter((l) => l.trim());
}
