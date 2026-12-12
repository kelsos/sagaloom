// Whether a new name would be confused with one the book has: the same
// name, the same sound (by Soundex), or the same start. Readers skim names
// by their first letters and their shape, so "Jo" and "Josephine" blur.

const plain = (s: string) =>
  s
    .normalize('NFD')
    .replace(/\p{M}/gu, '')
    .toLowerCase()
    .replace(/[^a-z\s'-]/g, '')
    .trim();

/** The American Soundex code of a word: "Robert" and "Rupert" are both R163. */
export function soundex(word: string) {
  const w = plain(word).replace(/[^a-z]/g, '');
  if (!w) return '';
  const code = (c: string) =>
    'bfpv'.includes(c)
      ? '1'
      : 'cgjkqsxz'.includes(c)
        ? '2'
        : 'dt'.includes(c)
          ? '3'
          : c === 'l'
            ? '4'
            : 'mn'.includes(c)
              ? '5'
              : c === 'r'
                ? '6'
                : '';
  let out = w[0]!.toUpperCase();
  let last = code(w[0]!);
  for (const c of w.slice(1)) {
    const d = code(c);
    if (d && d !== last) out += d;
    // H and W don't separate letters with the same code; vowels do.
    if (!'hw'.includes(c)) last = d;
    if (out.length === 4) break;
  }
  return out.padEnd(4, '0');
}

/** A name's first word: the part a reader takes it by. */
const given = (name: string) => plain(name).split(/[\s-]+/)[0] ?? '';

/** Why `name` would be mixed up with one of `taken`, or null if it wouldn't. */
export function clash(name: string, taken: string[]): string | null {
  const n = given(name);
  if (!n) return null;
  for (const t of taken) {
    const g = given(t);
    if (!g) continue;
    if (plain(name) === plain(t) || n === g) return `the same as ${t}`;
    if (soundex(n) === soundex(g)) return `sounds like ${t}`;
    if (n.length > 2 && g.length > 2 && n.slice(0, 2) === g.slice(0, 2)) return `starts like ${t}`;
  }
  return null;
}
