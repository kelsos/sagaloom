// Text that wraps around what a picture shows, not around its box.
//
// `shape-outside: url(...)` behaves differently from one engine to the next,
// so the outline is worked out here instead: the picture is drawn small, each
// row's first and last solid pixel are found, and the result is handed to
// the browser as a polygon.

import type { Placement } from '../lib/types';

/** A point on the outline, in percent of the picture: [x, y]. */
type Point = [number, number];
interface Outline {
  left: Point[];
  right: Point[];
}

/** Width the picture is sampled at; rows follow its proportions, up to MAX_ROWS. */
const SAMPLE_WIDTH = 120;
const MAX_ROWS = 96;
/** Alpha, out of 255, above which a pixel counts as part of the picture. */
const SOLID = 24;
/** Rows either side a row's extent is widened to, so text keeps clear of thin spikes. */
const REACH = 1;

const traced = new Map<string, Promise<Outline | null>>();

async function alphaRows(url: string) {
  const img = new Image();
  img.src = url;
  await img.decode();
  const w = SAMPLE_WIDTH;
  const h = Math.min(MAX_ROWS, Math.max(8, Math.round((w * img.naturalHeight) / Math.max(1, img.naturalWidth))));
  const canvas = document.createElement('canvas');
  canvas.width = w;
  canvas.height = h;
  const g = canvas.getContext('2d', { willReadFrequently: true });
  if (!g) return null;
  g.drawImage(img, 0, 0, w, h);
  const { data } = g.getImageData(0, 0, w, h);
  const alpha = (x: number, y: number) => data[(y * w + x) * 4 + 3]!;
  // Each row's solid span as [from, to) in pixels, or null when it's clear.
  return {
    w,
    rows: Array.from({ length: h }, (_, y) => {
      let from = 0;
      while (from < w && alpha(from, y) <= SOLID) from++;
      if (from === w) return null;
      let to = w;
      while (alpha(to - 1, y) <= SOLID) to--;
      return [from, to] as const;
    }),
  };
}

function outlineFrom(w: number, rows: (readonly [number, number] | null)[]): Outline | null {
  if (rows.every((r) => r === null)) return null;
  // Opaque edge to edge in every row: the box is already the shape.
  if (rows.every((r) => r && r[0] === 0 && r[1] === w)) return null;
  const n = rows.length;
  const near = (y: number) => rows.slice(Math.max(0, y - REACH), y + REACH + 1).filter((r) => r !== null);
  const left: Point[] = [];
  const right: Point[] = [];
  for (let y = 0; y < n; y++) {
    const spans = near(y);
    const mid = ((y + 0.5) / n) * 100;
    if (!spans.length) {
      // A clear row: the outline narrows to nothing and text crosses it.
      left.push([50, mid]);
      right.push([50, mid]);
      continue;
    }
    left.push([(Math.min(...spans.map((s) => s[0])) / w) * 100, mid]);
    right.push([(Math.max(...spans.map((s) => s[1])) / w) * 100, mid]);
  }
  // Square off the top and bottom edges.
  left.unshift([left[0]![0], 0]);
  right.unshift([right[0]![0], 0]);
  left.push([left.at(-1)![0], 100]);
  right.push([right.at(-1)![0], 100]);
  return { left: simplify(left), right: simplify(right) };
}

/** Drop points that sit on the straight line between their neighbours. */
function simplify(points: Point[], tolerance = 0.4) {
  const out: Point[] = [points[0]!];
  for (let i = 1; i < points.length - 1; i++) {
    const [ax, ay] = out.at(-1)!;
    const [bx, by] = points[i]!;
    const [cx, cy] = points[i + 1]!;
    const onLine = ax + ((cx - ax) * (by - ay)) / (cy - ay || 1);
    if (Math.abs(bx - onLine) > tolerance) out.push(points[i]!);
  }
  out.push(points.at(-1)!);
  return out;
}

function outlineOf(url: string) {
  let pending = traced.get(url);
  if (!pending) {
    pending = alphaRows(url)
      .then((m) => (m ? outlineFrom(m.w, m.rows) : null))
      .catch(() => null);
    traced.set(url, pending);
  }
  return pending;
}

/**
 * The outline as a `shape-outside` polygon. Percentages there are of the
 * figure's content box, which includes any caption below the picture, so
 * the outline is squeezed into the picture's share of the height and the
 * caption's band is kept solid.
 */
function polygon(o: Outline, pictureShare: number) {
  const at = ([x, y]: Point) => `${x.toFixed(1)}% ${(y * pictureShare).toFixed(1)}%`;
  const caption = pictureShare < 0.995 ? ['0% 100%', '100% 100%'] : [];
  return `polygon(${[...o.left.map(at), ...caption, ...o.right.toReversed().map(at)].join(', ')}) content-box`;
}

/** Give each wrapped picture with the "outline" shape in `flow` its traced polygon. True if any changed. */
export async function applyArtShapes(flow: HTMLElement, placements: Placement[], assetUrl: (assetId: string) => string) {
  let changed = false;
  for (const fig of flow.querySelectorAll<HTMLElement>('.pg-art.shape-alpha')) {
    const p = placements.find((x) => x.id === fig.dataset.art);
    if (!p || (p.side !== 'left' && p.side !== 'right')) continue;
    const outline = await outlineOf(assetUrl(p.assetId));
    if (!outline) continue;
    const figure = fig.clientHeight || 1;
    const picture = fig.querySelector('img')?.offsetHeight || figure;
    const shape = polygon(outline, Math.min(1, picture / figure));
    // Compared with what was set last: the browser rewrites style values.
    if (fig.dataset.outline !== shape) {
      fig.dataset.outline = shape;
      fig.style.shapeOutside = shape;
      changed = true;
    }
  }
  return changed;
}
