import { describe, expect, it } from 'vitest';
import { compareTimes, storyTime, timeline } from './storytime';
import type { Chapter, TimelineEvent } from './types';

const ch = (id: string, when: string): Chapter => ({
  id,
  title: id.toUpperCase(),
  summary: '',
  beats: [],
  content: '',
  actId: '',
  x: null,
  y: null,
  when,
});

describe('story time', () => {
  it('reads years, months, dates and numbered days', () => {
    expect(storyTime('Spring 1912')).toEqual({ year: 1912 });
    expect(storyTime('3 March 1913, dusk')).toEqual({ year: 1913, month: 3, date: 3 });
    expect(storyTime('March 3rd')).toEqual({ month: 3, date: 3 });
    expect(storyTime('Day 12, evening')).toEqual({ day: 12 });
    expect(storyTime('two days later')).toBeNull();
    expect(storyTime('')).toBeNull();
  });

  it('compares only what both say', () => {
    const c = (a: string, b: string) => compareTimes(storyTime(a), storyTime(b));
    expect(c('1912', '1913')).toBeLessThan(0);
    expect(c('May 1913', 'March 1913')).toBeGreaterThan(0);
    expect(c('1913', 'March 1913')).toBe(0);
    expect(c('Day 4', 'Day 2')).toBeGreaterThan(0);
    expect(c('Day 4', '1913')).toBeNull();
    expect(c('later', 'Day 2')).toBeNull();
  });

  it('flags a chapter set before the one before it, and an event after its chapter', () => {
    const chapters = [ch('a', 'Day 1'), ch('b', 'that night'), ch('c', 'Day 3'), ch('d', 'Day 2')];
    const events: TimelineEvent[] = [
      { when: 'Day 5', what: 'The ice', chapter: 'c' },
      { when: 'Day 3', what: 'The letter', chapter: 'c' },
      { when: 'Long ago', what: 'The club founded' },
    ];
    const { rows, loose } = timeline(chapters, events);
    expect(rows.map((r) => r.flag)).toEqual(['', '', '', 'Set before “C” (Day 3), which comes earlier in the book. A flashback?']);
    expect(rows[2]!.events.map((e) => e.what)).toEqual(['The ice', 'The letter']);
    expect(rows[2]!.eventFlags).toEqual(["Happens after its chapter (Day 3), though it's tied to it.", '']);
    expect(loose.map((e) => e.what)).toEqual(['The club founded']);
  });
});
