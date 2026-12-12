import { expect, test } from '@playwright/test';
import { seedBook } from './helpers';

test.afterEach(async ({ request }) => {
  await request.post('/api/settings/reset');
});

test('dialogue slants and tints without moving a word', async ({ page, request }) => {
  const line = '“The garret has never frozen, not in my grandmother’s time and not in hers, whatever the almanac says,”';
  const { id, chapters } = await seedBook(request, {
    content: `Rain fell. ${line} Jo said. ${line} Beth said, not looking up. ${line} the old man said. ${line} Nobody answered him.`,
  });
  const settings = await (await request.get('/api/settings')).json();
  await request.put('/api/settings', { data: { ...settings, editor: { ...settings.editor, slantDialogue: true, tintDialogue: true } } });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);

  const said = page.locator('.said').first();
  await expect(said).toHaveText(line);
  await expect(page.locator('.said')).toHaveCount(4);
  await expect(said).toHaveCSS('font-style', /oblique/);
  await expect(page.getByLabel('Manuscript')).toHaveCSS('color', 'rgba(0, 0, 0, 0)');

  // The leaned letters advance as far as the upright ones: the words
  // around the speech sit where they would unslanted, so the copy wraps
  // with the textarea. A real italic (the check's own control) would not.
  const boxes = (font: string) =>
    page.locator('.manuscript-text').evaluate(async (el, f) => {
      for (const n of el.querySelectorAll<HTMLElement>('.said')) n.style.font = f && `${f} 1em 'Source Serif 4 Variable'`;
      await document.fonts.ready;
      const r = document.createRange();
      return [...el.childNodes]
        .filter((n) => n.nodeType === Node.TEXT_NODE)
        .flatMap((n) => {
          r.selectNodeContents(n);
          return [...r.getClientRects()].map((b) => [Math.round(b.top), Math.round(b.left), Math.round(b.right)]);
        });
    }, font);
  const slanted = await boxes('');
  expect(slanted.length).toBeGreaterThan(4);
  expect(await boxes('normal')).toEqual(slanted);
  expect(await boxes('italic')).not.toEqual(slanted);
});

test('with both off, the textarea draws its own words', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request, { content: '“Go,” she said.' });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await expect(page.getByLabel('Manuscript')).toHaveValue('“Go,” she said.');
  await expect(page.locator('.manuscript-text')).toHaveCount(0);
});
