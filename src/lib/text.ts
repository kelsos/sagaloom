// Small text helpers: word counts, titles, number formats, and where the
// model's prose ends. The diff lives in diff.ts and the splice cleanup in
// splice.ts.

/** Word count, without building an array of every word. */
export function wc(text: string | undefined | null) {
  if (!text) return 0;
  const word = /\S+/g;
  let n = 0;
  while (word.exec(text)) n++;
  return n;
}

/** A title without the number a model puts in front: "3. ", "Chapter 3: ", "Chapter IV –". */
export const cleanTitle = (title: string | undefined | null) =>
  (title ?? '')
    .trim()
    .replace(/^(?:chapter\s+(?:\d+|[ivxlc]+)|\d+)\s*[-–—.:)]\s*/i, '')
    .trim() || 'Untitled';

const numberFormat = new Intl.NumberFormat();
export const nf = (n: number) => numberFormat.format(n);
/** A token count, short: 840, 6.1k, 32k. */
export const tokensShort = (n: number) => (n >= 10_000 ? `${Math.floor(n / 1000)}k` : n >= 1000 ? `${(n / 1000).toFixed(1)}k` : `${n}`);

/** Model tokens as words, shortened: about three words to four tokens. */
export const tokensAsWords = (n: number) => tokensShort(Math.round(n * 0.75));

/** Case-insensitive, trimmed key for matching names and titles. */
export const nameKey = (s: string | undefined | null) => (s ?? '').trim().toLowerCase();

/** Add a line to a notes box, the way the chip buttons do. */
export const appendLine = (text: string, line: string) => (text.trim() ? `${text.replace(/\s*$/, '')}\n${line}` : line);

/**
 * Word counts that are only recomputed when a text changes. Rendering the
 * chapter list or dragging a card then costs a lookup per chapter, not a
 * split of the whole book.
 */
export function wordCounter() {
  const cache = new Map<string, { text: string; n: number }>();
  const count = (key: string, text: string) => {
    const hit = cache.get(key);
    if (hit && hit.text === text) return hit.n;
    const n = wc(text);
    cache.set(key, { text, n });
    return n;
  };
  return Object.assign(count, { clear: () => cache.clear() });
}

/** Ends a sentence: its mark, then any closing quotes or brackets. */
const SENTENCE_END = /[.!?…]["”’)\]]*$/;

/** Whether text ends at the end of a sentence (or a line of dialogue). */
export const endsWhole = (text: string) => SENTENCE_END.test(text.trimEnd());

/**
 * Text cut back to its last whole sentence, when the model stopped part way
 * through one (it ran out of room, or rambled off). Left as it is when it
 * already ends whole, or when cutting would lose more than `most` of it.
 */
export function wholeSentences(text: string, most = 0.5) {
  const t = text.trimEnd();
  if (!t || endsWhole(t)) return t;
  let cut = -1;
  for (const m of t.matchAll(/[.!?…]["”’)\]]*(?=\s)/g)) cut = m.index + m[0].length;
  return cut > 0 && cut >= t.length * (1 - most) ? t.slice(0, cut) : t;
}

/** The first paragraph with words in it. */
export const firstParagraph = (text: string) => text.split(/\n\s*\n/).find((p) => p.trim()) ?? '';
