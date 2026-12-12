// The word diff shown when the model revises a passage: what stayed, what
// went, what came in. Myers' algorithm over words and the spaces between
// them, so the result reads as the author's own text with changes marked.

export type Seg = { type: 'same' | 'ins' | 'del'; text: string };

/** Words and the runs of space between them, both kept as tokens. */
const tokens = (s: string) => s.split(/(\s+)/).filter((t) => t !== '');

/** Past this many edits the texts share too little to mark up, and the search would cost too much memory. */
const MOST_EDITS = 2000;

/**
 * The shortest edit from `a` to `b` (Myers, "An O(ND) Difference Algorithm
 * and Its Variations", 1986), as the moves taken: one entry per token of
 * the result, each 'same', 'del' or 'ins'. Beyond MOST_EDITS, all of `a`
 * goes and all of `b` comes in.
 */
function shortestEdit(a: string[], b: string[]): Seg['type'][] {
  const n = a.length;
  const m = b.length;
  const max = n + m;
  const replaced = (): Seg['type'][] => [...Array<Seg['type']>(n).fill('del'), ...Array<Seg['type']>(m).fill('ins')];
  // v[k + mid]: the furthest x reached on diagonal k (k = x - y), for k in -max-1..max+1.
  const mid = max + 1;
  const v = new Int32Array(2 * mid + 1);
  // trace[d]: v as step d found it, only diagonals -d-1..d+1 (all it reads).
  const trace: Int32Array[] = [];
  let found = n === 0 && m === 0;
  for (let d = 0; d <= max && !found; d++) {
    if (d > MOST_EDITS) return replaced();
    trace.push(v.slice(mid - d - 1, mid + d + 2));
    for (let k = -d; k <= d; k += 2) {
      const down = k === -d || (k !== d && v[k - 1 + mid]! < v[k + 1 + mid]!);
      let x = down ? v[k + 1 + mid]! : v[k - 1 + mid]! + 1;
      let y = x - k;
      while (x < n && y < m && a[x] === b[y]) {
        x++;
        y++;
      }
      v[k + mid] = x;
      if (x >= n && y >= m) {
        found = true;
        break;
      }
    }
  }
  // Walk back from the end through each step's furthest points.
  const moves: Seg['type'][] = [];
  let x = n;
  let y = m;
  for (let d = trace.length - 1; d >= 0; d--) {
    const at = (k: number) => trace[d]![k + d + 1]!;
    const k = x - y;
    const down = k === -d || (k !== d && at(k - 1) < at(k + 1));
    const prevK = down ? k + 1 : k - 1;
    const prevX = at(prevK);
    const prevY = prevX - prevK;
    while (x > prevX && y > prevY) {
      moves.push('same');
      x--;
      y--;
    }
    if (d > 0) moves.push(down ? 'ins' : 'del');
    x = prevX;
    y = prevY;
  }
  return moves.toReversed();
}

export function diffSegments(before: string, after: string): Seg[] {
  const a = tokens(before);
  const b = tokens(after);
  // A revision mostly keeps its start and end: diff only the middle.
  let start = 0;
  while (start < a.length && start < b.length && a[start] === b[start]) start++;
  let end = 0;
  while (end < a.length - start && end < b.length - start && a[a.length - 1 - end] === b[b.length - 1 - end]) end++;
  const midA = a.slice(start, a.length - end);
  const midB = b.slice(start, b.length - end);

  const out: Seg[] = [];
  const add = (type: Seg['type'], text: string) => {
    const last = out.at(-1);
    if (last?.type === type) last.text += text;
    else out.push({ type, text });
  };
  for (const t of a.slice(0, start)) add('same', t);
  let i = 0;
  let j = 0;
  for (const move of shortestEdit(midA, midB)) {
    if (move === 'same') {
      add('same', midA[i++]!);
      j++;
    } else if (move === 'del') add('del', midA[i++]!);
    else add('ins', midB[j++]!);
  }
  for (const t of a.slice(a.length - end)) add('same', t);
  return out;
}

const words = (s: string) => s.match(/\S+/g)?.length ?? 0;

/**
 * Marked-up changes help while the revision is still mostly the original.
 * Once most words are new, or the changes are scattered all through it, the
 * marks are noise and the two versions read better side by side.
 */
export function wordDiff(before: string, after: string): { mode: 'inline'; segs: Seg[] } | { mode: 'blocks' } {
  const segs = diffSegments(before, after);
  const size = Math.max(words(before), words(after), 1);
  const kept = segs.reduce((n, s) => (s.type === 'same' ? n + words(s.text) : n), 0);
  const runs = segs.filter((s, i) => s.type !== 'same' && (i === 0 || segs[i - 1]!.type === 'same')).length;
  const scattered = runs > Math.max(12, size / 8);
  return kept / size < 0.4 || scattered ? { mode: 'blocks' } : { mode: 'inline', segs };
}
