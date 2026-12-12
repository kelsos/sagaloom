<script setup lang="ts">
import { computed } from 'vue';
import { nf } from '../../lib/text';
import { pace, paceNotes } from '../../lib/pacing';
import { useBook } from '../../stores/book';

// How the book moves, chapter by chapter, counted from the text: how long
// each is, how long its sentences run, how much is dialogue, how many
// scenes. What stands out is said in words above, and marked on its rows.
const emit = defineEmits<{ open: [id: string] }>();
const book = useBook();

const paces = computed(() => book.chapters.map((c) => pace(c.id, c.title, c.content)));
const notes = computed(() => paceNotes(paces.value, book.unit('chapter')));
const flagged = computed(() => {
  const m = new Map<string, string>();
  for (const n of notes.value) for (const id of n.ids) m.set(id, n.kind);
  return m;
});
const most = computed(() => ({
  words: Math.max(1, ...paces.value.map((p) => p.words)),
  sentence: Math.max(1, ...paces.value.map((p) => p.sentence)),
}));
const FLAG = { long: 'Long', short: 'Short', slow: 'Slow stretch' } as Record<string, string>;
</script>

<template>
  <section class="panel p-4" aria-label="Pacing">
    <ul v-if="notes.length" class="mb-3 flex flex-col gap-1 text-sm" aria-label="What stands out">
      <li v-for="n in notes" :key="n.text" :class="n.kind === 'slow' ? 'text-amber' : 'text-ink-dim'">{{ n.text }}</li>
    </ul>
    <p v-else class="mb-3 text-sm text-ink-faint">
      {{
        paces.filter((p) => p.words).length < 3
          ? `Write three ${book.unit('chapters')} or more to see how they compare.`
          : 'Nothing stands out: no chapter is far longer or shorter than the rest, and no run of slow ones.'
      }}
    </p>
    <div class="grid grid-cols-[minmax(8rem,1.2fr)_repeat(3,minmax(0,1fr))_3.5rem] items-center gap-x-3 gap-y-1.5 text-xs">
      <span class="label mb-0">{{ book.unit('Chapter') }}</span>
      <span class="label mb-0">Words</span>
      <span class="label mb-0">Sentence length</span>
      <span class="label mb-0">Dialogue</span>
      <span class="label mb-0 text-right">Scenes</span>
      <template v-for="(p, i) in paces" :key="p.id">
        <button
          class="truncate rounded px-1 py-0.5 text-left text-sm hover:bg-active"
          :class="flagged.get(p.id) === 'slow' ? 'bg-wash' : ''"
          :title="flagged.has(p.id) ? FLAG[flagged.get(p.id)!] : undefined"
          @click="emit('open', p.id)"
        >
          <span class="text-ink-faint">{{ i + 1 }}.</span> {{ p.title || 'Untitled' }}
          <span v-if="flagged.has(p.id)" class="ml-1 text-2xs uppercase tracking-wide text-amber">{{ FLAG[flagged.get(p.id)!] }}</span>
        </button>
        <div class="flex items-center gap-1.5" :aria-label="`${nf(p.words)} words`">
          <div class="h-2 min-w-0 flex-1">
            <div class="h-full rounded-sm bg-gold/70" :style="{ width: `${(100 * p.words) / most.words}%` }" />
          </div>
          <span class="shrink-0 text-ink-faint">{{ nf(p.words) }}</span>
        </div>
        <div class="flex items-center gap-1.5" :aria-label="`${p.sentence.toFixed(1)} words a sentence`">
          <div class="h-2 min-w-0 flex-1">
            <div class="h-full rounded-sm bg-violet/60" :style="{ width: `${(100 * p.sentence) / most.sentence}%` }" />
          </div>
          <span class="shrink-0 text-ink-faint">{{ p.words ? p.sentence.toFixed(1) : '—' }}</span>
        </div>
        <div class="flex items-center gap-1.5" :aria-label="`${Math.round(p.dialogue * 100)}% dialogue`">
          <div class="h-2 min-w-0 flex-1"><div class="h-full rounded-sm bg-teal/60" :style="{ width: `${p.dialogue * 100}%` }" /></div>
          <span class="shrink-0 text-ink-faint">{{ p.words ? `${Math.round(p.dialogue * 100)}%` : '—' }}</span>
        </div>
        <span class="text-right text-ink-faint">{{ p.scenes || '—' }}</span>
      </template>
    </div>
  </section>
</template>
