import { expect, test, type Locator, type Page } from '@playwright/test';
import { resetModel, seedBook } from './helpers';

test.use({ viewport: { width: 375, height: 812 } });
test.beforeEach(async ({ request }) => resetModel(request));

/** Nothing in it runs past the right edge of the screen. */
async function fits(page: Page, scope: Locator) {
  const width = page.viewportSize()!.width;
  const over = await scope.evaluate((root, w) => {
    const scrolls = (e: Element) => ['auto', 'scroll'].includes(getComputedStyle(e).overflowX);
    return [...root.querySelectorAll('button, input, textarea, select, label')]
      .filter((e) => {
        const r = e.getBoundingClientRect();
        if (!r.width || r.right <= w + 1) return false;
        for (let p = e.parentElement; p && p !== root.parentElement; p = p.parentElement) if (scrolls(p)) return false;
        return true;
      })
      .map((e) => e.textContent?.trim() || e.getAttribute('aria-label'));
  }, width);
  expect(over).toEqual([]);
}

test('the new-book form fits a phone and still holds still between kinds', async ({ page, request }) => {
  // The dialog: with no books, the form is the library page itself.
  await seedBook(request);
  await page.goto('/');
  await page.getByRole('button', { name: 'New book' }).click();
  const dialog = page.getByRole('dialog', { name: 'Start a new book' });
  await fits(page, dialog);
  const create = dialog.getByRole('button', { name: /^Create/ });
  const before = await create.boundingBox();
  await dialog.getByRole('radio', { name: /Picture book/ }).click();
  await fits(page, dialog);
  expect((await create.boundingBox())!.y).toBe(before!.y);
});

test('on a phone the selection menu shows every action, and outline rows keep their titles whole', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  const text = page.getByLabel('Manuscript');
  await text.click();
  await text.evaluate((el: HTMLTextAreaElement) => {
    el.setSelectionRange(0, 15);
    el.dispatchEvent(new Event('select'));
    el.dispatchEvent(new PointerEvent('pointerup', { bubbles: true }));
  });
  const menu = page.getByRole('toolbar', { name: 'Selection' });
  await expect(menu).toBeVisible();
  for (const name of ['Rewrite', 'Expand', 'Three versions', 'Revise with notes…', 'Add a note'])
    await expect(menu.getByRole('button', { name })).toBeInViewport({ ratio: 1 });

  await page.getByRole('link', { name: 'Outline' }).click();
  await page.getByRole('group', { name: 'View' }).getByRole('button', { name: 'List' }).click();
  const title = page.getByRole('button', { name: /A Merry Christmas/ }).getByText('A Merry Christmas');
  // One line: the controls sit under it rather than beside it.
  expect((await title.boundingBox())!.height).toBeLessThan(30);
  await fits(page, page.getByRole('main'));
});

test('on a phone the notes footer stays clear of the side panel, and a new view opens at its top', async ({ page, request }) => {
  const { id } = await seedBook(request);
  await page.goto(`/#/book/${id}/outline`);
  await page.getByRole('main').evaluate((m) => m.scrollTo({ top: 600 }));
  // On a phone Notes is under More.
  await page.getByRole('button', { name: 'More' }).click();
  await page.getByRole('menuitem', { name: 'Notes' }).click();
  await expect.poll(() => page.getByRole('main').evaluate((m) => m.scrollTop)).toBe(0);
  const footer = await page
    .getByRole('region', { name: 'Your notes' })
    .getByText(/^\d+ words?$/)
    .boundingBox();
  const side = await page.getByRole('region', { name: 'Start a section' }).boundingBox();
  expect(footer!.y + footer!.height).toBeLessThanOrEqual(side!.y);
});

test('on a phone the bar keeps five places; the rest are under More', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[0]}`);
  const nav = page.getByRole('navigation', { name: 'Main' });
  for (const name of ['Outline', 'Bible', 'Write', 'Read', 'More'])
    await expect(nav.getByRole(name === 'More' ? 'button' : 'link', { name })).toBeVisible();
  for (const name of ['Library', 'Notes', 'Pages', 'Export']) await expect(nav.getByRole('link', { name })).toBeHidden();
  await expect(nav.getByRole('link', { name: 'Write' })).toHaveAttribute('aria-current', 'page');

  await nav.getByRole('button', { name: 'More' }).click();
  const more = page.getByRole('menu', { name: 'More pages' });
  await more.getByRole('menuitem', { name: 'Export' }).click();
  await expect(page).toHaveURL(/\/export$/);
  await expect(more).toBeHidden();
  // More stands for the page it's holding.
  await nav.getByRole('button', { name: 'More' }).click();
  await expect(more.getByRole('menuitem', { name: 'Export' })).toHaveAttribute('aria-current', 'page');
  await more.getByRole('menuitem', { name: 'Settings' }).click();
  await expect(page.getByRole('dialog', { name: 'Settings' })).toBeVisible();
});
