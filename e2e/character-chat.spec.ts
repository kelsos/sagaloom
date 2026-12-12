import { expect, test } from '@playwright/test';
import { modelRequests, resetModel, savedBook, seedBook } from './helpers';

test.beforeEach(async ({ request }) => resetModel(request));

test('a character drafted in a chat, changed, and added to the bible', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, { data: { characters: [{ name: 'Jo', role: 'a writer' }] } });
  await page.goto(`/#/book/${id}/bible`);
  const panel = page.getByRole('region', { name: 'Character chat' });
  await panel.getByRole('button', { name: 'New character' }).click();

  const say = panel.getByLabel('Your message');
  await expect(say).toBeFocused();
  await say.fill('A smuggler who owes the club money.');
  await say.press('Enter');
  const drafts = panel.getByLabel('Draft');
  await expect(drafts.last()).toContainText('Name: Sallie Gardiner');
  await expect(drafts.last()).toContainText('in her thirties');
  // Sending waits for the draft to finish.
  await expect(panel.getByRole('button', { name: 'Send' })).toBeVisible();

  // The model was told the book and the cast, and the request.
  const first = (await modelRequests(request)).at(-1)!;
  expect(first.messages).toHaveLength(1);
  expect(first.messages[0]!.content).toContain('- Jo: a writer');
  expect(first.messages[0]!.content).toMatch(/The character: A smuggler who owes the club money\.$/);

  await say.fill('Make her older.');
  await say.press('Enter');
  await expect(drafts.last()).toContainText('in her fifties');
  // The second turn carries the first draft.
  const second = (await modelRequests(request)).at(-1)!;
  expect(second.messages.map((m) => m.role)).toEqual(['user', 'assistant', 'user']);
  await expect(panel.getByRole('button', { name: 'Send' })).toBeVisible();

  // Kept with the book, so it's there after a reload.
  await expect.poll(async () => (await savedBook(request, id)).plan.characterChats?.[0]?.messages.length).toBe(4);
  await page.reload();
  await panel.getByRole('button', { name: 'Open Sallie Gardiner' }).click();
  await expect(panel.getByLabel('Draft').last()).toContainText('in her fifties');

  await panel.getByRole('button', { name: 'Make it a bible entry' }).click();
  const form = panel.getByRole('form', { name: 'Character draft' });
  await expect(form.getByLabel('Name')).toHaveValue('Sallie Gardiner');
  await expect(form.getByLabel('Description')).toHaveValue(/in her fifties/);
  await expect(form.getByLabel('Related to')).toHaveValue('Jo');
  await form.getByLabel('Role').fill('the smuggler');
  await form.getByRole('button', { name: 'Add to the bible' }).click();

  await expect
    .poll(async () => (await savedBook(request, id)).bible.characters.map((c: { name: string }) => c.name))
    .toEqual(['Jo', 'Sallie Gardiner']);
  const sofie = (await savedBook(request, id)).bible.characters[1];
  expect(sofie.role).toBe('the smuggler');
  expect(sofie.lines).toEqual(['Not tonight.', 'Pay me first.']);
  expect(sofie.relationships).toEqual([{ with: 'Jo', is: 'owes her a favour' }]);
  // The finished chat is let go.
  await expect.poll(async () => (await savedBook(request, id)).plan.characterChats).toEqual([]);
});

test('a bible character reworked in a chat starts from their entry', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, {
    data: { characters: [{ name: 'Jo', role: 'a writer', description: 'Draws maps that come true.' }] },
  });
  await page.goto(`/#/book/${id}/bible`);
  await page.getByRole('button', { name: 'Expand Jo' }).click();
  await page.getByRole('button', { name: 'Rework in a chat' }).click();
  const panel = page.getByRole('region', { name: 'Character chat' });
  await expect(panel).toContainText('What should change about Jo?');
  await panel.getByLabel('Your message').fill('Make her older.');
  await panel.getByLabel('Your message').press('Enter');
  await expect(panel.getByLabel('Draft').last()).toContainText('in her fifties');

  // Her entry went first, as the draft being reworked; she isn't in the cast list.
  const sent = (await modelRequests(request)).at(-1)!.messages;
  expect(sent.map((m) => m.role)).toEqual(['user', 'assistant', 'user']);
  expect(sent[1]!.content).toContain('Description: Draws maps that come true.');
  expect(sent[2]!.content).toMatch(/^Make her older\.\n\n\(Reply with the whole character/);
  expect(sent[0]!.content).not.toContain('- Jo');
  await expect(panel.getByRole('button', { name: 'Use this for Jo' })).toBeVisible();
});

test('fleshing out a character starts from the manuscript and adds to their entry', async ({ page, request }) => {
  const { id } = await seedBook(request, {
    content: 'Jo wound the lamp at dusk. Rain fell on the quay. Jo counted the turns aloud.',
  });
  await request.patch(`/api/books/${id}/bible`, {
    data: {
      characters: [
        { name: 'Jo', role: 'a writer', lines: ['Wind it.'], relationships: [{ with: 'Beth', is: 'sister' }] },
        { name: 'Beth', role: 'her sister' },
      ],
    },
  });
  await page.goto(`/#/book/${id}/bible`);
  await page.getByRole('button', { name: 'Expand Jo' }).click();
  await page.getByRole('button', { name: 'Flesh out' }).click();

  // The request goes at once, with what the chapters show of her.
  const panel = page.getByRole('region', { name: 'Character chat' });
  await expect(panel.getByLabel('You', { exact: true })).toContainText('Flesh them out');
  await expect(panel.getByRole('button', { name: 'Send' })).toBeVisible();
  const first = (await modelRequests(request)).at(-1)!.messages[0]!.content;
  expect(first).toContain(
    'WHAT THE MANUSCRIPT SHOWS OF JO (keep to this):\n[Playing Pilgrims] Jo wound the lamp at dusk. Jo counted the turns aloud.',
  );

  await panel.getByRole('button', { name: 'Use this for Jo' }).click();
  const form = panel.getByRole('form', { name: 'Character draft' });
  // Her name stays; what's new and what changed are marked.
  await expect(form.getByLabel('Name')).toHaveValue('Jo');
  await expect(form.getByText('Look new')).toBeVisible();
  await expect(form.getByText('Role changed')).toBeVisible();
  await form.getByRole('button', { name: 'Update Jo' }).click();

  await expect
    .poll(async () => (await savedBook(request, id)).bible.characters[0].look)
    .toBe('Salt-grey coat, a scar through one eyebrow.');
  const jo = (await savedBook(request, id)).bible.characters[0];
  expect(jo.name).toBe('Jo');
  // Added to, not replaced; and never related to herself.
  expect(jo.lines).toEqual(['Wind it.', 'Not tonight.', 'Pay me first.']);
  expect(jo.relationships).toEqual([{ with: 'Beth', is: 'sister' }]);
});

test('a place drafted in a chat goes in the bible as one description', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await request.patch(`/api/books/${id}/bible`, {
    data: { characters: [{ name: 'Jo Bhaer', role: 'the keeper' }], locations: [{ name: 'The Light', description: 'The lighthouse.' }] },
  });
  await page.goto(`/#/book/${id}/bible`);
  const panel = page.getByRole('region', { name: 'Character chat' });
  await panel.getByRole('button', { name: 'New place' }).click();
  await panel.getByLabel('Your message').fill('The chapel the flood took.');
  await panel.getByLabel('Your message').press('Enter');
  await expect(panel.getByLabel('Draft').last()).toContainText('Kind: a drowned chapel');
  await expect(panel.getByRole('button', { name: 'Send' })).toBeVisible();
  const sent = (await modelRequests(request)).at(-1)!.messages[0]!.content;
  expect(sent).toContain("THE PLACES SO FAR (don't reuse these names):\n- The Light: The lighthouse.");
  expect(sent).toMatch(/The place: The chapel the flood took\.$/);

  await panel.getByRole('button', { name: 'Make it a bible entry' }).click();
  const form = panel.getByRole('form', { name: 'Character draft' });
  await expect(form).toContainText('A new place');
  await expect(form.getByLabel('Role')).toHaveCount(0);
  await expect(form.getByLabel('Description')).toHaveValue(
    'A drowned chapel. Under the bay since the flood took the old town.\nSenses: Green light through the water; a bell at low tide.\nDetails: a bell rope; pews furred with weed.\nPeople: Jo Bhaer (where her mother is buried).',
  );
  await form.getByRole('button', { name: 'Add to the bible' }).click();
  await expect
    .poll(async () => (await savedBook(request, id)).bible.locations.map((l: { name: string }) => l.name))
    .toEqual(['The Light', "St Bride's"]);
  // A place, with none of a character's fields.
  const place = (await savedBook(request, id)).bible.locations[1];
  for (const k of ['role', 'voice', 'lines', 'relationships', 'arc']) expect(place).not.toHaveProperty(k);
});

test('fleshing out a place starts from the chapters it appears in', async ({ page, request }) => {
  const { id } = await seedBook(request, { content: 'The Light stood on the point. Rain fell. Gulls slept on the Light all winter.' });
  await request.patch(`/api/books/${id}/bible`, { data: { locations: [{ name: 'The Light', description: 'The lighthouse.' }] } });
  await page.goto(`/#/book/${id}/bible`);
  await page.getByRole('button', { name: 'Expand The Light' }).click();
  await page.getByRole('button', { name: 'Flesh out' }).click();
  const panel = page.getByRole('region', { name: 'Character chat' });
  await expect(panel.getByRole('button', { name: 'Send' })).toBeVisible();
  const sent = (await modelRequests(request)).at(-1)!.messages;
  expect(sent[0]!.content).toContain(
    'WHAT THE MANUSCRIPT SHOWS OF THE LIGHT (keep to this):\n[Playing Pilgrims] The Light stood on the point. Gulls slept on the Light all winter.',
  );
  expect(sent[1]!.content).toBe('Name: The Light\nDescription: The lighthouse.');
  expect(sent[2]!.content).toMatch(/^Flesh it out/);

  await panel.getByRole('button', { name: 'Use this for The Light' }).click();
  const form = panel.getByRole('form', { name: 'Character draft' });
  await expect(form.getByLabel('Name')).toHaveValue('The Light');
  await form.getByRole('button', { name: 'Update The Light' }).click();
  await expect.poll(async () => (await savedBook(request, id)).bible.locations[0].description).toMatch(/^A drowned chapel\./);
  expect((await savedBook(request, id)).bible.locations[0].name).toBe('The Light');
});
