import { createPinia, setActivePinia } from 'pinia';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '../lib/transport';
import type { Book } from '../lib/types';
import { useApp } from './app';
import { useBook } from './book';

vi.mock('../lib/api', async (orig) => ({
  ...(await orig<typeof import('../lib/api')>()),
  api: {
    book: vi.fn(),
    books: vi.fn().mockResolvedValue({ books: [] }),
    snapshot: vi.fn().mockResolvedValue({ snapshot: 'snap-1' }),
    saveChapter: vi.fn().mockResolvedValue({ body: { ok: true }, version: 'v2' }),
    saveOutline: vi.fn(async (_id: string, acts: unknown, chapters: unknown) => ({ body: { acts, chapters }, version: 'o2' })),
    deleteChapter: vi.fn(async (_id: string, chId: string) => ({
      body: {
        outline: { acts: [], chapters: [{ id: chId === 'ch-1' ? 'ch-2' : 'ch-1', title: 'kept', actId: 'act-1' }] },
        versions: { outline: 'o9' },
      },
      version: '',
    })),
    fold: vi.fn().mockResolvedValue({
      recap: 'Jo left.',
      runningSummary: 'So far.',
      summarizedWords: 150,
      recapParts: [{ print: 'p1', recap: 'Jo left.' }],
      acts: [{ id: 'act-1', recap: 'Jo left the club.', recapPrint: 'a1' }],
      versions: { bible: 'b2', outline: 'o3' },
    }),
  },
}));
const { api } = await import('../lib/api');

const words = (n: number) => Array.from({ length: n }, (_, i) => `w${i}`).join(' ');

function fixture(): Book {
  const chapter = (id: string, content = '') => ({ id, title: id, summary: '', beats: [], actId: 'act-1', x: null, y: null, content });
  return {
    meta: { id: 'book-1', kind: 'novel', title: 'T' } as Book['meta'],
    bible: { characters: [], locations: [], themes: [], styleGuide: '', tone: '', runningSummary: '' },
    plan: { messages: [], suggested: null },
    notes: '',
    design: {} as Book['design'],
    art: { placements: [] },
    assets: [],
    outline: {
      acts: [{ id: 'act-1', title: 'Act 1', subtitle: '', color: 'violet' }],
      chapters: [chapter('ch-1', words(200)), chapter('ch-2')],
    },
    versions: { outline: 'o1', bible: 'b1', 'chapters/ch-1': 'c1', 'chapters/ch-2': 'c2' },
  };
}

describe('book store', () => {
  beforeEach(async () => {
    vi.useFakeTimers();
    vi.clearAllMocks();
    setActivePinia(createPinia());
    const app = useApp();
    app.catalog = {
      kinds: [
        { id: 'novel', unit: 'chapter', units: 'chapters', hasActs: true } as never,
        { id: 'picture', unit: 'spread', units: 'spreads' } as never,
      ],
      ages: [],
      areas: { novel: [], picture: [], genres: [], older: [] },
      actColors: [],
      languages: [],
    };
    app.settings = { context: { autoSummary: true } } as never;
    app.model = 'm';
    vi.mocked(api.book).mockResolvedValue(fixture());
    await useBook().open('book-1');
  });
  afterEach(() => vi.useRealTimers());

  it('saves each chapter it was edited in, even across a fast switch', async () => {
    const book = useBook();
    const [a, b] = book.chapters;
    a!.content += ' edited';
    book.saveChapter(a!);
    b!.content = 'second';
    book.saveChapter(b!);
    await vi.advanceTimersByTimeAsync(900);
    expect(api.saveChapter).toHaveBeenCalledWith('book-1', 'ch-1', expect.stringMatching(/ edited$/), 'c1');
    expect(api.saveChapter).toHaveBeenCalledWith('book-1', 'ch-2', 'second', 'c2');
    // The next save builds on the version this one created.
    expect(book.book!.versions['chapters/ch-1']).toBe('v2');
  });

  const conflictOn = (current: unknown, version = 'elsewhere') =>
    new ApiError('This was changed somewhere else since you opened it.', 409, 'conflict', { current, version });

  it('asks before overwriting a change made elsewhere, and keeps yours on request', async () => {
    const book = useBook();
    vi.mocked(api.saveChapter).mockRejectedValueOnce(conflictOn('Their words.'));
    const ch = book.chapters[1]!;
    ch.content = 'My words.';
    book.saveChapter(ch);
    const saving = book.flushSaves();
    await vi.advanceTimersByTimeAsync(0);
    expect(book.conflict?.label).toBe('“ch-2”');
    expect(book.conflict?.prose).toEqual({ mine: 'My words.', theirs: 'Their words.' });
    book.conflict!.resolve('mine');
    await saving;
    expect(api.saveChapter).toHaveBeenLastCalledWith('book-1', 'ch-2', 'My words.', 'elsewhere');
    expect(book.conflict).toBeNull();
    expect(ch.content).toBe('My words.');
  });

  it('loads the other version when you take it, dropping your edits', async () => {
    const book = useBook();
    vi.mocked(api.saveChapter).mockRejectedValueOnce(conflictOn('Their words.', 'c9'));
    const fresh = fixture();
    fresh.outline.chapters[1]!.content = 'Their words.';
    fresh.versions['chapters/ch-2'] = 'c9';
    vi.mocked(api.book).mockResolvedValue(fresh);
    const ch = book.chapters[1]!;
    ch.content = 'My words.';
    book.saveChapter(ch);
    const saving = book.flushSaves();
    await vi.advanceTimersByTimeAsync(0);
    // Typing on while the question is open doesn't sneak past it.
    ch.content = 'My words, more.';
    book.saveChapter(ch);
    book.conflict!.resolve('theirs');
    await saving;
    await vi.runAllTimersAsync();
    expect(book.chapters[1]!.content).toBe('Their words.');
    expect(book.book!.versions['chapters/ch-2']).toBe('c9');
    expect(api.saveChapter).toHaveBeenCalledTimes(1);
  });

  it('picks up changes made elsewhere, except where you have unsaved edits', async () => {
    const book = useBook();
    const fresh = fixture();
    fresh.outline.chapters[0]!.content = 'Rewritten elsewhere.';
    fresh.outline.chapters[1]!.content = 'Also rewritten.';
    fresh.bible.tone = 'Grim';
    Object.assign(fresh.versions, { 'chapters/ch-1': 'c5', 'chapters/ch-2': 'c6', bible: 'b5' });
    vi.mocked(api.book).mockResolvedValue(fresh);
    book.chapters[1]!.content = 'Unsaved here.';
    book.saveChapter(book.chapters[1]!);
    await book.sync();
    expect(book.chapters[0]!.content).toBe('Rewritten elsewhere.');
    expect(book.book!.bible.tone).toBe('Grim');
    expect(book.chapters[1]!.content).toBe('Unsaved here.');
    expect(book.book!.versions['chapters/ch-2']).toBe('c2');
  });

  it('flushes pending saves on demand', async () => {
    const book = useBook();
    book.chapters[1]!.content = 'now';
    book.saveChapter(book.chapters[1]!);
    book.saveOutline();
    await book.flushSaves();
    expect(api.saveChapter).toHaveBeenCalledWith('book-1', 'ch-2', 'now', 'c2');
    expect(api.saveOutline).toHaveBeenCalledTimes(1);
  });

  it('moves a chapter, which joins the act of its new neighbours', () => {
    const book = useBook();
    book.book!.outline.chapters.push({ ...book.chapters[1]!, id: 'ch-3', title: 'Three', actId: 'act-2', content: '' });
    book.moveChapter('ch-3', 0);
    expect(book.chapters.map((c) => c.id)).toEqual(['ch-3', 'ch-1', 'ch-2']);
    expect(book.chapters[0]!.actId).toBe('act-1');
    book.moveChapter('ch-3', 99);
    expect(book.chapters.map((c) => c.id)).toEqual(['ch-1', 'ch-2', 'ch-3']);
  });

  it('deletes a chapter only once confirmed, dropping its pending save', async () => {
    const book = useBook();
    const app = useApp();
    let asked = book.deleteChapter('ch-1');
    await vi.advanceTimersByTimeAsync(0);
    expect(app.confirming?.message).toContain('Its 200 words are deleted');
    app.confirming!.answer(false);
    expect(await asked).toBe(false);
    expect(api.deleteChapter).not.toHaveBeenCalled();

    book.chapters[0]!.content += ' more';
    book.saveChapter(book.chapters[0]!);
    asked = book.deleteChapter('ch-1');
    await vi.advanceTimersByTimeAsync(0);
    app.confirming!.answer(true);
    expect(await asked).toBe(true);
    expect(api.deleteChapter).toHaveBeenCalledWith('book-1', 'ch-1', 'o1');
    expect(book.chapters.map((c) => c.id)).toEqual(['ch-2']);
    expect(book.book!.versions).toMatchObject({ outline: 'o9' });
    expect(book.book!.versions['chapters/ch-1']).toBeUndefined();
    await vi.runAllTimersAsync();
    expect(api.saveChapter).not.toHaveBeenCalled();
  });

  it('manages acts: add, move chapters between them, remove', async () => {
    const book = useBook();
    const app = useApp();
    const second = book.addAct();
    expect(book.acts.map((a) => a.title)).toEqual(['Act 1', 'Act 2']);
    // Into an act with no chapters yet: to where that act falls, at the end.
    book.setChapterAct('ch-1', second);
    expect(book.chapters.map((c) => [c.id, c.actId])).toEqual([
      ['ch-2', 'act-1'],
      ['ch-1', second],
    ]);
    // Back again: after the last chapter of act 1.
    book.setChapterAct('ch-1', 'act-1');
    expect(book.chapters.map((c) => c.id)).toEqual(['ch-2', 'ch-1']);

    book.setChapterAct('ch-2', second);
    const removing = book.removeAct(second);
    await vi.advanceTimersByTimeAsync(0);
    expect(app.confirming?.message).toBe('Its 1 chapter moves to act 1. Nothing is deleted.');
    app.confirming!.answer(true);
    expect(await removing).toBe(true);
    expect(book.acts.map((a) => a.id)).toEqual(['act-1']);
    expect(book.chapters.every((c) => c.actId === 'act-1')).toBe(true);
    // The last act can't go.
    expect(await book.removeAct('act-1')).toBe(false);
  });

  it('notices when a chapter has moved on from its summary', () => {
    const book = useBook();
    const [written, empty] = book.chapters;
    // 200 words written against a plan made before any prose.
    expect(book.planDrifted(written!)).toBe(true);
    expect(book.planDrifted(empty!)).toBe(false);
    book.setPlan(written!, ' Now true. ', ['One', ' ', 'Two ']);
    expect(written).toMatchObject({ summary: 'Now true.', beats: ['One', 'Two'], summaryWords: 200 });
    expect(book.planDrifted(written!)).toBe(false);
    written!.content += ' ' + 'more '.repeat(150);
    expect(book.planDrifted(written!)).toBe(false);
    written!.content += ' ' + 'more '.repeat(60);
    expect(book.planDrifted(written!)).toBe(true);
  });

  it('counts words and names units from the catalog', () => {
    const book = useBook();
    expect(book.wordsOf(book.chapters[0]!)).toBe(200);
    expect(book.writtenChapters.map((c) => c.id)).toEqual(['ch-1']);
    expect(book.unit('Chapters')).toBe('Chapters');
    expect(book.units(1)).toBe('chapter');
  });

  it('folds a chapter into memory when you leave it', async () => {
    const book = useBook();
    book.foldOnLeave('ch-1');
    await vi.runAllTimersAsync();
    expect(api.fold).toHaveBeenCalledWith('book-1', 'm', 'ch-1');
    expect(book.book!.bible.runningSummary).toBe('So far.');
    expect(book.chapters[0]!.summarizedWords).toBe(150);
    expect(book.chapters[0]!.recap).toBe('Jo left.');
    // What only the fold writes is kept, so the next outline save doesn't lose it.
    expect(book.chapters[0]!.recapParts).toEqual([{ print: 'p1', recap: 'Jo left.' }]);
    expect(book.book!.outline.acts[0]).toMatchObject({ recap: 'Jo left the club.', recapPrint: 'a1' });
    expect(book.book!.versions).toMatchObject({ bible: 'b2', outline: 'o3' });

    // Too short to fold.
    vi.mocked(api.fold).mockClear();
    book.foldOnLeave('ch-2');
    await vi.runAllTimersAsync();
    expect(api.fold).not.toHaveBeenCalled();
  });

  it('recaps a long chapter as it is written, a stretch at a time', async () => {
    const book = useBook();
    const app = useApp();
    app.settings = { context: { autoSummary: true, proseWords: 2000 } } as never;
    const ch = book.chapters[0]!;
    ch.content = 'word '.repeat(1900);
    book.saveChapter(ch);
    await vi.runAllTimersAsync();
    expect(api.fold).not.toHaveBeenCalled();

    ch.content = 'word '.repeat(2100);
    book.saveChapter(ch);
    await vi.runAllTimersAsync();
    expect(api.fold).toHaveBeenCalledWith('book-1', 'm', 'ch-1');

    // Recapped at 2,100 words: due again a stretch later, not before.
    vi.mocked(api.fold).mockClear();
    ch.summarizedWords = 2100;
    ch.content = 'word '.repeat(3500);
    book.saveChapter(ch);
    await vi.runAllTimersAsync();
    expect(api.fold).not.toHaveBeenCalled();
    ch.content = 'word '.repeat(3700);
    book.saveChapter(ch);
    await vi.runAllTimersAsync();
    expect(api.fold).toHaveBeenCalledTimes(1);
  });

  it('auto-arrange clears positions instead of computing them', async () => {
    const book = useBook();
    book.chapters[0]!.x = 10;
    book.autoLayout();
    expect(book.chapters.every((c) => c.x === null && c.y === null)).toBe(true);
  });
});
