<script setup lang="ts">
import { computed } from 'vue';
import type { ContinuityIssue } from '../../lib/api';
import { issueAt } from '../../lib/bible';
import { fromIssue } from '../../lib/revise';
import type { Chapter } from '../../lib/types';
import { useBook } from '../../stores/book';
import SpinnerButton from '../SpinnerButton.vue';

// The chapter checked against the bible and the story so far: the last
// check's issues (kept with the book, and run on leaving a changed chapter),
// each pointing at its words in the text. "Show" selects them.
const props = defineProps<{ chapter: Chapter }>();
const emit = defineEmits<{ show: [start: number, end: number]; revise: [start: number, end: number, notes: string] }>();
const book = useBook();

/** Revise the passage to keep to the bible, starting from what's wrong. */
function revise(i: ContinuityIssue) {
  const at = where(i);
  if (at) emit('revise', ...at, fromIssue(i));
}

const last = computed(() => book.continuityOf(props.chapter));
const where = (i: ContinuityIssue) => issueAt(props.chapter.content, i);

/** The issue kept as a note on its passage, to come back to. */
function keep(i: ContinuityIssue) {
  const at = where(i)!;
  book.addNote(props.chapter, { quote: i.quote, start: at[0], end: at[1], text: i.problem, from: 'continuity' });
  book.dismissIssue(props.chapter, i);
}

function show(i: ContinuityIssue) {
  const at = where(i);
  if (at) emit('show', ...at);
}

/** "today at 14:05", "12 Mar". */
function when(iso: string) {
  const d = new Date(iso);
  const today = d.toDateString() === new Date().toDateString();
  return today
    ? `today at ${d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`
    : d.toLocaleDateString([], { day: 'numeric', month: 'short' });
}
</script>

<template>
  <section class="rounded-r border border-line-soft bg-panel-2 p-3" aria-label="Continuity">
    <div class="flex flex-wrap items-center gap-2">
      <h3 class="label mb-0 mr-auto">Continuity</h3>
      <!-- Checking unchanged text again is asking for another look: check it fresh. -->
      <SpinnerButton
        size="sm"
        :busy="book.checking.running"
        busy-label="Checking…"
        @click="book.checkContinuity(chapter, false, !!last && !last.stale)"
      >
        Check against the bible
      </SpinnerButton>
      <button v-if="book.checking.running" class="btn btn-ghost btn-sm" @click="book.stop('checking')">Stop</button>
    </div>
    <!-- What it's doing goes under the button, which stays short. -->
    <p v-if="book.checking.running && book.checking.label" class="mt-1 text-xs text-gold" role="status">{{ book.checking.label }}</p>
    <p v-if="!last" class="mt-1 text-xs text-ink-faint">
      Finds places where this {{ book.unit('chapter') }} contradicts the bible or the story so far.
    </p>
    <template v-else>
      <p class="mt-1 text-2xs text-ink-faint">
        Checked {{ when(last.checked) }}<template v-if="last.stale">, before your latest changes</template
        ><template v-else-if="last.cached">: the text hasn't changed since, so this is that check</template>.
      </p>
      <ul v-if="last.threads?.length" class="mt-2 flex flex-col gap-1" aria-label="Plot threads missing">
        <li v-for="t in last.threads" :key="t.name" class="text-sm text-amber">
          Planned to {{ t.role === 'setup' ? 'set up' : 'pay off' }} “{{ t.name }}” here, but the text doesn't seem to touch it.
        </li>
      </ul>
      <p v-if="!last.issues.length" class="mt-1 text-xs text-ink-faint">No contradictions found.</p>
      <ul v-else class="mt-2 flex flex-col gap-2">
        <li v-for="i in last.issues" :key="i.quote" class="text-sm">
          <p>{{ i.problem }}</p>
          <p class="mt-0.5 font-serif text-xs italic text-ink-dim">“{{ i.quote }}”</p>
          <p v-if="i.fact" class="mt-0.5 text-2xs text-ink-faint">Bible: {{ i.fact }}</p>
          <div class="mt-1 flex items-center gap-2">
            <button v-if="where(i)" class="btn btn-sm" @click="show(i)">Show</button>
            <button v-if="where(i)" class="btn btn-sm" @click="revise(i)">Revise</button>
            <button v-if="where(i)" class="btn btn-ghost btn-sm" @click="keep(i)">Keep as a note</button>
            <span v-else class="text-2xs text-ink-faint">The passage has changed since.</span>
            <button class="btn btn-ghost btn-sm" @click="book.dismissIssue(chapter, i)">Dismiss</button>
          </div>
        </li>
      </ul>
    </template>
  </section>
</template>
