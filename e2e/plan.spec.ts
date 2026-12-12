import { expect, test } from '@playwright/test';
import { expectToast, modelRequests, openNewBook, outlineTool, resetModel, savedBook, unique } from './helpers';

test.beforeEach(async ({ request }) => resetModel(request));

test('interview, build an outline, then refine it', async ({ page, request }) => {
  const title = unique('An Old-Fashioned Girl');
  await openNewBook(page);
  await page.getByPlaceholder('Untitled').fill(title);
  // What comes after depends on whether there's a premise.
  const after = page.getByRole('list', { name: 'What happens next' });
  await expect(after).toContainText('Start it when you are ready');
  await page.getByLabel('Premise').fill('A young writer pens a play that comes true.');
  await expect(after).toContainText('Its first question arrives on its own');
  await expect(after).toContainText('The outline');
  // The book as described, beside the form.
  await expect(page.getByRole('complementary', { name: 'Your new book' })).toContainText('9 words');
  await page.getByLabel('Premise').press('Control+Enter');

  // A premise is enough for the first question, which arrives on its own.
  await expect(page.getByText('Question 1 about hero')).toBeVisible();
  await page.getByRole('button', { name: 'Ask this' }).click();
  await page.getByLabel('Your answer').fill('Jo and her sister Beth.');
  await page.getByRole('button', { name: 'Send answer' }).click();
  await expect(page.getByText('Question 2 about obstacle')).toBeVisible();
  await expect(page.getByRole('listitem', { name: 'The hero: Settled' })).toBeVisible();

  await page.getByRole('button', { name: 'Build outline & bible' }).click();
  await expectToast(page, 'Built 8 chapters across 4 acts.');
  await expect(page.getByRole('button', { name: /^\d+\. / })).toHaveCount(8);
  // Model numbering is stripped from titles.
  await expect(page.getByRole('button', { name: '1. Playing Pilgrims' })).toBeVisible();
  // The acts are the board's columns, named as the model named them.
  await expect(page.getByRole('listitem', { name: 'The Discrepancy' })).toBeVisible();

  // Stored on the server in one go: outline, merged bible, meta.
  const id = page.url().split('/book/')[1]!.split('/')[0]!;
  const book = await savedBook(request, id);
  expect(book.meta.synopsis).toContain('writer');
  expect(book.bible.characters.map((c: { name: string }) => c.name)).toEqual(['Jo March', 'Beth March']);
  // Opening and building never stores map positions; the map lays them out.
  expect(book.outline.chapters.every((c: { x: unknown }) => c.x === null)).toBe(true);

  // Every planning call constrained the model with a schema, not just "JSON".
  const planning = (await modelRequests(request)).filter((r) => r.format);
  expect(planning.length).toBeGreaterThan(0);
  for (const r of planning) expect(r).toHaveProperty('format.type', 'object');
  expect(planning.map((r) => Object.keys(r.format?.properties ?? {}))).toContainEqual(['synopsis', 'acts', 'chapters']);

  await outlineTool(page, 'Rework the outline…');
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('button', { name: 'Give the ending room' }).click();
  await expect(dialog.getByLabel('Structural notes')).toHaveValue('Give the ending room');
  await dialog.getByRole('button', { name: 'Rework outline' }).click();
  // The proposal is laid out on the board, nothing changed yet.
  const proposed = page.getByRole('region', { name: 'Proposed outline' });
  await expect(proposed.getByRole('status')).toContainText('9 chapters · 4 acts (+1): 1 new');
  await expect(proposed.locator('.is-new')).toHaveCount(1);
  await expect(proposed.locator('.is-new')).toContainText('Coda');
  await proposed.getByRole('button', { name: 'Apply' }).click();
  await expectToast(page, 'Structure updated: 9 chapters.');
  await expect(page.getByText('9 chapters · 4 acts')).toBeVisible();
});

test('a picture book is planned as spreads with their words written in', async ({ page, request }) => {
  await openNewBook(page);
  await page.getByRole('radio', { name: /Picture book/ }).click();
  await expect(page.getByRole('list', { name: 'What happens next' })).toContainText('The spreads');
  await page.getByPlaceholder('Untitled').fill(unique('Peter'));
  await page.getByRole('button', { name: /Create/ }).click();
  // No premise: start the interview by hand.
  await page.getByRole('button', { name: 'Begin the interview' }).click();
  await page.getByRole('button', { name: 'Ask this' }).click();
  await page.getByLabel('Your answer').fill('A small bear.');
  await page.getByRole('button', { name: 'Send answer' }).click();
  await expect(page.getByRole('heading', { name: 'The spreads' })).toBeVisible();
  await page.getByRole('button', { name: 'Plan the spreads' }).click();
  await expectToast(page, /Built 8 spreads around “Not yet!”/);

  const id = page.url().split('/book/')[1]!.split('/')[0]!;
  const book = await savedBook(request, id);
  expect(book.outline.chapters[0].content).toBe('Peter looks. Not yet! (1)');
  expect(book.outline.chapters[0].art).toBe('Peter by the gate, 1');
  expect(book.bible.refrain).toBe('Not yet!');
  // Picture-book wording comes from the kinds catalog.
  await expect(page.getByRole('link', { name: 'Spreads', exact: true })).toBeVisible();
});

test('the interview notes what each answer settled, says it back and offers answers', async ({ page, request }) => {
  const meta = await (
    await request.post('/api/books', {
      data: { title: unique('Little Women'), premise: 'Four sisters in a cold house in Concord.', kind: 'novel', genre: 'Cozy mystery' },
    })
  ).json();
  const id: string = meta.id;
  await page.goto(`/#/book/${id}/outline`);
  const compass = page.getByRole('list', { name: 'What the plan needs' });
  // A cozy mystery needs its puzzle settled too.
  await expect(compass.getByRole('listitem')).toHaveCount(8);
  await expect(compass.getByRole('listitem', { name: 'The mystery: Still open' })).toBeVisible();

  await page.getByRole('button', { name: 'Begin the interview' }).click();
  await page.getByRole('button', { name: 'Ask this' }).click();
  // Offered answers fill the box, to send as they are or change first.
  const offered = page.getByRole('group', { name: 'Answers to pick from' });
  await offered.getByRole('button', { name: 'Another answer about hero' }).click();
  await expect(page.getByLabel('Your answer')).toHaveValue('Another answer about hero');
  await page.getByLabel('Your answer').fill('Jo, who writes plays in the garret.');
  await page.getByRole('button', { name: 'Send answer' }).click();

  // The answer is said back with the next question, and filed where it belongs.
  await expect(page.getByText('So: Jo, who writes plays in the garret.')).toBeVisible();
  await expect(compass.getByRole('listitem', { name: 'The hero: Settled' })).toBeVisible();
  await page.getByText('What’s settled so far').click();
  await expect(page.getByRole('definition').filter({ hasText: 'Jo, who writes plays' })).toBeVisible();

  // A shrug settles nothing: the area stays open, and the next question goes on to the rest.
  await page.getByRole('button', { name: 'Ask this' }).click();
  await page.getByLabel('Your answer').fill('Not sure yet.');
  await page.getByRole('button', { name: 'Send answer' }).click();
  await expect(page.getByText('Question 3 about obstacle')).toBeVisible();
  await expect(compass.getByRole('listitem', { name: "What's in the way: Up next" })).toBeVisible();

  // "You decide" hands the choice back.
  await page.getByRole('button', { name: 'Ask this' }).click();
  await offered.getByRole('button', { name: 'You decide' }).click();
  await expect(compass.getByRole('listitem', { name: "What's in the way: Settled" })).toBeVisible();

  const notes = async () =>
    (await savedBook(request, id)).plan.messages
      .filter((m: { role: string }) => m.role === 'user')
      .map((m: { noted?: unknown }) => m.noted);
  await expect
    .poll(notes)
    .toEqual([
      [{ area: 'hero', fact: 'Jo, who writes plays in the garret.' }],
      [],
      [{ area: 'obstacle', fact: 'Chosen for the author: the first answer offered.' }],
    ]);
});
