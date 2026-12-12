import { expect, test, type Page } from '@playwright/test';
import { MODEL, bibleTab, choose, expectToast, lastPrompt, modelRequests, resetModel, savedBook, seedBook, writingTab } from './helpers';

test.beforeEach(async ({ request }) => resetModel(request));

const section = (page: Page, name: string) => page.locator('section', { has: page.getByRole('heading', { name }) });

test('the bible saves itself, and a fold never undoes an edit', async ({ page, request }) => {
  const long = Array.from({ length: 260 }, (_, i) => `word${i}`).join(' ');
  const { id } = await seedBook(request, { content: long });
  await page.goto(`/#/book/${id}/bible`);
  await bibleTab(page, 'Style');
  const tone = page.getByPlaceholder(/^Wry/);
  await tone.fill('Salt-bitten');
  await bibleTab(page, 'Story so far');
  await expect(page.getByText('1 written chapter not in the story so far yet.')).toBeVisible();
  await page.getByRole('button', { name: /Update from written chapters/ }).click();
  await expectToast(page, 'Added 1 chapter to the story so far.');
  const recap = page.getByRole('textbox', { name: /^Recap of / });
  await expect(recap).toHaveValue('Jo wrote a play; the play came true. Beth noticed.');
  await expect(tone).toHaveValue('Salt-bitten');

  await expect(page.getByText('saved', { exact: true })).toBeVisible();
  await expect
    .poll(async () => (await savedBook(request, id)).bible)
    .toMatchObject({ tone: 'Salt-bitten', runningSummary: expect.stringContaining('Jo wrote a play') });
  expect((await savedBook(request, id)).outline.chapters[0].summarizedWords).toBe(260);

  // The recap is the author's to change, and is saved with the chapter.
  await recap.fill('Jo wrote a play, and Beth saw it come true.');
  await expect
    .poll(async () => (await savedBook(request, id)).outline.chapters[0].recap)
    .toBe('Jo wrote a play, and Beth saw it come true.');
});

test('a finished act gets a recap, and saving the outline keeps it', async ({ page, request }) => {
  const words = (who: string) => Array.from({ length: 130 }, (_, i) => (i ? `word${i}` : who)).join(' ');
  const { id, chapters } = await seedBook(request, { content: words('Jo') });
  for (const [i, who] of [
    [1, 'Meg'],
    [2, 'Laurie'],
  ] as const) {
    await request.put(`/api/books/${id}/chapters/${chapters[i]}`, { data: { content: words(who) } });
  }
  await page.goto(`/#/book/${id}/bible`);
  await bibleTab(page, 'Story so far');
  await page.getByRole('button', { name: /Update from written chapters/ }).click();
  await expectToast(page, 'Added 3 chapters to the story so far.');
  // All three chapters are in the first act, so it's recapped as a whole too.
  const act = await savedBook(request, id).then((b) => b.outline.acts[0]);
  expect(act.recap).toBe('Jo wrote a play; the play came true. Beth noticed.');
  expect(act.recapPrint).toBeTruthy();

  // An edit saves the whole outline from the editor; what the fold wrote stays.
  await page
    .getByRole('textbox', { name: /^Recap of / })
    .first()
    .fill('Jo wrote a play, and Beth saw it come true.');
  await expect
    .poll(async () => (await savedBook(request, id)).outline.chapters[0].recap)
    .toBe('Jo wrote a play, and Beth saw it come true.');
  const saved = (await savedBook(request, id)).outline;
  expect(saved.acts[0].recap).toBe(act.recap);
  expect(saved.chapters[1].recapParts).toEqual([{ print: expect.any(String), recap: expect.any(String) }]);
});

test('a chapter rewritten without growing is recapped again', async ({ page, request }) => {
  const paragraphs = (who: string) =>
    Array.from({ length: 4 }, (_, i) => Array.from({ length: 65 }, (__, j) => (j ? `word${i}x${j}` : who)).join(' ')).join('\n\n');
  const { id, chapters } = await seedBook(request, { content: paragraphs('Jo') });
  await page.goto(`/#/book/${id}/bible`);
  await bibleTab(page, 'Story so far');
  await page.getByRole('button', { name: /Update from written chapters/ }).click();
  await expectToast(page, 'Added 1 chapter to the story so far.');
  const before = (await savedBook(request, id)).outline.chapters[0].summarizedPrint;
  expect(before).toHaveLength(4);

  // Same length, but half of it is new: the recap no longer tells it.
  const rewritten = paragraphs('Jo').split('\n\n');
  rewritten[1] = rewritten[1]!.replace(/word1x/g, 'garret');
  rewritten[2] = rewritten[2]!.replace(/word2x/g, 'attic');
  await request.put(`/api/books/${id}/chapters/${chapters[0]}`, { data: { content: rewritten.join('\n\n') } });
  await page.reload();
  await bibleTab(page, 'Story so far');
  await expect(page.getByText('1 written chapter not in the story so far yet.')).toBeVisible();
  await page.getByRole('button', { name: /Update from written chapters/ }).click();
  await expectToast(page, 'Added 1 chapter to the story so far.');
  const after = (await savedBook(request, id)).outline.chapters[0].summarizedPrint;
  expect(after).toHaveLength(4);
  expect(after.filter((h: string) => before.includes(h))).toHaveLength(2);
});

test('characters can be added and removed', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await page.goto(`/#/book/${id}/bible`);
  const characters = section(page, 'Characters');
  await characters.getByRole('button', { name: 'Add', exact: true }).click();
  await characters.getByLabel('Name').fill('Jo');
  await characters.getByLabel('Role').fill('protagonist');
  await expect
    .poll(async () => (await savedBook(request, id)).bible.characters)
    .toEqual([expect.objectContaining({ name: 'Jo', role: 'protagonist' })]);

  await characters.getByRole('button', { name: 'Remove Jo' }).click();
  await expect.poll(async () => (await savedBook(request, id)).bible.characters).toEqual([]);
});

test('aliases, lore and the timeline are kept and reach the model', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/bible`);

  const characters = section(page, 'Characters');
  await characters.getByRole('button', { name: 'Add', exact: true }).click();
  await characters.getByLabel('Name').fill('Jo');
  await characters.getByLabel('Also called').fill('the writer, Josephine');
  await characters.getByLabel('Also called').blur();
  await characters.getByLabel('Description').fill('A writer of plays.');
  await characters.getByRole('button', { name: 'Add a relationship for Jo' }).click();
  // Beth isn't in the bible yet, so she's typed in.
  await choose(characters.getByLabel('Related to'), { label: 'Someone else…' });
  await expect(characters.getByLabel('Related to')).toBeFocused();
  await characters.getByLabel('Related to').fill('Beth');
  await characters.getByLabel('Relationship', { exact: true }).fill('her sister, who owes her money');

  const lore = section(page, 'Lore and rules');
  await lore.getByRole('button', { name: 'Add', exact: true }).click();
  await lore.getByLabel('Name').fill('Ink');
  await lore.getByLabel('Description').fill('Ink remembers what it draws.');

  const timeline = section(page, 'Timeline');
  await timeline.getByRole('button', { name: 'Add event' }).click();
  await timeline.getByLabel('When').fill('Winter');
  await timeline.getByLabel('What happened').fill('The garret freezes.');
  await choose(timeline.getByLabel('Tied to a chapter'), { label: 'Playing Pilgrims' });

  await expect
    .poll(async () => (await savedBook(request, id)).bible)
    .toMatchObject({
      characters: [
        {
          name: 'Jo',
          aliases: ['the writer', 'Josephine'],
          description: 'A writer of plays.',
          relationships: [{ with: 'Beth', is: 'her sister, who owes her money' }],
        },
      ],
      lore: [{ name: 'Ink', description: 'Ink remembers what it draws.' }],
      timeline: [{ when: 'Winter', what: 'The garret freezes.', chapter: chapters[0] }],
    });

  // Cards fold down to a line, and the search narrows every list.
  await characters.getByRole('button', { name: 'Collapse Jo' }).click();
  await expect(characters.getByLabel('Description')).toBeHidden();
  await expect(characters.getByText('also the writer, Josephine.')).toBeVisible();
  await page.getByLabel('Search the bible').fill('garret');
  await expect(characters.getByText('No matches.')).toBeVisible();
  await expect(timeline.getByLabel('What happened')).toHaveValue('The garret freezes.');

  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByRole('button', { name: 'Accept' })).toBeVisible();
  const prompt = await lastPrompt(request);
  expect(prompt).toContain(
    '- Jo (also called the writer, Josephine): A writer of plays. Relationships: Beth: her sister, who owes her money.',
  );
  expect(prompt).toContain('LORE / RULES:\n- Ink: Ink remembers what it draws.');
  expect(prompt).toContain('- Winter: The garret freezes.');
});

test('renaming a character carries their relationships with them', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, {
    data: {
      characters: [
        { name: 'Jo', relationships: [{ with: 'Beth', is: 'sister' }] },
        { name: 'Beth', relationships: [] },
      ],
    },
  });
  await page.goto(`/#/book/${id}/bible`);
  // Others in the bible are picked from a list.
  const jo = section(page, 'Characters').getByRole('group').first();
  await jo.getByRole('button', { name: 'Expand Jo' }).click();
  await expect(jo.getByLabel('Related to')).toHaveAttribute('data-value', 'Beth');
  await jo.getByLabel('Related to').click();
  await expect(page.getByRole('listbox').getByRole('option')).toHaveText(['Beth', 'Someone else…']);
  await page.keyboard.press('Escape');
  const beth = section(page, 'Characters').getByRole('group').nth(1);
  await expect(beth.getByLabel('Name')).toHaveValue('Beth');
  await beth.getByLabel('Name').fill('Elizabeth');
  await beth.getByLabel('Name').blur();
  await expect
    .poll(async () =>
      (await savedBook(request, id)).bible.characters.map((c: { name: string; relationships: unknown }) => [c.name, c.relationships]),
    )
    .toEqual([
      ['Jo', [{ with: 'Elizabeth', is: 'sister' }]],
      ['Elizabeth', []],
    ]);
});

test('a scene gets the bible entries it names, plus the pinned ones', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request, { content: 'Josephine met the archivist at Orchard House.' });
  const extras = Array.from({ length: 8 }, (_, i) => ({ name: `Stranger${i}`, description: 'nobody here' }));
  await request.patch(`/api/books/${id}/bible`, {
    data: {
      characters: [
        { name: 'Jo March', aliases: ['Josephine'], description: 'A writer.' },
        { name: 'Beth', aliases: ['the archivist'], description: 'Keeps the records.' },
        { name: 'Hannah', description: 'The club master.' },
        ...extras,
      ],
      locations: [
        { name: 'Orchard House', description: 'Tar and gulls.' },
        { name: 'Hillside', description: 'Far away.' },
      ],
    },
  });
  await page.goto(`/#/book/${id}/bible`);
  await section(page, 'Characters').getByRole('button', { name: 'Always send Hannah' }).click();
  await expect.poll(async () => (await savedBook(request, id)).bible.characters[2].always).toBe(true);

  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByText('From the bible: Jo March, Beth, Hannah, Orchard House (4 of 13')).toBeVisible();
  const prompt = await lastPrompt(request);
  expect(prompt).toContain('- Beth (also called the archivist): Keeps the records.');
  expect(prompt).toContain('- Hannah: The club master.');
  expect(prompt).not.toContain('Stranger');
  expect(prompt).not.toContain('Hillside');
});

test('a chapter is read for bible changes, and each is taken or skipped', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, {
    data: {
      characters: [
        { name: 'Jo', description: 'A writer of plays.', relationships: [] },
        { name: 'Beth', description: 'Keeps the records.', relationships: [] },
      ],
    },
  });
  await page.goto(`/#/book/${id}/bible`);
  await bibleTab(page, 'Add from…');
  const panel = page.getByRole('region', { name: 'Update from a chapter' });
  await panel.getByRole('button', { name: 'Read it' }).click();
  // Jo, Laurie, Ink and the event; the made-up fact and the pen are dropped.
  await expect(panel.getByText('From “Playing Pilgrims”: 4 to review.')).toBeVisible();
  await expect(panel.getByRole('listitem', { name: /pen/ })).toHaveCount(0);

  const jo = panel.getByRole('listitem', { name: 'Character updated: Jo' });
  await expect(jo).toContainText('Now: A writer of plays.');
  await expect(jo).not.toContainText('duchess');
  // Each fact shows the sentence it came from, and can be left out.
  const promised = jo.getByRole('checkbox', { name: /^The club had promised Jo the garret/ });
  await expect(promised).toBeChecked();
  await expect(jo.getByText('The garret 😀 was colder than the club had promised.', { exact: true })).toBeVisible();
  // The model says this one happens here: it holds from this chapter on.
  await expect(jo.getByRole('checkbox', { name: 'Happens in this chapter: Jo dipped the pen.' })).toBeChecked();
  await expect(jo.getByRole('checkbox', { name: /Happens in this chapter: The club/ })).not.toBeChecked();
  await jo.getByRole('button', { name: 'Add 2 facts' }).click();
  await panel.getByRole('listitem', { name: 'Lore new: Ink' }).getByRole('button', { name: 'Skip' }).click();
  await panel.getByRole('button', { name: 'Accept all' }).click();
  await expect(panel.getByText('Nothing left to review from “Playing Pilgrims”.')).toBeVisible();

  await expect
    .poll(async () => (await savedBook(request, id)).bible)
    .toMatchObject({
      characters: [
        {
          name: 'Jo',
          description: 'A writer of plays. The club had promised Jo the garret.',
          changes: [{ chapter: chapters[0], fact: 'Jo dipped the pen.' }],
        },
        { name: 'Beth', description: 'Keeps the records.' },
        { name: 'Laurie', description: 'Laurie found the garret colder than promised.' },
      ],
      lore: [],
      timeline: [{ when: 'Dawn', what: 'The garret freezes over.', chapter: chapters[0] }],
    });
});

test('plot threads are read from the text, and a planned one that is missing is noted', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  const [first] = chapters as [string];
  await request.patch(`/api/books/${id}/bible`, {
    data: {
      threads: [
        { id: 'th-a', name: "The club's promise", note: 'Will they keep it?', chapters: { [first]: 'setup' } },
        { id: 'th-b', name: 'The lost map', note: '', chapters: { [first]: 'payoff' } },
      ],
    },
  });
  await page.goto(`/#/book/${id}/bible`);
  await bibleTab(page, 'Add from…');
  const panel = page.getByRole('region', { name: 'Update from a chapter' });
  await panel.getByRole('button', { name: 'Read it' }).click();
  const thread = panel.getByRole('listitem', { name: "Thread: The club's promise" });
  await expect(thread).toContainText('This chapter moves it on; the board says it sets it up.');
  await expect(thread).toContainText('The garret 😀 was colder than the club had promised.');
  await expect(panel.getByRole('listitem', { name: 'Thread: The lost map' })).toHaveCount(0);
  await thread.getByRole('button', { name: 'Mark it' }).click();
  await expect.poll(async () => (await savedBook(request, id)).bible.threads[0].chapters).toEqual({ [first]: 'advance' });

  // The board says this chapter pays off the map; the text never touches it.
  await page.goto(`/#/book/${id}/write/${first}`);
  await writingTab(page, 'Check');
  const check = page.getByRole('region', { name: 'Continuity' });
  await check.getByRole('button', { name: 'Check' }).click();
  await expect(check.getByRole('list', { name: 'Plot threads missing' })).toHaveText(
    "Planned to pay off “The lost map” here, but the text doesn't seem to touch it.",
  );
});

test('a change holds from its chapter on: earlier chapters never hear of it', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await request.put(`/api/books/${id}/chapters/${chapters[1]}`, { data: { content: 'Jo walked the quay.' } });
  await request.patch(`/api/books/${id}/bible`, {
    data: {
      characters: [
        { name: 'Jo', description: 'A writer.', relationships: [], changes: [{ chapter: chapters[2], fact: 'Jo is in Varrow.' }] },
      ],
    },
  });
  // Added on the entry: from the second chapter, she has lost the pen.
  await page.goto(`/#/book/${id}/bible`);
  await page.getByRole('button', { name: 'Expand Jo' }).click();
  await page.getByRole('button', { name: 'Add a change for Jo' }).click();
  await choose(page.getByLabel('From chapter').last(), { label: 'From A Merry Christmas' });
  await page.getByLabel('Change', { exact: true }).last().fill('Jo has lost the pen.');
  await expect
    .poll(async () => (await savedBook(request, id)).bible.characters[0].changes)
    .toEqual([
      { chapter: chapters[2], fact: 'Jo is in Varrow.' },
      { chapter: chapters[1], fact: 'Jo has lost the pen.' },
    ]);

  const write = async (ch: string) => {
    await page.goto(`/#/book/${id}/write/${ch}`);
    // Started in an empty chapter, continued in one with text.
    await page.getByRole('button', { name: /^(Start|Continue)$/ }).click();
    await expect(page.getByRole('button', { name: 'Accept' })).toBeVisible();
    return lastPrompt(request);
  };
  const first = await write(chapters[0]!);
  expect(first).toContain('- Jo: A writer.\n');
  expect(first).not.toContain('lost the pen');
  const second = await write(chapters[1]!);
  expect(second).toContain('In this chapter: Jo has lost the pen.');
  expect(second).not.toContain('Varrow');
  const third = await write(chapters[2]!);
  expect(third).toContain('Since “A Merry Christmas”: Jo has lost the pen.');
  expect(third).toContain('In this chapter: Jo is in Varrow.');
});

test('the continuity check points at the words it means, marks them, and is kept', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, { data: { lore: [{ name: 'The garret', description: 'The garret never freezes.' }] } });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await writingTab(page, 'Check');
  const check = page.getByRole('region', { name: 'Continuity' });
  await check.getByRole('button', { name: 'Check against the bible' }).click();
  // Of four found, one quotes words not in the text, one the second check
  // rejects, and one only says something is new: one is left.
  await expect(check.getByRole('listitem')).toHaveCount(1);
  await expect(check).toContainText('The garret never freezes.');
  await expect(check).toContainText('Bible: The garret never freezes.');
  // Best of three: two agreeing answers settle each, so two questions each.
  const checks = (await modelRequests(request)).filter((r) => r.messages.at(-1)!.content.includes('SENTENCE from the novel'));
  expect(checks).toHaveLength(4);
  // Marked in the text itself.
  await expect(page.locator('.issue-mark')).toHaveText('The garret 😀 was colder');
  await check.getByRole('button', { name: 'Show' }).click();
  const selected = await page
    .getByLabel('Manuscript')
    .evaluate((el: HTMLTextAreaElement) => el.value.slice(el.selectionStart, el.selectionEnd));
  expect(selected).toBe('The garret 😀 was colder');
  await writingTab(page, 'Write');
  await expect(page.getByText('5 words selected')).toBeVisible();

  // Kept with the book: there after a reload, saying when.
  await page.reload();
  await writingTab(page, 'Check');
  await expect(check).toContainText(/Checked today at/);
  await expect(page.locator('.issue-mark')).toHaveText('The garret 😀 was colder');

  // Typed over since: the issue says so instead of selecting the wrong words.
  await page.getByLabel('Manuscript').fill('Jo dipped the pen. The tide was out.');
  await expect(check.getByText('The passage has changed since.')).toBeVisible();
  await expect(check).toContainText('before your latest changes');
  await expect(page.locator('.issue-mark')).toHaveCount(0);
  await check.getByRole('button', { name: 'Dismiss' }).click();
  await expect(check.getByRole('listitem')).toHaveCount(0);
});

test('continuity is checked on leaving a chapter only when asked to be', async ({ page, request }) => {
  const long = `${Array.from({ length: 130 }, (_, i) => `word${i}`).join(' ')}. The garret 😀 was colder than the club had promised.`;
  const { id, chapters } = await seedBook(request, { content: long });
  await request.patch(`/api/books/${id}/bible`, { data: { lore: [{ name: 'The garret', description: 'The garret never freezes.' }] } });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  // Off by default: leaving checks nothing.
  await expect(page.getByLabel('Chapter title')).toHaveValue('Playing Pilgrims');
  await page
    .getByRole('link', { name: /A Merry Christmas/ })
    .first()
    .click();
  await expect(page.getByLabel('Chapter title')).toHaveValue('A Merry Christmas');
  await page.waitForTimeout(1500);
  expect((await savedBook(request, id)).continuity?.[chapters[0]!]).toBeUndefined();

  // Turned on in Settings, it checks in the background.
  const settings = await (await request.get('/api/settings')).json();
  await request.put('/api/settings', { data: { ...settings, context: { ...settings.context, autoContinuity: true } } });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await page.reload();
  // Only once the chapter is open does following a link leave it.
  await expect(page.getByLabel('Chapter title')).toHaveValue('Playing Pilgrims');
  await page
    .getByRole('link', { name: /A Merry Christmas/ })
    .first()
    .click();
  // It waits for the chapter's save and fold first, so allow it time.
  await expect.poll(async () => (await savedBook(request, id)).continuity?.[chapters[0]!]?.issues, { timeout: 15_000 }).toHaveLength(1);
  await expectToast(page, '“Playing Pilgrims”: 1 possible continuity issue.');
  // The toast takes you there; unchanged since, so leaving it again doesn't check it again.
  await page.locator('.fixed[aria-live=polite]').getByRole('button', { name: 'Open' }).click();
  await expect(page.getByLabel('Chapter title')).toHaveValue('Playing Pilgrims');
  await expect(page.locator('.issue-mark')).toHaveText('The garret 😀 was colder');
  await expect(page.getByRole('region', { name: 'Continuity' })).toContainText(/Checked today at/);
  const before = (await modelRequests(request)).length;
  await page
    .getByRole('link', { name: /A Merry Christmas/ })
    .first()
    .click();
  await expect(page.getByLabel('Chapter title')).toHaveValue('A Merry Christmas');
  expect((await modelRequests(request)).length).toBe(before);
  await request.post('/api/settings/reset');
});

test('fan fiction says what departs from canon, and the model is told the bible wins', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, {
    data: { characters: [{ name: 'Jo', description: 'A writer of plays.', relationships: [] }] },
  });
  await page.goto(`/#/book/${id}/bible`);
  const characters = section(page, 'Characters');
  await characters.getByRole('button', { name: 'Expand Jo' }).click();
  // No canon field until the book is fan fiction.
  await expect(characters.getByLabel('Unlike canon')).toHaveCount(0);

  await bibleTab(page, 'Add from…');
  const fanfic = page.getByRole('region', { name: 'Fan fiction' });
  await fanfic.getByLabel('Fan fiction of').fill('Good Wives');
  await fanfic.getByLabel('Where this story departs from canon').fill('Beth never drowned.');
  await bibleTab(page, 'Entries');
  await characters.getByLabel('Unlike canon').fill('Left the club at twelve.');
  await expect
    .poll(async () => (await savedBook(request, id)).bible)
    .toMatchObject({
      fandom: 'Good Wives',
      divergence: 'Beth never drowned.',
      characters: [{ name: 'Jo', divergence: 'Left the club at twelve.' }],
    });

  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByRole('button', { name: 'Accept' })).toBeVisible();
  const [write] = (await modelRequests(request)).slice(-1);
  expect(write!.messages[0]!.content).toContain('where the Story Bible differs from canon, the Story Bible is right');
  const prompt = write!.messages.at(-1)!.content;
  expect(prompt).toContain('# FAN FICTION\nThis is fan fiction of Good Wives.');
  expect(prompt).toContain('Where this story departs from canon: Beth never drowned.');
  expect(prompt).toContain('- Jo: A writer of plays. In this story, unlike canon: Left the club at twelve.');

  await writingTab(page, 'Check');
  await page.getByRole('region', { name: 'Continuity' }).getByRole('button', { name: 'Check against the bible' }).click();
  await expect(page.getByRole('region', { name: 'Continuity' })).toContainText('No contradictions found.');
  const check = (await modelRequests(request)).find((r) => r.messages.at(-1)!.content.includes('CHECK THIS CHAPTER AGAINST THE BIBLE'))!;
  expect(check.messages.at(-1)!.content).toContain('a sentence that goes back to canon where this story departs from it');
});

test('a character comes in from a wiki, fact by fact, with its source', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await page.goto(`/#/book/${id}/bible`);
  await bibleTab(page, 'Add from…');
  const wiki = page.getByRole('region', { name: 'From a wiki' });
  await wiki.getByLabel('Wiki', { exact: true }).fill(`${MODEL}/wiki`);
  await wiki.getByLabel('Look up on the wiki').fill('writer');
  await wiki.getByRole('button', { name: 'Search' }).click();
  await expect(wiki.getByRole('list', { name: 'Wiki results' })).toContainText('A writer of plays');
  await wiki.getByRole('button', { name: 'Read Jo March' }).click();

  const card = wiki.getByRole('listitem', { name: 'Character new: Jo March' });
  // Facts read from the page (the made-up one is gone), her look and her
  // sister from the infobox (the sister in the page's words), how she
  // speaks, and her line.
  await expect(card.getByRole('checkbox', { name: 'Look: Eyes: Grey.' })).toBeChecked();
  await expect(card).not.toContainText('Family:');
  await expect(card).toContainText('She learned the trade from her mother.');
  await expect(card).not.toContainText('queen');
  await expect(card.getByRole('checkbox', { name: /Beth March: her younger sister/ })).toBeChecked();
  await expect(card.getByRole('checkbox', { name: 'Jo March speaks rarely and plainly.' })).toBeChecked();
  await expect(card.getByRole('checkbox', { name: "“The coast moves. I don't.”" })).toBeChecked();
  await expect(card.getByRole('checkbox')).toHaveCount(7);
  await expect(card.getByRole('link', { name: `${MODEL.replace('http://', '')}/wiki/Jo_March` })).toHaveAttribute(
    'href',
    `${MODEL}/wiki/Jo_March`,
  );
  await card.getByRole('checkbox', { name: /learned the trade/ }).uncheck();
  await card.getByRole('button', { name: 'Add Jo March' }).click();
  await expect(card, 'the card goes once it is added').toBeHidden();

  await expect
    .poll(async () => (await savedBook(request, id)).bible)
    .toMatchObject({
      wiki: `${MODEL}/wiki`,
      characters: [
        {
          name: 'Jo March',
          description: 'Jo March is a writer of plays in Concord. Jo March is stubborn.',
          look: 'Eyes: Grey.',
          sources: [`${MODEL}/wiki/Jo_March`],
          relationships: [{ with: 'Beth March', is: 'her younger sister' }],
          voice: 'Jo March speaks rarely and plainly.',
          lines: ["The coast moves. I don't."],
        },
      ],
    });
});

test('several wiki pages can be read in one go, each its own card', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await page.goto(`/#/book/${id}/bible`);
  await bibleTab(page, 'Add from…');
  const wiki = page.getByRole('region', { name: 'From a wiki' });
  await wiki.getByLabel('Wiki', { exact: true }).fill(`${MODEL}/wiki`);
  await wiki.getByLabel('Look up on the wiki').fill('March');
  await wiki.getByRole('button', { name: 'Search' }).click();
  await wiki.getByRole('checkbox', { name: 'Pick Jo March' }).check();
  await wiki.getByRole('checkbox', { name: 'Pick Beth March' }).check();
  await wiki.getByRole('button', { name: 'Read the 2 picked' }).click();
  await expect(wiki.getByRole('listitem', { name: 'Character new: Jo March' })).toBeVisible();
  const beth = wiki.getByRole('listitem', { name: 'Character new: Beth March' });
  await expect(beth).toContainText('Beth March is the archivist of Concord.');
  await beth.getByRole('button', { name: 'Add Beth March' }).click();
  await expect
    .poll(async () => (await savedBook(request, id)).bible.characters.map((c: { name: string }) => c.name))
    .toEqual(['Beth March']);
  await expect(beth).toBeHidden();
  await expect(wiki.getByRole('listitem', { name: 'Character new: Jo March' })).toBeVisible();
});

test('a wiki page can go to a character the bible calls by a shorter name', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, {
    data: { characters: [{ name: 'Jo', description: 'A writer.', relationships: [] }] },
  });
  await page.goto(`/#/book/${id}/bible`);
  await bibleTab(page, 'Add from…');
  const wiki = page.getByRole('region', { name: 'From a wiki' });
  await wiki.getByLabel('Wiki', { exact: true }).fill(`${MODEL}/wiki`);
  await wiki.getByLabel('Look up on the wiki').fill('writer');
  await wiki.getByRole('button', { name: 'Search' }).click();
  await wiki.getByRole('button', { name: 'Read Jo March' }).click();

  // "Jo" in the bible is likely the wiki's "Jo March": offered first.
  const card = wiki.getByRole('listitem', { name: 'Character new: Jo March' });
  await expect(card.getByRole('combobox', { name: 'Add as' })).toContainText('To Jo');
  await card.getByRole('button', { name: 'Add to Jo' }).click();
  await expect(card).toBeHidden();
  // Back to the results, for the next page, with this one marked.
  const results = wiki.getByRole('list', { name: 'Wiki results' });
  await expect(results.getByRole('listitem').filter({ hasText: 'Jo March' })).toContainText('Added');
  await expect(results.getByRole('button', { name: 'Read Jo March' })).toBeVisible();

  await expect
    .poll(async () => (await savedBook(request, id)).bible.characters)
    .toMatchObject([
      {
        name: 'Jo',
        aliases: ['Jo March'],
        description: expect.stringMatching(/^A writer\. .*Jo March is stubborn\.$/),
        look: 'Eyes: Grey.',
        relationships: [{ with: 'Beth March' }],
      },
    ]);
});

test("a character's voice and lines go with them into the scene", async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, {
    data: { characters: [{ name: 'Jo', description: 'A writer of plays.', relationships: [] }] },
  });
  await page.goto(`/#/book/${id}/bible`);
  const characters = section(page, 'Characters');
  await characters.getByRole('button', { name: 'Expand Jo' }).click();
  await characters.getByLabel('Voice').fill('Short, dry, never asks a question.');
  await characters.getByLabel("Lines they'd say").fill('Sit. Drink it.\n\nThe tide waits for nobody.');
  await characters.getByLabel("Lines they'd say").blur();
  await expect
    .poll(async () => (await savedBook(request, id)).bible.characters[0])
    .toMatchObject({ voice: 'Short, dry, never asks a question.', lines: ['Sit. Drink it.', 'The tide waits for nobody.'] });

  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByRole('button', { name: 'Accept' })).toBeVisible();
  const [write] = (await modelRequests(request)).slice(-1);
  expect(write!.messages[0]!.content).toContain('never reuse those lines');
  expect(write!.messages.at(-1)!.content).toContain(
    "- Jo: A writer of plays. Voice: Short, dry, never asks a question. Lines they'd say: “Sit. Drink it.” / “The tide waits for nobody.”",
  );
});

test('a long entry can be tidied, and the rewrite says what it left out', async ({ page, request }) => {
  const { id } = await seedBook(request);
  const long = [...Array(14).fill('Jo March is a writer of plays in Concord.'), 'She was born in 1890.', 'Her sister is Beth.'].join(' ');
  await request.patch(`/api/books/${id}/bible`, { data: { characters: [{ name: 'Jo March', description: long, relationships: [] }] } });
  await page.goto(`/#/book/${id}/bible`);
  const characters = section(page, 'Characters');
  await characters.getByRole('button', { name: 'Expand Jo March' }).click();
  await expect(characters.getByText(`Long: ${long.length} characters.`)).toBeVisible();
  await characters.getByRole('button', { name: 'Tidy it' }).click();

  const tidied = characters.getByLabel('Tidied');
  await expect(tidied).toContainText('Not in the rewrite: 1890.');
  await tidied.getByRole('button', { name: 'Use this' }).click();
  await expect(characters.getByLabel('Description')).toHaveValue('Jo March is a writer of plays in Concord. Her sister is Beth.');
  await expect
    .poll(async () => (await savedBook(request, id)).bible.characters[0].description)
    .toBe('Jo March is a writer of plays in Concord. Her sister is Beth.');
});

test('a character is renamed everywhere, after a preview, and it can be undone', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, {
    data: {
      characters: [
        { name: 'Jo March', description: 'Jo writes plays.', relationships: [] },
        { name: 'Beth', description: 'Her sister.', relationships: [{ with: 'Jo March', is: 'sister' }] },
      ],
    },
  });
  await page.goto(`/#/book/${id}/bible`);
  const characters = section(page, 'Characters');
  await characters.getByRole('button', { name: 'Expand Jo March' }).click();
  await characters.getByRole('button', { name: 'Rename everywhere…' }).click();

  const dialog = page.getByRole('dialog', { name: 'Rename “Jo March” everywhere' });
  await dialog.getByLabel('New name').fill('Joe March');
  await dialog.getByRole('button', { name: 'Find mentions' }).click();
  const mentions = dialog.getByRole('list', { name: 'Mentions' });
  await expect(mentions).toContainText('Playing Pilgrims · 1');
  await expect(mentions).toContainText('Jo dipped the pen.');
  await expect(mentions).toContainText('The bible, outline and notes · 3');
  await dialog.getByRole('button', { name: 'Rename 4 mentions' }).click();
  await expectToast(page, 'Renamed “Jo March” to “Joe March” in 4 places.');

  let book = await savedBook(request, id);
  expect(book.outline.chapters[0].content).toBe('Joe dipped the pen. The garret 😀 was colder than the club had promised.');
  expect(book.bible.characters).toMatchObject([
    { name: 'Joe March', description: 'Joe writes plays.' },
    { name: 'Beth', relationships: [{ with: 'Joe March', is: 'sister' }] },
  ]);
  await expect(characters.getByRole('group', { name: 'Joe March' })).toBeVisible();

  await page.locator('.fixed[aria-live=polite]').getByRole('button', { name: 'Undo' }).click();
  await expect
    .poll(async () => (await savedBook(request, id)).outline.chapters[0].content)
    .toBe('Jo dipped the pen. The garret 😀 was colder than the club had promised.');
  book = await savedBook(request, id);
  expect(book.bible.characters[0].name).toBe('Jo March');
  expect(chapters).toHaveLength(3);
});

test('the bible and the outline show who appears where', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await request.put(`/api/books/${id}/chapters/${chapters[1]}`, { data: { content: 'Beth waited on the quay. Jo came at dusk.' } });
  await request.patch(`/api/books/${id}/bible`, {
    data: {
      characters: [
        { name: 'Jo March', description: 'A writer.', relationships: [] },
        { name: 'Beth', description: 'Her sister.', relationships: [] },
        { name: 'Laurie', description: 'The postmaster.', relationships: [] },
      ],
    },
  });
  await page.goto(`/#/book/${id}/bible`);
  const characters = section(page, 'Characters');
  await expect(characters.getByRole('group', { name: 'Jo March' })).toContainText('In 2 chapters · first in Playing Pilgrims');
  await expect(characters.getByRole('group', { name: 'Laurie' })).toContainText('Not in the text yet');
  await characters.getByRole('button', { name: 'Expand Jo March' }).click();
  const appears = characters.getByLabel('Appears in');
  await expect(appears).toHaveText(/Appears in Playing Pilgrims \(1\), A Merry Christmas \(1\)/);
  await appears.getByRole('link', { name: 'A Merry Christmas' }).click();
  await expect(page.getByLabel('Chapter title')).toHaveValue('A Merry Christmas');

  await page.goto(`/#/book/${id}/outline`);
  await page.getByRole('button', { name: 'List', exact: true }).click();
  await expect(page.getByLabel('Cast of A Merry Christmas')).toHaveText('With Jo March and Beth');
  await expect(page.getByLabel('Cast of The Laurence Boy')).toHaveCount(0);
});

test('the voice is learned from the chapters into the style guide', async ({ page, request }) => {
  const content = Array.from({ length: 40 }, () => 'Jo dipped the pen. The garret 😀 was colder than the club had promised.').join('\n\n');
  const { id } = await seedBook(request, { content });
  await page.goto(`/#/book/${id}/bible`);
  await bibleTab(page, 'Style');
  await page.getByRole('button', { name: 'Learn from my chapters' }).click();
  const voice = page.getByRole('region', { name: 'Your voice' });
  await expect(voice).toContainText(/Sentences average [\d.]+ words/);
  await expect(voice).toContainText('Cold as a measure of trust.');
  await voice.getByRole('button', { name: 'Use this' }).click();
  await expect(voice).toHaveCount(0);
  await expect
    .poll(async () => (await savedBook(request, id)).bible.styleGuide)
    .toBe(
      '- Short, plain sentences that land on a concrete noun. (“Jo dipped the pen.”)\n- Cold as a measure of trust. (“colder than the club had promised”)',
    );
});

test('the relationship map shows who is tied to whom', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, {
    data: {
      characters: [
        {
          name: 'Jo',
          role: 'protagonist',
          relationships: [
            { with: 'Beth', is: 'sister' },
            { with: 'Laurie', is: 'owes him' },
          ],
        },
        { name: 'Beth', relationships: [{ with: 'jo', is: 'older sister' }] },
      ],
    },
  });
  await page.goto(`/#/book/${id}/bible`);
  await bibleTab(page, 'Relationships');
  const map = page.getByRole('region', { name: 'Relationships' });
  await expect(map.getByRole('img', { name: 'How 3 characters are tied to each other' })).toBeVisible();
  await map.getByRole('button', { name: 'Beth' }).click();
  await expect(map.getByRole('list', { name: "Beth's ties" })).toHaveText(['Jo → Beth: sister', 'Beth → Jo: older sister'].join(''));
  await map.getByRole('button', { name: 'Laurie' }).click();
  await expect(map.getByRole('list', { name: "Laurie's ties" })).toContainText('Jo → Laurie: owes him');
});

test('a character the outline brings in later stays out of earlier chapters until set to come in sooner', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  const outline = (await savedBook(request, id)).outline;
  outline.chapters[0].summary = 'Jo writes a play for her sisters.';
  outline.chapters[2].summary = 'At the dance Jo meets Laurie, the boy next door.';
  await request.put(`/api/books/${id}/outline`, { data: outline });
  await request.patch(`/api/books/${id}/bible`, {
    data: {
      characters: [
        { name: 'Jo', role: 'protagonist', relationships: [{ with: 'Laurie', is: 'her best friend' }] },
        { name: 'Laurie', description: 'The rich boy next door.' },
      ],
    },
  });

  // The outline shows who comes in where, on the board and in the list.
  await page.goto(`/#/book/${id}/outline`);
  await expect(page.getByLabel('Entrances in The Laurence Boy')).toHaveText('Enters: Laurie');
  await page.getByRole('button', { name: 'List', exact: true }).click();
  await expect(page.getByLabel('First appearances in Playing Pilgrims')).toHaveText('First appearance: Jo');
  await expect(page.getByLabel('First appearances in The Laurence Boy')).toHaveText('First appearance: Laurie');

  // Writing chapter one: two characters is a small bible, sent whole, but
  // Laurie isn't in the story yet, nor named through Jo's friendships.
  await resetModel(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByRole('button', { name: 'Accept' })).toBeVisible();
  let prompt = await lastPrompt(request);
  expect(prompt).toContain('- Jo');
  expect(prompt).not.toContain('Laurie');
  await page.getByRole('button', { name: 'Discard' }).click();

  // The author brings him in from the start.
  await page.goto(`/#/book/${id}/bible`);
  const characters = section(page, 'Characters');
  await characters.getByRole('button', { name: 'Expand Laurie' }).click();
  const enters = characters.getByLabel('Where Laurie first appears');
  await expect(enters).toContainText('As planned: The Laurence Boy');
  await choose(enters, { label: 'Playing Pilgrims' });
  await expect.poll(async () => (await savedBook(request, id)).bible.characters[1].enters).toBe(chapters[0]);

  await page.goto(`/#/book/${id}/outline`);
  await page.getByRole('button', { name: 'List', exact: true }).click();
  await expect(page.getByLabel('First appearances in Playing Pilgrims')).toHaveText('First appearance: Jo and Laurie');
  await expect(page.getByLabel('First appearances in The Laurence Boy')).toHaveCount(0);

  await resetModel(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByRole('button', { name: 'Accept' })).toBeVisible();
  prompt = await lastPrompt(request);
  expect(prompt).toContain('- Laurie: The rich boy next door.');
});
