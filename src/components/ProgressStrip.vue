<script setup lang="ts">
// Where the book stands, in the top bar: interview, brief, outline, draft,
// revise, export. Each step links to where it's done; the next one is
// marked. While writing it shrinks to its marks, to keep out of the way.
import { computed } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { exportsOf } from '../composables/useExport';
import { progress, type Step, type StepId } from '../lib/progress';
import { useApp } from '../stores/app';
import { useBook } from '../stores/book';

const app = useApp();
const book = useBook();
const route = useRoute();
const router = useRouter();

const steps = computed(() =>
  progress({
    answers: book.answeredCount,
    explored: book.settled.size,
    areas: book.areas.length,
    brief: { has: !!book.briefText, behind: book.briefBehind, moved: book.briefMoved },
    structure: book.kind?.hasActs === false ? 'spreads' : 'outline',
    unit: [book.unit('chapter'), book.unit('chapters')],
    chapters: book.chapters.map((c) => ({
      id: c.id,
      words: book.wordsOf(c),
      status: book.statusOf(c),
      notes: c.marginNotes?.length ?? 0,
    })),
    exported: exportsOf(book.id)[0] ?? null,
    words: book.chapters.reduce((n, c) => n + book.wordsOf(c), 0),
  }),
);

/** The step the page on screen belongs to. */
const HERE: Record<string, StepId> = { outline: 'outline', write: 'draft', export: 'export' };
const here = computed(() => HERE[String(route.name)]);
const compact = computed(() => route.name === 'write');

function go(s: Step) {
  const id = book.id;
  if (s.id === 'interview') {
    // The interview sits beside the outline.
    if (app.contextShown !== '1') app.togglePanel('context');
    return void router.push({ name: 'outline', params: { id } });
  }
  if (s.id === 'brief') return void router.push({ name: 'outline', params: { id }, query: { brief: '1' } });
  if (s.id === 'outline') return void router.push({ name: 'outline', params: { id } });
  if (s.id === 'export') return void router.push({ name: 'export', params: { id } });
  return void router.push({ name: 'write', params: { id, ...(s.chapter ? { chapter: s.chapter } : {}) } });
}

const STATE = { done: 'Done', part: 'Under way', todo: 'Not started', skipped: 'Passed over' } as const;
</script>

<template>
  <nav class="strip" :class="{ compact }" aria-label="Where the book stands">
    <ol class="flex items-center">
      <li v-for="(s, i) in steps" :key="s.id" class="flex items-center">
        <span v-if="i" class="rule" :class="s.state === 'done' || s.state === 'part' ? 'lit' : ''" aria-hidden="true" />
        <button
          type="button"
          class="step"
          :class="[s.state, { next: s.next, here: here === s.id }]"
          :data-tip="`${s.label}: ${s.detail}`"
          :aria-label="`${s.label}: ${STATE[s.state]}. ${s.detail}${s.next ? '. Next' : ''}`"
          :aria-current="here === s.id ? 'step' : undefined"
          @click="go(s)"
        >
          <span class="mark" aria-hidden="true" />
          <span class="name">{{ s.label }}</span>
        </button>
      </li>
    </ol>
  </nav>
</template>

<style scoped>
.strip {
  flex-shrink: 0;
}
.rule {
  width: 0.9rem;
  height: 1px;
  background: var(--color-line);
}
.rule.lit {
  background: color-mix(in srgb, var(--green) 55%, var(--color-line));
}
.step {
  position: relative;
  display: flex;
  align-items: center;
  gap: 0.4rem;
  padding: 0.25rem 0.45rem;
  border-radius: 999px;
  font-size: 0.75rem;
  color: var(--color-ink-faint);
  white-space: nowrap;
}
.step:hover {
  background: var(--color-panel-2);
  color: var(--color-ink);
}
.step:focus-visible {
  outline: 2px solid var(--gold);
  outline-offset: 1px;
}
.step.here {
  background: var(--color-panel-2);
  color: var(--color-ink);
}
.step.next {
  color: var(--gold);
}
/* Where it stands, under the step on hover or keyboard focus. */
.step::after {
  content: attr(data-tip);
  position: absolute;
  top: calc(100% + 0.5rem);
  left: 50%;
  z-index: 50;
  translate: -50% -2px;
  padding: 0.3rem 0.55rem;
  border: 1px solid var(--color-line);
  border-radius: 6px;
  background: var(--color-panel);
  color: var(--color-ink);
  font-size: 0.7rem;
  white-space: nowrap;
  box-shadow: 0 8px 20px -10px rgb(0 0 0 / 0.6);
  opacity: 0;
  pointer-events: none;
  transition:
    opacity 0.12s,
    translate 0.12s;
}
.step:hover::after,
.step:focus-visible::after {
  opacity: 1;
  translate: -50% 0;
}
/* The mark: filled when done, half when under way, a ring when not started, dashed when passed over. */
.mark {
  width: 0.6rem;
  height: 0.6rem;
  flex-shrink: 0;
  border-radius: 999px;
  border: 1.5px solid var(--color-line);
}
.done .mark {
  border-color: var(--green);
  background: var(--green);
}
.part .mark {
  border-color: var(--amber);
  background: linear-gradient(90deg, var(--amber) 50%, transparent 50%);
}
.skipped .mark {
  border-style: dashed;
}
.next .mark {
  border-color: var(--gold);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--gold) 22%, transparent);
}
.skipped .name {
  text-decoration: line-through;
  text-decoration-color: var(--color-line);
}
/* While writing, and on narrower screens: the marks alone, the names in the tooltips. */
.compact .name {
  display: none;
}
.compact .rule {
  width: 0.4rem;
}
@media (max-width: 1279px) {
  .name {
    display: none;
  }
  .rule {
    width: 0.4rem;
  }
}
</style>
