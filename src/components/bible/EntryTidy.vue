<script setup lang="ts">
import { ref } from 'vue';
import type { BibleEntry } from '../../lib/types';
import { useBook } from '../../stores/book';
import DiffView from '../write/DiffView.vue';

// A long entry, offered a compact rewrite: shown against what's there, with
// any names or numbers the rewrite dropped, and taken only if the author
// wants it.
const props = defineProps<{ entry: BibleEntry; kind: 'character' | 'location' | 'lore' }>();
const emit = defineEmits<{ touch: [] }>();
const book = useBook();

/** Longer than this, an entry is worth tidying. */
const LONG = 600;

const result = ref<{ before: string; after: string; dropped: string[] } | null>(null);
const mine = ref(false);

async function tidy() {
  mine.value = true;
  const r = await book.tidyEntry(props.kind, props.entry.name);
  mine.value = false;
  if (r) result.value = r;
}

function use() {
  // Only if it hasn't been edited meanwhile: the rewrite is of what was there.
  if (result.value && props.entry.description === result.value.before) {
    props.entry.description = result.value.after;
    emit('touch');
  }
  result.value = null;
}
</script>

<template>
  <div v-if="result" class="rounded-r border border-active-line bg-card p-3" aria-label="Tidied">
    <h4 class="label">Tidied</h4>
    <DiffView class="text-sm leading-relaxed" :before="result.before" :after="result.after" />
    <p v-if="result.dropped.length" class="mt-2 text-xs text-amber">Not in the rewrite: {{ result.dropped.join(', ') }}.</p>
    <div class="mt-2 flex gap-2">
      <button class="btn btn-primary btn-sm" @click="use">Use this</button>
      <button class="btn btn-ghost btn-sm" @click="result = null">Keep mine</button>
    </div>
  </div>
  <div v-else-if="(entry.description ?? '').length > LONG" class="flex items-center gap-2 text-xs text-ink-faint">
    <template v-if="mine && book.tidying.running">
      <span class="spin size-3 shrink-0 border-[1.5px] text-gold" />
      <span class="mr-auto text-gold">{{ book.tidying.label }}</span>
      <button class="btn btn-ghost btn-sm" @click="book.stop('tidying')">Stop</button>
    </template>
    <template v-else>
      <span class="mr-auto">Long: {{ (entry.description ?? '').length }} characters.</span>
      <button class="btn btn-sm" :disabled="book.tidying.running" @click="tidy">Tidy it</button>
    </template>
  </div>
</template>
