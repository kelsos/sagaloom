import { describe, expect, it } from 'vitest';
import {
  chapterNumber,
  flowHtml,
  furniture,
  geometry,
  numberInWords,
  paragraphs,
  printPageCss,
  proseInline,
  romanNumeral,
  visiblePages,
  type FlowContext,
} from './pages';
import type { Chapter, Design, Placement } from './types';

const design = {
  trim: { id: '6x9', w: 6, h: 9 },
  margins: { top: 0.8, bottom: 0.85, inner: 0.9, outer: 0.65 },
  type: { firstLine: 'dropcap' },
  opener: { style: 'classic', numbering: 'roman', label: 'Chapter', ornament: '❦' },
  furniture: { runningHead: 'title-chapter', folio: 'top-outer', sceneBreak: '· · ·' },
} as Design;

const chapter = (id: string, content: string): Chapter => ({
  id,
  title: `Title ${id}`,
  content,
  summary: '',
  beats: [],
  actId: 'act-1',
  x: null,
  y: null,
});

const ctx = (over: Partial<FlowContext> = {}): FlowContext => ({
  design,
  placements: [],
  assets: [],
  assetUrl: (id) => `/a/${id}`,
  picture: false,
  ...over,
});

describe('pages', () => {
  it('numbers chapters the way the design says', () => {
    expect([1, 4, 9, 14, 40, 90, 400, 1994, 2026].map(romanNumeral)).toEqual([
      'I',
      'IV',
      'IX',
      'XIV',
      'XL',
      'XC',
      'CD',
      'MCMXCIV',
      'MMXXVI',
    ]);
    expect([0, 7, 13, 20, 21, 30, 99, 100].map(numberInWords)).toEqual([
      'Zero',
      'Seven',
      'Thirteen',
      'Twenty',
      'Twenty-one',
      'Thirty',
      'Ninety-nine',
      '100',
    ]);
    expect(chapterNumber(design, 3)).toBe('Chapter IV');
    expect(chapterNumber({ ...design, opener: { ...design.opener, numbering: 'none' } }, 3)).toBe('');
    expect(chapterNumber({ ...design, opener: { ...design.opener, numbering: 'words', label: '' } }, 0)).toBe('One');
  });

  it('escapes prose before applying its markdown', () => {
    expect(proseInline('a <b> *soft* **loud**\nline _too_')).toBe('a &lt;b&gt; <em>soft</em> <strong>loud</strong><br/>line <em>too</em>');
    expect(paragraphs('One\r\n\r\nTwo\nstill two\n  \n\nThree')).toEqual(['One', 'Two\nstill two', 'Three']);
  });

  it('sets chapters with openers, scene breaks and anchored art', () => {
    const art: Placement = {
      id: 'p1',
      assetId: 'img1',
      chapterId: 'c2',
      para: 0,
      side: 'right',
      width: 40,
      shape: 'rect',
      gap: 1,
      radius: 0,
      rotate: 0,
      caption: '',
      frame: false,
    };
    const all = [chapter('c1', 'One.'), chapter('c2', 'First "para".\n\n***\n\nAfter.')];
    const html = flowHtml(
      [all[1]!],
      all,
      ctx({ placements: [art], assets: [{ id: 'img1', name: 'Map', kind: 'image', mime: 'image/png', w: 1, h: 1 }] }),
    );
    // Numbered by its place in the whole book, not in what's shown.
    expect(html).toContain('<div class="pg-number">Chapter II</div>');
    expect(html).toContain('<p class="pg-break">· · ·</p>');
    // The picture takes the corner, so the first paragraph drops its cap.
    expect(html).toContain('class="pg-para first no-initial"');
    expect(html.indexOf('<figure')).toBeLessThan(html.indexOf('class="pg-para first'));
    expect(html).toContain('<img src="/a/img1" alt="Map"');
    expect(html).toContain('First &quot;para&quot;.');
    expect(html.endsWith('<div class="pg-end"></div>')).toBe(true);
  });

  it('puts art anchored past the end after the last paragraph, and none in an unwritten chapter', () => {
    const asset = { id: 'img1', name: 'Map', kind: 'image' as const, mime: 'image/png', w: 1, h: 1 };
    const art = (para: number) =>
      ({
        id: `p${para}`,
        assetId: 'img1',
        chapterId: 'c1',
        para,
        side: 'full',
        width: 40,
        shape: 'rect',
        gap: 1,
        radius: 0,
        rotate: 0,
        caption: '',
        frame: false,
      }) as Placement;
    const html = flowHtml([chapter('c1', 'One.\n\nTwo.')], [chapter('c1', '')], ctx({ placements: [art(1), art(9)], assets: [asset] }));
    const order = ['One.', 'data-art="p1"', 'Two.', 'data-art="p9"'].map((s) => html.indexOf(s));
    expect(order).toEqual(order.toSorted((a, b) => a - b));
    expect(order.every((i) => i >= 0)).toBe(true);
    const empty = flowHtml([chapter('c1', '')], [chapter('c1', '')], ctx({ placements: [art(0)], assets: [asset] }));
    expect(empty).toContain("This chapter hasn't been written yet.");
    expect(empty).not.toContain('<figure');
  });

  it("prints no opener for a picture book's spreads", () => {
    const html = flowHtml([chapter('s1', 'Peter yawns.')], [chapter('s1', '')], ctx({ picture: true }));
    expect(html).toContain('<header class="pg-opening unseen" data-ch="s1"></header>');
    expect(html).not.toContain('pg-title');
  });

  it('lays pages out as a book: page 1 alone on the right', () => {
    expect(visiblePages(0, true)).toEqual([null, 0]);
    expect(visiblePages(2, true)).toEqual([1, 2]);
    expect(visiblePages(1, true)).toEqual([1, 2]);
    expect(visiblePages(5, false)).toEqual([5]);
    const g = geometry(design);
    expect(g.pageW).toBe(576);
    expect(g.gutter).toBeCloseTo(2 * 0.9 * 96);
    expect(printPageCss(design)).toContain('size: 6in 9in; margin: 0.8in 0.65in 0.85in 0.9in;');
  });

  it('keeps running heads and top folios off chapter openings', () => {
    const marks = [{ chapterId: 'c1', title: 'Salt', page: 0 }];
    const meta = { title: 'The Book' };
    expect(furniture(0, design, meta, marks)).toEqual({ head: null, folio: null });
    expect(furniture(1, design, meta, marks)).toEqual({ head: 'The Book', folio: '2' });
    expect(furniture(2, design, meta, marks)).toEqual({ head: 'Salt', folio: '3' });
  });
});
