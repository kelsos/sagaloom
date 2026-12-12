<script setup lang="ts">
import { computed } from 'vue';
import { useBook } from '../stores/book';

// The book's tone (or premise) as a pull quote, a reminder of what it's for.
const book = useBook();
const line = computed(() => book.book && (book.book.bible.tone || book.book.meta.premise));
</script>

<template>
  <blockquote v-if="line" class="rounded-r border border-line-soft bg-panel-2 p-3 font-serif text-sm italic leading-relaxed text-ink-dim">
    “{{ line }}”
    <footer class="mt-1.5 text-2xs not-italic text-ink-faint">from {{ book.book!.meta.title || 'Untitled' }}</footer>
  </blockquote>
</template>
