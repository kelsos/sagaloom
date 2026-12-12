import { describe, expect, it } from 'vitest';
import { nextRole, threadNotes } from './threads';
import type { StoredChapter, Thread } from './types';

const chapters = Array.from({ length: 9 }, (_, i) => ({ id: `c${i}`, title: `Ch ${i}` }) as StoredChapter);
const thread = (on: Thread['chapters']): Thread => ({ id: 't', name: 'The ledger', chapters: on });

describe('threads', () => {
  it('cycles a cell through the roles and back to none', () => {
    expect([nextRole(undefined), nextRole('setup'), nextRole('advance'), nextRole('payoff')]).toEqual([
      'setup',
      'advance',
      'payoff',
      undefined,
    ]);
  });

  it('reads well when set up, moved on and paid off', () => {
    expect(threadNotes(thread({ c0: 'setup', c2: 'advance', c4: 'payoff' }), chapters)).toEqual([]);
    expect(threadNotes(thread({}), chapters)).toEqual([]);
  });

  it('says what is wrong with its course', () => {
    expect(threadNotes(thread({ c1: 'advance' }), chapters)).toEqual(['Never set up', 'Not paid off']);
    expect(threadNotes(thread({ c1: 'payoff', c3: 'setup' }), chapters)).toEqual(["Paid off in “Ch 1” before it's set up"]);
    expect(threadNotes(thread({ c0: 'setup', c7: 'payoff' }), chapters)).toEqual(['Quiet for 6 chapters after “Ch 0”']);
  });
});
