// Searching one chapter's text in the editor: every match, as offsets.

export interface FindOptions {
  matchCase?: boolean;
  wholeWords?: boolean;
}

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** Every place `query` occurs, in order and not overlapping. Whole words don't run into letters or digits either side. */
export function findAll(text: string, query: string, opts: FindOptions = {}): [number, number][] {
  if (!query) return [];
  const body = escape(query);
  const re = new RegExp(opts.wholeWords ? `(?<![\\p{L}\\p{N}])${body}(?![\\p{L}\\p{N}])` : body, opts.matchCase ? 'gu' : 'giu');
  return [...text.matchAll(re)].map((m) => [m.index, m.index + m[0].length]);
}

/** The match to start on: the first at or after `at`, else the first. -1 with none. */
export function nearest(matches: [number, number][], at: number) {
  if (!matches.length) return -1;
  const i = matches.findIndex(([s]) => s >= at);
  return i < 0 ? 0 : i;
}

/** The text with every match replaced. */
export function replaceAll(text: string, matches: [number, number][], by: string) {
  let out = '';
  let at = 0;
  for (const [s, e] of matches) {
    out += text.slice(at, s) + by;
    at = e;
  }
  return out + text.slice(at);
}
