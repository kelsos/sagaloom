import { expect, test } from '@playwright/test';
import {
  chapterAction,
  choose,
  expectToast,
  lastPrompt,
  modelRequests,
  resetModel,
  savedBook,
  seedBook,
  selectInEditor,
  writingTab,
} from './helpers';

const STREAMED = 'The tide came in sideways that morning, carrying the smell of ink and something older.';

test.beforeEach(async ({ request }) => resetModel(request));

test('continue streams a suggestion that is accepted and saved', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByText(STREAMED)).toBeVisible();
  await page.getByRole('button', { name: 'Accept' }).click();
  await expectToast(page, 'Added to your draft.');
  await expect(page.getByLabel('Manuscript')).toHaveValue(new RegExp(`promised\\.\\n\\n${STREAMED}`));
  await expect(page.getByText('saved', { exact: true })).toBeVisible();
  expect((await savedBook(request, id)).outline.chapters[0].content).toContain(STREAMED);

  // The server built the three context layers from the saved book.
  const prompt = await lastPrompt(request);
  expect(prompt).toContain('# CURRENT CHAPTER: Playing Pilgrims');
  expect(prompt).toContain('Jo dipped the pen.');
});

test('a continuation is fixed with notes, the rest kept, and still goes at the end', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByText(STREAMED)).toBeVisible();
  await page.getByRole('button', { name: 'Fix with notes' }).click();
  const dialog = page.getByRole('dialog', { name: 'What needs fixing?' });
  await expect(dialog).toContainText(STREAMED);
  await dialog.getByLabel('Your notes').fill('No smell of ink yet.');
  await dialog.getByRole('button', { name: 'Fix it' }).click();

  // The model named one change; the card shows it.
  const fixed = 'The tide came in sideways that morning.';
  await expect(page.locator('del', { hasText: 'carrying' })).toBeVisible();
  const asked = (await modelRequests(request)).at(-1)!.messages.at(-1)!.content;
  expect(asked).toContain(`# THE DRAFT\n${STREAMED}\n\n# THE AUTHOR'S NOTES\nNo smell of ink yet.`);
  expect(asked).toContain('# THE TEXT JUST BEFORE\nJo dipped the pen.');

  await page.getByRole('button', { name: 'Accept' }).click();
  await expect(page.getByLabel('Manuscript')).toHaveValue(new RegExp(`promised\\.\\n\\n${fixed}$`));
});

test('rewrite sends only offsets; the server slices the saved chapter', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  // After the emoji, so UTF-16 offsets must be mapped correctly.
  await selectInEditor(page, 'colder than the club had promised');
  await expect(page.getByText('6 words selected')).toBeVisible();
  await page.getByRole('button', { name: 'Rewrite' }).click();
  await expect(page.getByText('Before', { exact: true })).toBeVisible();

  const prompt = await lastPrompt(request);
  expect(prompt).toContain('# THE PASSAGE\ncolder than the club had promised\n');
  expect(prompt).toContain("# THE TEXT JUST BEFORE (don't repeat it)\nJo dipped the pen. The garret 😀 was");
  expect(prompt).toContain('HOW IT FITS');
});

test('revise with notes, then give more notes on the revision', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await selectInEditor(page, 'Jo dipped the pen.');
  await page.getByRole('button', { name: 'Revise with notes…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Notes for this passage' });
  await dialog.getByRole('button', { name: 'Higher stakes' }).click();
  await dialog.getByRole('button', { name: 'Revise this passage' }).click();
  await expect(page.getByText('Revised with your notes')).toBeVisible();
  expect(await lastPrompt(request)).toContain("# THE AUTHOR'S NOTES\nHigher stakes");

  await page.getByRole('button', { name: 'More notes' }).click();
  const again = page.getByRole('dialog', { name: 'What’s still not right?' });
  await again.getByLabel('Your notes').fill('Shorter.');
  await again.getByRole('button', { name: 'Revise again' }).click();
  await expect(page.getByText('Revised with your notes')).toBeVisible();
  const prompt = await lastPrompt(request);
  expect(prompt).toContain('# THE PASSAGE AS WRITTEN\nJo dipped the pen.');
  expect(prompt).toContain(`# YOUR LAST REVISION\n${STREAMED}`);
});

test('an edit made just before switching chapters is saved to its own chapter', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  const editor = page.getByLabel('Manuscript');
  await editor.press('End');
  await editor.pressSequentially(' LAST');
  // Switch well inside the save delay.
  await page.getByRole('link', { name: /2\. A Merry Christmas/ }).click();
  await expect(page).toHaveURL(new RegExp(chapters[1]!));
  await expect.poll(async () => (await savedBook(request, id)).outline.chapters[0].content).toMatch(/ LAST$/);
  expect((await savedBook(request, id)).outline.chapters[1].content).toBe('');
});

test('a draft is kept before an AI suggestion goes in, and can be brought back', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  const original = 'Jo dipped the pen. The garret 😀 was colder than the club had promised.';
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await page.getByRole('button', { name: 'Continue' }).click();
  await page.getByRole('button', { name: 'Accept' }).click();
  await expect.poll(async () => (await savedBook(request, id)).outline.chapters[0].content).not.toBe(original);

  await chapterAction(page, 'Drafts');
  const dialog = page.getByRole('dialog', { name: 'Drafts of “Playing Pilgrims”' });
  const list = dialog.getByRole('list', { name: 'Drafts' });
  await expect(list.getByRole('listitem')).toHaveCount(1);
  await expect(list).toContainText('Before accepting a continuation');
  await list.getByRole('button').first().click();
  await expect(dialog.getByLabel('Against the text now')).toContainText('Jo dipped the pen.');
  await dialog.getByRole('button', { name: 'Bring this draft back' }).click();

  await expect(page.getByLabel('Manuscript')).toHaveValue(original);
  await expect.poll(async () => (await savedBook(request, id)).outline.chapters[0].content).toBe(original);
  // What was there before coming back is a draft too.
  await chapterAction(page, 'Drafts');
  await expect(list.getByRole('listitem')).toHaveCount(2);
  await expect(list).toContainText('Before bringing back a draft');
});

test('a request too long for the model leaves out the oldest of the story, and says so', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  const story = Array.from({ length: 4000 }, (_, i) => `event${i}`).join(' ');
  await request.patch(`/api/books/${id}/bible`, { data: { runningSummary: story } });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  // Before asking, the meter says how full it would be and what would go.
  const meter = page.getByLabel('What gets sent', { exact: true });
  await expect(meter).toContainText(/about [\d.]+k of 24k words/);
  await choose(page.getByLabel('Model'), 'small:1b');
  await expect(meter).toContainText(/about [\d.]+k of 4\.5k words/);
  await expect(meter).toContainText('To fit, continuing leaves out the earlier story so far.');
  expect(await modelRequests(request)).toHaveLength(0);
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByText(STREAMED)).toBeVisible();
  await expect(page.getByText(/The model read about [\d.]+k of the 4\.5k words it can take\./)).toBeVisible();
  await expect(page.getByText('Left out to fit: the earlier story so far.')).toBeVisible();

  const sent = (await modelRequests(request)).at(-1)!;
  expect(sent.options?.num_ctx).toBeLessThanOrEqual(6000);
  const prompt = sent.messages.at(-1)!.content;
  expect(prompt).toContain('event3999');
  expect(prompt).not.toContain('event0 ');
});

test('a thinking model is asked for the answer alone', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await choose(page.getByLabel('Model'), 'thinker:1b');
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByText(STREAMED)).toBeVisible();
  await expect(page.getByText('Pondering')).toHaveCount(0);
  const [sent] = (await modelRequests(request)).slice(-1);
  expect(sent!.think).toBe(false);
  // Models that don't think are left as they are.
  await choose(page.getByLabel('Model'), 'fake:1b');
  await page.getByRole('button', { name: 'Retry' }).click();
  await expect(page.getByText(STREAMED)).toBeVisible();
  expect((await modelRequests(request)).at(-1)!.think).toBeUndefined();
});

test('a first reader notes what works and what drags, and shows where', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await writingTab(page, 'Check');
  const reader = page.getByRole('region', { name: 'First reader' });
  await reader.getByRole('button', { name: 'Read this chapter' }).click();
  await expect(reader).toContainText('Some pull to read on. The club is a promise I want kept.');
  // In the chapter's order: the pacing note is on the first sentence.
  await expect(reader.getByRole('listitem').first()).toContainText('A quiet start.');
  await expect(reader.getByRole('listitem').nth(1)).toContainText('The cold garret lands');
  await reader.getByRole('button', { name: 'Show' }).nth(1).click();
  const selected = await page
    .getByLabel('Manuscript')
    .evaluate((el: HTMLTextAreaElement) => el.value.slice(el.selectionStart, el.selectionEnd));
  expect(selected).toBe('The garret 😀 was colder than the club had promised.');
  await expect(reader.getByRole('button', { name: 'Read again' })).toBeVisible();
});

test('keys: continue and accept, discard, move between chapters, and the palette', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  const editor = page.getByLabel('Manuscript');
  await editor.click();
  await page.keyboard.press('Control+Enter');
  await expect(page.getByText(STREAMED)).toBeVisible();
  await page.keyboard.press('Escape');
  // Gone from the page; the panel lists it as let go.
  await expect(page.getByTestId('suggestion')).toHaveCount(0);
  await expect(page.getByRole('region', { name: 'This session' })).toContainText('Let go');
  await page.keyboard.press('Control+Enter');
  await expect(page.getByRole('button', { name: 'Accept' })).toBeEnabled();
  await page.keyboard.press('Control+Enter');
  await expectToast(page, 'Added to your draft.');
  await expect.poll(async () => (await savedBook(request, id)).outline.chapters[0].content).toContain(STREAMED);

  await page.keyboard.press('Alt+PageDown');
  await expect(page).toHaveURL(new RegExp(`/write/${chapters[1]}$`));
  await page.keyboard.press('Alt+PageUp');
  await expect(page).toHaveURL(new RegExp(`/write/${chapters[0]}$`));

  // Ctrl+K: type a few letters, Enter.
  await page.keyboard.press('Control+k');
  const palette = page.getByRole('dialog', { name: 'Command palette' });
  await palette.getByLabel('Command', { exact: true }).fill('laurence b');
  await expect(palette.getByRole('option').first()).toContainText('3. The Laurence Boy');
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(new RegExp(`/write/${chapters[2]}$`));
  await page.keyboard.press('Control+k');
  await palette.getByLabel('Command', { exact: true }).fill('find and replace');
  await expect(palette.getByRole('option')).toHaveCount(0);
  await palette.getByLabel('Command', { exact: true }).fill('outline');
  await page.keyboard.press('Enter');
  // The outline's own commands are offered once it's on screen.
  await expect(page.getByRole('button', { name: 'Tools', exact: true })).toBeVisible();
  await page.keyboard.press('Control+k');
  await palette.getByLabel('Command', { exact: true }).fill('find and replace');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog', { name: 'Find and replace' })).toBeVisible();
});

test('a direction used twice comes back as a chip, and can be forgotten', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  const direction = page.getByLabel('Direction', { exact: true });
  const chips = page.getByRole('group', { name: 'Directions you use' });
  for (let i = 0; i < 2; i++) {
    await direction.fill('she lies about the letter');
    await page.getByRole('button', { name: 'Continue' }).click();
    await page.getByRole('button', { name: 'Discard' }).click();
  }
  await expect(chips.getByRole('button', { name: 'she lies about the letter', exact: true })).toBeVisible();
  await direction.fill('');
  await chips.getByRole('button', { name: 'she lies about the letter', exact: true }).click();
  await expect(direction).toHaveValue('she lies about the letter');
  await chips.getByRole('button', { name: 'Forget “she lies about the letter”' }).click();
  await expect(chips).toHaveCount(0);
});

test('a name in the text shows its bible card, and a new one can be added', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, {
    data: {
      characters: [
        {
          name: 'Jo',
          role: 'protagonist',
          description: 'A writer who keeps the light.',
          relationships: [{ with: 'Beth', is: 'sister' }],
        },
      ],
    },
  });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  const mark = page.locator('.name-mark', { hasText: 'Jo' }).first();
  const box = (await mark.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  const card = page.getByRole('tooltip', { name: 'Jo' });
  await expect(card).toContainText('A writer who keeps the light.');
  await expect(card).toContainText('Beth: sister');
  await card.getByRole('button', { name: 'Open in the bible' }).click();
  await expect(page).toHaveURL(/\/bible\?q=Jo/);
  await expect(page.getByRole('searchbox', { name: 'Search the bible' })).toHaveValue('Jo');

  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await selectInEditor(page, 'club');
  await page.getByRole('button', { name: 'as a place' }).click();
  await expectToast(page, 'Added “club” to the bible.');
  await expect.poll(async () => (await savedBook(request, id)).bible.locations.map((l: { name: string }) => l.name)).toContain('club');
});

test('margin notes: on a selection, kept from a first reader, shown and done', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await selectInEditor(page, 'colder than the club had promised');
  await writingTab(page, 'Write');
  await page.getByRole('button', { name: 'Add a note' }).click();
  const notes = page.getByRole('region', { name: 'Margin notes' });
  await notes.getByLabel('Note').fill('Which club? Name it.');
  await notes.getByRole('button', { name: 'Add note' }).click();
  await expect(notes.getByRole('listitem')).toHaveCount(1);
  await expect(page.locator('.note-mark')).toHaveText('colder than the club had promised');
  await expect
    .poll(async () => (await savedBook(request, id)).outline.chapters[0].marginNotes?.map((n: { text: string }) => n.text))
    .toEqual(['Which club? Name it.']);

  // Kept from the first reader's pacing note, on the first sentence.
  await writingTab(page, 'Check');
  const reader = page.getByRole('region', { name: 'First reader' });
  await reader.getByRole('button', { name: 'Read this chapter' }).click();
  await reader.getByRole('button', { name: 'Keep as a note' }).click();
  await writingTab(page, 'Notes');
  await expect(notes.getByRole('listitem')).toHaveCount(2);
  await expect(notes).toContainText('First reader');
  await notes.getByRole('listitem').nth(1).getByRole('button', { name: 'Show' }).click();
  const selected = await page
    .getByLabel('Manuscript')
    .evaluate((el: HTMLTextAreaElement) => el.value.slice(el.selectionStart, el.selectionEnd));
  expect(selected).toBe('Jo dipped the pen.');

  await notes.getByRole('button', { name: 'Done with the note: Which club? Name it.' }).click();
  await expect(notes.getByRole('listitem')).toHaveCount(1);
});

test('a daily goal, this session, focus mode, and the tally at home', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  const settings = await (await request.get('/api/settings')).json();
  await request.put('/api/settings', { data: { ...settings, goals: { dailyWords: 5000 } } });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  const status = page.getByLabel('Writing today');
  await expect(status).toContainText(/ \/ 5,000 today/);
  await expect(status).toContainText('min read');
  const editor = page.getByLabel('Manuscript');
  await editor.click();
  await page.keyboard.press('End');
  await page.keyboard.type(' Then the gulls came in, all of them, crying over the garret wall.');
  await expect(status).toContainText('+13 this session', { timeout: 10_000 });

  // Focus: only the text.
  await page.getByRole('button', { name: 'Focus', exact: true }).click();
  await expect(page.getByRole('navigation', { name: 'Main' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Continue' })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(page.getByRole('navigation', { name: 'Main' })).toBeVisible();
  await editor.click();
  await page.keyboard.press('Control+Shift+F');
  await expect(page.getByRole('button', { name: 'Leave focus (Esc)' })).toBeVisible();
  await page.getByRole('button', { name: 'Leave focus (Esc)' }).click();

  await page.goto('/#/');
  const tally = page.getByRole('region', { name: 'Your writing' });
  await expect(tally).toContainText('of 5,000');
  await expect(tally).toContainText('in a row');
  await request.put('/api/settings', { data: { ...settings, goals: { dailyWords: 0 } } });
});
