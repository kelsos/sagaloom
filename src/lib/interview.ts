import type { Area, Areas, PlanMessage } from './types';

/** The areas a book's interview covers: its kind's, and one more for a genre that needs it. */
export function areasFor(all: Areas, kind: string, genre: string): Area[] {
  if (kind === 'picture') return all.picture;
  const g = genre.toLowerCase();
  return [...all.novel, ...all.genres.filter((x) => x.words.some((w) => g.includes(w))).map((x) => x.area)];
}

/** The area a label names: an id, an older interview's dimension, or a near miss. */
export function areaOf(all: Areas, areas: Area[], label = ''): Area | undefined {
  const l = label.trim().toLowerCase();
  if (!l) return undefined;
  const byId = (id: string) => areas.find((a) => a.id === id);
  const picture = areas.some((a) => a.id === 'child');
  const old = all.older.find((o) => o.old === l);
  return byId(l) ?? (old && byId(picture ? old.picture : old.novel)) ?? areas.find((a) => l.includes(a.id));
}

/**
 * The ids of the areas the author has said something usable about: what each
 * answer's notes settled, or for an answer from before notes, its question's
 * area. While `reading`, the newest answer is being read for its notes and
 * settles nothing yet.
 */
export function settledAreas(all: Areas, areas: Area[], messages: PlanMessage[], reading = false): Set<string> {
  const out = new Set<string>();
  messages.forEach((m, i) => {
    if (m.role !== 'user' || !m.content.trim()) return;
    if (m.noted) {
      for (const n of m.noted) {
        const a = areaOf(all, areas, n.area);
        if (a && n.fact.trim()) out.add(a.id);
      }
      return;
    }
    if (reading && i === messages.length - 1) return;
    const q = messages[i - 1];
    const a = q?.role === 'assistant' ? areaOf(all, areas, q.probing) : undefined;
    if (a) out.add(a.id);
  });
  return out;
}
