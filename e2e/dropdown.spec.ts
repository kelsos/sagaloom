import { expect, test } from '@playwright/test';
import { seedBook, writingTab } from './helpers';

test('a dropdown works from the keyboard and closes on a click elsewhere', async ({ page, request }) => {
  await seedBook(request);
  await page.goto('/#/');
  const sort = page.getByRole('combobox', { name: 'Sort books' });
  const list = page.getByRole('listbox');
  await expect(sort).toHaveAttribute('data-value', 'recent');

  // Down opens on the chosen option; the arrows move; Enter picks.
  await sort.focus();
  await page.keyboard.press('ArrowDown');
  await expect(sort).toHaveAttribute('aria-expanded', 'true');
  await expect(list.getByRole('option', { name: 'Most recent' })).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(list).toBeHidden();
  await expect(sort).toHaveAttribute('data-value', 'author');
  await expect(sort).toBeFocused();

  // Typing jumps to a match; Escape leaves the value as it was.
  await page.keyboard.press('t');
  await expect(sort).toHaveAttribute('aria-activedescendant', /-1$/);
  await page.keyboard.press('Escape');
  await expect(list).toBeHidden();
  await expect(sort).toHaveAttribute('data-value', 'author');

  // Home and End reach the ends; a click outside closes without choosing.
  await page.keyboard.press('Enter');
  await page.keyboard.press('Home');
  await expect(sort).toHaveAttribute('aria-activedescendant', /-0$/);
  await page.keyboard.press('End');
  await expect(sort).toHaveAttribute('aria-activedescendant', /-2$/);
  await page.mouse.click(5, 5);
  await expect(list).toBeHidden();
  await expect(sort).toHaveAttribute('data-value', 'author');
});

test('every field, button and dropdown in a row is one of two heights', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  const height = (label: string) => page.getByLabel(label).evaluate((el) => el.getBoundingClientRect().height);
  // The chapter's small controls: status, point of view, when, target.
  for (const label of [
    'Status of Playing Pilgrims',
    'Point of view of Playing Pilgrims',
    'When Playing Pilgrims happens',
    'Word target for Playing Pilgrims',
  ])
    expect(await height(label), label).toBe(28);
  // The full-size ones: the model picker and a button.
  expect(await height('Model')).toBe(36);
  await writingTab(page, 'Check');
  expect(await page.getByRole('button', { name: 'Check against the bible' }).evaluate((el) => el.getBoundingClientRect().height)).toBe(28);
});
