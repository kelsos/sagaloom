<script setup lang="ts">
import { useBook } from '../stores/book';
import ChapterList from './ChapterList.vue';
import QuoteCard from './QuoteCard.vue';

const book = useBook();
</script>

<template>
  <aside class="flex min-h-0 flex-col gap-5 overflow-auto border-r border-line-soft bg-panel p-4">
    <ChapterList v-if="book.book" />
    <QuoteCard class="mt-auto" />
  </aside>
</template>
