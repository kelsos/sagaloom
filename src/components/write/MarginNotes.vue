<script setup lang="ts">
import { nextTick, ref, watch } from 'vue';
import { quoteAt } from '../../lib/bible';
import type { Chapter, MarginNote } from '../../lib/types';
import { useBook } from '../../stores/book';

// Comments on passages of this chapter: written on a selection, or kept
// from a first reader's note or a continuity issue. "Show" selects the
// passage wherever it is now; "Done" clears the note.
const props = defineProps<{ chapter: Chapter; draft: { start: number; end: number; text: string } | null }>();
const emit = defineEmits<{ show: [start: number, end: number]; done: []; revise: [start: number, end: number, notes: string] }>();
const book = useBook();
const text = ref('');
const field = ref<HTMLTextAreaElement>();
watch(
  () => props.draft,
  (d) => d && ((text.value = ''), void nextTick(() => field.value?.focus())),
);

const where = (n: MarginNote) => quoteAt(props.chapter.content, n);
function show(n: MarginNote) {
  const at = where(n);
  if (at) emit('show', ...at);
}
/** Revise the passage with the note as the notes. */
function revise(n: MarginNote) {
  const at = where(n);
  if (at) emit('revise', ...at, n.text);
}
function save() {
  const d = props.draft;
  if (!d || !text.value.trim()) return;
  book.addNote(props.chapter, { quote: d.text, start: d.start, end: d.end, text: text.value.trim() });
  emit('done');
}
const FROM = { reader: 'First reader', continuity: 'Continuity' };
</script>

<template>
  <section v-if="draft || chapter.marginNotes?.length" class="rounded-r border border-line-soft bg-panel-2 p-3" aria-label="Margin notes">
    <h3 class="label mb-0">
      Margin notes <span v-if="chapter.marginNotes?.length" class="font-normal">{{ chapter.marginNotes.length }}</span>
    </h3>
    <form v-if="draft" class="mt-2 flex flex-col gap-2" @submit.prevent="save">
      <p class="font-serif text-xs italic text-ink-dim">“{{ draft.text.length > 160 ? `${draft.text.slice(0, 160)}…` : draft.text }}”</p>
      <textarea
        ref="field"
        v-model="text"
        rows="2"
        class="field text-sm"
        placeholder="Check this date. Too slow? Her name here…"
        aria-label="Note"
        @keydown.ctrl.enter.prevent="save"
        @keydown.meta.enter.prevent="save"
        @keydown.esc="emit('done')"
      />
      <div class="flex gap-2">
        <button class="btn btn-primary btn-sm" type="submit" :disabled="!text.trim()">Add note</button>
        <button class="btn btn-ghost btn-sm" type="button" @click="emit('done')">Cancel</button>
      </div>
    </form>
    <ul class="mt-2 flex flex-col gap-2">
      <li v-for="n in chapter.marginNotes" :key="n.id" class="text-sm">
        <p><span v-if="n.from" class="mr-1 text-2xs uppercase tracking-wide text-teal">{{ FROM[n.from] }}</span>{{ n.text }}</p>
        <p class="mt-0.5 font-serif text-xs italic text-ink-dim">“{{ n.quote.length > 120 ? `${n.quote.slice(0, 120)}…` : n.quote }}”</p>
        <div class="mt-1 flex items-center gap-2">
          <button v-if="where(n)" class="btn btn-sm" @click="show(n)">Show</button>
          <button v-if="where(n)" class="btn btn-sm" @click="revise(n)">Revise</button>
          <span v-else class="text-2xs text-ink-faint">The passage has changed since.</span>
          <button class="btn btn-ghost btn-sm" :aria-label="`Done with the note: ${n.text}`" @click="book.removeNote(chapter, n.id)">
            Done
          </button>
        </div>
      </li>
    </ul>
  </section>
</template>
