<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { nf } from '../../lib/text';
import { useApp } from '../../stores/app';

// The last 30 days of words added, across every book, with the run of
// days written and today against the goal.
const app = useApp();
onMounted(() => void app.refreshWriting(true));
const days = computed(() => app.writing?.days ?? []);
const most = computed(() => Math.max(1, ...days.value.map((d) => d.words)));
const total = computed(() => days.value.reduce((n, d) => n + d.words, 0));
const goal = computed(() => app.settings?.goals?.dailyWords ?? 0);
const label = (d: { date: string; words: number }) =>
  `${new Date(`${d.date}T12:00:00`).toLocaleDateString([], { day: 'numeric', month: 'short' })}: ${nf(d.words)} words`;
</script>

<template>
  <section v-if="app.writing" class="panel flex flex-col gap-3 p-5" aria-label="Your writing">
    <h2 class="label mb-0">Your writing</h2>
    <div class="flex flex-wrap gap-x-6 gap-y-1 text-sm">
      <span
        ><b class="text-ink">{{ nf(app.writing.today) }}</b> <span class="text-ink-dim"
          >today{{ goal ? ` of ${nf(goal)}` : '' }}</span
        ></span
      >
      <span
        ><b class="text-ink">{{ app.writing.streak }}</b>{{ ' '
        }}<span class="text-ink-dim">{{ app.writing.streak === 1 ? 'day' : 'days' }} in a row</span></span
      >
      <span><b class="text-ink">{{ nf(total) }}</b> <span class="text-ink-dim">in 30 days</span></span>
    </div>
    <div
      class="relative flex h-16 items-end gap-0.5"
      role="img"
      :aria-label="`Words added each day for the last 30 days, ${nf(total)} in all`"
    >
      <div
        v-if="goal && goal <= most"
        class="pointer-events-none absolute inset-x-0 border-t border-dashed border-line"
        :style="{ bottom: `${(goal / most) * 100}%` }"
        aria-hidden="true"
      />
      <span
        v-for="d in days"
        :key="d.date"
        class="min-h-0.5 flex-1 rounded-t-sm"
        :class="d.words ? (goal && d.words >= goal ? 'bg-gold' : 'bg-gold-deep') : 'bg-line'"
        :style="{ height: `${Math.max(2, (d.words / most) * 100)}%` }"
        :title="label(d)"
      />
    </div>
    <p class="text-2xs text-ink-faint">Words added to your chapters, across every book. Set a daily goal in Settings.</p>
  </section>
</template>
