import { describe, expect, it } from 'vitest';
import { matchCommands, type Command } from './useCommands';

const cmd = (label: string, group = 'Action'): Command => ({ id: label, label, group, run: () => {} });
const all = [cmd('Find and replace'), cmd('A Merry Christmas', 'Chapter'), cmd('Jo', 'Character'), cmd('Show the timeline')];
const labels = (q: string) => matchCommands(all, q).map((c) => c.label);

describe('command palette matching', () => {
  it('needs every word, in the label or the kind of thing', () => {
    expect(labels('')).toHaveLength(4);
    expect(labels('replace find')).toEqual(['Find and replace']);
    expect(labels('chapter merry')).toEqual(['A Merry Christmas']);
    expect(labels('nothing')).toEqual([]);
  });

  it('puts labels that start with what is typed first', () => {
    expect(labels('show')).toEqual(['Show the timeline']);
    // "Merry" starts with "me"; "Show the timeline" only has it inside "timeline".
    expect(labels('me')).toEqual(['A Merry Christmas', 'Show the timeline']);
    expect(labels('in')).toEqual(['Find and replace', 'Show the timeline']);
  });
});
