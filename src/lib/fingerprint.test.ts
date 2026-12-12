import { describe, expect, it } from 'vitest';
import { changedShare, fingerprint } from './fingerprint';

const chapter = [
  'Jo sat in the garret with her apples and her manuscript.',
  'Meg called from below that supper was ready.',
  'Beth was at the piano, playing softly to the cat.',
  'Amy drew Laurie’s profile on the back of a letter.',
].join('\n\n');

describe('fingerprint', () => {
  it('hashes each paragraph the way the server does', () => {
    // The same value memory.rs's test expects.
    expect(fingerprint('Jo sat in the garret.\n\n  Meg called   from below.\n\n\n')).toEqual([
      '46a59fdf',
      fingerprint('meg called from below.')[0],
    ]);
    expect(fingerprint('jo sat in the\ngarret.\n \nMeg called from below.')).toEqual(
      fingerprint('Jo sat in the garret.\n\nMeg called from below.'),
    );
  });
});

describe('changedShare', () => {
  const print = fingerprint(chapter);

  it('is nothing for the text the print was taken from, however re-spaced', () => {
    expect(changedShare(chapter, print)).toBe(0);
    expect(changedShare(chapter.replace(/\n\n/g, '\n  \n'), print)).toBe(0);
  });

  it('counts the words in paragraphs that changed', () => {
    const one = chapter.replace('Beth was at the piano', 'Beth was by the fire');
    expect(changedShare(one, print)).toBeCloseTo(10 / 39);
    const rewritten = chapter.replace(/Meg|Beth|Amy/g, 'Hannah');
    expect(changedShare(rewritten, print)).toBeGreaterThan(0.7);
  });

  it('tells nothing without a print', () => {
    expect(changedShare(chapter, undefined)).toBe(0);
    expect(changedShare(chapter, [])).toBe(0);
  });
});
