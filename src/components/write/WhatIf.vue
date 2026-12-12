<script setup lang="ts">
import { ref, watch } from 'vue';
import type { Direction } from '../../lib/api';
import type { Chapter } from '../../lib/types';
import { useBook } from '../../stores/book';
import SpinnerButton from '../SpinnerButton.vue';

// Three directions the story could take from here, from the open plot
// threads and where the characters stand. Pick one as the direction for
// the next continuation, or write it now. Nothing changes until you do.
const props = defineProps<{ chapter: Chapter; instruction: string }>();
const emit = defineEmits<{ use: [direction: string]; write: [direction: string] }>();
const book = useBook();
const ideas = ref<Direction[] | null>(null);

// Ideas are for where this chapter ends now.
watch(
  () => props.chapter.id,
  () => (ideas.value = null),
);

async function ask() {
  ideas.value = (await book.whatIf(props.chapter, props.instruction.trim())) ?? ideas.value;
}

const as = (d: Direction) => `${d.title}: ${d.what}`;
</script>

<template>
  <section class="rounded-r border border-line-soft bg-panel-2 p-3" aria-label="What if">
    <div class="flex flex-wrap items-center gap-2">
      <h3 class="label mb-0 mr-auto">What if…</h3>
      <SpinnerButton size="sm" :busy="book.wondering.running" :busy-label="book.wondering.label" @click="ask">
        {{ ideas ? 'Three more' : 'Where could it go?' }}
      </SpinnerButton>
    </div>
    <p v-if="!ideas" class="mt-1 text-xs text-ink-faint">Three different directions from where the text ends, to pick from or ignore.</p>
    <ul v-else class="mt-2 flex flex-col gap-2" aria-label="Directions">
      <li v-for="d in ideas" :key="d.title" class="rounded-lg border border-line-soft p-2 text-sm">
        <p class="font-medium">{{ d.title }}</p>
        <p class="mt-0.5 text-ink-dim">{{ d.what }}</p>
        <div class="mt-1.5 flex gap-2">
          <button class="btn btn-sm btn-primary" @click="emit('write', as(d))">Write this</button>
          <button class="btn btn-ghost btn-sm" @click="emit('use', as(d))">Use as the direction</button>
        </div>
      </li>
    </ul>
  </section>
</template>
