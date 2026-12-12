import { describe, expect, it } from 'vitest';
import { areaOf, areasFor, settledAreas } from './interview';
import type { Areas, PlanMessage } from './types';

const a = (id: string) => ({ id, label: id, needs: '' });
const all: Areas = {
  novel: ['hero', 'obstacle', 'people', 'place'].map(a),
  picture: ['child', 'problem', 'refrain'].map(a),
  genres: [{ words: ['mystery', 'cozy'], area: a('puzzle') }],
  older: [
    { old: 'character', novel: 'hero', picture: 'child' },
    { old: 'conflict', novel: 'obstacle', picture: 'problem' },
  ],
};

describe('interview areas', () => {
  it('adds a genre area and keeps picture books to their own', () => {
    expect(areasFor(all, 'novel', 'Cozy Mystery').map((x) => x.id)).toEqual(['hero', 'obstacle', 'people', 'place', 'puzzle']);
    expect(areasFor(all, 'novel', 'Literary')).toHaveLength(4);
    expect(areasFor(all, 'picture', 'mystery').map((x) => x.id)).toEqual(['child', 'problem', 'refrain']);
  });

  it('reads older labels and near misses', () => {
    const novel = areasFor(all, 'novel', '');
    expect(areaOf(all, novel, 'Character')?.id).toBe('hero');
    expect(areaOf(all, areasFor(all, 'picture', ''), 'character')?.id).toBe('child');
    expect(areaOf(all, novel, "the hero's arc")?.id).toBe('hero');
    expect(areaOf(all, novel, 'plot')).toBeUndefined();
  });

  it('counts what was settled, not what was asked', () => {
    const novel = areasFor(all, 'novel', '');
    const settled = settledAreas(all, novel, [
      { role: 'assistant', content: 'Who is she?', probing: 'character' },
      { role: 'user', content: 'Jo, a writer.' },
      { role: 'assistant', content: 'Who is in her way?', probing: 'obstacle' },
      { role: 'user', content: 'Not sure.', noted: [] },
      { role: 'assistant', content: 'Where?', probing: 'place' },
      { role: 'user', content: 'Concord, and Meg is her sister.', noted: [{ area: 'people', fact: 'Meg is her sister.' }] },
    ]);
    expect([...settled].sort()).toEqual(['hero', 'people']);
    const newest: PlanMessage[] = [
      { role: 'assistant', content: 'Who is she?', probing: 'hero' },
      { role: 'user', content: 'Not sure.' },
    ];
    expect(settledAreas(all, novel, newest, true).size, 'an answer being read settles nothing yet').toBe(0);
    expect([...settledAreas(all, novel, newest)], 'an older book’s last answer still counts').toEqual(['hero']);
  });
});
