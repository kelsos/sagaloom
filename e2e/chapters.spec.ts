import { expect, test, type APIRequestContext } from '@playwright/test';
import { chapterAction, choose, expectToast, lastPrompt, modelRequests, outlineTool, savedBook, seedBook, writingTab } from './helpers';

const order = async (request: APIRequestContext, id: string) =>
  (await savedBook(request, id)).outline.chapters.map((c: { title: string }) => c.title);

test('chapters can be reordered with the arrows, the keyboard or a drag', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await page.goto(`/#/book/${id}/outline`);
  await page.getByRole('button', { name: 'List', exact: true }).click();

  await page.getByRole('button', { name: 'Move The Laurence Boy up' }).click();
  await expect.poll(() => order(request, id)).toEqual(['Playing Pilgrims', 'The Laurence Boy', 'A Merry Christmas']);

  const sidebar = page.getByRole('complementary').filter({ has: page.getByRole('heading', { name: 'Chapters' }) });
  await sidebar.getByRole('link', { name: /Playing Pilgrims/ }).focus();
  await page.keyboard.press('Alt+ArrowDown');
  await expect.poll(() => order(request, id)).toEqual(['The Laurence Boy', 'Playing Pilgrims', 'A Merry Christmas']);
  await expect(sidebar.getByRole('link', { name: /Playing Pilgrims/ })).toBeFocused();

  await sidebar.getByRole('link', { name: /A Merry Christmas/ }).dragTo(sidebar.getByRole('link', { name: /The Laurence Boy/ }), {
    targetPosition: { x: 10, y: 2 },
  });
  await expect.poll(() => order(request, id)).toEqual(['A Merry Christmas', 'The Laurence Boy', 'Playing Pilgrims']);
});

test('deleting a chapter asks first, then takes its prose with it', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await chapterAction(page, 'Delete chapter');
  const dialog = page.getByRole('dialog', { name: 'Delete “Playing Pilgrims”?' });
  await expect(dialog).toContainText("This can't be undone.");
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(dialog).toBeHidden();
  expect(await order(request, id)).toEqual(['Playing Pilgrims', 'A Merry Christmas', 'The Laurence Boy']);

  await chapterAction(page, 'Delete chapter');
  await dialog.getByRole('button', { name: 'Delete chapter' }).click();
  await expect(page).toHaveURL(new RegExp(`/write/${chapters[1]}$`));
  await expect(page.getByLabel('Chapter title')).toHaveValue('A Merry Christmas');
  expect(await order(request, id)).toEqual(['A Merry Christmas', 'The Laurence Boy']);
});

test('a chapter plan can be edited, or updated from the text', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  const plan = page.getByRole('region', { name: 'Chapter plan' });
  await expect(plan).toContainText('She starts.');

  await plan.getByRole('button', { name: 'Update from the text' }).click();
  await expect(plan).toContainText('Read from the text');
  await expect(plan.getByRole('listitem')).toHaveText(['She dips the pen', 'The garret is cold']);
  await plan.getByRole('button', { name: 'Use this' }).click();
  await expect(plan).toContainText('Jo finds the garret colder than promised.');
  await expect
    .poll(async () => (await savedBook(request, id)).outline.chapters[0])
    .toMatchObject({ summary: 'Jo finds the garret colder than promised.', beats: ['She dips the pen', 'The garret is cold'] });
  // Writing now aims at the beats as written.
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByRole('button', { name: 'Accept' })).toBeVisible();
  expect(await lastPrompt(request)).toContain('Beats to hit:\n- She dips the pen\n- The garret is cold');

  await plan.getByRole('button', { name: 'Edit plan' }).click();
  await plan.getByLabel('Beats').fill('She dips the pen\nThe tide turns');
  await plan.getByRole('button', { name: 'Save plan' }).click();
  await expect.poll(async () => (await savedBook(request, id)).outline.chapters[0].beats).toEqual(['She dips the pen', 'The tide turns']);
});

test('a chapter splits at the cursor and merges back', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request, {
    content: 'Jo dipped the pen.\n\nThe garret 😀 was colder than the club had promised.',
  });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await page.getByLabel('Manuscript').evaluate((el: HTMLTextAreaElement) => {
    const at = el.value.indexOf('The garret');
    el.focus();
    el.setSelectionRange(at, at);
  });
  await chapterAction(page, 'Split at cursor');
  await expect(page.getByText('Split “Playing Pilgrims” in two.')).toBeVisible();
  let book = await savedBook(request, id);
  expect(book.outline.chapters.map((c: { title: string }) => c.title)).toEqual([
    'Playing Pilgrims',
    'Playing Pilgrims (continued)',
    'A Merry Christmas',
    'The Laurence Boy',
  ]);
  expect(book.outline.chapters[0].content).toBe('Jo dipped the pen.');
  expect(book.outline.chapters[1].content).toBe('The garret 😀 was colder than the club had promised.');
  await expect(page.getByLabel('Manuscript')).toHaveValue('Jo dipped the pen.');

  await page.goto(`/#/book/${id}/outline`);
  await page.getByRole('button', { name: 'List', exact: true }).click();
  await page.getByRole('button', { name: 'Merge Playing Pilgrims with the next' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Merge chapters' }).click();
  await expect(page.getByText('Merged into “Playing Pilgrims”.')).toBeVisible();
  book = await savedBook(request, id);
  expect(book.outline.chapters.map((c: { title: string }) => c.title)).toEqual([
    'Playing Pilgrims',
    'A Merry Christmas',
    'The Laurence Boy',
  ]);
  expect(book.outline.chapters[0].content).toBe('Jo dipped the pen.\n\nThe garret 😀 was colder than the club had promised.');
});

test('chapters carry a status and a word target', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await expect(page.getByLabel('Status of Playing Pilgrims')).toHaveAttribute('data-value', 'drafting');
  await page.getByLabel('Word target for Playing Pilgrims').fill('2500');
  await page.getByLabel('Word target for Playing Pilgrims').press('Enter');
  await choose(page.getByLabel('Status of Playing Pilgrims'), 'done');
  await expect.poll(async () => (await savedBook(request, id)).outline.chapters[0]).toMatchObject({ status: 'done', wordTarget: 2500 });

  await page.goto(`/#/book/${id}/outline`);
  await expect(page.getByText('1 / 3', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'List', exact: true }).click();
  await expect(page.getByText(/14\s*\/\s*2,500\s*words/)).toBeVisible();
});

test("a chapter's point of view and time reach the writing and the continuity check", async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, { data: { characters: [{ name: 'Jo' }, { name: 'Beth' }] } });
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  await choose(page.getByLabel('Point of view of Playing Pilgrims'), { label: "Beth's view" });
  await page.getByLabel('When Playing Pilgrims happens').fill('Spring 1892');
  await page.getByLabel('When Playing Pilgrims happens').press('Enter');
  await page.getByLabel('When Playing Pilgrims happens').blur();
  await expect.poll(async () => (await savedBook(request, id)).outline.chapters[0]).toMatchObject({ pov: 'Beth', when: 'Spring 1892' });

  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByRole('button', { name: 'Accept' })).toBeVisible();
  const prompt = await lastPrompt(request);
  expect(prompt).toContain('Point of view: Beth. Tell it from inside Beth alone');
  expect(prompt).toContain('When: Spring 1892.');

  // The next chapter's time frames the check too.
  await page
    .getByRole('link', { name: /A Merry Christmas/ })
    .first()
    .click();
  await page.getByLabel('When A Merry Christmas happens').fill('Winter 1891');
  await page.getByLabel('When A Merry Christmas happens').blur();
  await page
    .getByRole('link', { name: /Playing Pilgrims/ })
    .first()
    .click();
  await writingTab(page, 'Check');
  await page.getByRole('region', { name: 'Continuity' }).getByRole('button', { name: 'Check against the bible' }).click();
  await expect(page.getByRole('region', { name: 'Continuity' })).toContainText(/Checked today/);
  const check = (await modelRequests(request)).find((r) => r.messages.at(-1)!.content.includes('CHECK THIS CHAPTER AGAINST THE BIBLE'))!;
  const text = check.messages.at(-1)!.content;
  expect(text).toContain("This chapter is told from Beth's point of view.");
  expect(text).toContain('This chapter takes place Spring 1892.');
  expect(text).toContain('The chapter after it, “A Merry Christmas”, takes place Winter 1891.');

  // A sentence inside someone else's head slips out of the point of view.
  await page.getByLabel('Manuscript').fill('Beth watched the tide. Laurie felt ashamed of the lie.');
  await writingTab(page, 'Check');
  await page.getByRole('region', { name: 'Continuity' }).getByRole('button', { name: 'Check against the bible' }).click();
  await expect(page.getByRole('region', { name: 'Continuity' })).toContainText(
    "Tells what Laurie thinks or feels from inside, in a chapter told from Beth's point of view.",
  );
  await expect(page.locator('.issue-mark')).toHaveText('Laurie felt ashamed of the lie.');
});

test('plot threads run through the outline, and a chapter is told which it carries', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/outline`);
  const board = page.getByRole('region', { name: 'Plot threads' });
  await board.getByRole('button', { name: 'Find threads in the outline' }).click();
  const found = board.getByRole('list', { name: 'Threads found' });
  // Threads touching fewer than two real chapters are dropped.
  await expect(found.getByRole('listitem')).toHaveCount(1);
  await expect(found).toContainText('sets up in Playing Pilgrims · pays off in The Laurence Boy');
  await found.getByRole('button', { name: 'Add thread' }).click();
  await expect(board.getByRole('button', { name: 'The stolen ledger in Playing Pilgrims: sets it up' })).toBeVisible();
  await board.getByRole('button', { name: 'The stolen ledger in A Merry Christmas: not in it' }).click();
  await expect(board.getByRole('button', { name: 'The stolen ledger in A Merry Christmas: sets it up' })).toBeVisible();
  await board.getByRole('button', { name: 'The stolen ledger in A Merry Christmas: sets it up' }).click();

  // One by hand, with only a middle: it says what's missing.
  await board.getByRole('button', { name: 'Add', exact: true }).click();
  await board.getByLabel('Thread', { exact: true }).last().fill('Jo and Beth');
  await board.getByRole('button', { name: 'Jo and Beth in A Merry Christmas: not in it' }).click();
  await board.getByRole('button', { name: 'Jo and Beth in A Merry Christmas: sets it up' }).click();
  await expect(board).toContainText('Never set up · Not paid off');

  await expect
    .poll(async () => (await savedBook(request, id)).bible.threads)
    .toMatchObject([
      {
        name: 'The stolen ledger',
        note: 'Who took it?',
        chapters: { [chapters[0]!]: 'setup', [chapters[1]!]: 'advance', [chapters[2]!]: 'payoff' },
      },
      { name: 'Jo and Beth', chapters: { [chapters[1]!]: 'advance' } },
    ]);

  await page.goto(`/#/book/${id}/write/${chapters[2]}`);
  await page.getByRole('button', { name: 'Start', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Accept' })).toBeVisible();
  const prompt = await lastPrompt(request);
  expect(prompt).toContain(
    'Plot threads in this chapter:\n- The stolen ledger: pay it off: resolve it here (earlier in “Playing Pilgrims”, “A Merry Christmas”). Who took it?',
  );
  expect(prompt).not.toContain('Jo and Beth');
});

test('the timeline puts events under their chapters and notes times out of order', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, {
    data: {
      timeline: [
        { when: 'Day 5', what: 'The garret freezes', chapter: chapters[1] },
        { when: 'Long ago', what: 'The club is founded' },
      ],
    },
  });
  await page.goto(`/#/book/${id}/outline`);
  await page.getByRole('button', { name: 'Time', exact: true }).click();
  const timeline = page.getByRole('region', { name: 'Timeline' });
  for (const [title, when] of [
    ['Playing Pilgrims', 'Day 1'],
    ['A Merry Christmas', 'Day 3'],
    ['The Laurence Boy', 'Day 2'],
  ]) {
    const input = timeline.getByLabel(`When ${title} happens`);
    await input.fill(when!);
    await input.press('Tab');
  }
  await expect(timeline).toContainText('Set before “A Merry Christmas” (Day 3), which comes earlier in the book. A flashback?');
  await expect(timeline.getByRole('list', { name: 'Events in A Merry Christmas' })).toContainText(
    "Happens after its chapter (Day 3), though it's tied to it.",
  );
  await expect(timeline).toContainText('Long ago · The club is founded');
  await expect
    .poll(async () => (await savedBook(request, id)).outline.chapters.map((c: { when: string }) => c.when))
    .toEqual(['Day 1', 'Day 3', 'Day 2']);
});

test('character arcs are read from the text, without overwriting the author', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, {
    data: { characters: [{ name: 'Jo', role: 'protagonist', arc: 'From trusting to wary.' }] },
  });
  await page.goto(`/#/book/${id}/outline`);
  const arcs = page.getByRole('region', { name: 'Character arcs' });
  await expect(arcs.getByLabel("Jo's arc")).toHaveValue('From trusting to wary.');
  await arcs.getByRole('button', { name: 'Read from the text' }).click();
  await expect(arcs.getByLabel('Jo in Playing Pilgrims')).toHaveValue('She knows the garret lied to her.');
  await expect
    .poll(async () => (await savedBook(request, id)).bible.characters[0].arcSteps)
    .toEqual({ [chapters[0]!]: 'She knows the garret lied to her.' });

  // The author's own step is kept; a different reading is offered beside it.
  const step = arcs.getByLabel('Jo in Playing Pilgrims');
  await step.fill('She still hopes.');
  await step.press('Tab');
  await arcs.getByRole('button', { name: 'Read from the text' }).click();
  await expect(arcs).toContainText('The text reads: She knows the garret lied to her.');
  await expect(step).toHaveValue('She still hopes.');
  await arcs.getByRole('button', { name: 'Use' }).click();
  await expect(step).toHaveValue('She knows the garret lied to her.');
});

test('find and replace across the prose, previewed, and undone', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/outline`);
  await outlineTool(page, 'Find and replace');
  const dialog = page.getByRole('dialog', { name: 'Find and replace' });
  await dialog.getByLabel('Find', { exact: true }).fill('the club');
  await dialog.getByLabel('Replace with').fill('the order');
  await expect(dialog).toContainText('1 match in 1 chapter.');
  await expect(dialog.getByRole('list', { name: 'Matches' }).locator('mark')).toHaveText('the club');
  await dialog.getByRole('button', { name: 'Replace 1 match' }).click();
  await expectToast(page, 'Replaced 1 match of “the club”.');
  const content = async () => (await savedBook(request, id)).outline.chapters[0].content as string;
  expect(await content()).toContain('colder than the order had promised');
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect.poll(content).toContain('colder than the club had promised');
  expect(chapters).toHaveLength(3);
});
