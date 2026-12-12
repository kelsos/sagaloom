// A length to reach by a date, turned into what it asks of each day: the
// words still to write, spread over the days left, today included.

export interface DeadlinePlan {
  /** Words still to write. */
  left: number;
  /** Days left, today included; 0 once the date has passed. */
  days: number;
  /** Words a day to get there. */
  perDay: number;
  state: 'done' | 'on' | 'passed';
}

const DAY = 24 * 3600 * 1000;

/** Midnight of a `YYYY-MM-DD` date, local time. */
const dayOf = (iso: string) => {
  const [y, m, d] = iso.split('-').map(Number);
  return new Date(y!, (m ?? 1) - 1, d ?? 1).getTime();
};

export function deadlinePlan(deadline: { words: number; by: string }, written: number, now = new Date()): DeadlinePlan {
  const left = Math.max(0, deadline.words - written);
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const days = Math.max(0, Math.round((dayOf(deadline.by) - today) / DAY) + 1);
  if (!left) return { left, days, perDay: 0, state: 'done' };
  if (!days) return { left, days, perDay: left, state: 'passed' };
  return { left, days, perDay: Math.ceil(left / days), state: 'on' };
}

/** "1 Mar 2027". */
export const shortDate = (iso: string) => new Date(dayOf(iso)).toLocaleDateString([], { day: 'numeric', month: 'short', year: 'numeric' });
