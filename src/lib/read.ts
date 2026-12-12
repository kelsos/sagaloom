// The prose as a reader sees it: paragraphs, scene breaks, italic and bold
// set, the marks themselves gone. And the way back: where a passage the
// reader selected is in the text as written, marks and all.

/** Text made safe for HTML, in a text node or an attribute. */
export const escapeHtml = (value: string | number) =>
  String(value).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]!);

export type Block = { kind: 'para'; html: string } | { kind: 'break' };

/**
 * A paragraph's text as HTML: escaped, with `**bold**`, `*italic*` and
 * `_italic_` set. The one reading of the prose's marks for every view (the
 * EPUB's, in Rust, follows the same rules): an underscore inside a word, as
 * in snake_case, is left alone. `br` is the line break, `<br/>` for XHTML.
 */
export function inline(text: string, br = '<br>') {
  return escapeHtml(text)
    .replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>')
    .replace(/(^|[^*])\*([^*\s][^*]*?)\*/g, '$1<em>$2</em>')
    .replace(/\b_([^_]+?)_\b/g, '<em>$1</em>')
    .replace(/\n/g, br);
}

export function blocks(text: string): Block[] {
  return text
    .replace(/\r\n/g, '\n')
    .split(/\n{2,}/)
    .map((b) => b.trim())
    .filter(Boolean)
    .map((b) => (/^\s*(?:[*#~⁂·-]\s*){1,5}$/.test(b) ? { kind: 'break' as const } : { kind: 'para' as const, html: inline(b) }));
}

/**
 * Where `quote`, as selected on the reading page, is in `text` as written:
 * the marks a reader doesn't see are skipped, and any run of spaces or line
 * breaks matches any other. Null if it isn't there.
 */
export function locateRead(text: string, quote: string): [number, number] | null {
  const q = quote.replace(/\s+/g, ' ').trim();
  if (!q) return null;
  // The text without its marks, each character remembering where it was.
  let plain = '';
  const at: number[] = [];
  for (let i = 0; i < text.length; i++) {
    const c = text[i]!;
    if (c === '*' || c === '_') continue;
    if (/\s/.test(c)) {
      if (plain.endsWith(' ')) continue;
      plain += ' ';
    } else plain += c;
    at.push(i);
  }
  const found = plain.indexOf(q);
  if (found < 0) return null;
  return [at[found]!, at[found + q.length - 1]! + 1];
}
