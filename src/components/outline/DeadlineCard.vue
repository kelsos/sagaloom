<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useBookStats } from '../../composables/useBookStats';
import { deadlinePlan, shortDate } from '../../lib/deadline';
import { nf } from '../../lib/text';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';

// A length to reach by a date ("80,000 words by 1 March"), as what it asks
// of each day: the words left over the days left. It moves as you write.
const app = useApp();
const book = useBook();
const { total } = useBookStats();
const deadline = computed(() => book.book?.meta.deadline ?? null);
const plan = computed(() => deadline.value && deadlinePlan(deadline.value, total.value));

const editing = ref(false);
const words = ref(80_000);
const by = ref('');
watch(
  deadline,
  (d) => {
    words.value = d?.words ?? Math.max(80_000, Math.ceil(total.value / 10_000) * 10_000);
    by.value = d?.by ?? '';
  },
  { immediate: true },
);

async function save() {
  if (!by.value || words.value <= 0) return;
  await book.setDeadline({ words: Math.round(words.value), by: by.value }).catch(app.fail);
  editing.value = false;
}
async function clear() {
  await book.setDeadline(null).catch(app.fail);
  editing.value = false;
}
</script>

<template>
  <section class="panel p-4" aria-label="Deadline">
    <div class="flex flex-wrap items-center gap-2">
      <h2 class="label mb-0 mr-auto">Deadline</h2>
      <button v-if="!editing" class="btn btn-ghost btn-sm" @click="editing = true">{{ deadline ? 'Change' : 'Set one' }}</button>
    </div>
    <form v-if="editing" class="mt-2 flex flex-wrap items-end gap-2" @submit.prevent="save">
      <label class="flex flex-col"
        ><span class="label">Words</span>
        <input v-model.number="words" type="number" min="1000" step="1000" class="field w-32" />
      </label>
      <label class="flex flex-col"><span class="label">By</span><input v-model="by" type="date" class="field" required /></label>
      <button class="btn btn-primary btn-sm" type="submit">Save</button>
      <button v-if="deadline" class="btn btn-ghost btn-sm" type="button" @click="clear">Remove</button>
      <button class="btn btn-ghost btn-sm" type="button" @click="editing = false">Cancel</button>
    </form>
    <p v-else-if="deadline && plan" class="mt-1 text-sm" role="status">
      <template v-if="plan.state === 'done'">Reached: {{ nf(total) }} of {{ nf(deadline.words) }} words.</template>
      <template v-else-if="plan.state === 'passed'">
        {{ shortDate(deadline.by) }} has passed, {{ nf(plan.left) }} words short. Set a new date?
      </template>
      <template v-else>
        {{ nf(plan.left) }} words to go by {{ shortDate(deadline.by) }}: about
        <span class="font-medium text-gold">{{ nf(plan.perDay) }} a day</span> for {{ plan.days }} {{ plan.days === 1 ? 'day' : 'days' }}.
      </template>
    </p>
    <p v-else class="mt-1 text-xs text-ink-faint">A length to reach by a date, turned into words a day as you go.</p>
  </section>
</template>
