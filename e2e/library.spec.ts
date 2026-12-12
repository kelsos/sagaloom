import { readFileSync, writeFileSync } from 'node:fs';
import { expect, test } from '@playwright/test';
import { choose, expectToast, savedBook, seedBook, unique } from './helpers';

test('export a book folder, import it back, then delete the copy', async ({ page, request }) => {
  const title = unique('Round Trip');
  const { id } = await seedBook(request, { title });
  await page.goto(`/#/book/${id}/export`);
  await page.getByRole('radio', { name: /Book folder/ }).click();
  // The preview lists the files inside.
  await expect(page.getByLabel('Folder preview')).toContainText('chapters/');

  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download .zip' }).click();
  const file = await (await download).path();
  expect((await download).suggestedFilename()).toMatch(/^Round_Trip_\w+\.sagaloom\.zip$/);
  // A zip starts "PK".
  expect(readFileSync(file).subarray(0, 2).toString()).toBe('PK');

  await page.goto('/#/');
  const chooser = page.waitForEvent('filechooser');
  await page.getByRole('button', { name: 'Import' }).click();
  await (await chooser).setFiles(file);
  await expectToast(page, 'Imported 1 book.');
  await expect(page).toHaveURL(/\/book\/.+\/outline/);
  // The id was taken, so the copy got a new one; the prose came along.
  const copyId = page.url().split('/book/')[1]!.split('/')[0]!;
  expect(copyId).not.toBe(id);
  expect((await savedBook(request, copyId)).outline.chapters[0].content).toContain('Jo dipped the pen.');

  await page.goto('/#/');
  await page
    .getByRole('button', { name: `Delete ${title}` })
    .nth(1)
    .click();
  await expect(page.getByRole('link', { name: new RegExp(title) })).toHaveCount(1);
});

test('the EPUB download is a valid EPUB container', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await page.goto(`/#/book/${id}/export`);
  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download .epub' }).click();
  const bytes = readFileSync(await (await download).path());
  // The mimetype entry is first and stored uncompressed.
  expect(bytes.subarray(30, 58).toString()).toBe('mimetypeapplication/epub+zip');
});

test('the library finds a book by its premise, and says when nothing matches', async ({ page, request }) => {
  const tag = unique('zq').replace(/\W/g, '');
  const keeper = unique('Keeper');
  const other = unique('Other');
  await request.post('/api/books', { data: { title: keeper, premise: `A lighthouse ${tag}.`, kind: 'novel' } });
  await request.post('/api/books', { data: { title: other, premise: 'A writer.', kind: 'novel' } });
  await page.goto('/#/');
  const search = page.getByRole('searchbox', { name: 'Search your library' });
  await search.fill(`${tag} lighthouse`);
  await expect(page.getByRole('link', { name: new RegExp(keeper) })).toHaveCount(1);
  await expect(page.getByRole('link', { name: new RegExp(other) })).toHaveCount(0);
  await expect(page.getByText(/^1 of \d+$/)).toBeVisible();
  await search.fill(`${tag} writer`);
  await expect(page.getByText(`No books match “${tag} writer”.`)).toBeVisible();
  await search.press('Escape');
  await expect(page.getByRole('link', { name: new RegExp(other) })).toHaveCount(1);
});

test('a manuscript imports as a book, and its chapters are read for their plans', async ({ page, request }, info) => {
  const title = unique('Imported Light');
  const file = info.outputPath('draft.md');
  writeFileSync(file, `# ${title}\n\nBy Anne March\n\n## Chapter 1: Salt\n\nJo dipped the pen.\n\n## Chapter 2: Ice\n\nThe sea froze.\n`);
  await page.goto('/#/');
  const chooser = page.waitForEvent('filechooser');
  await page.getByRole('button', { name: 'Import' }).click();
  await (await chooser).setFiles(file);
  await expectToast(page, `Imported “${title}” in 2 chapters.`);
  await expect(page).toHaveURL(/\/book\/.+\/outline/);
  await expect(page.getByText('2 chapters have text but no summary.')).toBeVisible();
  await page.getByRole('button', { name: 'Read all 2' }).click();
  await expect(page.getByText('have text but no summary')).toHaveCount(0);
  const id = page.url().split('/book/')[1]!.split('/')[0]!;
  await expect
    .poll(async () => (await savedBook(request, id)).outline.chapters.map((c: { summary: string }) => c.summary))
    .toEqual(['Jo finds the garret colder than promised.', 'Jo finds the garret colder than promised.']);
});

test('books are tagged, picked out by tag, and sorted', async ({ page, request }) => {
  const stamp = Date.now().toString(36);
  const [first, second] = [`Aaa Tagged ${stamp}`, `Zzz Tagged ${stamp}`];
  await request.post('/api/books', { data: { title: second, premise: 'x', kind: 'novel' } });
  await request.post('/api/books', { data: { title: first, premise: 'x', kind: 'novel' } });
  await page.goto('/#/');
  await page.getByRole('button', { name: `Tags for ${second}` }).click();
  const field = page.getByRole('textbox', { name: `Tags for ${second}` });
  await field.fill(`series ${stamp}, draft`);
  await field.press('Enter');
  await page
    .getByRole('group', { name: 'Tags' })
    .getByRole('button', { name: `series ${stamp}` })
    .click();
  await expect(page.getByRole('link', { name: new RegExp(`Tagged ${stamp}`) })).toHaveText([new RegExp(second)]);
  await page
    .getByRole('group', { name: 'Tags' })
    .getByRole('button', { name: `series ${stamp}` })
    .click();
  await page.getByRole('searchbox', { name: 'Search your library' }).fill(`tagged ${stamp}`);
  await choose(page.getByRole('combobox', { name: 'Sort books' }), 'title');
  await expect(page.getByRole('link', { name: new RegExp(`Tagged ${stamp}`) })).toHaveText([new RegExp(first), new RegExp(second)]);
  // Tagging isn't editing: the tagged book didn't jump to the top of "most recent".
  await choose(page.getByRole('combobox', { name: 'Sort books' }), 'recent');
  await expect(page.getByRole('link', { name: new RegExp(`Tagged ${stamp}`) })).toHaveText([new RegExp(first), new RegExp(second)]);
});

test('a deleted book can be brought back, or deleted for good', async ({ page, request }) => {
  const title = unique('Trashed');
  await request.post('/api/books', { data: { title, premise: 'x', kind: 'novel' } });
  await page.goto('/#/');
  const link = page.getByRole('link', { name: new RegExp(title) });
  await page.getByRole('button', { name: `Delete ${title}` }).click();
  await expectToast(page, `Moved “${title}” to recently deleted.`);
  await expect(link).toHaveCount(0);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(link).toHaveCount(1);

  await page.getByRole('button', { name: `Delete ${title}` }).click();
  await expect(link).toHaveCount(0);
  const deleted = page.getByRole('group', { name: 'Recently deleted' });
  // Open, whether or not it already is (other tests leave books in the trash).
  const open = () => deleted.evaluate((d: HTMLDetailsElement) => (d.open = true));
  await open();
  await deleted.getByRole('button', { name: `Restore ${title}` }).click();
  await expect(link).toHaveCount(1);

  await page.getByRole('button', { name: `Delete ${title}` }).click();
  await expect(link).toHaveCount(0);
  await open();
  await deleted.getByRole('button', { name: `Delete ${title} for good` }).click();
  // Asked in the app's own dialog, which says it can't be undone.
  const ask = page.getByRole('dialog', { name: `Delete “${title}” for good?` });
  await expect(ask).toContainText("This can't be undone.");
  await ask.getByRole('button', { name: 'Delete for good' }).click();
  await expect(deleted.getByRole('button', { name: `Restore ${title}` })).toHaveCount(0);
  expect(((await (await request.get('/api/trash')).json()).books as { title: string }[]).some((b) => b.title === title)).toBe(false);
});

test('an empty library is the new-book form, with no second way to the same form', async ({ page }) => {
  await page.route('**/api/books', (route) =>
    route.request().method() === 'GET' ? route.fulfill({ json: { books: [] } }) : route.continue(),
  );
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Start your first book' })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Start a new book' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'New book' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Import' })).toBeVisible();
});
