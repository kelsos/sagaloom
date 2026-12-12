<script setup lang="ts">
import { computed } from 'vue';
import { bookRoute } from '../../router';
import { useBook } from '../../stores/book';

const book = useBook();
const rows = computed(() => {
  const b = book.book;
  if (!b) return [];
  return (
    [
      ['Premise', b.meta.premise],
      ['Themes', (b.bible.themes ?? []).join(', ')],
      ['Tone', b.bible.tone],
      ['POV / Tense', book.kind?.hasPovTense ? `${b.meta.pov} / ${b.meta.tense}` : ''],
    ] as const
  ).filter(([, v]) => v);
});
</script>

<template>
  <section v-if="rows.length">
    <div class="flex items-baseline justify-between">
      <h3 class="label">Story bible</h3>
      <RouterLink :to="bookRoute(book.id, 'bible')" class="text-xs text-gold hover:underline">Open</RouterLink>
    </div>
    <div v-for="[k, v] in rows" :key="k" class="mb-2">
      <div class="text-2xs text-ink-faint">{{ k }}</div>
      <div class="line-clamp-4 text-sm text-ink-dim">{{ v }}</div>
    </div>
  </section>
</template>
