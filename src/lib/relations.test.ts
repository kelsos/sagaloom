import { describe, expect, it } from 'vitest';
import { layout, relationGraph } from './relations';
import type { BibleEntry } from './types';

const cast: BibleEntry[] = [
  {
    name: 'Jo',
    role: 'protagonist',
    aliases: ['the writer'],
    relationships: [
      { with: 'beth', is: 'sister' },
      { with: 'Laurie', is: 'owes him' },
    ],
  },
  {
    name: 'Beth',
    relationships: [
      { with: 'The Writer', is: 'younger sister' },
      { with: 'Beth', is: 'herself' },
    ],
  },
  { name: 'Laurence' },
  { name: '' },
];

describe('relationship graph', () => {
  it('has a node per character and per person only named, an edge per pair', () => {
    const { nodes, edges } = relationGraph(cast);
    expect(nodes).toEqual([
      { name: 'Jo', known: true, lead: true },
      { name: 'Beth', known: true, lead: false },
      { name: 'Laurence', known: true, lead: false },
      { name: 'Laurie', known: false, lead: false },
    ]);
    expect(edges).toEqual([
      { a: 'Beth', b: 'Jo', labels: ['Jo → Beth: sister', 'Beth → Jo: younger sister'] },
      { a: 'Jo', b: 'Laurie', labels: ['Jo → Laurie: owes him'] },
    ]);
  });

  it('puts the lead in the middle and the rest around them', () => {
    const { nodes, edges } = relationGraph(cast);
    const at = layout(nodes, edges, 400);
    expect(at.get('Jo')).toEqual({ x: 200, y: 200 });
    expect(at.get('Beth')).toEqual({ x: 200, y: 56 });
    expect(at.size).toBe(4);
  });
});
