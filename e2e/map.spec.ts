import { expect, test } from '@playwright/test';
import { savedBook, seedBook } from './helpers';

const order = async (request: Parameters<typeof savedBook>[0], id: string) =>
  (await savedBook(request, id)).outline.chapters.map((c: { title: string; actId: string }) => [c.title, c.actId]);

test('on the board, dragging a card into another act moves the chapter there', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await page.goto(`/#/book/${id}/outline`);
  await page.getByRole('button', { name: 'Board', exact: true }).click();
  const board = page.getByRole('list', { name: 'Acts' });
  const card = board.locator('[data-card]', { has: page.getByRole('button', { name: '1. Playing Pilgrims' }) });
  // Native drag and drop wants the pointer moved in steps, not jumped.
  const from = (await card.locator('p').first().boundingBox())!;
  const to = (await board.getByRole('listitem', { name: 'Complication' }).boundingBox())!;
  await page.mouse.move(from.x + 10, from.y + 5);
  await page.mouse.down();
  await page.mouse.move(from.x + 30, from.y + 20, { steps: 5 });
  await page.mouse.move(to.x + to.width / 2, to.y + 90, { steps: 10 });
  await page.mouse.up();
  await expect
    .poll(() => order(request, id))
    .toEqual([
      ['A Merry Christmas', 'act-1'],
      ['The Laurence Boy', 'act-1'],
      ['Playing Pilgrims', 'act-2'],
    ]);
  // Numbered by its new place.
  await expect(board.getByRole('button', { name: '3. Playing Pilgrims' })).toBeVisible();
});

test('on the board, Alt and the arrows move a focused card', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await page.goto(`/#/book/${id}/outline`);
  await page.getByRole('button', { name: 'Board', exact: true }).click();
  await page.getByRole('button', { name: '1. Playing Pilgrims' }).focus();
  await page.keyboard.press('Alt+ArrowDown');
  await expect(page.getByRole('button', { name: '2. Playing Pilgrims' })).toBeFocused();
  await page.keyboard.press('Alt+ArrowRight');
  await expect.poll(() => order(request, id)).toContainEqual(['Playing Pilgrims', 'act-2']);
  await expect(page.getByRole('button', { name: '3. Playing Pilgrims' })).toBeFocused();
});
