// Typefaces for the printed page. The bundled ones are free fonts shipped
// with the app, so a book set in them looks the same on every computer and
// in every PDF. Their files are only fetched once a page uses them.
//
// Regular, italic and bold of each, which is all prose and headings use.
import '@fontsource/eb-garamond/400.css';
import '@fontsource/eb-garamond/400-italic.css';
import '@fontsource/eb-garamond/600.css';
import '@fontsource/eb-garamond/700.css';
import '@fontsource-variable/literata/opsz.css';
import '@fontsource-variable/literata/opsz-italic.css';
import '@fontsource/libre-caslon-text/400.css';
import '@fontsource/libre-caslon-text/400-italic.css';
import '@fontsource/libre-caslon-text/700.css';
import '@fontsource/libre-baskerville/400.css';
import '@fontsource/libre-baskerville/400-italic.css';
import '@fontsource/libre-baskerville/700.css';
import '@fontsource/andika/400.css';
import '@fontsource/andika/400-italic.css';
import '@fontsource/andika/700.css';
import '@fontsource/courier-prime/400.css';
import '@fontsource/courier-prime/400-italic.css';
import '@fontsource/courier-prime/700.css';

/** The first family named in a CSS font stack. */
export const firstFamily = (stack: string) =>
  stack
    .split(',')[0]!
    .trim()
    .replace(/^['"]|['"]$/g, '');

let canvas: CanvasRenderingContext2D | null | undefined;

/**
 * Whether this computer has a typeface installed. A face that isn't there
 * falls back to the generic family, so text measures the same as it would
 * in that family alone; two different generic families rule out a match by
 * chance.
 */
export function installed(family: string) {
  canvas ??= document.createElement('canvas').getContext('2d');
  if (!canvas) return true;
  const sample = 'The quick brown fox, jumping 0123456789 wizards';
  return ['monospace', 'serif'].some((generic) => {
    canvas!.font = `40px ${generic}`;
    const alone = canvas!.measureText(sample).width;
    canvas!.font = `40px "${family}", ${generic}`;
    return canvas!.measureText(sample).width !== alone;
  });
}
