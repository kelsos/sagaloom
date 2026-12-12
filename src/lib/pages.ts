// The book set as printed pages.
//
// The browser does the pagination. The whole text goes into one box laid out
// in CSS columns, each column exactly the size of a page's text block, so
// each column is a page. Sheets of paper are drawn behind the columns in
// view and the text slides sideways beneath them a page at a time. Line
// breaking, widows and orphans, floats and the wrap around pictures are all
// the browser's own, which is why the same markup can be printed.
//
// Sizes are paper pixels, 96 to the inch, and the stage scales the result
// to the screen: a 6 × 9 inch page is 6 × 9 inches at 100%.

import { escapeHtml, inline } from './read';
import type { Asset, Chapter, Design, Placement } from './types';

export const PX_PER_INCH = 96;
const PX_PER_POINT = PX_PER_INCH / 72;

// ---------- markup ----------

export { escapeHtml };

type Attrs = Record<string, string | number | false | null | undefined>;

/** An element as HTML. Attribute values are escaped; `inner` is taken as markup. */
function tag(name: string, attrs: Attrs, inner = '') {
  const list = Object.entries(attrs)
    .filter(([, v]) => v !== false && v !== null && v !== undefined && v !== '')
    .map(([k, v]) => ` ${k}="${escapeHtml(v as string | number)}"`)
    .join('');
  return `<${name}${list}>${inner}</${name}>`;
}

const classes = (...names: (string | false | null | undefined)[]) => names.filter(Boolean).join(' ');

/** The prose's own markup, as the EPUB also reads it: **bold**, *italic* or _italic_, and line breaks. */
export const proseInline = (text: string) => inline(text, '<br/>');

/** The text's paragraphs: a blank line ends one. */
export const paragraphs = (text: string) =>
  (text ?? '')
    .split(/\r?\n(?:[ \t]*\r?\n)+/)
    .map((p) => p.trim())
    .filter(Boolean);

/** A paragraph that is only a scene-break mark: ***, ---, #, ## or ·· ·. */
const isSceneBreak = (p: string) => /^(?:\*{3}|-{3}|#{1,3}|·{3})$/.test(p);

// ---------- chapter numbers ----------

const ROMAN_PLACES = [
  ['', 'I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX'],
  ['', 'X', 'XX', 'XXX', 'XL', 'L', 'LX', 'LXX', 'LXXX', 'XC'],
  ['', 'C', 'CC', 'CCC', 'CD', 'D', 'DC', 'DCC', 'DCCC', 'CM'],
];

/** 14 → XIV. Thousands are written as repeated Ms. */
export function romanNumeral(n: number) {
  if (n < 1) return String(n);
  const digits = String(Math.floor(n)).split('').toReversed().map(Number);
  const low = digits
    .slice(0, 3)
    .map((d, place) => ROMAN_PLACES[place]![d]!)
    .toReversed()
    .join('');
  return 'M'.repeat(Math.floor(n / 1000)) + low;
}

const UNITS =
  'Zero One Two Three Four Five Six Seven Eight Nine Ten Eleven Twelve Thirteen Fourteen Fifteen Sixteen Seventeen Eighteen Nineteen'.split(
    ' ',
  );
const TENS = 'Twenty Thirty Forty Fifty Sixty Seventy Eighty Ninety'.split(' ');

/** 21 → Twenty-one. Past ninety-nine, digits. */
export function numberInWords(n: number) {
  if (n < 20) return UNITS[n] ?? String(n);
  if (n > 99) return String(n);
  const tens = TENS[Math.floor(n / 10) - 2]!;
  return n % 10 ? `${tens}-${UNITS[n % 10]!.toLowerCase()}` : tens;
}

/** The heading's number for the chapter at `index` in the book: "Chapter IV", "One", or nothing. */
export function chapterNumber(design: Design, index: number) {
  const { numbering, label } = design.opener;
  const n = index + 1;
  const written = { none: '', roman: romanNumeral(n), words: numberInWords(n), arabic: String(n) }[numbering] ?? String(n);
  return written && label ? `${label} ${written}` : written;
}

// ---------- the flow ----------

export interface FlowContext {
  design: Design;
  placements: Placement[];
  assets: Asset[];
  assetUrl: (assetId: string) => string;
  /** Picture books: spread titles are for the author and aren't printed. */
  picture: boolean;
  selected?: string | null;
}

const wrapsText = (p: Placement) => p.side === 'left' || p.side === 'right';

function artHtml(p: Placement, ctx: FlowContext) {
  const asset = ctx.assets.find((a) => a.id === p.assetId);
  if (!asset) return '';
  // Circles and ellipses wrap by CSS alone. An "alpha" outline is traced
  // from the picture once it has loaded (see useArtShapes).
  const outline = { circle: 'circle(50%)', ellipse: 'ellipse(50% 50%)' }[p.shape as string];
  const style = [
    `--pg-art-width:${p.width}%`,
    `--pg-art-gap:${p.gap}em`,
    `--pg-art-round:${p.radius}%`,
    `--pg-art-turn:${p.rotate}deg`,
    outline && `shape-outside:${outline}`,
    wrapsText(p) && `shape-margin:${p.gap}em`,
  ]
    .filter(Boolean)
    .join(';');
  const img = `<img src="${escapeHtml(ctx.assetUrl(p.assetId))}" alt="${escapeHtml(p.caption || asset.name)}" draggable="false" />`;
  const caption = p.caption ? tag('figcaption', {}, proseInline(p.caption)) : '';
  return tag(
    'figure',
    {
      class: classes('pg-art', `side-${p.side}`, `shape-${p.shape}`, p.frame && 'framed', ctx.selected === p.id && 'selected'),
      style,
      'data-art': p.id,
    },
    img + caption,
  );
}

function openingHtml(ch: Chapter, index: number, ctx: FlowContext) {
  // A picture book's spreads have no printed heading, but the marker still
  // tells the pager and the running heads where each spread starts.
  if (ctx.picture) return tag('header', { class: 'pg-opening unseen', 'data-ch': ch.id });
  const { style, ornament } = ctx.design.opener;
  const number = chapterNumber(ctx.design, index);
  const parts = [
    number && tag('div', { class: 'pg-number' }, escapeHtml(number)),
    style === 'rule' && tag('div', { class: 'pg-rule' }),
    tag('h2', { class: 'pg-title' }, escapeHtml(ch.title || 'Untitled')),
    (style === 'classic' || style === 'ornament') && tag('div', { class: 'pg-ornament' }, escapeHtml(ornament)),
  ];
  return tag('header', { class: 'pg-opening', 'data-ch': ch.id }, parts.filter(Boolean).join(''));
}

function chapterHtml(ch: Chapter, index: number, ctx: FlowContext) {
  const paras = paragraphs(ch.content);
  if (!paras.length) {
    const note = tag('p', { class: 'pg-unwritten' }, `This ${ctx.picture ? 'spread' : 'chapter'} hasn't been written yet.`);
    return tag('section', { class: 'pg-chapter', 'data-ch': ch.id }, openingHtml(ch, index, ctx) + note);
  }
  const art = ctx.placements.filter((p) => p.chapterId === ch.id).toSorted((a, b) => a.para - b.para);
  // Art is anchored before a paragraph. Anchors past the end go after the
  // last paragraph, so nothing placed is lost.
  const artBefore = (i: number) => art.filter((p) => (i === 0 ? p.para <= 0 : p.para === i));
  const artAfterAll = art.filter((p) => p.para >= paras.length);
  // A picture at the start of the opening paragraph takes the corner a drop
  // cap would use, so the cap is left out.
  const capBlocked = art.some((p) => p.para <= 0 && p.side !== 'full');
  const breakMark = ctx.design.furniture.sceneBreak;

  const paraHtml = (text: string, i: number) => {
    if (isSceneBreak(text)) {
      return breakMark === '(blank line)'
        ? tag('p', { class: 'pg-break empty' }, '&#160;')
        : tag('p', { class: 'pg-break' }, escapeHtml(breakMark));
    }
    const first = i === 0;
    return tag(
      'p',
      { class: classes('pg-para', first && 'first', first && capBlocked && 'no-initial'), 'data-ch': ch.id, 'data-para': i },
      proseInline(text),
    );
  };
  const pictures = (list: Placement[]) => list.map((p) => artHtml(p, ctx)).join('');
  const body = paras.map((text, i) => pictures(artBefore(i)) + paraHtml(text, i)).join('') + pictures(artAfterAll);
  return tag('section', { class: 'pg-chapter', 'data-ch': ch.id }, openingHtml(ch, index, ctx) + body);
}

/** The flow's markup for the `shown` chapters, each numbered by its place in `all`. */
export function flowHtml(shown: Chapter[], all: Chapter[], ctx: FlowContext) {
  const end = tag('div', { class: 'pg-end' });
  if (!shown.length) return tag('p', { class: 'pg-unwritten' }, 'Nothing to set yet. Build an outline first.') + end;
  const position = new Map(all.map((c, i) => [c.id, i]));
  return shown.map((ch) => chapterHtml(ch, position.get(ch.id) ?? -1, ctx)).join('') + end;
}

// ---------- page geometry ----------

export interface Geometry {
  pageW: number;
  pageH: number;
  inner: number;
  outer: number;
  top: number;
  bottom: number;
  textW: number;
  textH: number;
  /** Space between two columns of the flow. */
  gutter: number;
  /** From one page's text to the next: a column and its gutter. */
  step: number;
}

export function geometry(d: Design): Geometry {
  const px = (inches: number) => inches * PX_PER_INCH;
  const pageW = px(d.trim.w);
  const pageH = px(d.trim.h);
  const [inner, outer, top, bottom] = [d.margins.inner, d.margins.outer, d.margins.top, d.margins.bottom].map(px) as [
    number,
    number,
    number,
    number,
  ];
  const textW = Math.max(60, pageW - inner - outer);
  const textH = Math.max(60, pageH - top - bottom);
  // Wide enough that the next column clears this page's margin whichever
  // side the binding is on.
  const gutter = 2 * Math.max(inner, outer);
  return { pageW, pageH, inner, outer, top, bottom, textW, textH, gutter, step: textW + gutter };
}

/** Books start on a recto, so page 1 is on the right and the even indexes are rectos. */
export const isRecto = (page: number) => page % 2 === 0;
/** A page's left margin: the binding is on a recto's left and a verso's right. */
export const leftMargin = (g: Geometry, page: number) => (isRecto(page) ? g.inner : g.outer);

/** The pages in view: one, or a verso and recto (page 1 alone on the right, nothing facing it). */
export function visiblePages(page: number, spread: boolean): (number | null)[] {
  if (!spread) return [page];
  if (page === 0) return [null, 0];
  const verso = page - (page % 2 === 0 ? 1 : 0);
  return [verso, verso + 1];
}

/** How wide the pages in view are together. */
export const spreadWidth = (g: Geometry, spread: boolean) => (spread ? g.step + g.outer - g.inner + g.pageW : g.pageW);

/** Which page an element in the flow is on, from its left edge on screen. */
export const pageAt = (left: number, flowLeft: number, scale: number, g: Geometry) => Math.round((left - flowLeft) / scale / g.step);

/** The paper's CSS custom properties, in their own namespace so the app theme can't collide. */
export function paperVars(d: Design, g: Geometry): Record<string, string> {
  const px = (n: number) => `${n}px`;
  return {
    '--pg-page-w': px(g.pageW),
    '--pg-page-h': px(g.pageH),
    '--pg-text-w': px(g.textW),
    '--pg-text-h': px(g.textH),
    '--pg-gutter': px(g.gutter),
    '--pg-top': px(g.top),
    '--pg-bottom': px(g.bottom),
    '--pg-inner': px(g.inner),
    '--pg-outer': px(g.outer),
    '--pg-size': `${(d.type.size * PX_PER_POINT).toFixed(2)}px`,
    '--pg-leading': String(d.type.leading),
    '--pg-indent': `${d.type.indent}em`,
    '--pg-para-space': `${d.type.spacing}em`,
    '--pg-tracking': `${d.type.tracking}em`,
    '--pg-face': d.type.stack,
    '--pg-ink': d.paper.ink,
    '--pg-paper': d.paper.tint,
    '--pg-accent': d.paper.accent,
    '--pg-shade': String(d.paper.vignette),
    '--pg-sink': `${(d.opener.drop * g.textH).toFixed(1)}px`,
    '--pg-cap-lines': String(d.type.dropcapLines),
  };
}

/** The design's switches, as `data-*` attributes for the paper's CSS. */
export function paperData(d: Design): Record<string, string> {
  const onOff = (b: boolean) => (b ? 'on' : 'off');
  return {
    'data-align': d.type.align,
    'data-hyphens': onOff(d.type.hyphens),
    'data-first-line': d.type.firstLine,
    'data-opener': d.opener.style,
    'data-opener-align': d.opener.align,
    'data-new-page': onOff(d.opener.newPage),
    'data-texture': d.paper.texture,
    'data-edges': onOff(d.paper.edges),
  };
}

// ---------- running heads and page numbers ----------

/** Where a chapter starts. */
export interface Mark {
  chapterId: string;
  title: string;
  page: number;
}

/**
 * The running head and page number for a page. They sit on the sheet, out
 * of the text, so they never move a line. A page that opens a chapter has
 * no running head, nor a page number at its top.
 */
export function furniture(page: number, d: Design, meta: { title: string; author?: string }, marks: Mark[]) {
  const opens = marks.some((m) => m.page === page);
  const chapter = marks.findLast((m) => m.page <= page)?.title ?? '';
  const { runningHead, folio } = d.furniture;
  let head: string | null = null;
  if (!opens && runningHead !== 'none') {
    // [left-hand page, right-hand page]
    const pair = {
      title: [meta.title, meta.title],
      chapter: [chapter, chapter],
      'title-chapter': [meta.title, chapter],
      'author-title': [meta.author || meta.title, meta.title],
    }[runningHead];
    head = pair[isRecto(page) ? 1 : 0]!;
  }
  const numbered = folio !== 'none' && !(opens && folio === 'top-outer');
  return { head, folio: numbered ? String(page + 1) : null };
}

// ---------- printing ----------

/** `@page` rules that print at the trim size, with the inner margin at the binding. */
export function printPageCss(d: Design) {
  const { top, bottom, inner, outer } = d.margins;
  return [
    '@media print {',
    `  @page { size: ${d.trim.w}in ${d.trim.h}in; margin: ${top}in ${outer}in ${bottom}in ${inner}in; }`,
    `  @page :left { margin-left: ${outer}in; margin-right: ${inner}in; }`,
    `  @page :right { margin-left: ${inner}in; margin-right: ${outer}in; }`,
    '}',
  ].join('\n');
}
