import { describe, expect, it } from 'vitest';
import { bookLangAttrs } from './language';

describe('bookLangAttrs', () => {
  it('reads an empty tag as English', () => {
    expect(bookLangAttrs(undefined)).toEqual({ lang: 'en', dir: 'ltr' });
    expect(bookLangAttrs('  ')).toEqual({ lang: 'en', dir: 'ltr' });
  });

  it('keeps the tag and turns right-to-left languages around', () => {
    expect(bookLangAttrs('el')).toEqual({ lang: 'el', dir: 'ltr' });
    expect(bookLangAttrs('he')).toEqual({ lang: 'he', dir: 'rtl' });
    expect(bookLangAttrs('ar-EG')).toEqual({ lang: 'ar-EG', dir: 'rtl' });
  });
});
