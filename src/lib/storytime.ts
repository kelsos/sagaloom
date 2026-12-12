// When in the story a chapter or event happens, as far as its "when" can be
// read: a year, a month, a date, or "Day 3". Anything else ("two days
// later", "that night") can't be compared, and is never flagged.

import type { Chapter, TimelineEvent } from './types';

export interface StoryTime {
  year?: number;
  month?: number;
  date?: number;
  day?: number;
}

const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];
const MONTH =
  /\b(jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sep(?:t(?:ember)?)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?)\b/i;

export function storyTime(when: string | undefined): StoryTime | null {
  const w = (when ?? '').trim();
  if (!w) return null;
  const t: StoryTime = {};
  const day = /\bday\s+(\d{1,4})\b/i.exec(w);
  if (day) t.day = Number(day[1]);
  const year = /\b(?:year\s+(\d{1,4})|(1\d{3}|2\d{3}))\b/i.exec(w);
  if (year) t.year = Number(year[1] ?? year[2]);
  const month = MONTH.exec(w);
  if (month) {
    t.month = MONTHS.indexOf(month[1]!.slice(0, 3).toLowerCase()) + 1;
    const date = new RegExp(
      `(?:\\b(\\d{1,2})(?:st|nd|rd|th)?\\s+(?:of\\s+)?${month[1]}|${month[1]}\\s+(\\d{1,2})(?:st|nd|rd|th)?\\b)`,
      'i',
    ).exec(w);
    const d = Number(date?.[1] ?? date?.[2]);
    if (d >= 1 && d <= 31) t.date = d;
  }
  return Object.keys(t).length ? t : null;
}

/**
 * Which comes first: negative if `a` is before `b`, positive if after, 0 if
 * the same as far as both say, null if they can't be compared.
 */
export function compareTimes(a: StoryTime | null, b: StoryTime | null): number | null {
  if (!a || !b) return null;
  if (a.year !== undefined && b.year !== undefined) {
    if (a.year !== b.year) return a.year - b.year;
    if (a.month !== undefined && b.month !== undefined && a.month !== b.month) return a.month - b.month;
    if (a.month === b.month && a.date !== undefined && b.date !== undefined) return a.date - b.date;
    return 0;
  }
  if (a.year === undefined && b.year === undefined) {
    if (a.day !== undefined && b.day !== undefined) return a.day - b.day;
    if (a.month !== undefined && b.month !== undefined && a.day === undefined && b.day === undefined) {
      if (a.month !== b.month) return a.month - b.month;
      return a.date !== undefined && b.date !== undefined ? a.date - b.date : 0;
    }
  }
  return null;
}

export interface TimelineRow {
  chapter: Chapter;
  events: TimelineEvent[];
  /** Why this chapter's time looks out of order, if it does. */
  flag: string;
  /** Per event, why it looks out of place, or ''. */
  eventFlags: string[];
}

const named = (c: Chapter) => `“${c.title || 'Untitled'}”`;

/**
 * The book in reading order, each chapter with the events tied to it, and
 * notes where the times seem out of order: a chapter set before the one
 * before it (perhaps a flashback), or an event set after its chapter.
 */
export function timeline(chapters: Chapter[], events: TimelineEvent[]): { rows: TimelineRow[]; loose: TimelineEvent[] } {
  const ids = new Set(chapters.map((c) => c.id));
  const rows = chapters.map((chapter, i) => {
    const t = storyTime(chapter.when);
    let flag = '';
    // The nearest earlier chapter whose time can be compared with this one.
    for (let j = i - 1; j >= 0; j--) {
      const order = compareTimes(t, storyTime(chapters[j]!.when));
      if (order === null) continue;
      if (order < 0) flag = `Set before ${named(chapters[j]!)} (${chapters[j]!.when}), which comes earlier in the book. A flashback?`;
      break;
    }
    const mine = events.filter((e) => e.chapter === chapter.id);
    const eventFlags = mine.map((e) =>
      (compareTimes(storyTime(e.when), t) ?? 0) > 0 ? `Happens after its chapter (${chapter.when}), though it's tied to it.` : '',
    );
    return { chapter, events: mine, flag, eventFlags };
  });
  return { rows, loose: events.filter((e) => !e.chapter || !ids.has(e.chapter)) };
}
