import { expect, test } from '@playwright/test';
import { modelRequests, resetModel, savedBook, unique } from './helpers';

test.beforeEach(async ({ request }) => resetModel(request));

test('a story brief is drafted, reworked, and what the outline is built from', async ({ page, request }) => {
  // A book with a premise and an interview answer, not yet built.
  const meta = await (
    await request.post('/api/books', { data: { title: unique('The Keeper'), premise: 'A keeper on a cold coast.', kind: 'novel' } })
  ).json();
  const id: string = meta.id;
  await request.put(`/api/books/${id}/plan`, {
    data: {
      messages: [
        { role: 'assistant', content: 'Who is she?', probing: 'character' },
        { role: 'user', content: 'Jo, the last keeper.' },
      ],
      suggested: null,
    },
  });
  await request.patch(`/api/books/${id}/bible`, { data: { characters: [{ name: 'Beth', role: 'her sister' }] } });
  await page.goto(`/#/book/${id}/outline`);
  const panel = page.getByRole('region', { name: 'Story brief' });
  await panel.getByRole('button', { name: 'Draft the story' }).click();
  const brief = panel.getByLabel('The brief');
  // A document, a part per heading, and the model's question set apart.
  await expect(brief.getByRole('region', { name: 'Logline' })).toContainText('A lighthouse keeper');
  await expect(panel.getByText('Should Beth know about the letters?')).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Send' })).toBeVisible();

  // The first request carried the premise and the interview.
  const first = (await modelRequests(request)).at(-1)!.messages;
  expect(first[1]!.content).toContain('PREMISE: A keeper on a cold coast.');
  expect(first[1]!.content).toContain('Q: Who is she?\nA: Jo, the last keeper.');
  // And the people already in the bible, to build on.
  expect(first[1]!.content).toContain('MY STORY BIBLE SO FAR');
  expect(first[1]!.content).toContain('CHARACTERS:\n- Beth: her sister');

  await panel.getByLabel('What should change').fill('Make the ending darker.');
  await panel.getByLabel('What should change').press('Enter');
  await expect(brief).toContainText('The light goes dark');
  await expect(panel.getByRole('button', { name: 'Send' })).toBeVisible();
  // Only the part that changed is marked, here and beside the interview.
  await expect(brief.getByText('Changed')).toHaveCount(1);
  await expect(brief.getByRole('region', { name: 'Ending' })).toContainText('Changed');
  await expect(page.getByRole('region', { name: 'The brief at a glance' })).toContainText('Endingchanged');
  await expect(panel.getByText('Version 2 of 2')).toBeVisible();
  await expect(panel.getByLabel('What you asked for')).toContainText('Version 2: Make the ending darker.');
  // Later turns ask for the whole brief again.
  expect((await modelRequests(request)).at(-1)!.messages.at(-1)!.content).toMatch(
    /^Make the ending darker\.\n\n\(Reply with the whole brief/,
  );

  // What changed, and a look back at the first version.
  await panel.getByRole('button', { name: 'What changed' }).click();
  await expect(brief.locator('ins', { hasText: 'dark' }).first()).toBeVisible();
  await panel.getByRole('button', { name: 'Earlier version' }).click();
  await expect(panel.getByText('Version 1 of 2')).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Use this version' })).toBeVisible();
  await panel.getByRole('button', { name: 'Later version' }).click();
  await expect(panel.getByText('The version the build uses.')).toBeVisible();

  // An interview answer given after the brief can be folded in.
  await page.getByRole('button', { name: 'Next question' }).click();
  await page.getByRole('button', { name: 'Ask this' }).click();
  await page.getByLabel('Your answer').fill('Beth finds out, and it breaks her.');
  await page.getByRole('button', { name: 'Send answer' }).click();
  await expect(panel.getByRole('status').filter({ hasText: 'since this version' })).toBeVisible();
  await panel.getByRole('button', { name: 'Fold it in' }).click();
  await expect(panel.getByText('Version 3 of 3')).toBeVisible();
  await expect(panel.getByRole('status').filter({ hasText: 'since this version' })).toHaveCount(0);
  // The new answer reaches the brief as the interview noted it, under its area.
  expect((await modelRequests(request)).at(-1)!.messages[1]!.content).toContain("What's in the way:\n- Beth finds out, and it breaks her.");
  // Settle back on the darker version 2, the one the build below uses.
  await panel.getByRole('button', { name: 'Earlier version' }).click();
  await panel.getByRole('button', { name: 'Use this version' }).click();
  await expect(panel.getByText('The version the build uses.')).toBeVisible();

  // Its premise can become the book's.
  await panel.getByRole('button', { name: 'Use its premise for the book' }).click();
  await expect.poll(async () => (await savedBook(request, id)).meta.premise).toMatch(/^Jo March keeps the last light/);

  // Building tells the model it's the agreed story, and its telling is the synopsis.
  await page.getByRole('button', { name: 'Build outline & bible' }).click();
  await expect(page.getByRole('button', { name: /^\d+\. / }).first()).toBeVisible();
  const outline = (await modelRequests(request)).find((r) => 'chapters' in (r.format?.properties ?? {}))!;
  const asked = outline.messages.at(-1)!.content;
  expect(asked).toMatch(/^THE AGREED STORY/);
  expect(asked).toContain('Ending: The light goes dark, and Jo goes with it.');
  const book = await savedBook(request, id);
  expect(book.meta.synopsis).toBe(
    'Jo finds the first bottle at low tide. The letters name the club. She hides them, then cannot.\nIn the end she reads them aloud in the council hall.',
  );
  await expect.poll(async () => (await savedBook(request, id)).plan.brief?.built).toContain('The light goes dark');

  // Changing the brief afterwards offers a rebuild.
  await expect(page.getByText('The story brief has changed')).toHaveCount(0);
  await page.locator('summary', { hasText: 'Story brief' }).click();
  await panel.getByRole('button', { name: 'Earlier version' }).click();
  await panel.getByRole('button', { name: 'Use this version' }).click();
  await expect(page.getByText('The story brief has changed since this outline was built.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Rebuild from the brief' })).toBeVisible();
});

test('the brief can be edited by hand, and the chat goes on from the edit', async ({ page, request }) => {
  const meta = await (
    await request.post('/api/books', { data: { title: unique('The Edit'), premise: 'A keeper on a cold coast.', kind: 'novel' } })
  ).json();
  await page.goto(`/#/book/${meta.id}/outline`);
  const panel = page.getByRole('region', { name: 'Story brief' });
  await panel.getByRole('button', { name: 'Draft the story' }).click();
  const brief = panel.getByLabel('The brief');
  await expect(brief.getByRole('region', { name: 'Logline' })).toContainText('A lighthouse keeper');

  // The whole brief can be edited as text; Escape leaves it as it was.
  await panel.getByRole('button', { name: 'Edit', exact: true }).click();
  await expect(panel.getByLabel('Edit the brief')).toHaveValue(/^Logline: A lighthouse keeper/);
  await panel.getByLabel('Edit the brief').press('Escape');

  // One part, on its own: the rest of the brief is kept as it was.
  await brief.getByRole('region', { name: 'Logline' }).hover();
  await panel.getByRole('button', { name: 'Edit Logline' }).click();
  await panel.getByLabel('Logline, by hand').fill('A keeper who will not leave.');
  await panel.getByRole('button', { name: 'Save as a new version' }).click();
  await expect(brief.getByRole('region', { name: 'Logline' })).toContainText('A keeper who will not leave.');
  await expect(brief.getByRole('region', { name: 'Logline' })).toContainText('Changed');
  await expect(brief.getByRole('region', { name: 'Ending' })).toContainText('The light stays lit');
  await expect(panel.getByText('Version 2 of 2')).toBeVisible();
  await expect(panel.getByLabel('What you asked for')).toContainText('Version 2: Edited by hand.');
  await expect
    .poll(async () => (await savedBook(request, meta.id)).plan.brief?.messages.at(-1)?.content)
    .toContain('A keeper who will not leave.');

  // The next change starts from the edit.
  await panel.getByLabel('What should change').fill('Darker.');
  await panel.getByLabel('What should change').press('Enter');
  await expect(panel.getByText('Version 3 of 3')).toBeVisible();
  const sent = (await modelRequests(request)).at(-1)!.messages;
  expect(sent.at(-2)!.content).toContain('Logline: A keeper who will not leave.');
});
