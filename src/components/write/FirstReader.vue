<script setup lang="ts">
import { computed } from 'vue';
import type { CritiqueKind, CritiqueNote } from '../../lib/api';
import { quoteAt } from '../../lib/bible';
import { fromReader } from '../../lib/revise';
import type { Chapter } from '../../lib/types';
import { useBook } from '../../stores/book';
import SpinnerButton from '../SpinnerButton.vue';

// How the chapter reads to a first reader: where it grips, drags, confuses
// or loses interest, each note pointing at its sentence ("Show" selects it),
// and whether the ending pulls the reader on.
const props = defineProps<{ chapter: Chapter }>();
const emit = defineEmits<{ show: [start: number, end: number]; revise: [start: number, end: number, notes: string] }>();
const book = useBook();

const last = computed(() => book.critiqueOf(props.chapter));

const KIND: Record<CritiqueKind, { label: string; tone: string }> = {
  works: { label: 'Works', tone: 'text-green' },
  pacing: { label: 'Pacing', tone: 'text-amber' },
  clarity: { label: 'Clarity', tone: 'text-amber' },
  interest: { label: 'Interest', tone: 'text-amber' },
  dialogue: { label: 'Dialogue', tone: 'text-amber' },
  character: { label: 'Character', tone: 'text-amber' },
};
const PULL = { strong: 'Strong pull to read on', some: 'Some pull to read on', weak: 'Little pull to read on' };

/** Where the note's sentence is now. */
const where = (n: CritiqueNote) => quoteAt(props.chapter.content, n);

/** The note kept on its passage, to come back to. */
function keep(n: CritiqueNote) {
  const at = where(n)!;
  book.addNote(props.chapter, { quote: n.quote, start: at[0], end: at[1], text: n.note, from: 'reader' });
}

/** Revise the passage with notes, starting from what the reader said. */
function revise(n: CritiqueNote) {
  const at = where(n);
  if (at) emit('revise', ...at, fromReader(n));
}

function show(n: CritiqueNote) {
  const at = where(n);
  if (at) emit('show', ...at);
}
</script>

<template>
  <section class="rounded-r border border-line-soft bg-panel-2 p-3" aria-label="First reader">
    <div class="flex flex-wrap items-center gap-2">
      <h3 class="label mb-0 mr-auto">First reader</h3>
      <!-- Reading unchanged text again is asking for another opinion: read it fresh. -->
      <SpinnerButton size="sm" :busy="book.critiquing.running" busy-label="Reading…" @click="book.critique(chapter, !!last && !last.stale)">
        {{ last ? 'Read again' : 'Read this chapter' }}
      </SpinnerButton>
      <button v-if="book.critiquing.running" class="btn btn-ghost btn-sm" @click="book.stop('critiquing')">Stop</button>
    </div>
    <!-- What it's doing goes under the button, which stays short. -->
    <p v-if="book.critiquing.running && book.critiquing.label" class="mt-1 text-xs text-gold" role="status">{{ book.critiquing.label }}</p>
    <p v-if="!last" class="mt-1 text-xs text-ink-faint">
      Honest notes on how this {{ book.unit('chapter') }} reads: what grips, where it drags or confuses, and whether the ending pulls a
      reader on.
    </p>
    <template v-else>
      <p v-if="last.stale" class="mt-1 text-2xs text-ink-faint">Read before your latest changes.</p>
      <p v-else-if="last.result.cached" class="mt-1 text-2xs text-ink-faint">
        The text hasn't changed since it was last read, so this is that reading. Read again for a fresh one.
      </p>
      <p v-if="last.result.ending" class="mt-2 text-sm">
        <span class="font-medium">{{ PULL[last.result.ending.pull] }}.</span>
        {{ last.result.ending.why }}
      </p>
      <ul class="mt-2 flex flex-col gap-2">
        <li v-for="n in last.result.notes" :key="n.kind + n.start" class="text-sm">
          <p>
            <span class="mr-1 text-2xs uppercase tracking-wide" :class="KIND[n.kind].tone">{{ KIND[n.kind].label }}</span>
            {{ n.note }}
          </p>
          <p class="mt-0.5 font-serif text-xs italic text-ink-dim">“{{ n.quote }}”</p>
          <div class="mt-1 flex items-center gap-2">
            <button v-if="where(n)" class="btn btn-sm" @click="show(n)">Show</button>
            <span v-else class="text-2xs text-ink-faint">The passage has changed since.</span>
            <button v-if="where(n) && n.kind !== 'works'" class="btn btn-sm" @click="revise(n)">Revise</button>
            <button v-if="where(n) && n.kind !== 'works'" class="btn btn-ghost btn-sm" @click="keep(n)">Keep as a note</button>
          </div>
        </li>
      </ul>
    </template>
  </section>
</template>
