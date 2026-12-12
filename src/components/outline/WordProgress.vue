<script setup lang="ts">
// A chapter's words against its target, with the target editable in place.
import { computed } from 'vue';
import { nf } from '../../lib/text';
import type { Chapter } from '../../lib/types';
import { useBook } from '../../stores/book';

const props = defineProps<{ chapter: Chapter; editable?: boolean }>();
const book = useBook();
const words = computed(() => book.wordsOf(props.chapter));
const target = computed(() => props.chapter.wordTarget ?? 0);
const share = computed(() => (target.value ? Math.min(1, words.value / target.value) : 0));

function setTarget(e: Event) {
  const n = Math.max(0, Math.round(Number((e.target as HTMLInputElement).value) || 0));
  book.setWordTarget(props.chapter, n);
}
</script>

<template>
  <span class="inline-flex flex-col gap-1">
    <span class="inline-flex items-center gap-1">
      {{ nf(words) }}
      <template v-if="editable">
        /
        <input
          :value="target || ''"
          type="number"
          min="0"
          step="100"
          class="field field-sm w-20 tabular-nums"
          placeholder="target"
          :aria-label="`Word target for ${chapter.title || 'Untitled'}`"
          @change="setTarget"
        />
      </template>
      <template v-else-if="target">/ {{ nf(target) }}</template>
      words
    </span>
    <span v-if="target" class="block h-0.5 w-full overflow-hidden rounded-full bg-line" aria-hidden="true">
      <span class="block h-full rounded-full" :class="share >= 1 ? 'bg-green' : 'bg-gold'" :style="{ width: `${share * 100}%` }" />
    </span>
  </span>
</template>
