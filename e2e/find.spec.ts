import { expect, test } from '@playwright/test';
import { savedBook, seedBook } from './helpers';

const text = 'The garret froze. Jo watched the garret from the light.\n\nGarrets do not keep out the cold.';

test('find marks every match, steps through them, and leaves the current one selected', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request, { content: text });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  const editor = page.getByLabel('Manuscript');
  await editor.click();
  await editor.press('Control+Home');
  await page.keyboard.press('Control+f');

  const bar = page.getByRole('search', { name: 'Find in this chapter' });
  const find = bar.getByLabel('Find', { exact: true });
  await expect(find).toBeFocused();
  await find.fill('garret');
  await expect(bar.getByRole('status')).toHaveText('1 of 3');
  await expect(page.locator('.find-mark')).toHaveCount(3);
  await expect(page.locator('.found-mark')).toHaveText('garret');

  await find.press('Enter');
  await expect(bar.getByRole('status')).toHaveText('2 of 3');
  await find.press('Shift+Enter');
  await find.press('Shift+Enter');
  await expect(bar.getByRole('status')).toHaveText('3 of 3');

  // Whole words leaves out "Garrets"; match case leaves out none here.
  await bar.getByRole('button', { name: 'Whole words' }).click();
  await expect(bar.getByRole('status')).toHaveText(/of 2$/);
  await bar.getByRole('button', { name: 'Match case' }).click();
  await find.fill('Garret');
  await expect(bar.getByRole('status')).toHaveText('No matches');
  await find.fill('garret');

  await find.press('Escape');
  await expect(bar).toBeHidden();
  await expect(page.locator('.find-mark')).toHaveCount(0);
  await expect(editor).toBeFocused();
  const sel = await editor.evaluate((el: HTMLTextAreaElement) => el.value.slice(el.selectionStart, el.selectionEnd));
  expect(sel).toBe('garret');
});

test('replace one or all, and Ctrl+Z takes it back', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request, { content: text });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  const editor = page.getByLabel('Manuscript');
  await editor.click();
  await editor.press('Control+Home');
  await page.keyboard.press('Control+f');
  const bar = page.getByRole('search', { name: 'Find in this chapter' });
  await bar.getByLabel('Find', { exact: true }).fill('garret');
  await bar.getByRole('button', { name: 'Whole words' }).click();
  await bar.getByRole('button', { name: 'Show replace' }).click();
  const by = bar.getByLabel('Replace with');
  await by.fill('bay');

  // Enter replaces the current match and stays in the box for the next.
  await by.press('Enter');
  await expect(editor).toHaveValue(text.replace('garret', 'bay'));
  await expect(bar.getByRole('status')).toHaveText('1 of 1');
  await expect(by).toBeFocused();

  await bar.getByRole('button', { name: 'Replace all' }).click();
  await expect(editor).toHaveValue(text.replaceAll(' garret ', ' bay ').replace('garret froze', 'bay froze'));
  await expect(bar.getByRole('status')).toHaveText('No matches');

  // Two replaces, two undos; then redo one.
  await bar.getByRole('button', { name: 'Close find' }).click();
  await editor.press('Control+z');
  await expect(editor).toHaveValue(text.replace('garret', 'bay'));
  await editor.press('Control+z');
  await expect(editor).toHaveValue(text);
  await editor.press('Control+Shift+z');
  await expect(editor).toHaveValue(text.replace('garret', 'bay'));
  await expect.poll(async () => (await savedBook(request, id)).outline.chapters[0].content).toContain('The bay froze.');
});

test('an accepted suggestion can be undone', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  const editor = page.getByLabel('Manuscript');
  const before = await editor.inputValue();
  await editor.click();
  await page.keyboard.press('Control+Enter');
  await page.getByRole('button', { name: /^Accept/ }).click();
  await expect(editor).not.toHaveValue(before);
  await editor.press('Control+z');
  await expect(editor).toHaveValue(before);
});
