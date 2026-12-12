<script setup lang="ts">
import { computed } from 'vue';
import type { VoiceSlip } from '../../lib/api';
import { quoteAt } from '../../lib/bible';
import { PROSE_KINDS, type PetPhrase, type ProseKind, type ProseMark } from '../../lib/prose';
import { fromMark, fromVoice, markRange } from '../../lib/revise';
import type { Chapter } from '../../lib/types';
import { useProseMarks } from '../../composables/useProseMarks';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import SpinnerButton from '../SpinnerButton.vue';

// Things in the prose to look at again, counted as you write and marked in
// the text when turned on: echoes, filter words, stacked adverbs, your pet
// phrases, and dialogue with no one named. Then, with the model, lines that
// don't sound like the character who says them.
const props = defineProps<{
  chapter: Chapter;
  counts: Record<ProseKind, number>;
  phrases: PetPhrase[];
  /** Name slips in this chapter: the slip, the name it's close to, how often. */
  slips: { from: string; to: string; count: number }[];
  /** The marks turned on, in the text's order. */
  marks: ProseMark[];
}>();
const emit = defineEmits<{ show: [start: number, end: number]; revise: [start: number, end: number, notes: string] }>();

/** The most marks listed; the rest are still marked in the text. */
const LISTED = 12;
const words = (m: ProseMark) => props.chapter.content.slice(m.start, m.end);

/** Revise what a mark is about, the mark as the note. */
function reviseMark(m: ProseMark) {
  emit('revise', ...markRange(props.chapter.content, m), fromMark(m, words(m)));
}

/** Rewrite a line in its speaker's voice, as the bible gives it. */
function reviseVoice(v: VoiceSlip) {
  const at = where(v);
  const entry = book.book?.bible.characters.find((c) => c.name.trim() === v.speaker);
  if (at) emit('revise', ...at, fromVoice(v, typeof entry?.voice === 'string' ? entry.voice : ''));
}
const app = useApp();
const book = useBook();
const { shown, toggle } = useProseMarks();

const voices = computed(() => book.voicesOf(props.chapter));

/** Put the name right everywhere in the book, whole words and this case only. Undoable. */
async function fix(from: string, to: string) {
  await book.replaceText({ find: from, with: to, matchCase: true, wholeWords: true }, true).catch(app.fail);
}
const where = (v: VoiceSlip) => quoteAt(props.chapter.content, v);
function show(v: VoiceSlip) {
  const at = where(v);
  if (at) emit('show', ...at);
}
function keep(v: VoiceSlip) {
  const at = where(v)!;
  book.addNote(props.chapter, { quote: v.quote, start: at[0], end: at[1], text: `${v.speaker}: ${v.why}`, from: 'reader' });
}
</script>

<template>
  <section class="rounded-r border border-line-soft bg-panel-2 p-3" aria-label="Prose">
    <h3 class="label mb-1">Prose</h3>
    <p class="text-xs text-ink-faint">Mark in the text, to look at again:</p>
    <div class="mt-1.5 flex flex-wrap gap-1.5" role="group" aria-label="Marks">
      <button
        v-for="k in PROSE_KINDS"
        :key="k.kind"
        class="chip"
        :class="shown.has(k.kind) ? 'chosen' : 'text-ink-dim'"
        :aria-pressed="shown.has(k.kind)"
        :title="k.hint"
        @click="toggle(k.kind)"
      >
        {{ k.label }} <span class="text-ink-faint">{{ counts[k.kind] }}</span>
      </button>
    </div>
    <ul v-if="slips.length" class="mt-2 flex flex-col gap-1" aria-label="Name slips">
      <li v-for="s in slips" :key="s.from" class="flex items-center gap-2 text-xs">
        <span class="mr-auto">
          “{{ s.from }}” for <span class="font-medium">{{ s.to }}</span>
          <span class="text-ink-faint">{{ ` · ${s.count} ${s.count === 1 ? 'time' : 'times'} here` }}</span>
        </span>
        <button class="btn btn-ghost btn-sm" :title="`Change “${s.from}” to “${s.to}” across the book`" @click="fix(s.from, s.to)">
          Fix
        </button>
      </li>
    </ul>
    <ul v-if="marks.length" class="mt-2 flex flex-col gap-1" aria-label="Marked in this chapter">
      <li v-for="m in marks.slice(0, LISTED)" :key="`${m.kind}${m.start}`" class="flex items-center gap-2 text-xs">
        <span class="mr-auto min-w-0">{{ m.note }}</span>
        <button class="btn btn-ghost btn-sm" @click="emit('show', m.start, m.end)">Show</button>
        <button class="btn btn-sm" @click="reviseMark(m)">Revise</button>
      </li>
      <li v-if="marks.length > LISTED" class="text-2xs text-ink-faint">And {{ marks.length - LISTED }} more, marked in the text.</li>
    </ul>
    <div v-if="shown.has('pet') && phrases.length" class="mt-2">
      <p class="text-2xs text-ink-faint">Across the book:</p>
      <ul class="mt-0.5 text-xs text-ink-dim" aria-label="Pet phrases">
        <li v-for="p in phrases.slice(0, 6)" :key="p.phrase">“{{ p.phrase }}” · {{ p.count }} times</li>
      </ul>
    </div>

    <div class="mt-3 flex flex-wrap items-center gap-2">
      <span class="mr-auto text-xs text-ink-dim">Does each line sound like who says it?</span>
      <SpinnerButton
        size="sm"
        :busy="book.voiceChecking.running"
        :busy-label="book.voiceChecking.label"
        @click="book.checkVoices(chapter, !!voices && !voices.stale)"
      >
        Listen
      </SpinnerButton>
      <button v-if="book.voiceChecking.running" class="btn btn-ghost btn-sm" @click="book.stop('voiceChecking')">Stop</button>
    </div>
    <template v-if="voices">
      <p class="mt-1 text-2xs text-ink-faint">
        {{ voices.lines }} {{ voices.lines === 1 ? 'line' : 'lines' }} of dialogue read<template v-if="voices.stale"
          >, before your latest changes</template
        ><template v-else-if="voices.cached">, as last time: nothing has changed</template>.
      </p>
      <p v-if="!voices.slips.length" class="mt-1 text-xs text-ink-faint">Everyone sounds like themselves.</p>
      <ul v-else class="mt-2 flex flex-col gap-2" aria-label="Lines out of voice">
        <li v-for="v in voices.slips" :key="v.start" class="text-sm">
          <p><span class="font-medium">{{ v.speaker }}:</span> {{ v.why }}</p>
          <p class="mt-0.5 font-serif text-xs italic text-ink-dim">“{{ v.quote }}”</p>
          <div class="mt-1 flex items-center gap-2">
            <button v-if="where(v)" class="btn btn-sm" @click="show(v)">Show</button>
            <button v-if="where(v)" class="btn btn-sm" @click="reviseVoice(v)">Revise</button>
            <button v-if="where(v)" class="btn btn-ghost btn-sm" @click="keep(v)">Keep as a note</button>
            <span v-else class="text-2xs text-ink-faint">The line has changed since.</span>
          </div>
        </li>
      </ul>
    </template>
  </section>
</template>
