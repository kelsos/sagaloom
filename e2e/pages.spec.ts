import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { lastPrompt, resetModel, savedBook, seedBook } from './helpers';

const LONG = Array.from(
  { length: 30 },
  (_, i) =>
    `Paragraph ${i + 1}. Jo walked the garret wall at dusk, counting the boats that had not come back, and the ink on her fingers would not wash off.`,
).join('\n\n');

test.beforeEach(async ({ request }) => resetModel(request));

/** The design panel, opened if the screen didn't open it already. */
async function openDesigner(page: Page) {
  await expect(page.getByTestId('paper').getByRole('heading', { name: 'Playing Pilgrims' })).toBeVisible();
  const designer = page.getByRole('complementary', { name: 'Design' });
  if (!(await designer.isVisible())) await page.getByRole('button', { name: 'Design', exact: true }).click();
  await expect(designer.getByRole('button', { name: /^Classic/ })).toBeVisible();
  return designer;
}

test('the book is set as printed pages, a chapter or the whole book at a time', async ({ page, request }) => {
  const { id } = await seedBook(request, { content: LONG });
  await page.goto(`/#/book/${id}/pages`);
  const paper = page.getByTestId('paper');
  await expect(paper.getByRole('heading', { name: 'Playing Pilgrims' })).toBeVisible();
  await expect(paper.getByText('Chapter One', { exact: true })).toBeVisible();
  const pageNo = page.getByTestId('page-number');
  await expect(pageNo).toHaveText(/\/ [2-9]$/);

  await page.getByRole('radio', { name: 'Whole book' }).click();
  // A tick on the slider where each chapter starts.
  await expect(page.getByRole('button', { name: /^Go to / })).toHaveCount(3);
  await page.getByRole('button', { name: 'Go to The Laurence Boy' }).click();
  await expect(paper.getByRole('heading', { name: 'The Laurence Boy' })).toBeInViewport();

  await page.keyboard.press('Home');
  await expect(pageNo).toHaveText(/^1 \//);
  await page.keyboard.press('ArrowRight');
  await expect(pageNo).toHaveText(/^2–3 \//);
});

test('the designer changes the pages and saves the design', async ({ page, request }) => {
  const { id } = await seedBook(request, { content: LONG });
  await page.goto(`/#/book/${id}/pages`);
  const designer = await openDesigner(page);

  await designer.getByRole('button', { name: /^Paperback/ }).click();
  await expect(page.getByTestId('paper')).toHaveAttribute('data-opener', 'rule');
  await expect.poll(async () => (await savedBook(request, id)).design.trim.id).toBe('4.25x6.87');

  await designer.getByRole('tab', { name: 'Chapters' }).click();
  await designer.getByRole('radio', { name: 'Small caps' }).click();
  await expect.poll(async () => (await savedBook(request, id)).design.type.firstLine).toBe('smallcaps');
  expect((await savedBook(request, id)).design).toMatchObject({ preset: 'custom', basedOn: 'paperback' });

  // A changed design remembers where it started, and can go back.
  await expect(designer.getByRole('status')).toHaveText(/Custom, based on Paperback/);
  await designer.getByRole('button', { name: 'Back to Paperback' }).click();
  await expect(designer.getByRole('status')).toHaveText(/Look: Paperback/);
  await expect.poll(async () => (await savedBook(request, id)).design.type.firstLine).not.toBe('smallcaps');
});

test('the typeface list shows each face and which come with the app', async ({ page, request }) => {
  const { id } = await seedBook(request, { content: LONG });
  await page.goto(`/#/book/${id}/pages`);
  const designer = await openDesigner(page);
  await designer.getByRole('tab', { name: 'Text' }).click();
  await designer.getByRole('combobox', { name: 'Typeface' }).click();
  const literata = page.getByRole('option', { name: /^Literata/ });
  await expect(literata.locator('span').first()).toHaveCSS('font-family', /Literata Variable/);
  await literata.click();
  await expect(page.getByTestId('paper')).toHaveCSS('--pg-face', /Literata Variable/);
  await expect.poll(async () => (await savedBook(request, id)).design.type.fontId).toBe('literata');
});

test('the model designs the pages from the book and a steer', async ({ page, request }) => {
  const { id } = await seedBook(request, { content: LONG });
  await page.goto(`/#/book/${id}/pages`);
  const designer = await openDesigner(page);

  await designer.getByPlaceholder(/Optional steer/).fill('like a train paperback');
  await designer.getByRole('button', { name: 'Design this book' }).click();
  await expect(designer.getByText('Dense and quick, like a paperback read on a train.')).toBeVisible();
  await expect(page.getByTestId('paper').getByText('Chapter One', { exact: true })).toBeVisible();
  const saved = (await savedBook(request, id)).design;
  expect([saved.type.fontId, saved.trim.id, saved.preset, saved.basedOn]).toEqual(['baskerville', '5x8', 'custom', 'paperback']);
  expect(await lastPrompt(request)).toContain('# WHAT THE AUTHOR WANTS\nlike a train paperback\n');

  // Undo puts back the design from before.
  await designer.getByRole('button', { name: 'Undo' }).click();
  await expect(designer.getByRole('button', { name: 'Design this book' })).toBeVisible();
  await expect.poll(async () => (await savedBook(request, id)).design.preset).toBe('classic');
});

test('printing sets the same pages for paper, at the trim size', async ({ page, request }) => {
  const { id } = await seedBook(request, { content: LONG });
  await page.goto(`/#/book/${id}/pages`);
  await expect(page.getByTestId('paper').getByRole('heading', { name: 'Playing Pilgrims' })).toBeVisible();
  await page.evaluate(() => (window.print = () => {}));
  await page.getByRole('button', { name: 'Print / PDF' }).click();
  await page.emulateMedia({ media: 'print' });
  await expect(page.locator('#app')).toBeHidden();
  const printed = page.locator('.pg-print');
  await expect(printed.getByRole('heading', { name: 'Playing Pilgrims' })).toBeVisible();
  await expect(printed.getByText(/^Paragraph 30\./)).toBeAttached();
  expect(await page.locator('#pg-print-page').textContent()).toContain('size: 5.5in 8.5in;');
});

test('a design set in an uploaded font shows in it on Export too', async ({ page, request }) => {
  const { id } = await seedBook(request);
  const font = readFileSync('node_modules/@fontsource-variable/inter/files/inter-latin-wght-normal.woff2');
  const asset = await (
    await request.post(`/api/books/${id}/assets?kind=font&name=Inter.woff2`, { headers: { 'content-type': 'font/woff2' }, data: font })
  ).json();
  const design = await (await request.get(`/api/books/${id}/design`)).json();
  await request.put(`/api/books/${id}/design`, { data: { ...design, type: { ...design.type, fontId: `upload:${asset.id}` } } });

  // Straight to Export, without Pages having registered the font first.
  await page.goto(`/#/book/${id}/export`);
  await expect(page.locator('.pg-flow p').first()).toHaveCSS('font-family', new RegExp(`^"?up-${asset.id}`));
  await expect
    .poll(() =>
      page.evaluate(
        (family) => [...document.fonts].some((f) => f.family.replace(/"/g, '') === family && f.status === 'loaded'),
        `up-${asset.id}`,
      ),
    )
    .toBe(true);
});
