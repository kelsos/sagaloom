import { expect, test } from '@playwright/test';
import { choose, expectToast, modelRequests, resetModel, seedBook } from './helpers';

test('themes preview live; cancel restores, save keeps', async ({ page }) => {
  await page.goto('/');
  const html = page.locator('html');
  await page.getByRole('button', { name: 'Settings' }).click();
  const dialog = page.getByRole('dialog', { name: 'Settings' });
  await dialog.getByRole('radio', { name: /Latte/ }).click();
  await expect(html).toHaveAttribute('data-theme', 'latte');
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(html).toHaveAttribute('data-theme', 'frappe');

  await page.getByRole('button', { name: 'Settings' }).click();
  await dialog.getByRole('radio', { name: /Mocha/ }).click();
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expectToast(page, 'Settings saved.');
  await page.reload();
  await expect(html).toHaveAttribute('data-theme', 'mocha');
});

test.afterEach(async ({ request }) => {
  await request.post('/api/settings/reset');
});

test('the API key is never sent back to the browser', async ({ page, request }) => {
  await request.put('/api/settings', { data: { cloud: { enabled: false, service: 'openai', apiKey: 'sk-secret-123' } } });
  await page.goto('/');
  const settings = await (await request.get('/api/settings')).json();
  expect(settings.cloud.apiKey).toBe('__saved__');
});

test('a helper model reads and checks; the writing model writes', async ({ page, request }) => {
  await resetModel(request);
  const { id, chapters } = await seedBook(request);
  await page.goto('/');
  await page.getByRole('button', { name: 'Settings' }).click();
  const dialog = page.getByRole('dialog', { name: 'Settings' });
  await dialog.getByRole('tab', { name: 'Models and writing' }).click();
  await choose(dialog.getByLabel('Helper model'), 'small:1b');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expectToast(page, 'Settings saved.');

  await page.goto(`/#/book/${id}/bible?tab=sources`);
  await page.getByRole('region', { name: 'Update from a chapter' }).getByRole('button', { name: 'Read it' }).click();
  await expect(page.getByText(/From “Playing Pilgrims”/)).toBeVisible();
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByRole('button', { name: 'Accept' })).toBeVisible();
  // The reading (held to a schema) went to the reading model, the prose to the writing one.
  const used = (await modelRequests(request)).map((r) => [r.model, Boolean(r.format)]);
  expect(used).toEqual([
    ['small:1b', true],
    ['fake:1b', false],
  ]);
});

test('a model gets a report card, kept for next time', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Settings' }).click();
  const dialog = page.getByRole('dialog', { name: 'Settings' });
  await dialog.getByRole('tab', { name: 'Install and test models' }).click();
  const cards = dialog.getByRole('region', { name: 'Model report cards' });
  const row = cards.getByRole('listitem').filter({ hasText: 'fake:1b' });
  await row.getByRole('button', { name: /^Test( again)?$/ }).click();
  await expect(row).toContainText('✗ Checking');
  await expect(row).toContainText('✓ Reading');
  await expect(row).toContainText('✓ Writing');
  await expect(row).toContainText('Good for writing');
  await expect(row.getByText('✗ Checking')).toHaveAttribute('title', 'Flagged a sentence that contradicts nothing.');
  await page.reload();
  await page.getByRole('button', { name: 'Settings' }).click();
  await dialog.getByRole('tab', { name: 'Install and test models' }).click();
  await expect(row).toContainText('✓ Writing');
  await expect(row.getByRole('button', { name: 'Test again' })).toBeVisible();
});

test('books are backed up to a chosen folder', async ({ page, request }, info) => {
  await seedBook(request);
  const folder = info.outputPath('backups');
  await page.goto('/');
  await page.getByRole('button', { name: 'Settings' }).click();
  const dialog = page.getByRole('dialog', { name: 'Settings' });
  await dialog.getByRole('tab', { name: 'Data and backups' }).click();
  const backups = dialog.getByRole('region', { name: 'Backups' });
  await backups.getByLabel('Folder').fill(folder);
  await backups.getByRole('button', { name: 'Back up now' }).click();
  await expect(backups).toContainText(new RegExp(`Backed up \\d+ books? to ${folder.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\.`));
  await backups.getByRole('button', { name: 'Back up now' }).click();
  await expect(backups).toContainText('Nothing has changed since the last backup.');
  // Off again, so other tests don't back up into this test's folder.
  await backups.getByLabel('Folder').fill('');
  await page.getByRole('button', { name: 'Save' }).click();
});

test('settings come in groups, one at a time, chosen by click or arrow key', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Settings' }).click();
  const dialog = page.getByRole('dialog', { name: 'Settings' });
  const appearance = dialog.getByRole('tab', { name: 'Appearance' });
  await expect(appearance).toHaveAttribute('aria-selected', 'true');
  await expect(dialog.getByRole('radio', { name: /Frappé/ })).toBeVisible();
  await expect(dialog.getByLabel('Helper model')).toBeHidden();

  await appearance.focus();
  await page.keyboard.press('ArrowDown');
  const writing = dialog.getByRole('tab', { name: 'Models and writing' });
  await expect(writing).toBeFocused();
  await expect(writing).toHaveAttribute('aria-selected', 'true');
  await expect(dialog.getByLabel('Helper model')).toBeVisible();
  // The rarely changed sliders wait behind "More".
  await expect(dialog.getByLabel('Boldness')).toBeHidden();
  await dialog.getByText('More model settings').click();
  await expect(dialog.getByLabel('Boldness')).toBeVisible();

  await writing.focus();
  await page.keyboard.press('End');
  await expect(dialog.getByRole('tab', { name: 'Data and backups' })).toBeFocused();
  await expect(dialog.getByRole('region', { name: 'Backups' })).toBeVisible();
});

test('dialogs fade in, and hold still for anyone who asks for less motion', async ({ page }) => {
  const motion = async (reducedMotion: 'reduce' | 'no-preference') => {
    await page.emulateMedia({ reducedMotion });
    await page.goto('/');
    // Slowed down, so the opening is still running when it's read.
    await page.addStyleTag({ content: '.dialog-backdrop, .dialog-panel { animation-duration: 20s !important }' });
    await page.getByRole('button', { name: 'Settings' }).click();
    const panel = page.getByRole('dialog', { name: 'Settings' });
    await expect(panel).toBeAttached();
    return panel.evaluate((p) => [p.parentElement!, p].flatMap((e) => e.getAnimations().map((a) => (a as CSSAnimation).animationName)));
  };
  expect(await motion('no-preference')).toEqual(['dialog-fade', 'dialog-rise']);
  expect(await motion('reduce')).toEqual([]);
});
