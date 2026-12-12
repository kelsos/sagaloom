import { mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it } from 'vitest';
import type { Proposal } from '../../lib/api';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import OutlineBoard from '../outline/OutlineBoard.vue';

const titles = ['Salt', 'Ink', 'A Merry Christmas', 'Garret', 'Storm', 'Coda'];

describe('a refine proposal on the board', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    useApp().catalog = {
      kinds: [{ id: 'novel', unit: 'chapter', units: 'chapters', hasActs: true } as never],
      ages: [],
      areas: { novel: [], picture: [], genres: [], older: [] },
      actColors: [],
      languages: [],
    };
    useBook().book = {
      meta: { id: 'b', kind: 'novel' },
      outline: { acts: [], chapters: titles.map((t, i) => ({ id: `c${i}`, title: t, content: i === 1 ? 'Written words.' : '' })) },
    } as never;
  });

  const proposal = (chapters: string[]): Proposal => ({
    acts: [{ id: 'act-1', subtitle: 'One' }],
    chapters: chapters.map((title) => ({ title, act: 1 })),
  });

  it('warns when the model runs the outline together, and keeps written chapters', () => {
    const w = mount(OutlineBoard, { props: { proposal: proposal(['Salt', 'Storm']) } });
    const alert = w.find('[role=alert]');
    expect(alert.text()).toContain('This drops 3 of your 6 chapters');
    expect(alert.text()).toContain('A Merry Christmas, Garret, Coda');
    // "Ink" has prose, so it isn't lost: it's kept at the end.
    expect(w.find('.is-written').text()).toContain('Ink');
    expect(w.text()).toContain('3 chapters · 1 acts');
    expect(w.findAll('.is-leaving').map((c) => c.text())).toEqual(['A Merry ChristmasLeaving', 'GarretLeaving', 'CodaLeaving']);
  });

  it('stays quiet about an ordinary edit', () => {
    const w = mount(OutlineBoard, { props: { proposal: proposal(['Salt', 'Ink', 'A Merry Christmas', 'Storm', 'Coda']) } });
    expect(w.find('[role=alert]').exists()).toBe(false);
    expect(w.text()).toContain('(-1)');
    // Garret goes, so Storm and Coda each move up a place.
    expect(w.findAll('.is-moved').map((c) => c.find('.font-medium').text())).toEqual(['Storm', 'Coda']);
  });
});
