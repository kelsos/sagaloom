<script setup lang="ts">
// Whose point of view a chapter is told from, and when in the story it
// happens. Writing keeps to both; the continuity check flags slips.
import { computed } from 'vue';
import type { Chapter } from '../../lib/types';
import { useBook } from '../../stores/book';
import Dropdown from '../Dropdown.vue';

const props = defineProps<{ chapter: Chapter }>();
const book = useBook();
const characters = computed(() => (book.book?.bible.characters ?? []).map((c) => c.name).filter((n) => n.trim()));
/** The chapter's point of view, kept even if its character has gone from the bible. */
const choices = computed(() => {
  const pov = props.chapter.pov?.trim();
  return pov && !characters.value.includes(pov) ? [...characters.value, pov] : characters.value;
});

const options = computed(() => [
  { value: '', label: 'No set point of view' },
  ...choices.value.map((n) => ({ value: n, label: `${n}'s view` })),
]);

function set(field: 'pov' | 'when', value: string) {
  props.chapter[field] = value.trim();
  book.saveOutline();
}
</script>

<template>
  <span class="inline-flex max-w-full flex-wrap items-center gap-1.5">
    <Dropdown
      v-if="book.kind?.hasActs"
      :model-value="chapter.pov ?? ''"
      :options="options"
      size="sm"
      class="w-auto max-w-48"
      :aria-label="`Point of view of ${chapter.title || 'Untitled'}`"
      @change="set('pov', $event ?? '')"
    />
    <input
      :value="chapter.when ?? ''"
      class="field field-sm w-36 text-ink-dim hover:border-active-line"
      placeholder="When in the story"
      :aria-label="`When ${chapter.title || 'Untitled'} happens`"
      @click.stop
      @change="set('when', ($event.target as HTMLInputElement).value)"
    />
  </span>
</template>
