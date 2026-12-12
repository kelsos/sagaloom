import { describe, expect, it } from 'vitest';
import { findAll, nearest, replaceAll } from './find';

describe('find in a chapter', () => {
  const text = 'The garret. Garretson said the garret (1.5) froze.';

  it('finds matches ignoring case unless asked', () => {
    expect(findAll(text, 'garret').map(([s, e]) => text.slice(s, e))).toEqual(['garret', 'Garret', 'garret']);
    expect(findAll(text, 'Garret', { matchCase: true })).toHaveLength(1);
  });

  it('keeps whole words whole, and treats the query as plain text', () => {
    expect(findAll(text, 'garret', { wholeWords: true })).toHaveLength(2);
    expect(findAll(text, '(1.5)').map(([s, e]) => text.slice(s, e))).toEqual(['(1.5)']);
    expect(findAll(text, '')).toEqual([]);
  });

  it('starts at the match after the caret, wrapping to the first', () => {
    const m = findAll(text, 'garret');
    expect(nearest(m, 5)).toBe(1);
    expect(nearest(m, text.length)).toBe(0);
    expect(nearest([], 0)).toBe(-1);
  });

  it('replaces every match', () => {
    expect(replaceAll(text, findAll(text, 'garret', { wholeWords: true }), 'bay')).toBe('The bay. Garretson said the bay (1.5) froze.');
  });
});
