import type { BookSummary } from './types';

/** Lower case without accents, so "Bronte" finds "Brontë". */
const fold = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/**
 * The books a library search finds, in the order given. Every word of the
 * query must appear in the title, author, genre, premise or kind, in any
 * order: "jo light" finds a lighthouse novel with Jo in its premise.
 */
export function findBooks(books: BookSummary[], query: string): BookSummary[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  if (!words.length) return books;
  return books.filter((b) => {
    const hay = fold([b.title, b.author, b.genre, b.premise, b.kind, ...(b.tags ?? [])].filter(Boolean).join(' '));
    return words.every((w) => hay.includes(w));
  });
}

export type BookOrder = 'recent' | 'title' | 'author';

/** The library in an order: most recently edited first, or by title or author (then title). */
export function sortBooks(books: BookSummary[], by: BookOrder): BookSummary[] {
  const name = (s: string) => fold(s.trim()).replace(/^(the|a|an)\s+/, '');
  const byTitle = (a: BookSummary, b: BookSummary) => name(a.title || 'untitled').localeCompare(name(b.title || 'untitled'));
  if (by === 'title') return books.toSorted(byTitle);
  if (by === 'author')
    return books.toSorted(
      (a, b) => (!a.author.trim() ? 1 : 0) - (!b.author.trim() ? 1 : 0) || fold(a.author).localeCompare(fold(b.author)) || byTitle(a, b),
    );
  return books.toSorted((a, b) => b.updatedAt.localeCompare(a.updatedAt));
}

/** Every tag in the library, most used first. */
export function allTags(books: BookSummary[]): string[] {
  const counts = new Map<string, number>();
  for (const b of books) for (const t of b.tags ?? []) counts.set(t, (counts.get(t) ?? 0) + 1);
  return [...counts].toSorted((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map(([t]) => t);
}

/** Tags as typed, comma-separated: trimmed, without repeats or blanks. */
export function parseTags(text: string): string[] {
  return [
    ...new Set(
      text
        .split(',')
        .map((t) => t.trim().replace(/\s+/g, ' '))
        .filter(Boolean),
    ),
  ];
}
