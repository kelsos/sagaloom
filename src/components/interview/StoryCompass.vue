<script setup lang="ts">
import { computed } from 'vue';
import { useBook } from '../../stores/book';
import { areaOf } from '../../lib/interview';
import { useApp } from '../../stores/app';

// What the plan needs from the interview, what the author has settled, and
// the notes the interview kept.
const app = useApp();
const book = useBook();
const next = computed(() => book.plan.suggested?.probing ?? '');

const status = computed(() => {
  const n = book.settled.size;
  const total = book.areas.length;
  if (n >= total) return ['Every area is settled.', 'Build the outline now, or keep talking to go deeper.'];
  if (n >= total - 2) return [`${n} of ${total} areas settled.`, 'That’s enough to build on. Carry on if the rest matter to this book.'];
  return [`${n} of ${total} areas settled.`, 'The next questions go to what’s still open.'];
});

const state = (id: string) => (book.settled.has(id) ? 'settled' : next.value === id ? 'next' : 'open');
const CLASS = { settled: 'border-green/60 bg-green/15 text-ink', next: 'border-gold/70 text-gold', open: 'border-line text-ink-faint' };
const TITLE = { settled: 'Settled', next: 'Up next', open: 'Still open' };

/** The notes, under their areas, in the areas' order. */
const notes = computed(() => {
  const facts = new Map<string, string[]>();
  for (const m of book.plan.messages) {
    for (const n of m.noted ?? []) {
      const a = areaOf(app.catalog.areas, book.areas, n.area);
      if (a && n.fact.trim()) facts.set(a.id, [...(facts.get(a.id) ?? []), n.fact]);
    }
  }
  return book.areas.filter((a) => facts.has(a.id)).map((a) => ({ label: a.label, facts: facts.get(a.id)! }));
});
</script>

<template>
  <section>
    <h3 class="label">Interview</h3>
    <ul class="flex flex-wrap gap-1.5" aria-label="What the plan needs">
      <li
        v-for="a in book.areas"
        :key="a.id"
        class="rounded-full border px-2 py-0.5 text-2xs"
        :class="CLASS[state(a.id)]"
        :title="`${TITLE[state(a.id)]}: ${a.needs}`"
        :aria-label="`${a.label}: ${TITLE[state(a.id)]}`"
      >
        {{ a.label }}
      </li>
    </ul>
    <p class="mt-2 text-xs text-ink-dim"><b class="text-ink">{{ status[0] }}</b> {{ status[1] }}</p>
    <details v-if="notes.length" class="mt-2 text-xs">
      <summary class="cursor-pointer text-ink-dim hover:text-ink">What’s settled so far</summary>
      <dl class="mt-1.5 flex flex-col gap-1.5">
        <div v-for="n in notes" :key="n.label">
          <dt class="font-medium text-ink">{{ n.label }}</dt>
          <dd v-for="f in n.facts" :key="f" class="text-ink-dim">{{ f }}</dd>
        </div>
      </dl>
    </details>
  </section>
</template>
