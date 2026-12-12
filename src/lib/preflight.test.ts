import { describe, expect, it } from 'vitest';
import { preflight, type PreflightBook } from './preflight';

const ch = (id: string, words: number, extra: Partial<PreflightBook['chapters'][number]> = {}) => ({
  id,
  title: id,
  words,
  notes: 0,
  drifted: false,
  ...extra,
});
const book = (over: Partial<PreflightBook> = {}): PreflightBook => ({
  title: 'Little Women',
  author: 'Jo March',
  wordTarget: 0,
  unit: ['chapter', 'chapters'],
  chapters: [ch('Playing Pilgrims', 900), ch('A Merry Christmas', 800)],
  ...over,
});
const ids = (b: PreflightBook, f: 'epub' | 'docx' | 'zip') => preflight(b, f).map((c) => `${c.id}:${c.level}`);

describe('preflight', () => {
  it('passes a finished book', () => {
    expect(ids(book(), 'epub')).toEqual(['ready:ok']);
  });

  it('suggests a title and author, saying what each format does without them', () => {
    expect(ids(book({ title: '', author: '' }), 'docx')).toEqual(['title:look', 'author:look']);
    expect(preflight(book({ author: '' }), 'docx')[0]!.text).toMatch(/“Your name”/);
    expect(preflight(book({ author: '' }), 'epub')[0]!.text).toMatch(/e-readers/);
  });

  it('names the chapters left out, and links to the first', () => {
    const b = book({ chapters: [ch('Playing Pilgrims', 900), ch('Beth', 0), ch('Meg', 0)] });
    const [c] = preflight(b, 'epub');
    expect(c!.text).toBe('2 chapters with no text are left out: Beth, Meg.');
    expect(c!.fix).toEqual({ label: 'Write it', view: 'write', chapter: 'Beth' });
  });

  it('stops when nothing is written', () => {
    expect(ids(book({ chapters: [ch('Beth', 0)] }), 'epub')).toEqual(['nothing:stop']);
  });

  it('counts open notes and outgrown summaries in written chapters', () => {
    const b = book({ chapters: [ch('A', 900, { notes: 2, drifted: true }), ch('B', 500, { notes: 1 })] });
    expect(ids(b, 'docx')).toEqual(['notes:look', 'drifted:look']);
    expect(preflight(b, 'docx')[0]!.text).toMatch(/^3 margin notes are still open/);
    expect(preflight(b, 'docx')[0]!.fix).toEqual({ label: 'See them', view: 'write', chapter: 'A', tab: 'notes' });
  });

  it('notes a book well short of its target', () => {
    expect(preflight(book({ wordTarget: 80_000 }), 'epub')[0]!.text).toBe('2% of the 80,000-word target.');
    expect(preflight(book({ wordTarget: 800_000 }), 'epub')[0]!.text).toBe('Under 1% of the 800,000-word target.');
  });

  it('checks nothing for the book folder', () => {
    expect(ids(book({ title: '', author: '', chapters: [] }), 'zip')).toEqual(['whole:ok']);
  });
});
