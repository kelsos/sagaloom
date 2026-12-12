import { expect, test } from '@playwright/test';
import { choose, modelRequests, resetModel, savedBook, seedBook, writingTab } from './helpers';

test.beforeEach(async ({ request }) => resetModel(request));

test('a model Ollama does not have shows how to fix it', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await choose(page.getByLabel('Model'), 'broken:1b');
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByText(/Couldn't use broken:1b: Ollama doesn't have it.*ollama pull broken:1b/)).toBeVisible();
});

test('interview failures can be retried from the panel', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await page.goto(`/#/book/${id}/outline`);
  await choose(page.getByLabel('Model'), 'broken:1b');
  await page.getByRole('button', { name: 'Next question' }).click();
  const alert = page.getByRole('alert');
  await expect(alert).toContainText('ollama pull broken:1b');
  await choose(page.getByLabel('Model'), 'fake:1b');
  await alert.getByRole('button', { name: 'Retry' }).click();
  await expect(page.getByText(/Question \d+ about/)).toBeVisible();
});

test('an unknown book sends you home', async ({ page }) => {
  await page.goto('/#/book/book-does-not-exist/outline');
  await expect(page.getByRole('heading', { name: 'Your library' })).toBeVisible();
});

test('a build can be stopped, which stops the model and changes nothing', async ({ page, request }) => {
  const { id } = await seedBook(request);
  const before = (await savedBook(request, id)).outline.chapters.map((c: { title: string }) => c.title);
  await page.goto(`/#/book/${id}/outline`);
  await choose(page.getByLabel('Model'), 'slow:1b');
  await page
    .getByRole('button', { name: /Rebuild/ })
    .first()
    .click();
  await page.getByRole('dialog').getByRole('button', { name: 'Rebuild', exact: true }).click();
  await expect(page.getByText('Building the outline… (1 of 3)')).toBeVisible();
  await page.getByRole('button', { name: 'Stop' }).click();
  await expect(page.getByText('Stopped. Nothing was changed.')).toBeVisible();
  await expect.poll(async () => (await modelRequests(request)).at(-1)?.hungUp).toBe(true);
  expect((await savedBook(request, id)).outline.chapters.map((c: { title: string }) => c.title)).toEqual(before);
});

test('a continuity check says what it is doing and can be stopped', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await choose(page.getByLabel('Model'), 'slow:1b');
  await writingTab(page, 'Check');
  const check = page.getByRole('region', { name: 'Continuity' });
  await check.getByRole('button', { name: 'Check against the bible' }).click();
  await expect(check.getByText('Reading the chapter against the bible…')).toBeVisible();
  await check.getByRole('button', { name: 'Stop' }).click();
  await expect(page.getByText('Stopped.', { exact: true })).toBeVisible();
  await expect.poll(async () => (await modelRequests(request)).at(-1)?.hungUp).toBe(true);
  await expect(check.getByRole('button', { name: 'Check against the bible' })).toBeEnabled();
});
