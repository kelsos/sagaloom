import { describe, expect, it } from 'vitest';
import { lines, remember, top } from './phrases';

describe('saved phrases', () => {
  it('offers a phrase once it has been used twice, most used first', () => {
    let s = remember({}, ['More dread'], 1);
    expect(top(s, 5)).toEqual([]);
    s = remember(s, ['more  dread', 'Cut the adverbs'], 2);
    expect(top(s, 5)).toEqual(['More dread']);
    s = remember(s, ['Cut the adverbs'], 3);
    s = remember(s, ['Cut the adverbs'], 4);
    expect(top(s, 5)).toEqual(['Cut the adverbs', 'More dread']);
    expect(top(s, 1)).toEqual(['Cut the adverbs']);
  });

  it('ignores scraps and walls of text, and forgets the least used past its limit', () => {
    expect(remember({}, ['ok', 'x'.repeat(200)])).toEqual({});
    let s = {};
    for (let i = 0; i < 70; i++) s = remember(s, [`phrase ${i}`], i);
    s = remember(s, ['phrase 69'], 100);
    expect(Object.keys(s)).toHaveLength(60);
    expect(s).toHaveProperty(['phrase 69']);
    expect(s).not.toHaveProperty(['phrase 0']);
  });

  it('splits notes into lines without their bullets', () => {
    expect(lines('- Tighten\n\n2. More dialogue\n• Darker')).toEqual(['Tighten', 'More dialogue', 'Darker']);
  });
});
