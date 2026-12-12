import { expect, test } from '@playwright/test';
import { choose, modelRequests, resetModel, seedBook } from './helpers';

test.beforeEach(async ({ request }) => resetModel(request));
test.afterEach(async ({ request }) => {
  await request.post('/api/settings/reset');
});

test("prose from a known family uses that family's own settings, unless turned off", async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await choose(page.getByLabel('Model'), 'gemma4:e4b');
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByRole('button', { name: 'Accept' })).toBeVisible();
  let sent = (await modelRequests(request)).at(-1)!;
  expect(sent.model).toBe('gemma4:e4b');
  expect(sent.options).toMatchObject({ temperature: 1, top_k: 64 });
  // The switch is Sagaloom's, not Ollama's.
  expect(sent.options).not.toHaveProperty('tuned');

  // Settings says what the model writes with.
  await page.getByRole('button', { name: 'Settings' }).click();
  const settings = page.getByRole('dialog', { name: 'Settings' });
  await settings.getByRole('tab', { name: 'Models and writing' }).click();
  await expect(settings).toContainText("gemma4:e4b writes with the settings Gemma's makers recommend");
  await settings.getByLabel("Write with each model's own settings, where they're known").uncheck();
  await settings.getByRole('button', { name: 'Save' }).click();

  await page.getByRole('button', { name: 'Discard' }).click();
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByRole('button', { name: 'Accept' })).toBeVisible();
  sent = (await modelRequests(request)).at(-1)!;
  expect(sent.options?.temperature).toBe(0.8);
  expect(sent.options).not.toHaveProperty('top_k');
});

test('a suggested model, once installed, is chosen for the job it suits', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Settings' }).click();
  const settings = page.getByRole('dialog', { name: 'Settings' });
  await settings.getByRole('tab', { name: 'Install and test models' }).click();
  const gemma = settings.getByRole('region', { name: 'Install models' }).getByRole('listitem').filter({ hasText: 'gemma4:e4b' });
  await gemma.getByRole('button', { name: 'Write with it' }).click();
  await expect(gemma).toContainText('Writing with it');
  await settings.getByRole('tab', { name: 'Models and writing' }).click();
  await expect(settings.getByLabel('Default model')).toContainText('gemma4:e4b');
});
