<script setup lang="ts">
import { computed } from 'vue';
import { nf, wc } from '../../lib/text';
import type { Chapter } from '../../lib/types';
import { useBookStats } from '../../composables/useBookStats';
import { deadlinePlan, shortDate } from '../../lib/deadline';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';

// Today's words against the daily goal, this session's, and how long the
// chapter takes to read.
const props = defineProps<{ chapter: Chapter }>();
const app = useApp();
const goal = computed(() => app.settings?.goals?.dailyWords ?? 0);
const today = computed(() => app.writing?.today ?? 0);
const book = useBook();
const { total } = useBookStats();
const deadline = computed(() => book.book?.meta.deadline ?? null);
const plan = computed(() => deadline.value && deadlinePlan(deadline.value, total.value));
/** About 230 words a minute, as most readers go. */
const minutes = computed(() => Math.max(1, Math.round(wc(props.chapter.content) / 230)));
</script>

<template>
  <span class="inline-flex flex-wrap items-center gap-x-3 gap-y-1" aria-label="Writing today">
    <span v-if="goal" class="inline-flex items-center gap-1.5" :title="`${nf(today)} of ${nf(goal)} words today`">
      <span class="h-1.5 w-16 overflow-hidden rounded-full bg-line" aria-hidden="true">
        <span class="block h-full bg-gold" :style="{ width: `${Math.min(100, (today / goal) * 100)}%` }" />
      </span>
      {{ nf(today) }} / {{ nf(goal) }} today
    </span>
    <span v-else-if="app.writing">{{ nf(today) }} words today</span>
    <span v-if="app.sessionWords > 0">+{{ nf(app.sessionWords) }} this session</span>
    <span v-if="deadline && plan?.state === 'on'" :title="`${nf(plan.left)} words to go by ${shortDate(deadline.by)}`">
      {{ nf(plan.perDay) }} a day to {{ nf(deadline.words) }} by {{ shortDate(deadline.by) }}
    </span>
    <span>~{{ minutes }} min read</span>
  </span>
</template>
