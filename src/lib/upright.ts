// The editor's serif under a second name with no italic face, so slanted
// dialogue is the upright letters leaned by the browser: same widths, same
// wrapping as the textarea above it. A real italic would wrap differently
// and pull the caret off the words.
import { ref } from 'vue';
import latin from '@fontsource-variable/source-serif-4/files/source-serif-4-latin-opsz-normal.woff2?url';
import latinExt from '@fontsource-variable/source-serif-4/files/source-serif-4-latin-ext-opsz-normal.woff2?url';

export const UPRIGHT = 'Sagaloom Upright';

const FACES = [
  {
    url: latinExt,
    range:
      'U+0100-02BA,U+02BD-02C5,U+02C7-02CC,U+02CE-02D7,U+02DD-02FF,U+0304,U+0308,U+0329,U+1D00-1DBF,U+1E00-1E9F,U+1EF2-1EFF,U+2020,U+20A0-20AB,U+20AD-20C4,U+2113,U+2C60-2C7F,U+A720-A7FF',
  },
  {
    url: latin,
    range:
      'U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+0304,U+0308,U+0329,U+2000-206F,U+20AC,U+2122,U+2191,U+2193,U+2212,U+2215,U+FEFF,U+FFFD',
  },
];

/** Register the faces; the browser fetches one only when a slanted line needs it. */
export function addUpright() {
  for (const f of FACES)
    document.fonts.add(
      new FontFace(UPRIGHT, `url(${f.url}) format('woff2-variations')`, { style: 'normal', weight: '200 900', unicodeRange: f.range }),
    );
}

/** Leaning the letters keeps their widths in this engine (Chromium does; an engine that doesn't would pull the caret off the words). */
export const slantSafe = ref(true);

const SAMPLE = '“The garret has never frozen, not in my grandmother’s time,” Jo said, whatever the almanac says.';

/** Measure a line upright and leaned; turn slanting off if they differ. */
export async function checkSlant() {
  try {
    await document.fonts.load(`18px "${UPRIGHT}"`, SAMPLE);
  } catch {
    return;
  }
  const width = (style: string) => {
    const s = document.createElement('span');
    s.style.cssText = `position:absolute;left:-9999px;visibility:hidden;white-space:nowrap;text-rendering:geometricPrecision;font:${style} 18px "${UPRIGHT}",serif`;
    s.textContent = SAMPLE;
    document.body.append(s);
    const w = s.getBoundingClientRect().width;
    s.remove();
    return w;
  };
  slantSafe.value = Math.abs(width('normal') - width('oblique')) < 0.5;
}
