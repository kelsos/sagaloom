import { describe, expect, it } from 'vitest';
import { echoes, filterWords, petMarks, petPhrases, stackedAdverbs, stem, unclearSpeakers } from './prose';
import { clash, soundex } from './names';
import { pace, paceNotes } from './pacing';

const at = (text: string, m: { start: number; end: number }) => text.slice(m.start, m.end);

describe('echoes', () => {
  it('marks a word used again close by, both times, by its stem', () => {
    const t = 'The lantern swung. She looked at the lanterns again.';
    const m = echoes(t);
    expect(m.map((x) => at(t, x))).toEqual(['lantern', 'lanterns']);
    expect(m[1]!.note).toBe('“lantern” used twice, 6 words apart');
    expect(stem('garret’s')).toBe('garret');
    expect(stem('waited')).toBe('wait');
  });

  it('leaves common words, short words, known names and distant repeats alone', () => {
    expect(echoes('Jo said that Jo would, and that was that.', new Set(['jo']))).toEqual([]);
    const far = `storm ${'word '.repeat(45)}storm`;
    expect(echoes(far.replaceAll('word', 'x'))).toEqual([]);
  });
});

describe('filter words and adverbs', () => {
  it('finds a scene told through someone noticing it', () => {
    const t = 'She saw the gull. I could hear the bell. They seen nothing.';
    expect(filterWords(t).map((x) => at(t, x))).toEqual(['She saw', 'I could hear']);
  });

  it('finds two adverbs doing one job, not -ly words that are not adverbs', () => {
    const t = 'He moved very slowly. She was only lonely. It ended quite suddenly, finally.';
    expect(stackedAdverbs(t).map((x) => at(t, x))).toEqual(['very slowly', 'quite suddenly']);
  });
});

describe('pet phrases', () => {
  it('finds phrases used across chapters, and where they are', () => {
    const one = 'She let out a breath. Then she let out a breath again. She let out a breath.';
    const two = 'He let out a breath. The tide came in.';
    const phrases = petPhrases([one, two]);
    expect(phrases[0]).toEqual({ phrase: 'out a breath', count: 4, chapters: 2 });
    expect(phrases.map((p) => p.phrase)).not.toContain('let out a');
    // One chapter is not a habit.
    expect(petPhrases([one + one])).toEqual([]);
    const marks = petMarks(two, [phrases[0]!]);
    expect(marks.map((m) => at(two, m))).toEqual(['out a breath']);
  });
});

describe('who is speaking', () => {
  it('marks a long run of lines with no name, from the fourth', () => {
    const t = ['“Where?”', '“There.”', '“Now?”', '“Yes.”', '“Go.”', 'Jo went.', '“Back?”'].join('\n');
    expect(unclearSpeakers(t).map((x) => at(t, x))).toEqual(['“Yes.”', '“Go.”']);
    expect(unclearSpeakers('“One,” she said.\n“Two.”\n“Three.”\n“Four,” he said.')).toEqual([]);
  });
});

describe('pacing', () => {
  it('counts words, sentences, dialogue and scenes', () => {
    const p = pace('a', 'A', 'She ran. “Stop him,” Laurie said.\n\n* * *\n\nNight fell.');
    expect(p).toMatchObject({ words: 8, scenes: 2 });
    expect(p.sentence).toBeCloseTo(8 / 3);
    expect(p.dialogue).toBeCloseTo(2 / 8);
  });

  it('points out chapters much longer than most, and slow stretches', () => {
    const talk = '“Go,” she said. “Now.” ';
    const slow = 'The long grey shore ran on past the garret wall and the boats and the nets. ';
    const paces = [
      pace('1', 'One', talk.repeat(20)),
      pace('2', 'Two', slow.repeat(8)),
      pace('3', 'Three', slow.repeat(8)),
      pace('4', 'Four', slow.repeat(8)),
      pace('5', 'Five', talk.repeat(60)),
      pace('6', 'Six', talk.repeat(20)),
    ];
    const notes = paceNotes(paces);
    expect(notes.find((n) => n.kind === 'long')?.ids).toEqual(['5']);
    expect(notes.find((n) => n.kind === 'slow')).toMatchObject({ ids: ['2', '3', '4'] });
    // Too few to compare.
    expect(paceNotes(paces.slice(0, 2))).toEqual([]);
  });
});

describe('names', () => {
  it('codes names by sound', () => {
    expect(soundex('Robert')).toBe('R163');
    expect(soundex('Rupert')).toBe('R163');
    expect(soundex('Ashcraft')).toBe('A261');
    expect(soundex('Lee')).toBe('L000');
  });

  it('says why a name would be mixed up with one the book has', () => {
    const taken = ['Jo Bhaer', 'Laurie', 'Plumfield'];
    expect(clash('jo', taken)).toBe('the same as Jo Bhaer');
    expect(clash('Joe', taken)).toBe('sounds like Jo Bhaer');
    expect(clash('Lavinia', taken)).toBe('starts like Laurie');
    expect(clash('Ysolde', taken)).toBeNull();
    expect(clash('Ámy', ['Amy'])).toBe('the same as Amy');
  });
});

import { deadlinePlan } from './deadline';
import { edits, nameSlips, ordinaryWords, repeats, sentenceIndex } from './prose';

describe('name slips', () => {
  it('counts edits, a swap of two letters as one', () => {
    expect(edits('marrch', 'march')).toBe(1);
    expect(edits('mrach', 'march')).toBe(1);
    expect(edits('bethe', 'beth')).toBe(1);
    expect(edits('garret', 'laurie')).toBe(3);
  });

  it('finds a name spelled a letter or two off, but not a word the book uses', () => {
    const t = 'Marrch ran. Bethe followed, and Jo laughed. Match stood still. Concrod was quiet.';
    const ordinary = ordinaryWords(['the old match burned.']);
    const m = nameSlips(t, ['Jo March', 'Beth', 'Concord'], ordinary);
    expect(m.map((x) => [t.slice(x.start, x.end), x.fix])).toEqual([
      ['Marrch', 'March'],
      ['Bethe', 'Beth'],
      ['Concrod', 'Concord'],
    ]);
    expect(m[0]!.note).toBe('“Marrch”: did you mean March?');
  });
});

describe('repeated sentences', () => {
  it('finds a long sentence twice in a chapter, or also in another', () => {
    const line = 'The lamp swung over the garret wall and the nets lay drying.';
    const others = sentenceIndex([{ id: 'b', title: 'A Merry Christmas', text: `Rain. ${line}` }]);
    const t = `${line} Short one. A different sentence that is also long enough to count here.`;
    expect(repeats(t, others).map((m) => [t.slice(m.start, m.end), m.note])).toEqual([[line, 'Also in “A Merry Christmas”.']]);
    // Case and punctuation aside.
    const twice = `${line} ${line.toUpperCase().replace('.', '!')}`;
    expect(repeats(twice, new Map()).map((m) => m.note)).toEqual(['Twice in this chapter.', 'Twice in this chapter.']);
  });
});

describe('a deadline', () => {
  const now = new Date(2027, 0, 1, 15);
  it('spreads the words left over the days left, today included', () => {
    expect(deadlinePlan({ words: 80_000, by: '2027-01-10' }, 70_000, now)).toEqual({ left: 10_000, days: 10, perDay: 1000, state: 'on' });
    expect(deadlinePlan({ words: 80_000, by: '2027-01-01' }, 79_000, now)).toMatchObject({ days: 1, perDay: 1000 });
    expect(deadlinePlan({ words: 80_000, by: '2026-12-31' }, 1000, now)).toMatchObject({ state: 'passed', left: 79_000 });
    expect(deadlinePlan({ words: 80_000, by: '2027-02-01' }, 81_000, now)).toMatchObject({ state: 'done', left: 0 });
  });
});

import { blocks, locateRead } from './read';

describe('reading', () => {
  it('sets paragraphs, breaks and marks, escaped', () => {
    expect(blocks('She read *The Tides* & **slept**.\n\n* * *\n\nOne\nTwo')).toEqual([
      { kind: 'para', html: 'She read <em>The Tides</em> &amp; <strong>slept</strong>.' },
      { kind: 'break' },
      { kind: 'para', html: 'One<br>Two' },
    ]);
  });

  it('finds what a reader selected in the text as written', () => {
    const t = 'She read *The Tides* and\nslept   well.';
    const found = locateRead(t, 'The Tides and slept')!;
    expect(t.slice(...found)).toBe('The Tides* and\nslept');
    expect(locateRead(t, 'not there')).toBeNull();
  });
});
