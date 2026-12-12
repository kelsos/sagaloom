import { describe, expect, it } from 'vitest';
import { allTags, findBooks, parseTags, sortBooks } from './library';
import type { BookSummary } from './types';

const book = (id: string, over: Partial<BookSummary>): BookSummary => ({
  id,
  title: '',
  author: '',
  genre: '',
  premise: '',
  tags: [],
  kind: 'novel',
  updatedAt: '2026-11-22T00:00:00Z',
  chapterCount: 0,
  ...over,
});

const books = [
  book('a', { title: 'The Low Light', author: 'Anne Brontë', premise: 'Jo keeps a lighthouse.' }),
  book('b', { title: 'Peter in the Garden', kind: 'picture', premise: 'A small rabbit.' }),
  book('c', { title: 'Ledger', genre: 'Thriller', tags: ['series: Coast', 'draft'], updatedAt: '2026-11-23T00:00:00Z' }),
];
const ids = (q: string) => findBooks(books, q).map((b) => b.id);

describe('library search', () => {
  it('finds every book for an empty query, in the order given', () => {
    expect(ids('  ')).toEqual(['a', 'b', 'c']);
  });

  it('needs every word, anywhere in title, author, genre, premise or kind', () => {
    expect(ids('jo light')).toEqual(['a']);
    expect(ids('LIGHTHOUSE low')).toEqual(['a']);
    expect(ids('thriller')).toEqual(['c']);
    expect(ids('picture')).toEqual(['b']);
    expect(ids('jo hedgehog')).toEqual([]);
  });

  it('ignores accents', () => {
    expect(ids('bronte')).toEqual(['a']);
    expect(ids('Brontë')).toEqual(['a']);
  });
});

describe('library order and tags', () => {
  it('sorts by recent edit, by title without a leading article, or by author', () => {
    expect(sortBooks(books, 'recent').map((b) => b.id)).toEqual(['c', 'a', 'b']);
    // Ledger, (The) Low Light, Peter.
    expect(sortBooks(books, 'title').map((b) => b.id)).toEqual(['c', 'a', 'b']);
    // Books without an author last, then by title.
    expect(sortBooks(books, 'author').map((b) => b.id)).toEqual(['a', 'c', 'b']);
  });

  it('finds by tag, lists tags most used first, and reads them as typed', () => {
    expect(ids('coast')).toEqual(['c']);
    expect(allTags([...books, book('d', { tags: ['draft'] })])).toEqual(['draft', 'series: Coast']);
    expect(parseTags(' draft,  series:  Coast ,draft, ,')).toEqual(['draft', 'series: Coast']);
  });
});
