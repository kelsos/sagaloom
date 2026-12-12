// What the Design panel offers, as data. Each control edits one design.json
// value by its path; DesignControl.vue draws it, and DesignPanel.vue shows
// one group per tab. The allowed values are the book format's (see design.rs).

import type { Design, DesignCatalog } from '../../lib/types';

type Options = readonly (readonly [string, string])[];

export type Control =
  | { t: 'range'; path: string; label: string; min: number; max: number; step: number; unit?: string; fmt?: (v: number) => string }
  | { t: 'select' | 'seg'; path: string; label: string; options: Options }
  | { t: 'glyph'; path: string; label: string; glyphs: string[] }
  | { t: 'check' | 'color'; path: string; label: string }
  | { t: 'text'; path: string; label: string; placeholder?: string }
  /** The typeface list, each shown in its own face. */
  | { t: 'font'; path: string; label: string }
  | { t: 'font-upload' };

type Shown = Control & { when?: (d: Design) => boolean };

export type GroupId = 'page' | 'text' | 'chapters' | 'headers' | 'paper';

export interface ControlGroup {
  id: GroupId;
  title: string;
  /** Its tab's name. */
  short: string;
  controls: Shown[];
}

/** How margins read: inches, or millimetres for A-size thinking. */
export type MarginUnit = 'in' | 'mm';
export const formatMargin = (inches: number, unit: MarginUnit) =>
  unit === 'mm' ? `${Math.round(inches * 25.4)} mm` : `${inches.toFixed(2)} in`;

// Small constructors, so the groups below read as a list of settings.
const slider = (path: string, label: string, [min, max, step]: [number, number, number], unit?: string): Shown => ({
  t: 'range',
  path,
  label,
  min,
  max,
  step,
  unit,
});
const percent = (path: string, label: string, max: number, step: number, scale = 100): Shown => ({
  t: 'range',
  path,
  label,
  min: 0,
  max,
  step,
  fmt: (v) => `${Math.round(v * scale)}%`,
});
const choice = (path: string, label: string, options: Options, t: 'seg' | 'select' = 'seg'): Shown => ({ t, path, label, options });
const toggle = (path: string, label: string): Shown => ({ t: 'check', path, label });
const colour = (path: string, label: string): Shown => ({ t: 'color', path, label });

export function designControls(cat: DesignCatalog, unit: MarginUnit): ControlGroup[] {
  const margin = (side: string, label: string): Shown => ({
    t: 'range',
    path: `margins.${side}`,
    label,
    min: 0.25,
    max: 2,
    step: 0.05,
    fmt: (v) => formatMargin(v, unit),
  });
  const ornamented = (d: Design) => d.opener.style === 'classic' || d.opener.style === 'ornament';

  return [
    {
      id: 'page',
      title: 'Page',
      short: 'Page',
      controls: [
        choice(
          'trim.id',
          'Size',
          cat.trims.map((t) => [t.id, t.label] as const),
          'select',
        ),
        margin('top', 'Top margin'),
        margin('bottom', 'Bottom margin'),
        margin('inner', 'Inside margin (spine)'),
        margin('outer', 'Outside margin'),
      ],
    },
    {
      id: 'text',
      title: 'Text',
      short: 'Text',
      controls: [
        { t: 'font', path: 'type.fontId', label: 'Typeface' },
        { t: 'font-upload' },
        slider('type.size', 'Size', [8, 18, 0.25], ' pt'),
        slider('type.leading', 'Line spacing', [1.1, 2.2, 0.02]),
        slider('type.tracking', 'Letter spacing', [-0.03, 0.12, 0.005], ' em'),
        choice('type.align', 'Lines end', [
          ['justify', 'Even'],
          ['left', 'Ragged'],
        ]),
        toggle('type.hyphens', 'Break long words with hyphens'),
        slider('type.indent', 'Paragraph indent', [0, 3, 0.1], ' em'),
        slider('type.spacing', 'Space after paragraphs', [0, 1.5, 0.05], ' em'),
      ],
    },
    {
      id: 'chapters',
      title: 'Start of each chapter',
      short: 'Chapters',
      controls: [
        choice('opener.style', 'Heading', [
          ['classic', 'Classic'],
          ['modern', 'Modern'],
          ['ornament', 'Ornament'],
          ['rule', 'Rule'],
          ['plain', 'Plain'],
        ]),
        choice('opener.align', 'Heading sits', [
          ['center', 'Centred'],
          ['left', 'Left'],
        ]),
        choice(
          'opener.numbering',
          'Number as',
          [
            ['words', 'Words: One'],
            ['roman', 'Roman: I'],
            ['arabic', 'Figures: 1'],
            ['none', 'No number'],
          ],
          'select',
        ),
        { t: 'text', path: 'opener.label', label: 'Before the number', placeholder: 'Chapter' },
        { t: 'glyph', path: 'opener.ornament', label: 'Ornament', glyphs: cat.ornaments, when: ornamented },
        percent('opener.drop', 'Space above heading', 0.45, 0.01),
        toggle('opener.newPage', 'Each chapter on a new page'),
        choice('type.firstLine', 'First letters', [
          ['plain', 'Plain'],
          ['dropcap', 'Drop cap'],
          ['raised', 'Raised'],
          ['smallcaps', 'Small caps'],
        ]),
        { ...slider('type.dropcapLines', 'Drop cap height', [2, 5, 1], ' lines'), when: (d) => d.type.firstLine === 'dropcap' },
      ],
    },
    {
      id: 'headers',
      title: 'Headers and page numbers',
      short: 'Headers',
      controls: [
        choice(
          'furniture.runningHead',
          'Header',
          [
            ['none', 'None'],
            ['title', 'Book title'],
            ['chapter', 'Chapter title'],
            ['title-chapter', 'Book, then chapter'],
            ['author-title', 'Author, then book'],
          ],
          'select',
        ),
        choice(
          'furniture.folio',
          'Page numbers',
          [
            ['bottom-center', 'Foot, centred'],
            ['bottom-outer', 'Foot, outside corner'],
            ['top-outer', 'Head, outside corner'],
            ['none', 'None'],
          ],
          'select',
        ),
        { t: 'glyph', path: 'furniture.sceneBreak', label: 'Scene break', glyphs: cat.sceneBreaks },
      ],
    },
    {
      id: 'paper',
      title: 'Paper',
      short: 'Paper',
      controls: [
        colour('paper.tint', 'Paper'),
        colour('paper.ink', 'Text'),
        colour('paper.accent', 'Accent'),
        choice('paper.texture', 'Texture', [
          ['none', 'Smooth'],
          ['paper', 'Laid'],
          ['linen', 'Linen'],
          ['vignette', 'Aged'],
        ]),
        percent('paper.vignette', 'Shaded edges', 0.5, 0.02, 200),
        toggle('paper.edges', 'Shadow under the page'),
      ],
    },
  ];
}

/** A design value by its path, such as "type.size". */
export function valueAt(d: Design, path: string): unknown {
  let at: unknown = d;
  for (const key of path.split('.')) at = at == null ? at : (at as Record<string, unknown>)[key];
  return at;
}
