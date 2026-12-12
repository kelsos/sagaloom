// Where the speech is: the spans between quote marks, so the editor can
// slant or tint them. Offsets are UTF-16, the quote marks included.

export interface Said {
  start: number;
  end: number;
}

/** Opening marks and what closes each. A single ‘ closes on a ’ that isn't an apostrophe. */
const CLOSE: Record<string, RegExp> = { '“': /”/g, '"': /"/g, '‘': /’(?!\p{L})/gu };

/**
 * Each quoted span, paragraph by paragraph. A quote left open at a
 * paragraph's end runs to that end when the next paragraph opens with the
 * same mark (speech over several paragraphs); otherwise it's left alone, so
 * a quote still being typed doesn't slant everything after it.
 */
export function dialogue(text: string): Said[] {
  const out: Said[] = [];
  const opener = /[“"]|(?<![\p{L}\p{N}])‘/gu;
  let start = 0;
  while (start <= text.length) {
    const nl = text.indexOf('\n', start);
    const end = nl < 0 ? text.length : nl;
    const line = text.slice(start, end);
    opener.lastIndex = 0;
    for (let m = opener.exec(line); m; m = opener.exec(line)) {
      const close = CLOSE[m[0]]!;
      close.lastIndex = m.index + 1;
      const c = close.exec(line);
      if (c) {
        out.push({ start: start + m.index, end: start + c.index + 1 });
        opener.lastIndex = c.index + 1;
      } else {
        if (text.slice(end).trimStart().startsWith(m[0])) out.push({ start: start + m.index, end });
        break;
      }
    }
    if (nl < 0) break;
    start = nl + 1;
  }
  return out;
}

/** The text cut into speech and the rest, for the editor's text layer. A trailing zero-width space keeps a final newline's line. */
export function dialogueParts(text: string, said: Said[]): { text: string; said?: true }[] {
  const parts: { text: string; said?: true }[] = [];
  let at = 0;
  for (const s of said) {
    if (s.start > at) parts.push({ text: text.slice(at, s.start) });
    parts.push({ text: text.slice(s.start, s.end), said: true });
    at = s.end;
  }
  parts.push({ text: `${text.slice(at)}​` });
  return parts;
}
