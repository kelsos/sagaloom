import { describe, expect, it } from 'vitest';
import { proseInline } from './pages';
import { inline } from './read';

describe('one reading of the marks', () => {
  it('leaves an underscore inside a word alone, here and on the printed page', () => {
    const text = 'Jo kept _Pickwick_ notes in snake_case_name files and *never* * apart *';
    const want = 'Jo kept <em>Pickwick</em> notes in snake_case_name files and <em>never</em> * apart *';
    expect(inline(text)).toBe(want);
    expect(proseInline(text)).toBe(want);
  });
});
