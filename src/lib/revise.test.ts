import { describe, expect, it } from 'vitest';
import { fromIssue, fromMark, fromVoice, markRange, sentenceAround } from './revise';

describe('revise from a suggestion', () => {
  it('turns each kind of suggestion into notes', () => {
    expect(fromIssue({ quote: 'q', start: 0, end: 1, problem: 'She reads, but cannot.', fact: 'Jo cannot read.' })).toBe(
      'This contradicts the story: She reads, but cannot.\nThe bible says: Jo cannot read.\nRevise so it keeps to that.',
    );
    expect(fromIssue({ quote: 'q', start: 0, end: 1, problem: 'Inside Laurie.', fact: '' })).not.toContain('The bible says');
    const v = { speaker: 'Jo', why: 'Ornate.', quote: 'q', start: 0, end: 1 };
    expect(fromVoice(v, 'Plain and clipped.')).toBe(
      "Jo talks like this: Plain and clipped.\nThis line doesn't sound like Jo: Ornate.\nRewrite it in Jo's voice, saying the same thing.",
    );
    expect(fromVoice(v, '')).toMatch(/^This line/);
    expect(fromMark({ start: 0, end: 1, kind: 'adverb', note: '' }, 'very slowly')).toBe(
      'Replace “very slowly” with a stronger verb or one exact word.\nChange only that; keep the rest of the sentence as it is.',
    );
    expect(fromMark({ start: 0, end: 1, kind: 'repeat', note: 'Also in “A Merry Christmas”.' }, 'x')).toBe(
      'This sentence repeats one elsewhere (Also in “A Merry Christmas”). Vary it or cut it.',
    );
  });

  it('revises the sentence around a word mark, the passage of a passage mark', () => {
    const t = 'Rain fell. The lamp moved very slowly in the wind. Jo slept.';
    const at = (w: string) => ({ start: t.indexOf(w), end: t.indexOf(w) + w.length, note: '' });
    expect(t.slice(...markRange(t, { ...at('in the wind'), kind: 'pet' }))).toBe('The lamp moved very slowly in the wind.');
    expect(t.slice(...markRange(t, { ...at('Rain fell. The lamp'), kind: 'repeat' }))).toBe('Rain fell. The lamp');
    expect(fromMark({ ...at('lamp'), kind: 'echo' }, 'lamp')).toMatch(/keep the rest of the sentence as it is\.$/);
  });

  it('widens a mark to its sentence, its quote marks kept', () => {
    const t = 'Rain fell. “She saw the gull,” Laurie said. Then\nmore.';
    const at = t.indexOf('saw');
    expect(t.slice(...sentenceAround(t, at, at + 3))).toBe('“She saw the gull,” Laurie said.');
    const then = t.indexOf('Then');
    expect(t.slice(...sentenceAround(t, then, then + 4))).toBe('Then');
  });
});
