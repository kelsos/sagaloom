import { expect, test } from '@playwright/test';
import {
  bibleTab,
  chapterAction,
  choose,
  expectToast,
  lastPrompt,
  modelRequests,
  outlineTool,
  resetModel,
  savedBook,
  seedBook,
  writingTab,
} from './helpers';

test.beforeEach(async ({ request }) => resetModel(request));

const PROSE = [
  'She saw the lantern swing. The lantern creaked very slowly in the wind.',
  '“Where?”',
  '“There.”',
  '“Now?”',
  '“Yes.”',
  'Jo went.',
].join('\n');

test('prose marks: counted as you write, marked when turned on, each saying why', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request, { content: PROSE });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await writingTab(page, 'Check');
  const prose = page.getByRole('region', { name: 'Prose' });
  const echoes = prose.getByRole('button', { name: /^Echoes/ });
  await expect(echoes).toContainText('2');
  await expect(prose.getByRole('button', { name: /^Filter words/ })).toContainText('1');
  await expect(prose.getByRole('button', { name: /^Stacked adverbs/ })).toContainText('1');
  await expect(prose.getByRole('button', { name: /^Who is speaking/ })).toContainText('1');
  await expect(page.locator('.echo-mark')).toHaveCount(0);

  await echoes.click();
  await expect(echoes).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('.echo-mark')).toHaveText(['lantern', 'lantern']);
  await expect(page.locator('.echo-mark').nth(1)).toHaveAttribute('data-tip', '“lantern” used twice, 3 words apart');
  // The marks sit under the textarea: move the pointer there, as a reader would.
  const box = (await page.locator('.echo-mark').nth(1).boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await expect(page.getByRole('tooltip')).toHaveText('“lantern” used twice, 3 words apart');

  // Remembered on this device.
  await page.reload();
  await expect(page.locator('.echo-mark')).toHaveCount(2);
  await prose.getByRole('button', { name: /^Who is speaking/ }).click();
  await expect(page.locator('.speaker-mark')).toHaveText(['“Yes.”']);
});

test('a line that does not sound like its speaker is found, shown and marked', async ({ page, request }) => {
  const text = 'Jo looked up. “The evening light is a benediction upon the waters,” she said.\n“Get in,” Jo said.';
  const { id, chapters } = await seedBook(request, { content: text });
  await request.patch(`/api/books/${id}/bible`, {
    data: { characters: [{ name: 'Jo March', description: 'A writer.', voice: 'Plain, clipped, never flowery.' }] },
  });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await writingTab(page, 'Check');
  const prose = page.getByRole('region', { name: 'Prose' });
  await prose.getByRole('button', { name: 'Listen' }).click();
  const slips = prose.getByRole('list', { name: 'Lines out of voice' });
  await expect(slips).toContainText('Jo March: Ornate and formal.');
  await expect(prose).toContainText('2 lines of dialogue read');
  await expect(page.locator('.voice-mark')).toHaveText('The evening light is a benediction upon the waters,');
  await slips.getByRole('button', { name: 'Show' }).click();
  const selected = await page
    .getByLabel('Manuscript')
    .evaluate((el: HTMLTextAreaElement) => el.value.slice(el.selectionStart, el.selectionEnd));
  expect(selected).toBe('The evening light is a benediction upon the waters,');
  const prompt = (await modelRequests(request))[0]!.messages.map((m) => m.content).join('\n');
  expect(prompt).toContain('- Jo March: Plain, clipped, never flowery.');
});

test('what if: three directions, one written as the next continuation', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  const whatIf = page.getByRole('region', { name: 'What if' });
  await whatIf.getByRole('button', { name: 'Where could it go?' }).click();
  const ideas = whatIf.getByRole('listitem');
  await expect(ideas).toHaveCount(3);
  await expect(ideas.first()).toContainText('The map was never wrong');
  await ideas.nth(1).getByRole('button', { name: 'Use as the direction' }).click();
  await expect(page.getByLabel('Direction', { exact: true })).toHaveValue(/^The club comes early: They arrive/);
  await ideas.first().getByRole('button', { name: 'Write this' }).click();
  await expect(page.getByRole('button', { name: 'Accept' })).toBeVisible();
  expect(await lastPrompt(request)).toContain("Author's direction: The map was never wrong: Beth redrew it.");
});

test('reading unchanged text again brings back the last reading, unless asked afresh', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await writingTab(page, 'Check');
  const reader = page.getByRole('region', { name: 'First reader' });
  await reader.getByRole('button', { name: 'Read this chapter' }).click();
  await expect(reader).toContainText('The cold garret lands');
  const asked = (await modelRequests(request)).length;
  await page.reload();
  await reader.getByRole('button', { name: 'Read this chapter' }).click();
  await expect(reader).toContainText("The text hasn't changed since it was last read");
  expect((await modelRequests(request)).length).toBe(asked);
  await reader.getByRole('button', { name: 'Read again' }).click();
  await expect(reader).not.toContainText("hasn't changed since");
  expect((await modelRequests(request)).length).toBe(asked + 1);
});

test('a job runs on while you go elsewhere, shows in the tray, and says when it is done', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await choose(page.getByLabel('Model'), 'slow:1b');
  await writingTab(page, 'Check');
  await page.getByRole('region', { name: 'First reader' }).getByRole('button', { name: 'Read this chapter' }).click();
  await page.getByRole('link', { name: 'Bible' }).click();
  const tray = page.getByRole('button', { name: 'Running jobs' });
  await expect(tray).toHaveText(/1 running/);
  await tray.click();
  await expect(page.getByRole('dialog', { name: 'Running jobs' })).toContainText('First reader');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog', { name: 'Running jobs' })).toBeHidden();
  // The slow model takes eight seconds.
  await expect(page.locator('.fixed[aria-live=polite]').getByText('Finished: First reader.')).toBeVisible({ timeout: 15_000 });
  await expect(tray).toBeHidden();
  await page.locator('.fixed[aria-live=polite]').getByRole('button', { name: 'Open' }).click();
  await expect(page).toHaveURL(new RegExp(`/write/${chapters[0]}`));
  await expect(page.getByRole('region', { name: 'First reader' })).toContainText('The cold garret lands');
});

test('the whole book is checked chapter by chapter, its findings under each', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await request.put(`/api/books/${id}/chapters/${chapters[1]}`, { data: { content: 'The tide went out. Nothing else happened.' } });
  await request.patch(`/api/books/${id}/bible`, { data: { lore: [{ name: 'The garret', description: 'The garret never freezes.' }] } });
  await page.goto(`/#/book/${id}/outline`);
  await outlineTool(page, 'Check the book');
  const check = page.getByRole('dialog', { name: 'The whole book' });
  await check.getByRole('button', { name: 'Check the book' }).click();
  await expect(check.getByRole('status')).toHaveText(/Checked 2 of 2 chapters: 1 possible issue\./);
  const found = check.getByRole('list', { name: 'Found by chapter' }).getByRole('listitem');
  await expect(found).toHaveCount(1);
  await expect(found).toContainText('Playing Pilgrims');
  await expect(found).toContainText('The garret never freezes.');
  await expectToast(page, 'Checked the book: possible issues in 1 chapter.');
  // Kept with the chapter, as its own check would be.
  expect(Object.keys((await savedBook(request, id)).continuity ?? {})).toEqual(expect.arrayContaining([chapters[0], chapters[1]]));
  await found.getByRole('button', { name: 'Open' }).click();
  await expect(page).toHaveURL(new RegExp(`/write/${chapters[0]}`));
  await expect(page.getByRole('region', { name: 'Continuity' })).toContainText('The garret never freezes.');
});

test('pacing: each chapter counted, and what stands out said in words', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  const talk = '“Go,” she said. “Now.” ';
  const slow = 'The long grey shore ran on past the garret wall and the boats and the nets. ';
  const outline = await (await request.get(`/api/books/${id}/outline`)).json();
  outline.chapters.push({ title: 'Fourth' }, { title: 'Fifth' }, { title: 'Sixth' }, { title: 'Seventh' });
  const saved = await (await request.put(`/api/books/${id}/outline`, { data: outline })).json();
  const ids: string[] = saved.chapters.map((c: { id: string }) => c.id);
  const texts = [talk.repeat(20), slow.repeat(8), slow.repeat(8), slow.repeat(8), talk.repeat(70), talk.repeat(20), talk.repeat(20)];
  for (const [i, content] of texts.entries()) await request.put(`/api/books/${id}/chapters/${ids[i]}`, { data: { content } });
  expect(ids[0]).toBe(chapters[0]);
  await page.goto(`/#/book/${id}/outline`);
  await page.getByRole('button', { name: 'pacing' }).click();
  const pacing = page.getByRole('region', { name: 'Pacing' });
  const notes = pacing.getByRole('list', { name: 'What stands out' });
  await expect(notes).toContainText('“Fifth” is 2.2× as long as most chapters.');
  await expect(notes).toContainText('3 slow chapters in a row, from “A Merry Christmas” to “Fourth”');
  await expect(pacing.getByLabel('280 words', { exact: true })).toBeVisible();
  await pacing.getByRole('button', { name: /Fifth/ }).click();
  await expect(page).toHaveURL(new RegExp(`/write/${ids[4]}`));
});

test('a submission kit is written from the outline, checked, and kept', async ({ page, request }) => {
  const { id } = await seedBook(request);
  const outline = await (await request.get(`/api/books/${id}/outline`)).json();
  outline.chapters[1].summary = 'The tide goes out on Concord.';
  await request.put(`/api/books/${id}/outline`, { data: outline });
  await request.patch(`/api/books/${id}/bible`, {
    data: {
      characters: [
        { name: 'Jo March', description: 'A writer.' },
        { name: 'Beth March', description: 'Her sister.' },
      ],
    },
  });
  await page.goto(`/#/book/${id}/outline`);
  await outlineTool(page, 'Submission kit');
  const kit = page.getByRole('dialog', { name: 'Submission kit' });
  await expect(kit.getByRole('tabpanel')).toContainText('Jo March writes plays in Concord');
  await expect(kit).toContainText('Names the book never uses: Brooke.');
  await kit.getByRole('tab', { name: 'Blurb' }).click();
  await expect(kit.getByRole('tabpanel')).toContainText('Every map Jo draws comes true.');
  await expect(kit).toContainText('nothing contradicts it');
  const asked = (await modelRequests(request)).length;
  const synopsis = (await modelRequests(request)).find((r) => r.messages.some((m) => m.content.includes('one-page synopsis')))!;
  expect(synopsis.messages[1]!.content).toContain('2. A Merry Christmas: The tide goes out on Concord.');
  await kit.getByRole('button', { name: 'Close' }).last().click();

  // Again on an unchanged book: the same kit, at once.
  await page.reload();
  await outlineTool(page, 'Submission kit');
  await expect(page.getByRole('dialog', { name: 'Submission kit' })).toContainText("the outline and bible haven't changed");
  expect((await modelRequests(request)).length).toBe(asked);
});

test('names are offered for the setting, leaving out ones that sound like the cast', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, {
    data: {
      characters: [
        { name: 'Jo March', description: '' },
        { name: 'Beth March', description: '' },
      ],
    },
  });
  await page.goto(`/#/book/${id}/bible`);
  await bibleTab(page, 'Add from…');
  const names = page.getByRole('region', { name: 'Names' });
  await names.getByLabel("Who or what it's for").fill('A ferryman');
  await names.getByRole('button', { name: 'Suggest names' }).click();
  const offered = names.getByRole('group', { name: 'Suggested names' });
  await expect(offered.getByRole('button')).toHaveText(['Tobiah Wren', 'Ysolde Carr', 'Corrin Bale']);
  await expect(names).toContainText('Left out: Joy Holt (sounds like Jo March), Betty Dunmore (sounds like Beth March).');
  await offered.getByRole('button', { name: 'Tobiah Wren' }).click();
  await expectToast(page, 'Added “Tobiah Wren” to the bible.');
  await expect
    .poll(async () => (await savedBook(request, id)).bible.characters.map((c: { name: string }) => c.name))
    .toContain('Tobiah Wren');
  expect(await lastPrompt(request)).toContain('NAMES THE BOOK ALREADY HAS: Jo March, Beth March');
});

test('a version is kept by hand under a name', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await chapterAction(page, 'Drafts');
  const drafts = page.getByRole('dialog', { name: /Drafts of/ });
  await drafts.getByLabel('Name for this version').fill('Before the ending changed');
  await drafts.getByRole('button', { name: 'Keep this version' }).click();
  await expectToast(page, 'Kept this version.');
  await expect(drafts.getByRole('list', { name: 'Drafts' })).toContainText('Before the ending changed');
  await drafts.getByRole('button', { name: 'Keep this version' }).click();
  await expectToast(page, 'This version is already kept.');
});
