import { expect, test, type Page } from '@playwright/test';
import { lastPrompt, modelRequests, outlineTool, resetModel, seedBook, writingTab } from './helpers';

test.beforeEach(async ({ request }) => resetModel(request));

/** The notes dialog that Revise opens, with what it's about and how its notes start. */
async function composer(page: Page, excerpt: string, notes: RegExp) {
  const dialog = page.getByRole('dialog', { name: 'Notes for this passage' });
  await expect(dialog).toContainText(excerpt);
  await expect(dialog.getByLabel('Your notes')).toHaveValue(notes);
  return dialog;
}

test('a first reader note revises its passage, the note as the notes', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await writingTab(page, 'Check');
  const reader = page.getByRole('region', { name: 'First reader' });
  await reader.getByRole('button', { name: 'Read this chapter' }).click();
  // The pacing note on the first sentence; the "works" note gets no Revise.
  const pacing = reader.getByRole('listitem').first();
  await expect(reader.getByRole('listitem').nth(1).getByRole('button', { name: 'Revise' })).toHaveCount(0);
  await pacing.getByRole('button', { name: 'Revise' }).click();
  const dialog = await composer(page, 'Jo dipped the pen.', /^A first reader said: A quiet start\..*\nRevise so that no longer holds\.$/s);
  await dialog.getByRole('button', { name: 'Revise this passage' }).click();
  await expect(page.getByText('Revised with your notes')).toBeVisible();
  const prompt = await lastPrompt(request);
  expect(prompt).toContain('# THE PASSAGE\nJo dipped the pen.');
  expect(prompt).toContain("# THE AUTHOR'S NOTES\nA first reader said: A quiet start.");
  // About as long as the passage, and no room to run on for a page.
  expect(prompt).toContain('Keep the revision about as long as the passage');
  expect((await modelRequests(request)).at(-1)!.options?.num_predict).toBe(60 + 4 * 4);
});

test('a continuity issue revises its passage to keep to the bible', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, { data: { lore: [{ name: 'The garret', description: 'The garret never freezes.' }] } });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await writingTab(page, 'Check');
  const check = page.getByRole('region', { name: 'Continuity' });
  await check.getByRole('button', { name: 'Check against the bible' }).click();
  await check.getByRole('button', { name: 'Revise' }).click();
  await composer(
    page,
    'The garret 😀 was colder',
    /^This contradicts the story: The garret never freezes\.\nThe bible says: .*\nRevise so it keeps to that\.$/s,
  );
});

test('a prose mark revises its sentence, and a margin note its passage', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request, { content: 'Rain fell. The lamp moved very slowly in the wind. Jo slept.' });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await writingTab(page, 'Check');
  const prose = page.getByRole('region', { name: 'Prose' });
  await prose.getByRole('button', { name: /^Stacked adverbs/ }).click();
  const marked = prose.getByRole('list', { name: 'Marked in this chapter' });
  await expect(marked).toContainText('“very slowly”: one stronger word?');
  await marked.getByRole('button', { name: 'Revise' }).click();
  let dialog = await composer(
    page,
    'The lamp moved very slowly in the wind.',
    /^Replace “very slowly” with a stronger verb or one exact word\.\nChange only that; keep the rest of the sentence as it is\.$/,
  );
  await dialog.getByRole('button', { name: 'Cancel' }).click();

  // A note written by hand revises with its own words.
  await page.getByLabel('Manuscript').evaluate((el: HTMLTextAreaElement) => {
    el.focus();
    el.setSelectionRange(0, 'Rain fell.'.length);
    el.dispatchEvent(new Event('select'));
  });
  await writingTab(page, 'Write');
  await page.getByRole('button', { name: 'Add a note' }).click();
  const notes = page.getByRole('region', { name: 'Margin notes' });
  await notes.getByLabel('Note').fill('Open on something stranger than rain.');
  await notes.getByRole('button', { name: 'Add note' }).click();
  await notes.getByRole('button', { name: 'Revise' }).click();
  dialog = await composer(page, 'Rain fell.', /^Open on something stranger than rain\.$/);
});

test('a line out of voice is rewritten in the voice the bible gives', async ({ page, request }) => {
  const text = 'Jo looked up. “The evening light is a benediction upon the waters,” she said.';
  const { id, chapters } = await seedBook(request, { content: text });
  await request.patch(`/api/books/${id}/bible`, {
    data: { characters: [{ name: 'Jo March', description: 'A writer.', voice: 'Plain, clipped, never flowery.' }] },
  });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await writingTab(page, 'Check');
  const prose = page.getByRole('region', { name: 'Prose' });
  await prose.getByRole('button', { name: 'Listen' }).click();
  await prose.getByRole('list', { name: 'Lines out of voice' }).getByRole('button', { name: 'Revise' }).click();
  await composer(
    page,
    'The evening light is a benediction upon the waters,',
    /^Jo March talks like this: Plain, clipped, never flowery\.\nThis line doesn't sound like Jo March: Ornate and formal\.\n/,
  );
});

test('from the whole-book check, Revise opens the chapter with the passage up', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, { data: { lore: [{ name: 'The garret', description: 'The garret never freezes.' }] } });
  await page.goto(`/#/book/${id}/outline`);
  await outlineTool(page, 'Check the book');
  const check = page.getByRole('dialog', { name: 'The whole book' });
  await check.getByRole('button', { name: 'Check the book' }).click();
  await check.getByRole('button', { name: 'Revise' }).click();
  await expect(page).toHaveURL(new RegExp(`/write/${chapters[0]}`));
  await composer(page, 'The garret 😀 was colder', /^This contradicts the story: The garret never freezes\./);
});
