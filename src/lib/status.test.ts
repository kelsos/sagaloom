import { describe, expect, it } from 'vitest';
import { statusOf } from './status';
import type { Chapter } from './types';

const ch = (status?: string) =>
  ({ id: 'c', title: 't', summary: '', beats: [], actId: 'a', x: null, y: null, content: '', status }) as Chapter;

describe('chapter status', () => {
  it('reads a planned chapter with words as being drafted', () => {
    expect(statusOf(ch('planned'), 0)).toBe('planned');
    expect(statusOf(ch('planned'), 12)).toBe('drafting');
    expect(statusOf(ch(undefined), 12)).toBe('drafting');
  });

  it('keeps a status that was set, and ignores ones it does not know', () => {
    expect(statusOf(ch('revising'), 900)).toBe('revising');
    expect(statusOf(ch('done'), 0)).toBe('done');
    expect(statusOf(ch('published?'), 0)).toBe('planned');
  });
});
