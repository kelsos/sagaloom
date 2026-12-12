/** Languages written right to left, by primary tag. */
const RTL = new Set(['ar', 'he', 'fa', 'ur', 'yi']);

/**
 * `lang` and `dir` for an element holding the book's own text. An empty tag is
 * English, as every book was before it could be chosen.
 */
export function bookLangAttrs(code: string | undefined): { lang: string; dir: 'ltr' | 'rtl' } {
  const lang = code?.trim() || 'en';
  const primary = (lang.split(/[-_]/)[0] ?? '').toLowerCase();
  return { lang, dir: RTL.has(primary) ? 'rtl' : 'ltr' };
}
