import { expect, test } from '@playwright/test';
import { choose, savedBook, seedBook } from './helpers';

test('acts can be named, coloured, added and removed, and chapters moved between them', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await page.goto(`/#/book/${id}/outline`);
  const acts = page.getByRole('list', { name: 'Acts' });
  await expect(acts.getByRole('listitem')).toHaveCount(4);

  await acts.getByLabel('Name of act II', { exact: true }).fill('The Crossing');
  await acts.getByLabel('Name of act II', { exact: true }).press('Enter');
  await acts.getByLabel('Change the colour of act II', { exact: true }).click();
  await acts.getByRole('radio', { name: 'amber' }).click();
  await expect.poll(async () => (await savedBook(request, id)).outline.acts[1]).toMatchObject({ subtitle: 'The Crossing', color: 'amber' });

  await page.getByRole('button', { name: 'Add act' }).click();
  await expect(acts.getByRole('listitem')).toHaveCount(5);

  await page.getByRole('button', { name: 'List', exact: true }).click();
  await choose(page.getByLabel('Act of Playing Pilgrims'), { label: 'Act II: The Crossing' });
  await expect
    .poll(async () => (await savedBook(request, id)).outline.chapters.map((c: { title: string }) => c.title))
    .toEqual(['A Merry Christmas', 'The Laurence Boy', 'Playing Pilgrims']);

  await acts.getByRole('listitem').nth(1).hover();
  await acts.getByRole('button', { name: 'Remove act II', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Remove “The Crossing”?' });
  await expect(dialog).toContainText('Its 1 chapter moves to “Setup”. Nothing is deleted.');
  await dialog.getByRole('button', { name: 'Remove act' }).click();
  await expect(acts.getByRole('listitem')).toHaveCount(4);
  await expect
    .poll(async () => (await savedBook(request, id)).outline.chapters.every((c: { actId: string }) => c.actId === 'act-1'))
    .toBe(true);
});
