<script setup lang="ts">
// Which act a chapter belongs to. Changing it moves the chapter to sit with
// that act's chapters.
import type { Chapter } from '../../lib/types';
import { computed } from 'vue';
import { useBook } from '../../stores/book';
import Dropdown from '../Dropdown.vue';

defineProps<{ chapter: Chapter }>();
const book = useBook();
const ROMAN = ['I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX', 'X'];
const options = computed(() =>
  book.acts.map((a, i) => ({ value: a.id, label: `Act ${ROMAN[i] ?? i + 1}${a.subtitle ? `: ${a.subtitle}` : ''}` })),
);
</script>

<template>
  <Dropdown
    :model-value="chapter.actId"
    :options="options"
    size="sm"
    class="w-auto max-w-56"
    :aria-label="`Act of ${chapter.title || 'Untitled'}`"
    @change="book.setChapterAct(chapter.id, $event!)"
  />
</template>
