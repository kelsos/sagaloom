import { expect, test } from '@playwright/test';
import { seedBook } from './helpers';

test('a book opens where it was left, and Home offers the way back', async ({ page, request }) => {
  const { id, chapters } = await seedBook(request);
  await page.goto(`/#/book/${id}/write/${chapters[1]}`);
  await expect(page.getByLabel('Chapter title')).toHaveValue('A Merry Christmas');
  await page.getByRole('link', { name: 'Bible' }).click();
  await expect(page).toHaveURL(/\/bible/);

  // The library: the book last open, with where it was left.
  await page.getByRole('link', { name: 'Library' }).click();
  const resume = page.getByRole('region', { name: 'Pick up where you left off' });
  await expect(resume).toContainText('Back to the bible');
  await resume.getByRole('link', { name: 'Continue' }).click();
  await expect(page).toHaveURL(new RegExp(`/book/${id}/bible`));

  // Write goes back to the chapter last open, even after a reload.
  await page.reload();
  await page.getByRole('link', { name: 'Write', exact: true }).click();
  await expect(page.getByLabel('Chapter title')).toHaveValue('A Merry Christmas');

  // A fresh start lands on the last book, where it was left.
  await page.goto('/');
  await expect(page).toHaveURL(new RegExp(`/book/${id}/write/${chapters[1]}`));
});

test('while reading, chapter links move through the book instead of opening the editor', async ({ page, request }) => {
  // A long first chapter, so the third starts well below the fold.
  const { id, chapters } = await seedBook(request, {
    content: Array.from({ length: 60 }, () => 'The tide came in over the flats.').join('\n\n'),
  });
  await request.put(`/api/books/${id}/chapters/${chapters[2]}`, { data: { content: 'North, at last.' } });
  await page.goto(`/#/book/${id}/read`);
  // Once the book is open on the reading page, its links are for reading.
  await expect(page.getByRole('article', { name: 'Playing Pilgrims' })).toBeVisible();
  const sidebar = page.getByRole('complementary').filter({ has: page.getByRole('heading', { name: 'Chapters' }) });
  await sidebar.getByRole('link', { name: /The Laurence Boy/ }).click();
  await expect(page).toHaveURL(new RegExp(`/read\\?ch=${chapters[2]}`));
  await expect(sidebar.getByRole('link', { name: /The Laurence Boy/ })).toHaveAttribute('aria-current', 'location');
  await expect(page.getByRole('article', { name: 'The Laurence Boy' })).toBeInViewport();
});
