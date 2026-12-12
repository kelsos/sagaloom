import { describe, expect, it } from 'vitest';
import { editBetween, shiftRange } from './range';

describe('following a passage through edits', () => {
  const text = 'Rain fell. The lamp moved. Rain fell.';
  const lamp: [number, number] = [11, 26];

  it('finds the one span that changed', () => {
    expect(editBetween(text, text)).toBeNull();
    expect(editBetween('abc', 'aXbc')).toEqual({ at: 1, removed: 0, added: 1 });
    expect(editBetween('abcd', 'ad')).toEqual({ at: 1, removed: 2, added: 0 });
  });

  it('moves with typing before it, and stays for typing after it', () => {
    const before = editBetween(text, `Cold. ${text}`)!;
    expect(shiftRange(lamp, before)).toEqual({ range: [17, 32], touched: false });
    const after = editBetween(text, `${text} Then dawn.`)!;
    expect(shiftRange(lamp, after)).toEqual({ range: lamp, touched: false });
  });

  it('notices typing inside it, keeping all of it covered', () => {
    const now = text.replace('lamp moved', 'lamp slowly moved');
    const r = shiftRange(lamp, editBetween(text, now)!);
    expect(r.touched).toBe(true);
    expect(now.slice(...r.range)).toBe('The lamp slowly moved.');
  });

  it('follows the right copy of a repeated sentence', () => {
    const second: [number, number] = [27, 37];
    const now = `Rain fell hard. The lamp moved. Rain fell.`;
    const r = shiftRange(second, editBetween(text, now)!);
    expect(now.slice(...r.range)).toBe('Rain fell.');
    expect(r.range[0]).toBe(32);
  });
});
