import { expect, test } from '@playwright/test';
import { choose, expectToast, resetModel, savedBook, seedBook } from './helpers';

test.beforeEach(async ({ request }) => resetModel(request));

test('a book’s details can be changed after it’s started', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await page.goto(`/#/book/${id}/outline`);

  // From the book menu in the top bar.
  await choose(page.getByLabel('Switch book'), '__details');
  const dialog = page.getByRole('dialog', { name: 'Book details' });
  await expect(dialog.getByLabel('Premise')).toHaveValue('A writer.');
  // Nothing changed, nothing to save.
  await expect(dialog.getByRole('button', { name: 'Save' })).toBeDisabled();

  await dialog.getByLabel('Author').fill('Louisa May Alcott');
  await dialog.getByLabel('Premise').fill('Four sisters grow up while their father is away at war.');
  await dialog.getByLabel('Genre').fill('Domestic novel');
  await choose(dialog.getByLabel('Tense'), 'Present');
  await dialog.getByLabel('Length to aim for').fill('80,000');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expectToast(page, 'Book details saved.');
  await expect(dialog).toBeHidden();

  const meta = (await savedBook(request, id)).meta;
  expect(meta).toMatchObject({
    author: 'Louisa May Alcott',
    premise: 'Four sisters grow up while their father is away at war.',
    genre: 'Domestic novel',
    tense: 'Present',
    wordTarget: 80000,
  });
  // Beside the interview, the bible's summary shows them.
  await expect(page.getByText('Third person limited / Present')).toBeVisible();

  // And from the command palette.
  await page.keyboard.press('Control+k');
  const palette = page.getByRole('dialog', { name: 'Command palette' });
  await palette.getByLabel('Command', { exact: true }).fill('book details');
  await expect(palette.getByRole('option').first()).toContainText('Book details');
  await page.keyboard.press('Enter');
  await expect(dialog.getByLabel('Genre')).toHaveValue('Domestic novel');
});

test('a book can be written in another language', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await page.goto(`/#/book/${id}/outline`);
  await choose(page.getByLabel('Switch book'), '__details');
  const dialog = page.getByRole('dialog', { name: 'Book details' });
  await expect(dialog.getByLabel('Language')).toContainText('English');
  await choose(dialog.getByLabel('Language'), { label: 'Greek' });
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expectToast(page, 'Book details saved.');
  expect((await savedBook(request, id)).meta.language).toBe('el');

  // The manuscript is marked as Greek, so the browser spellchecks it in Greek.
  await page.goto(`/#/book/${id}/write`);
  await expect(page.locator('textarea.manuscript')).toHaveAttribute('lang', 'el');
});
