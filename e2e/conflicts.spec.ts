import { expect, test, type Page } from '@playwright/test';
import { savedBook, seedBook } from './helpers';

// Two tabs (or two devices) on the same book: a save never silently
// overwrites what the other one wrote.

async function typeInto(page: Page, text: string) {
  const editor = page.getByLabel('Manuscript');
  await editor.fill(text);
  await editor.blur();
}

test('a stale save asks first, and "keep mine" overwrites on purpose', async ({ browser, request }) => {
  const { id, chapters } = await seedBook(request);
  const url = `/#/book/${id}/write/${chapters[0]}`;
  const [a, b] = await Promise.all([browser.newPage(), browser.newPage()]);
  await Promise.all([a.goto(url), b.goto(url)]);
  await expect(b.getByLabel('Manuscript')).toHaveValue(/Jo dipped the pen/);

  await typeInto(a, 'Written in tab A.');
  await expect(a.getByText('saved', { exact: true })).toBeVisible();

  await typeInto(b, 'Written in tab B.');
  const dialog = b.getByRole('dialog', { name: 'Changed somewhere else' });
  await expect(dialog).toBeVisible();
  await expect(dialog.locator('del')).toContainText('A.');
  await expect(dialog.locator('ins')).toContainText('B.');
  expect((await savedBook(request, id)).outline.chapters[0].content).toBe('Written in tab A.');

  await dialog.getByRole('button', { name: 'Keep mine' }).click();
  await expect(dialog).toBeHidden();
  await expect(b.getByText('saved', { exact: true })).toBeVisible();
  expect((await savedBook(request, id)).outline.chapters[0].content).toBe('Written in tab B.');
});

test('"use the other version" loads it in place of your edit', async ({ browser, request }) => {
  const { id, chapters } = await seedBook(request);
  const url = `/#/book/${id}/write/${chapters[0]}`;
  const [a, b] = await Promise.all([browser.newPage(), browser.newPage()]);
  await Promise.all([a.goto(url), b.goto(url)]);
  await expect(b.getByLabel('Manuscript')).toHaveValue(/Jo dipped the pen/);

  await typeInto(a, 'Written in tab A.');
  await expect(a.getByText('saved', { exact: true })).toBeVisible();
  await typeInto(b, 'Written in tab B.');
  await b.getByRole('button', { name: 'Use the other version' }).click();
  await expect(b.getByLabel('Manuscript')).toHaveValue('Written in tab A.');
  expect((await savedBook(request, id)).outline.chapters[0].content).toBe('Written in tab A.');
});

test('coming back to a tab picks up what changed elsewhere', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await expect(page.getByLabel('Manuscript')).toHaveValue(/Jo dipped the pen/);

  // Another device saves this chapter, based on what it had loaded.
  const { versions } = await savedBook(request, id);
  const saved = await request.put(`/api/books/${id}/chapters/${chapters[0]}`, {
    headers: { 'If-Match': `"${versions[`chapters/${chapters[0]}`]}"` },
    data: { content: 'Changed on another device.' },
  });
  expect(saved.ok()).toBe(true);

  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(page.getByLabel('Manuscript')).toHaveValue('Changed on another device.');
});

test('a bible edit saves over a change elsewhere in the bible, and asks only on a real clash', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, { data: { characters: [{ name: 'Jo', role: 'a writer' }] } });
  await page.goto(`/#/book/${id}/bible`);
  await page.getByRole('button', { name: 'Expand Jo' }).click();
  const role = page.getByRole('group').first().getByLabel('Role');
  await expect(role).toHaveValue('a writer');

  // Elsewhere, the running summary is written (as a fold does), moving the file on.
  await request.patch(`/api/books/${id}/bible`, { data: { runningSummary: 'Jo found the letters.' } });
  await role.fill('the keeper');
  await expect.poll(async () => (await savedBook(request, id)).bible.characters[0].role).toBe('the keeper');
  await expect(page.getByRole('dialog', { name: 'Changed somewhere else' })).toBeHidden();
  expect((await savedBook(request, id)).bible.runningSummary).toBe('Jo found the letters.');

  // The same field changed elsewhere too: that one is the author's call.
  await request.patch(`/api/books/${id}/bible`, { data: { characters: [{ name: 'Jo', role: 'a smuggler' }] } });
  await role.fill('the lighthouse keeper');
  await expect(page.getByRole('dialog', { name: 'Changed somewhere else' })).toBeVisible();
  expect((await savedBook(request, id)).bible.characters[0].role).toBe('a smuggler');
});
