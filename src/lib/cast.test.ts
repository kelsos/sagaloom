import { describe, expect, it } from 'vitest';
import { arrivals, entranceOf, plannedEntrance } from './cast';
import type { BibleEntry } from './types';

const chapter = (id: string, title: string, summary: string, extra: { beats?: string[]; pov?: string } = {}) => ({
  id,
  title,
  summary,
  beats: extra.beats ?? [],
  pov: extra.pov,
});

const outline = [
  chapter('a', 'Playing Pilgrims', 'Meg and Beth plan Christmas.', { pov: 'Jo March' }),
  chapter('b', 'A Merry Christmas', 'Breakfast goes to the Hummels.', { beats: ['Hannah keeps the coffee warm'] }),
  chapter('c', 'The Laurence Boy', 'At the dance jo meets laurie.'),
];
const jo: BibleEntry = { name: 'Jo March' };
const laurie: BibleEntry = { name: 'Theodore Laurence', aliases: ['Laurie'] };
const hannah: BibleEntry = { name: 'Hannah' };
const amy: BibleEntry = { name: 'Amy' };

describe('cast', () => {
  it('finds where the plan first names a character, as the server does', () => {
    expect(plannedEntrance(jo, outline)).toBe(0); // the point of view
    expect(plannedEntrance(hannah, outline)).toBe(1); // a beat
    expect(plannedEntrance(laurie, outline)).toBe(2); // an alias, in any case
    expect(plannedEntrance(amy, outline)).toBe(-1);
    expect(plannedEntrance({ name: '' }, outline)).toBe(-1);
  });

  it('lets the author set the entrance, and falls back to the plan if that chapter goes', () => {
    expect(entranceOf({ ...laurie, enters: 'b' }, outline)).toBe(1);
    expect(entranceOf({ ...laurie, enters: 'gone' }, outline)).toBe(2);
  });

  it('lists who comes in at each chapter', () => {
    const map = arrivals([jo, laurie, hannah, amy, { ...amy, name: 'Meg', enters: 'c' }], outline);
    expect(Object.fromEntries(map)).toEqual({ a: ['Jo March'], b: ['Hannah'], c: ['Theodore Laurence', 'Meg'] });
  });
});
