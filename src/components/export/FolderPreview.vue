<script setup lang="ts">
// What the book folder holds, as the files inside the zip (see store.rs),
// each with what's in it for this book.
import { computed } from 'vue';
import { useBook } from '../../stores/book';

const book = useBook();
const b = computed(() => book.book!);
const count = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString('en')} ${n === 1 ? one : many}`;

const files = computed(() => {
  const bible = b.value.bible;
  const answers = book.answeredCount;
  const brief = book.briefVersions.length;
  return [
    { name: 'book.json', what: 'Title, author, premise and the book’s settings' },
    {
      name: 'outline.json',
      what: [count(book.chapters.length, book.unit('chapter'), book.unit('chapters')), book.acts.length && count(book.acts.length, 'act')]
        .filter(Boolean)
        .join(', '),
    },
    {
      name: 'chapters/',
      what: `${count(book.writtenChapters.length, 'file')} with text, ${count(
        book.chapters.reduce((n, c) => n + book.wordsOf(c), 0),
        'word',
      )}`,
    },
    {
      name: 'bible.json',
      what: [count(bible?.characters?.length ?? 0, 'character'), count(bible?.locations?.length ?? 0, 'place')].join(', '),
    },
    {
      name: 'plan.json',
      what:
        answers || brief
          ? [count(answers, 'interview answer'), brief ? count(brief, 'brief version') : ''].filter(Boolean).join(', ')
          : 'No interview yet',
    },
    { name: 'notes.md', what: b.value.notes?.trim() ? count(b.value.notes.trim().split(/\s+/).length, 'word') : 'Empty' },
    { name: 'design.json', what: 'The page design' },
    { name: 'assets/', what: count(b.value.assets.length, 'image or font', 'images and fonts') },
  ];
});
</script>

<template>
  <div class="flex h-full flex-col justify-center" aria-label="Folder preview">
    <div class="rounded-r border border-line-soft bg-panel-2 p-4 font-mono text-xs">
      <p class="mb-2 text-ink">{{ b.meta.id }}/</p>
      <ul class="flex flex-col gap-1.5">
        <li v-for="f in files" :key="f.name" class="grid grid-cols-[9rem_minmax(0,1fr)] gap-3 pl-4">
          <span class="text-gold">{{ f.name }}</span>
          <span class="truncate font-sans text-ink-dim">{{ f.what }}</span>
        </li>
      </ul>
    </div>
    <p class="mt-3 text-xs text-ink-faint">Import the zip into Sagaloom on another computer to carry on there.</p>
  </div>
</template>
