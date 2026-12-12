import { describe, expect, it } from 'vitest';
import { progress, type ProgressInput } from './progress';

const base: ProgressInput = {
  answers: 0,
  explored: 0,
  areas: 7,
  brief: { has: false, behind: 0, moved: false },
  structure: 'outline',
  unit: ['chapter', 'chapters'],
  chapters: [],
  exported: null,
  words: 0,
};
const ch = (id: string, words: number, status: 'planned' | 'drafting' | 'revising' | 'done' = 'planned', notes = 0) => ({
  id,
  words,
  status,
  notes,
});
const states = (p: Partial<ProgressInput>) => progress({ ...base, ...p }).map((s) => `${s.id}:${s.state}${s.next ? '*' : ''}`);

describe('progress', () => {
  it('starts at the interview', () => {
    expect(states({})).toEqual(['interview:todo*', 'brief:todo', 'outline:todo', 'draft:todo', 'revise:todo', 'export:todo']);
  });

  it('counts the interview done once most areas are explored', () => {
    expect(states({ answers: 2, explored: 2 })[0]).toBe('interview:part*');
    expect(states({ answers: 5, explored: 5 }).slice(0, 2)).toEqual(['interview:done', 'brief:todo*']);
  });

  it('marks a brief behind the interview, and an outline behind the brief', () => {
    const s = progress({
      ...base,
      answers: 6,
      explored: 6,
      brief: { has: true, behind: 2, moved: true },
      chapters: [ch('a', 0)],
    });
    expect(s[1]).toMatchObject({ state: 'part', detail: '2 answers aren’t in it yet', next: true });
    expect(s[2]).toMatchObject({ state: 'part', detail: 'The brief has changed since it was built' });
  });

  it('follows the drafting, and points at the first chapter with no text', () => {
    const s = progress({
      ...base,
      answers: 6,
      explored: 6,
      brief: { has: true, behind: 0, moved: false },
      chapters: [ch('a', 500), ch('b', 0)],
    });
    expect(s[3]).toMatchObject({ state: 'part', detail: '1 of 2 chapters written', next: true, chapter: 'b' });
  });

  it('passes over steps an imported book never had', () => {
    expect(states({ chapters: [ch('a', 900, 'revising'), ch('b', 700, 'done', 2)], words: 1600 })).toEqual([
      'interview:skipped',
      'brief:skipped',
      'outline:done',
      'draft:done',
      'revise:part*',
      'export:todo',
    ]);
  });

  it('doesn’t send someone drafting back to a half-done interview', () => {
    expect(states({ answers: 1, explored: 1, chapters: [ch('a', 500), ch('b', 0)], words: 500 })).toEqual([
      'interview:part',
      'brief:skipped',
      'outline:done',
      'draft:part*',
      'revise:todo',
      'export:todo',
    ]);
  });

  it('counts an export done only while the book is as it was exported', () => {
    const done = { chapters: [ch('a', 900, 'done')], words: 900 };
    expect(states({ ...done, exported: { words: 900 } }).at(-1)).toBe('export:done');
    const changed = progress({ ...base, ...done, exported: { words: 850 } }).at(-1)!;
    expect(changed).toMatchObject({ state: 'part', detail: '50 words changed since the last export', next: true });
  });
});
