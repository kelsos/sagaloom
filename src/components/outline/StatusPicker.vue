<script setup lang="ts">
// Set where a chapter is in the writing.
import { STATUSES } from '../../lib/status';
import type { Chapter } from '../../lib/types';
import { useBook } from '../../stores/book';
import ChapterStatusDot from '../ChapterStatusDot.vue';
import Dropdown from '../Dropdown.vue';

defineProps<{ chapter: Chapter }>();
const book = useBook();
const options = STATUSES.map((s) => ({ value: s.id, label: s.label }));
</script>

<template>
  <span class="inline-flex items-center gap-1.5">
    <ChapterStatusDot :status="book.statusOf(chapter)" />
    <Dropdown
      :model-value="book.statusOf(chapter)"
      :options="options"
      size="sm"
      class="w-auto"
      :aria-label="`Status of ${chapter.title || 'Untitled'}`"
      @change="book.setStatus(chapter, $event!)"
    />
  </span>
</template>
