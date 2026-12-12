// Fitting a rewritten passage back into the gap it came from. Models asked
// to rewrite a passage often repeat the words on either side of it, copy
// whole paragraphs from around it, or stop mid-phrase; each of those would
// show as a seam in the prose.

/** A word as compared across the seam: lower case, letters and digits. */
const plain = (w: string) => w.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '');

/** The words of a text with where each starts, so a cut keeps the text as written. */
function wordsAt(text: string) {
  return [...text.matchAll(/\S+/g)].map((m) => ({ key: plain(m[0]), at: m.index }));
}

const same = (a: { key: string }[], b: { key: string }[]) => a.length === b.length && a.every((w, i) => w.key === b[i]!.key);

/**
 * Words at the start of `text` that repeat the end of the text before the
 * gap ("…she watched the door" + "the door closed" → "closed"). The longest
 * repeat wins, up to a dozen words, and at least one word is always left.
 */
export function stripLeadingEcho(text: string, before: string) {
  const mine = wordsAt(text);
  const theirs = wordsAt(before);
  for (let k = Math.min(12, theirs.length, mine.length - 1); k > 0; k--) {
    const head = mine.slice(0, k);
    if (head.some((w) => w.key) && same(head, theirs.slice(-k))) return text.slice(mine[k]!.at).trim();
  }
  return text;
}

/**
 * Where `text` runs on into the words after the gap: the opening of
 * `after`, four words or more, found among the last words of `text`. The
 * text is cut there.
 */
export function stripTrailingEcho(text: string, after: string) {
  const mine = wordsAt(text);
  const opening = wordsAt(after)
    .slice(0, 8)
    .filter((w) => w.key);
  if (opening.length < 4) return text;
  const from = Math.max(1, mine.length - 80);
  for (let i = from; i <= mine.length - 4; i++) {
    const run = Math.min(opening.length, mine.length - i);
    if (run >= 4 && same(mine.slice(i, i + run), opening.slice(0, run))) return text.slice(0, mine[i]!.at).trimEnd();
  }
  return text;
}

/** Words a sentence can't stop on: articles, joining words, prepositions, possessives and helpers. */
const CANT_END = new Set(
  `a an the this that these those my your his her its our their whose
   and or but nor so yet because although though if unless until while whereas
   of to in on at by for from with without into onto upon over under about after before between through toward towards than as like
   is are was were be been being am has have had do does did will would shall should can could may might must`.split(/\s+/),
);

/** Text without the punctuation and loose words that would leave it hanging. */
function untrail(text: string) {
  let out = text.trimEnd();
  for (let left = 6; left > 0; left--) {
    out = out.replace(/[\s,;:–—-]+$/, '');
    const last = out.match(/(?:^|\s)([\p{L}']+)$/u);
    if (!last || !CANT_END.has(last[1]!.toLowerCase())) break;
    out = out.slice(0, last.index);
  }
  return out;
}

/**
 * The end of the rewrite as it meets the text after it: nothing left
 * hanging, and no full stop when the text after carries on the sentence
 * (it starts in lower case or with a comma).
 */
function meet(text: string, after: string) {
  const out = untrail(text);
  return /^\s*(?:[,;:]|\p{Ll})/u.test(after) ? untrail(out.replace(/[.!?…]+$/, '')) : out;
}

const flat = (s: string) =>
  s
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s]/gu, '')
    .replace(/\s+/g, ' ')
    .trim();

/**
 * Drop paragraphs the model copied from the text around the passage: a
 * small model asked to rewrite one sentence sometimes hands back the
 * paragraphs before or after it too. Only runs of three words or more, so
 * a lone "Yes." the author also wrote elsewhere stays.
 */
export function dropCopiedParagraphs(text: string, around: string) {
  const known = flat(around);
  return text
    .split(/\n\s*\n/)
    .filter((p) => {
      const f = flat(p);
      return f.split(' ').length < 3 || !known.includes(f);
    })
    .join('\n\n');
}

/**
 * A continuation without what it copied from the text before it. Small
 * models often start by writing out the last sentence, or the whole last
 * paragraph, again before going on. Three words or more are needed, so a
 * continuation that happens to begin with the last word stays as it is.
 * When the copy carries on into a sentence of its own ("…wet sand, her
 * boots sinking."), the rest of that sentence goes too: it would start
 * mid-sentence after a full stop.
 */
export function continuationClean(text: string, before: string) {
  const out = dropCopiedParagraphs(text.trim(), before).trim();
  if (!before.trim()) return out;
  const cut = copiedOpening(out, before);
  if (cut < 3) return out;
  let stripped = out.slice(wordsAt(out)[cut]!.at).trim();
  if (/[.!?…]["”’)]*\s*$/.test(before) && /^[\p{Ll},;:]/u.test(stripped)) {
    const end = stripped.search(/[.!?…]["”’)]*\s+(?=\S)/u);
    if (end < 0) return out;
    stripped = stripped.slice(end).replace(/^[.!?…]["”’)]*\s+/u, '');
  }
  return stripped;
}

/**
 * How many words at the start of `text` copy the end of `before`. A copy
 * may change a word here and there (a model retyping a sentence slips), so
 * one word in eight may differ, as long as the copy's first and last words
 * match. The longest copy wins; at least one word is always left.
 */
function copiedOpening(text: string, before: string) {
  const mine = wordsAt(text);
  const theirs = wordsAt(before);
  for (let k = Math.min(150, theirs.length, mine.length - 1); k >= 3; k--) {
    const tail = theirs.slice(-k);
    if (mine[0]!.key !== tail[0]!.key || mine[k - 1]!.key !== tail[k - 1]!.key) continue;
    const differ = tail.filter((w, i) => w.key !== mine[i]!.key).length;
    if (differ <= Math.floor(k / 8)) return k;
  }
  return 0;
}

/** A passage rewrite, cleaned so it drops into the gap without seams. */
export function spliceClean(text: string, before: string, after: string) {
  let out = dropCopiedParagraphs(text.trim(), `${before}\n${after}`).trim();
  if (before.trim()) out = stripLeadingEcho(out, before);
  if (after.trim()) out = stripTrailingEcho(out, after);
  return meet(out, after);
}
