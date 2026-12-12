import { expect, test, type Page } from '@playwright/test';
import { choose, resetModel, seedBook } from './helpers';
const STREAMED = 'The tide came in sideways that morning, carrying the smell of ink and something older.';

test.beforeEach(async ({ request }) => resetModel(request));

/** Select the `n`th copy of a passage. */
async function selectCopy(page: Page, passage: string, n: number) {
  await page.getByLabel('Manuscript').evaluate(
    (el: HTMLTextAreaElement, { p, k }) => {
      let at = -1;
      for (let i = 0; i <= k; i++) at = el.value.indexOf(p, at + 1);
      el.focus();
      el.setSelectionRange(at, at + p.length);
      el.dispatchEvent(new Event('select'));
    },
    { p: passage, k: n },
  );
}

test('a rewrite goes back where its passage is, however the text around it changed', async ({ page, request }) => {
  const text = 'Rain fell. The lamp moved.\n\nRain fell. Jo slept.';
  const { id, chapters } = await seedBook(request, { content: text });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  const editor = page.getByLabel('Manuscript');

  // The second "Rain fell. ", space and all.
  await selectCopy(page, 'Rain fell. ', 1);
  await page.getByRole('button', { name: 'Rewrite' }).click();
  const card = page.getByText('Rewrite', { exact: true }).locator('xpath=ancestor::div[contains(@class,"bg-card")][1]');
  await expect(card.getByRole('button', { name: 'Accept' })).toBeEnabled();
  // The passage it replaces is marked while the suggestion is open.
  await expect(page.locator('.target-mark')).toHaveText('Rain fell. ');

  // Typing before it, after the model finished, moves it.
  await editor.press('Control+Home');
  await editor.pressSequentially('Cold. ');
  await card.getByRole('button', { name: 'Accept' }).click();

  // The second copy is replaced (not the first), keeping the space after it.
  await expect(editor).toHaveValue(`Cold. Rain fell. The lamp moved.\n\n${STREAMED} Jo slept.`);
  // What went in is marked, and can be found again.
  await expect(page.locator('.recent-mark')).toHaveText(STREAMED);
  await editor.press('Control+End');
  await page.getByRole('button', { name: 'Last change' }).click();
  const sel = await editor.evaluate((el: HTMLTextAreaElement) => el.value.slice(el.selectionStart, el.selectionEnd));
  expect(sel).toBe(STREAMED);
});

test('a continuation that ran out of room ends on its last whole sentence', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await choose(page.getByLabel('Model'), 'cutoff:1b');
  const editor = page.getByLabel('Manuscript');
  const before = await editor.inputValue();
  await editor.click();
  await page.keyboard.press('Control+Enter');
  await expect(page.getByRole('button', { name: 'Accept' })).toBeEnabled();
  // Typed at the end while it was open: the continuation still goes last.
  await editor.press('Control+End');
  await editor.pressSequentially(' Then dawn.');
  await page.getByRole('button', { name: 'Accept' }).click();
  await expect(editor).toHaveValue(`${before} Then dawn.\n\n${STREAMED}`);
});

test('a continuation that starts by copying the last sentence goes on from after it', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await choose(page.getByLabel('Model'), 'echo:1b');
  const editor = page.getByLabel('Manuscript');
  const before = await editor.inputValue();
  await page.getByRole('button', { name: 'Continue' }).click();
  await page.getByRole('button', { name: 'Accept' }).click();
  await expect(editor).toHaveValue(`${before}\n\n${STREAMED}`);
});

test('the suggestion card shows its passage in the text', async ({ page, request }) => {
  const filler = Array.from({ length: 60 }, (_, i) => `Line ${i} of the garret.`).join('\n\n');
  const { id, chapters } = await seedBook(request, { content: `${filler}\n\nThe last lamp went out.` });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await selectCopy(page, 'The last lamp went out.', 0);
  await page.getByRole('button', { name: 'Rewrite' }).click();
  await expect(page.getByRole('button', { name: 'Accept' })).toBeEnabled();
  const scroller = page.getByLabel('Manuscript').locator('xpath=ancestor::div[contains(@class,"overflow-auto")][1]');
  await scroller.evaluate((el) => el.scrollTo({ top: 0 }));
  await page.getByRole('button', { name: 'Show in text' }).click();
  await expect(page.locator('.target-mark')).toBeInViewport();
});

test('an empty chapter is started, not continued, and its placeholder makes way for the first words', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[1]}`);
  const editor = page.getByLabel('Manuscript');
  await expect(editor).not.toHaveAttribute('placeholder', '');
  await expect(page.getByRole('button', { name: 'Continue', exact: true })).toHaveCount(0);
  await page.getByRole('button', { name: 'Start', exact: true }).click();
  await expect(page.getByText(STREAMED)).toBeVisible();
  await expect(editor).toHaveAttribute('placeholder', '');
  await page.getByRole('button', { name: 'Accept' }).click();
  await expect(editor).toHaveValue(STREAMED);
  await expect(page.getByRole('button', { name: 'Continue', exact: true })).toBeVisible();
});

for (const [width, height] of [
  [1280, 800],
  [375, 812],
] as const) {
  test(`a continuation at the end of a long chapter brings its buttons up the screen (${width}px)`, async ({ page, request }) => {
    const filler = Array.from({ length: 40 }, (_, i) => `Line ${i} of the garret, where Jo wrote by the window.`).join('\n\n');
    const { id, chapters } = await seedBook(request, { content: filler });
    await page.setViewportSize({ width, height });
    await page.goto(`/#/book/${id}/write/${chapters[0]}`);
    const editor = page.getByLabel('Manuscript');
    await editor.click();
    await page.keyboard.press('Control+End');
    await page.keyboard.press('Control+Enter');
    const bar = page.getByTestId('suggestion').getByRole('toolbar');
    await expect(bar.getByRole('button', { name: 'Accept' })).toBeEnabled();
    // In the middle of the screen, not against its bottom edge.
    await expect.poll(async () => (await bar.boundingBox())!.y / height).toBeLessThan(0.65);
    expect((await bar.boundingBox())!.y).toBeGreaterThan(0);
  });
}
