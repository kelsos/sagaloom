<script setup lang="ts">
import { computed } from 'vue';
import { useBook } from '../../stores/book';

// The bible's contents, and how far into the written chapters the story so
// far reaches.
const book = useBook();
const rows = computed(() => {
  const b = book.book?.bible;
  return [
    ['Characters', b?.characters?.length ?? 0, 'text-violet'],
    ['Locations', b?.locations?.length ?? 0, 'text-bad'],
    ['Themes', b?.themes?.length ?? 0, 'text-teal'],
    ['Timeline events', b?.timeline?.length ?? 0, 'text-amber'],
  ] as const;
});
const status = computed(() => {
  const { written, folded } = book.memoryCoverage;
  if (!written) return 'nothing written yet';
  return `${folded >= written ? written : `${folded} of ${written}`} ${book.units(written)} in the story so far`;
});
</script>

<template>
  <section>
    <div class="flex items-baseline justify-between">
      <h3 class="label">What the model knows</h3>
      <span class="text-2xs text-ink-faint">{{ status }}</span>
    </div>
    <div v-for="[k, v, c] in rows" :key="k" class="flex items-center gap-2 py-1 text-sm">
      <span :class="c">◆</span><span class="flex-1 text-ink-dim">{{ k }}</span><span>{{ v }}</span>
    </div>
  </section>
</template>
