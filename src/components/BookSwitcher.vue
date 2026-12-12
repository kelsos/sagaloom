<script setup lang="ts">
// The open book's details, and its other books, a click away in the top
// bar: the most recent few, then the whole library and a new book.
import { computed } from 'vue';
import { useRouter } from 'vue-router';
import { resumeRoute } from '../router';
import { useApp } from '../stores/app';
import { useBook } from '../stores/book';
import Dropdown, { type DropdownOption } from './Dropdown.vue';

const app = useApp();
const book = useBook();
const router = useRouter();

const RECENT = 8;
const LIBRARY = '__library';
const DETAILS = '__details';
const options = computed<DropdownOption[]>(() => [
  { value: DETAILS, label: 'Book details…', group: 'This book' },
  ...app.books
    .filter((b) => b.id !== book.id)
    .slice(0, RECENT)
    .map((b) => ({
      value: b.id,
      label: `${b.title || 'Untitled'} · ${b.chapterCount} ${app.unitsOf(b.kind, b.chapterCount)}`,
      group: 'Recent books',
    })),
  { value: LIBRARY, label: app.books.length > RECENT + 1 ? `All ${app.books.length} books, or a new one` : 'Library, or a new book' },
]);

function go(id: string | undefined) {
  if (!id) return;
  if (id === DETAILS) return void (app.detailsOpen = true);
  void router.push(id === LIBRARY ? '/' : resumeRoute(id));
}
</script>

<template>
  <Dropdown
    class="w-auto shrink-0"
    :model-value="''"
    :options="options"
    size="sm"
    placeholder="Books"
    aria-label="Switch book"
    @update:model-value="go"
  />
</template>
