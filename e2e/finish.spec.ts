import { expect, test, type APIRequestContext } from '@playwright/test';
import { MODEL, expectToast, lastPrompt, outlineTool, resetModel, savedBook, seedBook, selectInEditor, writingTab } from './helpers';

test.beforeEach(async ({ request }) => resetModel(request));

const warmed = async (request: APIRequestContext): Promise<{ messages: { content: string }[]; options: { num_predict: number } }[]> =>
  (await request.get(`${MODEL}/__warmed`)).json();

test('opening a chapter warms the writing model with what Continue would send, once', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await expect.poll(async () => (await warmed(request)).length).toBe(1);
  const first = (await warmed(request))[0]!;
  expect(first.options.num_predict).toBe(1);
  expect(first.messages.map((m) => m.content).join('\n')).toContain('# CURRENT CHAPTER: Playing Pilgrims');
  await page.getByRole('link', { name: /2\. A Merry Christmas/ }).click();
  await expect.poll(async () => (await warmed(request)).length).toBe(2);
  await page.getByRole('link', { name: /1\. Playing Pilgrims/ }).click();
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByRole('button', { name: 'Accept' })).toBeVisible();
  expect((await warmed(request)).length).toBe(2);
  // Continue was sent the prompt the warm-up read ahead.
  expect(await lastPrompt(request)).toBe(first.messages.at(-1)!.content);
});

test('three versions of a passage, one put in its place', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await selectInEditor(page, 'Jo dipped the pen.');
  await page.getByRole('button', { name: 'Three versions' }).click();
  const card = page.getByRole('region', { name: 'Three versions' });
  await expect(card.getByRole('listitem')).toHaveCount(3);
  await expect(card).toContainText('Now: “Jo dipped the pen.”');
  expect(await lastPrompt(request)).toContain('# THE PASSAGE\nJo dipped the pen.\n');
  await card.getByRole('listitem').nth(1).getByRole('button', { name: 'Use this' }).click();
  await expectToast(page, 'Put in. Ctrl+Z takes it back, and the passage before it is kept in Drafts.');
  await expect(page.getByLabel('Manuscript')).toHaveValue(/^Jo wet the nib\. The garret/);
  await expect.poll(async () => (await savedBook(request, id)).outline.chapters[0].content).toMatch(/^Jo wet the nib\./);
  const drafts = await (await request.get(`/api/books/${id}/chapters/${chapters[0]}/drafts`)).json();
  expect(drafts.drafts[0].label).toBe('Before choosing a version');
});

test('a misspelled name is marked and put right across the book', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request, { content: 'Marrch dipped the pen. The match in the grate would not catch.' });
  await request.put(`/api/books/${id}/chapters/${chapters[1]}`, {
    data: { content: 'Marrch slept. Match was a word the book uses, as is match.' },
  });
  await request.patch(`/api/books/${id}/bible`, { data: { characters: [{ name: 'Jo March', description: 'A writer.' }] } });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await writingTab(page, 'Check');
  const prose = page.getByRole('region', { name: 'Prose' });
  await expect(prose.getByRole('button', { name: /^Name slips/ })).toContainText('1');
  await prose.getByRole('button', { name: /^Name slips/ }).click();
  await expect(page.locator('.name-mark, .prose-mark.name-mark')).toHaveText(['Marrch']);
  await expect(page.locator('.prose-mark.name-mark')).toHaveAttribute('data-tip', '“Marrch”: did you mean March?');
  const slips = prose.getByRole('list', { name: 'Name slips' });
  await expect(slips).toContainText('“Marrch” for March');
  await slips.getByRole('button', { name: 'Fix' }).click();
  await expectToast(page, 'Replaced 2 matches of “Marrch”.');
  const book = await savedBook(request, id);
  expect(book.outline.chapters[0].content).toMatch(/^March dipped/);
  expect(book.outline.chapters[1].content).toMatch(/^March slept\. Match was/);
});

test('a sentence repeated from another chapter is marked with where', async ({ page, request }) => {
  const line = 'The garret lamp swung over the wall and the nets lay drying.';
  const { id, chapters } = await seedBook(request, { content: `Jo woke. ${line}` });
  await request.put(`/api/books/${id}/chapters/${chapters[1]}`, { data: { content: `Rain came. ${line}` } });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await writingTab(page, 'Check');
  const prose = page.getByRole('region', { name: 'Prose' });
  await expect(prose.getByRole('button', { name: /^Repeated/ })).toContainText('1');
  await prose.getByRole('button', { name: /^Repeated/ }).click();
  await expect(page.locator('.repeat-mark')).toHaveText(line);
  await expect(page.locator('.repeat-mark')).toHaveAttribute('data-tip', 'Also in “A Merry Christmas”.');
});

test('the manuscript downloads as a Word file', async ({ page, request }) => {
  const { id, title } = await seedBook(request);
  await page.goto(`/#/book/${id}/export`);
  await page.getByRole('radio', { name: /Manuscript/ }).click();

  // What's worth a look first: no author, and the chapters with no text.
  const checks = page.getByRole('region', { name: 'Worth a look first' });
  await expect(checks).toContainText('No author: the title page says “Your name”');
  await expect(checks).toContainText('2 chapters with no text are left out: A Merry Christmas, The Laurence Boy.');
  const preview = page.getByLabel('Manuscript preview');
  await expect(preview.getByLabel('Title page')).toContainText('Your name');
  await expect(preview.getByLabel('First page')).toContainText('Jo dipped the pen.');

  // The author is set here, for the title page and the header.
  await page.getByLabel('Author').fill('Louisa May Alcott');
  await expect(preview.getByLabel('Title page')).toContainText('by Louisa May Alcott');
  await expect(preview.getByLabel('First page')).toContainText(`Alcott / ${title.toUpperCase()} / 2`);
  await expect(checks).not.toContainText('No author');
  await expect.poll(async () => (await savedBook(request, id)).meta.author).toBe('Louisa May Alcott');

  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download .docx' }).click();
  expect((await download).suggestedFilename()).toMatch(new RegExp(`${title.split(' ')[0]}.*\\.docx$`));
  await expectToast(page, 'Manuscript exported.');
  // Remembered, with how the book has grown since.
  await expect(page.getByRole('region', { name: 'Earlier exports' })).toContainText('Manuscript');
  await expect(page.getByRole('status').filter({ hasText: 'No new words since the last one.' })).toBeVisible();
  // A chapter with no text links to where it's written.
  await checks.getByRole('button', { name: 'Write it' }).click();
  await expect(page).toHaveURL(/\/write\//);
});

test('a milestone marks the book, and shows what changed since', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/outline`);
  await outlineTool(page, 'Milestones');
  let dialog = page.getByRole('dialog', { name: 'Milestones' });
  await dialog.getByLabel('Milestone name').fill('First draft');
  await dialog.getByRole('button', { name: 'Mark it' }).click();
  await expectToast(page, 'Marked “First draft”.');
  await expect(dialog.getByRole('list', { name: 'Milestones' })).toContainText('First draft');
  await request.put(`/api/books/${id}/chapters/${chapters[1]}`, { data: { content: 'Five more words came here.' } });
  await page.reload();
  await outlineTool(page, 'Milestones');
  dialog = page.getByRole('dialog', { name: 'Milestones' });
  const since = dialog.getByLabel('Since then');
  await expect(since).toContainText('Since “First draft”');
  // The header, then Playing Pilgrims, then A Merry Christmas.
  await expect(since.getByRole('row').nth(2)).toContainText('A Merry Christmas');
  await expect(since.getByRole('row').nth(2)).toContainText('+5');
});

test('a deadline becomes words a day, here and in the editor', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  const by = new Date(Date.now() + 9 * 24 * 3600 * 1000);
  const iso = `${by.getFullYear()}-${String(by.getMonth() + 1).padStart(2, '0')}-${String(by.getDate()).padStart(2, '0')}`;
  await page.goto(`/#/book/${id}/outline`);
  const card = page.getByRole('region', { name: 'Deadline' });
  await card.getByRole('button', { name: 'Set one' }).click();
  await card.getByLabel('Words').fill('1000');
  await card.getByLabel('By').fill(iso);
  await card.getByRole('button', { name: 'Save' }).click();
  await expect(card.getByRole('status')).toHaveText(/words to go by .*: about \d+ a day for 10 days\./);
  expect((await savedBook(request, id)).meta.deadline).toEqual({ words: 1000, by: iso });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await expect(page.getByLabel('Writing today').first()).toContainText(/\d+ a day to 1,000 by/);
});

test('models are installed from Settings, the download shown as it goes', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Settings' }).click();
  await page.getByRole('tab', { name: 'Install and test models' }).click();
  const install = page.getByRole('region', { name: 'Install models' });
  await install.getByLabel('Model to install').fill('gemma2:9b');
  await install.getByRole('button', { name: 'Install' }).last().click();
  await expectToast(page, 'gemma2:9b is installed.');
  await install.getByLabel('Model to install').fill('nope:1b');
  await install.getByRole('button', { name: 'Install' }).last().click();
  await expectToast(page, /couldn't install nope:1b/);
});

test('reading the book through, a passage is marked to come back to', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request, { content: 'Jo dipped the pen.\n\nThe garret was *colder* than promised.' });
  await page.goto(`/#/book/${id}/read`);
  const chapter = page.getByRole('article', { name: 'Playing Pilgrims' });
  await expect(chapter).toContainText('The garret was colder than promised.');
  await expect(chapter.locator('em')).toHaveText('colder');
  // Select "was colder than" across the italic, as a reader would.
  await chapter.locator('p', { hasText: 'The garret' }).evaluate((p) => {
    const range = document.createRange();
    range.setStart(p.firstChild!, 'The garret '.length);
    range.setEnd(p.lastChild!, ' than'.length);
    const sel = window.getSelection()!;
    sel.removeAllRanges();
    sel.addRange(range);
  });
  const mark = page.getByRole('dialog', { name: 'Mark this passage' });
  await mark.getByRole('button', { name: 'Mark to come back to' }).click();
  await mark.getByLabel('Note').fill('Too easy a word.');
  await mark.getByRole('button', { name: 'Mark', exact: true }).click();
  await expectToast(page, 'Marked. It waits in the margin, here and in the editor.');
  await expect(page.getByRole('complementary', { name: 'Notes on Playing Pilgrims' })).toContainText('Too easy a word.');
  await expect
    .poll(async () => (await savedBook(request, id)).outline.chapters[0].marginNotes?.[0])
    .toMatchObject({ quote: 'was *colder* than', text: 'Too easy a word.' });
  // Shown in the editor too.
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await expect(page.locator('.note-mark')).toHaveText('was *colder* than');
});
