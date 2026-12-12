import { describe, expect, it } from 'vitest';
import { applyProposal, markParts, matches, mentionCounter, mentionRanges, normalize, quoteAt, renameInRelationships } from './bible';
import type { Bible } from './types';

const bible = (): Bible => ({
  characters: [{ name: 'Jo', aliases: ['Josephine'], description: 'A writer.', relationships: [{ with: 'Beth', is: 'sister' }] }],
  locations: [],
  themes: [],
  styleGuide: '',
  tone: '',
  runningSummary: '',
  lore: ['Ink remembers.'],
});

describe('bible helpers', () => {
  it('normalizes plain-string lore and missing lists', () => {
    const b = bible();
    normalize(b);
    expect(b.lore).toEqual([{ name: '', description: 'Ink remembers.', changes: [] }]);
    expect(b.timeline).toEqual([]);
  });

  it('matches across names, aliases and relationships', () => {
    const [m] = bible().characters;
    expect(matches(m!, 'josephine')).toBe(true);
    expect(matches(m!, 'sister')).toBe(true);
    expect(matches(m!, 'garret')).toBe(false);
  });

  it('adds the facts kept to an entry, or makes a new one', () => {
    const b = bible();
    const key = applyProposal(b, {
      kind: 'character',
      name: 'jo',
      existing: true,
      before: 'A writer.',
      facts: [
        { fact: 'The club found her out.', source: 'The club found her out.' },
        { fact: 'She owes Laurie.', source: 'She owed Laurie.' },
      ],
    });
    expect(key).toBe('characters');
    expect(b.characters[0]!.description).toBe('A writer. The club found her out. She owes Laurie.');
    expect(b.characters[0]!.relationships).toEqual([{ with: 'Beth', is: 'sister' }]);
    expect(applyProposal(b, { kind: 'event', when: 'Dawn', what: 'Ice', chapter: 'c1' })).toBe('timeline');
    expect(b.timeline).toEqual([{ when: 'Dawn', what: 'Ice', chapter: 'c1' }]);
    applyProposal(b, { kind: 'location', name: 'Orchard House', existing: false, before: '', facts: [{ fact: 'Tar.', source: 'Tar.' }] });
    expect(b.locations).toEqual([{ name: 'Orchard House', description: 'Tar.' }]);
  });

  it("fills a character's own fields from a wiki, keeping what the author wrote", () => {
    const b = bible();
    const m = b.characters[0]!;
    m.relationships = [{ with: 'Beth', is: 'sister' }];
    m.look = 'Tall.';
    m.role = 'keeper';
    applyProposal(b, {
      kind: 'character',
      name: m.name,
      existing: true,
      before: '',
      facts: [],
      relationships: [
        { with: 'Beth', is: 'twin', source: 'From the infobox: Siblings' },
        { with: 'Laurie', is: 'father', source: 'From the infobox: Family' },
      ],
      aliases: ['Josephine', 'The Pen'],
      look: 'Eyes: Grey.',
      role: 'writer',
    });
    expect(m.relationships).toEqual([
      { with: 'Beth', is: 'sister; twin' },
      { with: 'Laurie', is: 'father' },
    ]);
    expect(m.aliases).toContain('The Pen');
    expect(m.aliases!.filter((a) => a === 'Josephine')).toHaveLength(1);
    expect(m.look).toBe('Tall. Eyes: Grey.');
    expect(m.role).toBe('keeper');
    applyProposal(b, {
      kind: 'character',
      name: m.name,
      existing: true,
      before: '',
      facts: [
        { fact: 'A writer.', source: 'x' },
        { fact: 'Left-handed.', source: 'y' },
      ],
    });
    expect(m.description).toBe('A writer. Left-handed.');
  });

  it('a rename follows into relationships', () => {
    const b = bible();
    renameInRelationships(b.characters, 'BETH', 'Elizabeth');
    expect(b.characters[0]!.relationships).toEqual([{ with: 'Elizabeth', is: 'sister' }]);
  });
});

describe('mentions', () => {
  it('counts names, parts of names and aliases as whole words', () => {
    const count = mentionCounter({ name: 'Jo March', aliases: ['the writer'] });
    expect(count('Jo met March. The writer laughed; Joanna and jo did not. Jo’s pen.')).toBe(4);
    expect(mentionCounter({ name: 'Old Laurence' })('Laurence rowed. Old Laurence sang.')).toBe(2);
    expect(mentionCounter({ name: 'Will' })('I will go. Will went.')).toBe(1);
  });
});

describe('names in the text', () => {
  it('finds each mention, longest first where two overlap', () => {
    const jo = { entry: { name: 'Jo March', aliases: ['the writer'] }, key: 'm' };
    const vale = { entry: { name: 'Walden' }, key: 'v' };
    const text = 'Jo March rowed. The writer smiled at Walden.';
    expect(mentionRanges(text, [vale, jo]).map((r) => [text.slice(r.start, r.end), r.key])).toEqual([
      ['Jo March', 'm'],
      ['The writer', 'm'],
      ['Walden', 'v'],
    ]);
  });

  it('cuts the text into parts: an issue over a note over a name', () => {
    const text = 'Jo saw Beth.\n';
    const parts = markParts(
      text,
      [
        { start: 3, end: 11, mark: 'note' },
        { start: 7, end: 11, mark: 'issue' },
      ],
      [
        { start: 0, end: 2 },
        { start: 7, end: 11 },
      ],
    );
    expect(parts).toEqual([{ text: 'Jo', mention: 0 }, { text: ' saw ' }, { text: 'Beth', mark: 'issue' }, { text: '.\n\u200b' }]);
    expect(markParts('Jo saw Beth.', [{ start: 3, end: 6, mark: 'note' }], [])).toEqual([
      { text: 'Jo ' },
      { text: 'saw', mark: 'note' },
      { text: ' Beth.\u200b' },
    ]);
  });

  it('finds a quote where it moved to', () => {
    expect(quoteAt('One. Two.', { quote: 'Two.', start: 5, end: 9 })).toEqual([5, 9]);
    expect(quoteAt('Zero. One. Two.', { quote: 'Two.', start: 5, end: 9 })).toEqual([11, 15]);
    expect(quoteAt('One.', { quote: 'Two.', start: 0, end: 4 })).toBeNull();
  });
});
