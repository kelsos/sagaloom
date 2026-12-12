import { expect, test } from '@playwright/test';
import { expectToast, resetModel, seedBook } from './helpers';

test.beforeEach(async ({ request }) => resetModel(request));

test('the strip shows where the book stands, and each step leads there', async ({ page, request }) => {
  // One interview answer, an outline of three, the first one written.
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/outline`);
  const strip = page.getByRole('navigation', { name: 'Where the book stands' });
  const step = (name: string) => strip.getByRole('button', { name: new RegExp(`^${name}:`) });

  await expect(step('Interview')).toHaveAccessibleName(/^Interview: Under way\. 1 of 7 areas settled$/);
  // No brief, but the outline is built: passed over, not nagged about.
  await expect(step('Brief')).toHaveAccessibleName(/^Brief: Passed over/);
  await expect(step('Outline')).toHaveAttribute('aria-current', 'step');
  await expect(step('Draft')).toHaveAccessibleName('Draft: Under way. 1 of 3 chapters written. Next');

  // Drafting opens the first chapter with no text.
  await step('Draft').click();
  await expect(page).toHaveURL(new RegExp(`/write/${chapters[1]}$`));
  await expect(step('Draft')).toHaveAttribute('aria-current', 'step');

  // An export counts while the book is as it was exported.
  await step('Export').click();
  await expect(page).toHaveURL(/\/export$/);
  await expect(step('Export')).toHaveAccessibleName(/^Export: Not started/);
  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download .epub' }).click();
  await download;
  await expectToast(page, 'EPUB exported.');
  await expect(step('Export')).toHaveAccessibleName('Export: Done. Exported as it is now');

  // The interview is beside the outline.
  await step('Interview').click();
  await expect(page).toHaveURL(/\/outline$/);
  await expect(page.getByRole('button', { name: 'Next question' })).toBeVisible();
});
