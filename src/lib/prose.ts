// Things to look at again in the prose, found without a model: words
// echoed close together, filter words that put a pane of glass between the
// reader and the scene, adverbs stacked on adverbs, the author's own pet
// phrases, and long runs of dialogue with no one named. Offsets are UTF-16,
// as the editor's.

export type ProseKind = 'name' | 'repeat' | 'echo' | 'filter' | 'adverb' | 'pet' | 'speaker';

export interface ProseMark {
  start: number;
  end: number;
  kind: ProseKind;
  /** What to look at, in a few words: "“garret” used twice, 9 words apart". */
  note: string;
  /** A name slip: the name it's close to. */
  fix?: string;
}

export const PROSE_KINDS: { kind: ProseKind; label: string; hint: string }[] = [
  { kind: 'name', label: 'Name slips', hint: 'A name spelled one or two letters away from one in the bible: “Marrch” for March.' },
  { kind: 'repeat', label: 'Repeated', hint: 'A sentence that appears twice: in this chapter, or in another one.' },
  { kind: 'echo', label: 'Echoes', hint: 'The same word again within a few lines.' },
  { kind: 'filter', label: 'Filter words', hint: '“She saw”, “he felt”: telling the reader someone noticed, instead of showing it.' },
  { kind: 'adverb', label: 'Stacked adverbs', hint: '“very slowly”, “quite suddenly”: two adverbs doing one job.' },
  { kind: 'pet', label: 'Pet phrases', hint: 'Phrases you use again and again across the book.' },
  { kind: 'speaker', label: 'Who is speaking?', hint: 'Long runs of dialogue where no line says who speaks.' },
];

/** Words too common to notice when repeated. */
const COMMON = new Set(
  `about above after again against almost along also although always among another anything around because been before behind
being below beneath beside between both came cannot could did does doing done down during each either else enough even ever
every from further gave going gone good got had has have having her here hers herself him himself his how however into its
itself just know knew last least less like little made make many might more most much must myself near need never next nothing
now off once one only onto other others our ours ourselves out over own perhaps quite rather really said same say says shall
she should since some something still such than that the their theirs them themselves then there these they thing things this
those though through thus till too toward towards under until upon very want was way were what whatever when where whether
which while who whom whose why will with within without would yet you your yours yourself asked told back away look looked
looking took take come comes coming went goes left right just even turned turn`.split(/\s+/),
);

/** Words ending in -ly that aren't adverbs. */
const NOT_ADVERBS = new Set(
  `only family reply early likely belly holy ugly lonely lovely friendly silly jelly rally ally apply supply fly july emily lily
sally molly holly ally bully curly daily deadly elderly fly folly heavenly hilly jolly kindly lively manly melancholy oily
orderly poly rely scaly smelly surly woolly wobbly wrinkly costly cowardly ghastly ghostly gnarly grisly homely leisurely
likely lowly measly nightly portly prickly saintly shapely sickly sly stately timely unruly weekly yearly monthly hourly
assembly anomaly butterfly dragonfly firefly italy`.split(/\s+/),
);

const WORD = /[\p{L}][\p{L}’'-]*/gu;

/** A word's stem for echoes: lower case, no possessive, common endings off. */
export function stem(word: string) {
  const w = word
    .toLowerCase()
    .replace(/[’']s$/, '')
    .replace(/[’']/g, '');
  for (const end of ['ings', 'ing', 'edly', 'ed', 'es', 's']) {
    if (w.endsWith(end) && w.length - end.length >= 4) return w.slice(0, -end.length);
  }
  return w;
}

/**
 * The same word (by stem) again within `window` words, both marked. Names
 * the book knows (`skip`, lower case) and common words are left out:
 * repeating them is how prose works.
 */
export function echoes(text: string, skip: Set<string> = new Set(), window = 40): ProseMark[] {
  const words = [...text.matchAll(WORD)].map((m) => ({ start: m.index, end: m.index + m[0].length, word: m[0] }));
  const last = new Map<string, number>();
  const out = new Map<number, ProseMark>();
  words.forEach((w, i) => {
    const lower = w.word.toLowerCase();
    if (lower.length < 4 || COMMON.has(lower) || skip.has(lower)) return;
    const key = stem(w.word);
    if (COMMON.has(key) || skip.has(key)) return;
    const before = last.get(key);
    last.set(key, i);
    if (before === undefined || i - before > window) return;
    const gap = i - before;
    const note = `“${words[before]!.word.toLowerCase()}” used twice, ${gap} ${gap === 1 ? 'word' : 'words'} apart`;
    if (!out.has(before)) out.set(before, { start: words[before]!.start, end: words[before]!.end, kind: 'echo', note });
    out.set(i, { start: w.start, end: w.end, kind: 'echo', note });
  });
  return [...out.values()].toSorted((a, b) => a.start - b.start);
}

const PERCEIVE =
  'saw|see|sees|seeing|heard|hear|hears|felt|feel|feels|noticed|notice|notices|realised|realized|realise|realize|wondered|wonder|watched|watch|watches|seemed|seems|knew|decided|could see|could hear|could feel|could smell|could tell|began to|started to';
const FILTER = new RegExp(`\\b(?:I|he|she|they|we|you)\\s+(?:${PERCEIVE})\\b`, 'gi');

/** "She saw", "he felt", "I could hear": the scene told through someone noticing it. */
export function filterWords(text: string): ProseMark[] {
  return [...text.matchAll(FILTER)].map((m) => ({
    start: m.index,
    end: m.index + m[0].length,
    kind: 'filter' as const,
    note: `“${m[0]}”: could the scene simply happen?`,
  }));
}

const INTENSIFIERS = new Set(['very', 'really', 'quite', 'rather', 'so', 'too', 'extremely', 'incredibly', 'terribly', 'awfully', 'truly']);
const isAdverb = (w: string) => {
  const l = w.toLowerCase();
  return l.length > 4 && l.endsWith('ly') && !NOT_ADVERBS.has(l);
};

/** Two adverbs in a row: "very slowly", "suddenly quietly". */
export function stackedAdverbs(text: string): ProseMark[] {
  const words = [...text.matchAll(WORD)];
  const out: ProseMark[] = [];
  for (let i = 1; i < words.length; i++) {
    const [a, b] = [words[i - 1]!, words[i]!];
    const between = text.slice(a.index + a[0].length, b.index);
    if (!/^\s+$/.test(between) || !isAdverb(b[0])) continue;
    if (INTENSIFIERS.has(a[0].toLowerCase()) || isAdverb(a[0])) {
      out.push({ start: a.index, end: b.index + b[0].length, kind: 'adverb', note: `“${a[0]} ${b[0]}”: one stronger word?` });
    }
  }
  return out;
}

export interface PetPhrase {
  phrase: string;
  count: number;
  /** In how many chapters. */
  chapters: number;
}

/**
 * Three-word phrases the author returns to across the book: used at least
 * `min` times, in more than one chapter, and not made only of common words.
 */
export function petPhrases(chapters: string[], min = 4, most = 12): PetPhrase[] {
  const counts = new Map<string, { count: number; in: Set<number> }>();
  chapters.forEach((text, c) => {
    // Phrases don't run across sentences.
    for (const sentence of text.split(/[.!?…;:\n]+/)) {
      const words = (sentence.match(WORD) ?? []).map((w) => w.toLowerCase().replace(/’/g, "'"));
      for (let i = 0; i + 3 <= words.length; i++) {
        const three = words.slice(i, i + 3);
        if (three.every((w) => COMMON.has(w) || w.length < 4)) continue;
        const key = three.join(' ');
        const e = counts.get(key) ?? { count: 0, in: new Set<number>() };
        e.count++;
        e.in.add(c);
        counts.set(key, e);
      }
    }
  });
  return [...counts]
    .filter(([, e]) => e.count >= min && e.in.size > 1)
    .map(([phrase, e]) => ({ phrase, count: e.count, chapters: e.in.size }))
    .toSorted((a, b) => b.count - a.count || a.phrase.localeCompare(b.phrase))
    .slice(0, most);
}

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** Where the pet phrases are in one chapter. */
export function petMarks(text: string, phrases: PetPhrase[]): ProseMark[] {
  return phrases.flatMap((p) => {
    const words = p.phrase.split(' ').map((w) => escape(w).replace(/'/g, "['’]"));
    const re = new RegExp(`(?<![\\p{L}])${words.join('[\\s]+')}(?![\\p{L}])`, 'giu');
    return [...text.matchAll(re)].map((m) => ({
      start: m.index,
      end: m.index + m[0].length,
      kind: 'pet' as const,
      note: `“${p.phrase}”: ${p.count} times in ${p.chapters} chapters`,
    }));
  });
}

/** Paragraphs that are only speech: nothing outside the quote marks says who. */
function untagged(paragraph: string) {
  if (!/[“"]/.test(paragraph)) return null;
  const outside = paragraph.replace(/“[^”]*(”|$)/g, ' ').replace(/"[^"]*("|$)/g, ' ');
  return !/[\p{L}]{2,}/u.test(outside);
}

/**
 * Runs of dialogue paragraphs with no tag or action naming the speaker:
 * two speakers trading lines read fine for a while, so the paragraphs from
 * the `after`th untagged line on are marked.
 */
export function unclearSpeakers(text: string, after = 4): ProseMark[] {
  const out: ProseMark[] = [];
  let run = 0;
  let at = 0;
  for (const line of text.split('\n')) {
    const start = at;
    at += line.length + 1;
    if (!line.trim()) continue;
    const bare = untagged(line);
    run = bare ? run + 1 : 0;
    if (bare && run >= after) {
      const lead = line.length - line.trimStart().length;
      out.push({ start: start + lead, end: start + line.trimEnd().length, kind: 'speaker', note: `${run} lines in a row without a name` });
    }
  }
  return out;
}

/**
 * How many single-letter edits (adding, dropping, changing or swapping two
 * letters) turn `a` into `b`, up to `most`; `most + 1` if more.
 */
export function edits(a: string, b: string, most = 2) {
  if (Math.abs(a.length - b.length) > most) return most + 1;
  const d = Array.from({ length: a.length + 1 }, (_row, i) => Array.from({ length: b.length + 1 }, (_cell, j) => (i ? (j ? 0 : i) : j)));
  for (let i = 1; i <= a.length; i++) {
    for (let j = 1; j <= b.length; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      d[i]![j] = Math.min(d[i - 1]![j]! + 1, d[i]![j - 1]! + 1, d[i - 1]![j - 1]! + cost);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) d[i]![j] = Math.min(d[i]![j]!, d[i - 2]![j - 2]! + 1);
    }
  }
  return Math.min(d[a.length]![b.length]!, most + 1);
}

/**
 * Capitalised words one letter from a name the bible knows (two, for a name
 * of seven letters or more), starting with the same letter: "Marrch" for
 * March. Words the book also uses in lower case (`ordinary`) are words, not
 * names, and are left alone.
 */
export function nameSlips(text: string, names: string[], ordinary: Set<string>): ProseMark[] {
  const parts = [...new Set(names.flatMap((n) => n.split(/[\s-]+/)).filter((p) => p.length >= 4 && /^\p{Lu}/u.test(p)))];
  const known = new Set(parts.map((p) => p.toLowerCase()));
  const out: ProseMark[] = [];
  for (const m of text.matchAll(/\p{Lu}[\p{L}’']+/gu)) {
    const word = m[0].replace(/[’']s$/, '');
    const lower = word.toLowerCase();
    if (word.length < 4 || known.has(lower) || ordinary.has(lower)) continue;
    const near = parts.find((p) => p[0] === word[0] && edits(lower, p.toLowerCase()) <= (p.length >= 7 ? 2 : 1));
    if (near) out.push({ start: m.index, end: m.index + word.length, kind: 'name', note: `“${word}”: did you mean ${near}?`, fix: near });
  }
  return out;
}

/** Words the book uses in lower case: ordinary words, not names. */
export function ordinaryWords(texts: string[]) {
  const out = new Set<string>();
  for (const t of texts) for (const m of t.matchAll(/(?<![\p{L}])\p{Ll}[\p{L}’']*/gu)) out.add(m[0]);
  return out;
}

/** A sentence as it's compared: lower case, letters and spaces only. */
const sentenceKey = (s: string) =>
  s
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s]/gu, '')
    .replace(/\s+/g, ' ')
    .trim();

/** Sentences of eight words or more, with where each is. */
function longSentences(text: string) {
  return [...text.matchAll(/[^.!?…\n]+[.!?…]*["”’]?/g)]
    .map((m) => {
      const lead = m[0].length - m[0].trimStart().length;
      const body = m[0].trim();
      return { start: m.index + lead, end: m.index + lead + body.length, key: sentenceKey(body) };
    })
    .filter((s) => s.key.split(' ').length >= 8);
}

/** Every long sentence in the other chapters, by its key, with the chapter titles it's in. */
export function sentenceIndex(chapters: { id: string; title: string; text: string }[]) {
  const index = new Map<string, { id: string; title: string }[]>();
  for (const c of chapters) {
    for (const s of longSentences(c.text)) {
      const list = index.get(s.key) ?? [];
      if (!list.some((x) => x.id === c.id)) list.push({ id: c.id, title: c.title });
      index.set(s.key, list);
    }
  }
  return index;
}

/**
 * Sentences of eight words or more that appear twice: in this chapter, or
 * in another (`others`, from `sentenceIndex` without this chapter). The
 * leftovers of a split, a merge or a pasted draft.
 */
export function repeats(text: string, others: Map<string, { id: string; title: string }[]>): ProseMark[] {
  const sentences = longSentences(text);
  const here = new Map<string, number>();
  for (const s of sentences) here.set(s.key, (here.get(s.key) ?? 0) + 1);
  return sentences.flatMap((s) => {
    const elsewhere = others.get(s.key) ?? [];
    if ((here.get(s.key) ?? 0) < 2 && !elsewhere.length) return [];
    const where = elsewhere.length ? `Also in ${elsewhere.map((c) => `“${c.title || 'Untitled'}”`).join(', ')}` : 'Twice in this chapter';
    return [{ start: s.start, end: s.end, kind: 'repeat' as const, note: `${where}.` }];
  });
}

/** Everything in one chapter, by kind. */
export function proseMarks(
  text: string,
  opts: {
    skip: Set<string>;
    phrases: PetPhrase[];
    names: string[];
    ordinary: Set<string>;
    others: Map<string, { id: string; title: string }[]>;
  },
): Record<ProseKind, ProseMark[]> {
  return {
    name: nameSlips(text, opts.names, opts.ordinary),
    repeat: repeats(text, opts.others),
    echo: echoes(text, opts.skip),
    filter: filterWords(text),
    adverb: stackedAdverbs(text),
    pet: petMarks(text, opts.phrases),
    speaker: unclearSpeakers(text),
  };
}
