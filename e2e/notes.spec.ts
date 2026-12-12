import { expect, test } from '@playwright/test';
import { resetModel, savedBook, seedBook } from './helpers';

test.beforeEach(async ({ request }) => resetModel(request));

test('the notebook starts sections, counts words, and lists margin notes by chapter', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  // A margin note on the first chapter.
  const outline = await (await request.get(`/api/books/${id}/outline`)).json();
  outline.chapters[0].marginNotes = [{ id: 'n1', quote: 'garret', start: 18, end: 24, text: 'Colder?', at: '2026-12-12T09:00:00Z' }];
  await request.put(`/api/books/${id}/outline`, { data: outline });

  await page.goto(`/#/book/${id}/notes`);
  const notes = page.getByLabel('Notes', { exact: true });
  await expect(notes).toHaveAttribute('placeholder', /^Research, ideas, things to fix later/);

  // A section heading at the end, the cursor under it; offered once.
  const sections = page.getByRole('region', { name: 'Start a section' });
  await sections.getByRole('button', { name: 'Research' }).click();
  await page.keyboard.type('Concord in the 1860s.');
  await expect(notes).toHaveValue('## Research\n\nConcord in the 1860s.');
  await expect(sections.getByRole('button', { name: 'Research' })).toBeDisabled();
  // Heading marks aren't words.
  await expect(page.getByRole('region', { name: 'Your notes' })).toContainText('5 words');
  await expect.poll(async () => (await savedBook(request, id)).notes).toBe('## Research\n\nConcord in the 1860s.');

  // Margin notes live with their chapter; the list leads there.
  const margin = page.getByRole('region', { name: 'Margin notes in the chapters' });
  await margin.getByRole('button', { name: /^1\. Playing Pilgrims/ }).click();
  await expect(page).toHaveURL(new RegExp(`/write/${chapters[0]}$`));
  await expect(page.getByRole('tab', { name: 'Notes', selected: true })).toBeVisible();
});

test('a library card shows the premise and where the book is', async ({ page, request }) => {
  const { title } = await seedBook(request);
  await page.goto('/');
  const card = page.locator('.panel').filter({ has: page.getByRole('heading', { name: title }) });
  await expect(card).toContainText('A writer.');
  await expect(card).toContainText('Drafting: 1 of 3 chapters begun');
  await expect(card.getByRole('meter')).toHaveAccessibleName(`${title}: 1 of 3 begun, 0 done`);
});
