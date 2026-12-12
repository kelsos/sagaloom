// How each chapter moves, counted from its text: length, how long its
// sentences run, how much of it is dialogue, how many scenes. Then what
// stands out against the rest of the book: a chapter much longer or
// shorter than most, and runs of slow chapters (little talk, long
// sentences) in a row.

export interface Pace {
  id: string;
  title: string;
  words: number;
  /** Words per sentence, on average. */
  sentence: number;
  /** The share of words inside quote marks, 0 to 1. */
  dialogue: number;
  scenes: number;
}

export interface PaceNote {
  /** The chapters it's about, by id. */
  ids: string[];
  kind: 'long' | 'short' | 'slow';
  text: string;
}

const WORD = /[\p{L}\p{N}][\p{L}\p{N}’'-]*/gu;
const count = (s: string) => s.match(WORD)?.length ?? 0;

/** A line that only breaks scenes: "***", "* * *", "#", "⁂", "~". */
const BREAK = /^\s*(?:[*#~⁂•·-]\s*){1,5}$/;

export function pace(id: string, title: string, text: string): Pace {
  const words = count(text);
  const sentences = text.split(/[.!?…]+(?=[\s"”’)]|$)/).filter((s) => count(s) > 0).length;
  const spoken = [...text.matchAll(/“([^”]*)”|"([^"]*)"/g)].reduce((n, m) => n + count(m[1] ?? m[2] ?? ''), 0);
  const scenes = text.split('\n').filter((l) => BREAK.test(l)).length + (words ? 1 : 0);
  return {
    id,
    title,
    words,
    sentence: sentences ? words / sentences : 0,
    dialogue: words ? Math.min(1, spoken / words) : 0,
    scenes,
  };
}

const median = (xs: number[]) => {
  const s = xs.toSorted((a, b) => a - b);
  const m = s.length >> 1;
  return s.length % 2 ? s[m]! : (s[m - 1]! + s[m]!) / 2;
};

/**
 * What stands out, among the written chapters: much longer (1.6×) or
 * shorter (0.4×) than the median, and three or more slow chapters in a
 * row, each with less dialogue and longer sentences than the median.
 */
export function paceNotes(paces: Pace[], unit = 'chapter'): PaceNote[] {
  const written = paces.filter((p) => p.words > 0);
  if (written.length < 3) return [];
  const words = median(written.map((p) => p.words));
  const sentence = median(written.map((p) => p.sentence));
  const dialogue = median(written.map((p) => p.dialogue));
  const notes: PaceNote[] = [];
  const name = (p: Pace) => `“${p.title || 'Untitled'}”`;
  for (const p of written) {
    if (p.words > words * 1.6) {
      notes.push({ ids: [p.id], kind: 'long', text: `${name(p)} is ${(p.words / words).toFixed(1)}× as long as most ${unit}s.` });
    } else if (p.words < words * 0.4) {
      notes.push({ ids: [p.id], kind: 'short', text: `${name(p)} is much shorter than most ${unit}s.` });
    }
  }
  const slow = (p: Pace) => p.dialogue < dialogue && p.sentence > sentence;
  let run: Pace[] = [];
  const close = () => {
    if (run.length >= 3) {
      notes.push({
        ids: run.map((p) => p.id),
        kind: 'slow',
        text: `${run.length} slow ${unit}s in a row, from ${name(run[0]!)} to ${name(run.at(-1)!)}: less dialogue and longer sentences than most.`,
      });
    }
    run = [];
  };
  for (const p of written) {
    if (slow(p)) run.push(p);
    else close();
  }
  close();
  return notes;
}
