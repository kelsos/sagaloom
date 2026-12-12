import { expect, test, type APIRequestContext } from '@playwright/test';
import { outlineTool, savedBook, seedBook } from './helpers';

const titles = async (request: APIRequestContext, id: string) =>
  (await savedBook(request, id)).outline.chapters.map((c: { title: string }) => c.title);

test('a deleted chapter comes back with Undo, prose and all', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await page.goto(`/#/book/${id}/outline`);
  await page.getByRole('button', { name: 'List', exact: true }).click();
  await page.getByRole('button', { name: 'Delete Playing Pilgrims' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete chapter' }).click();
  await expect.poll(() => titles(request, id)).toEqual(['A Merry Christmas', 'The Laurence Boy']);

  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(page.getByText('Restored.')).toBeVisible();
  const book = await savedBook(request, id);
  expect(book.outline.chapters.map((c: { title: string }) => c.title)).toEqual([
    'Playing Pilgrims',
    'A Merry Christmas',
    'The Laurence Boy',
  ]);
  expect(book.outline.chapters[0].content).toContain('Jo dipped the pen.');
});

test('the outline history restores an earlier structure, and the restore can be undone', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await page.goto(`/#/book/${id}/outline`);
  await page.getByRole('button', { name: 'List', exact: true }).click();
  await page.getByRole('button', { name: 'Delete The Laurence Boy' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete chapter' }).click();
  await expect.poll(() => titles(request, id)).toEqual(['Playing Pilgrims', 'A Merry Christmas']);

  await outlineTool(page, 'History');
  const history = page.getByRole('dialog', { name: 'Outline history' });
  await expect(history.getByRole('listitem')).toHaveCount(1);
  await expect(history).toContainText('Before: Delete “The Laurence Boy”');
  await history.getByRole('button', { name: 'Restore' }).click();
  await page.getByRole('dialog', { name: 'Restore this outline?' }).getByRole('button', { name: 'Restore' }).click();
  await expect.poll(() => titles(request, id)).toEqual(['Playing Pilgrims', 'A Merry Christmas', 'The Laurence Boy']);

  // Undoing the restore takes it back out.
  await expect(page.getByText('Restored.')).toBeVisible();
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect.poll(() => titles(request, id)).toEqual(['Playing Pilgrims', 'A Merry Christmas']);
});

test('Escape closes only the topmost dialog', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await page.goto(`/#/book/${id}/outline`);
  await page.getByRole('button', { name: 'List', exact: true }).click();
  await page.getByRole('button', { name: 'Delete The Laurence Boy' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete chapter' }).click();
  await expect.poll(() => titles(request, id)).toEqual(['Playing Pilgrims', 'A Merry Christmas']);

  await outlineTool(page, 'History');
  const history = page.getByRole('dialog', { name: 'Outline history' });
  await history.getByRole('button', { name: 'Restore' }).click();
  const ask = page.getByRole('dialog', { name: 'Restore this outline?' });
  await expect(ask).toBeVisible();
  // The question goes; the history it was asked over stays.
  await page.keyboard.press('Escape');
  await expect(ask).toHaveCount(0);
  await expect(history).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(history).toHaveCount(0);
  expect(await titles(request, id)).toEqual(['Playing Pilgrims', 'A Merry Christmas']);
});
