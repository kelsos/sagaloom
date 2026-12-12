import { expect, type APIRequestContext, type Locator, type Page } from '@playwright/test';

/** The stand-in model's address; it also serves the stand-in wiki. */
export const MODEL = `http://127.0.0.1:${process.env.FAKE_OLLAMA_PORT ?? 11555}`;

/** Clear what the stand-in model recorded. */
export async function resetModel(request: APIRequestContext) {
  await request.post(`${MODEL}/__reset`);
}

/** Every chat request the stand-in model received, oldest first. */
export async function modelRequests(request: APIRequestContext): Promise<
  {
    model: string;
    stream: boolean;
    format?: { type: string; properties: Record<string, unknown> };
    messages: { role: string; content: string }[];
    options?: { num_ctx?: number; num_predict?: number; temperature?: number; top_k?: number; tuned?: boolean };
    think?: boolean;
    /** Set by `slow:1b` when the caller hung up before it answered. */
    hungUp?: boolean;
  }[]
> {
  return (await request.get(`${MODEL}/__requests`)).json();
}

/** The user message of the last chat request. */
export async function lastPrompt(request: APIRequestContext) {
  const all = await modelRequests(request);
  return all.at(-1)!.messages.at(-1)!.content;
}

export const unique = (prefix: string) => `${prefix} ${Date.now().toString(36)}${Math.random().toString(36).slice(2, 5)}`;

/** A book with an outline, prose in its first chapter and an answered interview. */
export async function seedBook(request: APIRequestContext, opts: { title?: string; content?: string; kind?: string } = {}) {
  const meta = await (
    await request.post('/api/books', {
      data: { title: opts.title ?? unique('Seeded'), premise: 'A writer.', kind: opts.kind ?? 'novel' },
    })
  ).json();
  const id: string = meta.id;
  const outline = await (
    await request.put(`/api/books/${id}/outline`, {
      data: {
        chapters: [{ title: 'Playing Pilgrims', summary: 'She starts.' }, { title: 'A Merry Christmas' }, { title: 'The Laurence Boy' }],
      },
    })
  ).json();
  const chapters: string[] = outline.chapters.map((c: { id: string }) => c.id);
  await request.put(`/api/books/${id}/chapters/${chapters[0]}`, {
    data: { content: opts.content ?? 'Jo dipped the pen. The garret 😀 was colder than the club had promised.' },
  });
  await request.put(`/api/books/${id}/plan`, {
    data: {
      messages: [
        { role: 'assistant', content: 'Who is she?', probing: 'character' },
        { role: 'user', content: 'Jo, a writer.' },
      ],
      suggested: null,
    },
  });
  return { id, chapters, title: meta.title as string };
}

/** The saved book, as the server has it. */
/** Open the new-book form: the dialog, or the library itself when it's empty. */
export async function openNewBook(page: Page) {
  await page.goto('/');
  const button = page.getByRole('button', { name: 'New book' });
  const inline = page.getByRole('heading', { name: 'Start your first book' });
  await expect(button.or(inline)).toBeVisible();
  if (await button.isVisible()) await button.click();
}

export async function savedBook(request: APIRequestContext, id: string) {
  return (await request.get(`/api/books/${id}`)).json();
}

/** Wait for a toast with this text. */
export async function expectToast(page: Page, text: string | RegExp) {
  await expect(page.locator('.fixed[aria-live=polite]').getByText(text)).toBeVisible();
}

/** Select a passage in the manuscript textarea by its text. */
export async function selectInEditor(page: Page, passage: string) {
  await page.getByLabel('Manuscript').evaluate((el: HTMLTextAreaElement, p) => {
    const start = el.value.indexOf(p);
    el.focus();
    el.setSelectionRange(start, start + p.length);
    el.dispatchEvent(new Event('select'));
  }, passage);
}

/**
 * Pick from one of the app's dropdowns (a combobox button and its listbox),
 * by the option's value or, given `{ label }`, by its text.
 */
export async function choose(dropdown: Locator, option: string | { label: string }) {
  await dropdown.click();
  const list = dropdown.page().getByRole('listbox');
  const item =
    typeof option === 'string'
      ? list.locator(`[role="option"][data-value="${option}"]`)
      : list.getByRole('option', { name: option.label, exact: true });
  await item.click();
  await expect(list).toBeHidden();
}

/** Opens a tab of the writing panel beside the manuscript. */
export async function writingTab(page: Page, name: 'Write' | 'Notes' | 'Check') {
  await page.getByRole('tablist', { name: 'Writing tools' }).getByRole('tab', { name }).click();
}

/** Opens a tab of the story bible. */
export async function bibleTab(page: Page, name: 'Entries' | 'Relationships' | 'Style' | 'Story so far' | 'Add from…') {
  await page.getByRole('tablist', { name: 'Bible sections' }).getByRole('tab', { name }).click();
}

/** Runs one of the open chapter's actions from its menu. */
export async function chapterAction(page: Page, name: string) {
  await page.getByRole('button', { name: 'Chapter', exact: true }).click();
  await page.getByRole('menuitem', { name }).click();
}

/** Runs one of the outline's tools from its menu. */
export async function outlineTool(page: Page, name: string) {
  await page.getByRole('button', { name: 'Tools', exact: true }).click();
  await page.getByRole('menuitem', { name }).click();
}
