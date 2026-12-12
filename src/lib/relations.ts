import type { BibleEntry } from './types';

export interface RelationNode {
  name: string;
  /** In the bible's cast, rather than only named in someone's relationships. */
  known: boolean;
  lead: boolean;
}

export interface RelationEdge {
  a: string;
  b: string;
  /** What each side says: "Jo → Beth: sister". */
  labels: string[];
}

/**
 * The cast as a graph: a node per character (and per person a relationship
 * names who isn't in the cast), an edge per pair however many times, and
 * from whichever side, it's described. Names match aliases and ignore case.
 */
export function relationGraph(characters: BibleEntry[]): { nodes: RelationNode[]; edges: RelationEdge[] } {
  const cast = characters.filter((c) => c.name.trim());
  const lookup = new Map<string, string>();
  for (const c of cast) for (const n of [c.name, ...(c.aliases ?? [])]) if (n.trim()) lookup.set(n.trim().toLowerCase(), c.name.trim());
  const nodes = new Map<string, RelationNode>(
    cast.map((c) => [c.name.trim(), { name: c.name.trim(), known: true, lead: c.role === 'protagonist' }]),
  );
  const edges = new Map<string, RelationEdge>();
  for (const c of cast) {
    const from = c.name.trim();
    for (const r of c.relationships ?? []) {
      const raw = r.with?.trim();
      if (!raw) continue;
      const to = lookup.get(raw.toLowerCase()) ?? raw;
      if (to === from) continue;
      if (!nodes.has(to)) nodes.set(to, { name: to, known: false, lead: false });
      const [a, b] = [from, to].toSorted();
      const key = `${a}\n${b}`;
      const edge = edges.get(key) ?? { a: a!, b: b!, labels: [] };
      const label = r.is?.trim();
      if (label) edge.labels.push(`${from} → ${to}: ${label}`);
      edges.set(key, edge);
    }
  }
  return { nodes: [...nodes.values()], edges: [...edges.values()] };
}

/**
 * Where each node goes in a `size` square: the lead (if one) in the middle,
 * the most connected next to them around a circle, so lines cross less.
 */
export function layout(nodes: RelationNode[], edges: RelationEdge[], size: number): Map<string, { x: number; y: number }> {
  const degree = (n: string) => edges.filter((e) => e.a === n || e.b === n).length;
  const lead = nodes.length > 3 ? nodes.find((n) => n.lead) : undefined;
  const ring = nodes.filter((n) => n !== lead).toSorted((p, q) => degree(q.name) - degree(p.name) || p.name.localeCompare(q.name));
  const at = new Map<string, { x: number; y: number }>();
  const c = size / 2;
  const r = size / 2 - 56;
  if (lead) at.set(lead.name, { x: c, y: c });
  ring.forEach((n, i) => {
    const angle = -Math.PI / 2 + (i * 2 * Math.PI) / ring.length;
    at.set(n.name, { x: Math.round(c + r * Math.cos(angle)), y: Math.round(c + r * Math.sin(angle)) });
  });
  return at;
}
