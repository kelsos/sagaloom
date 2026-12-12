<script setup lang="ts">
// The model designs the pages from the book and an optional steer. Its
// design shows at once, and stays only if it's kept.
import { ref } from 'vue';
import { useBook } from '../../stores/book';
import { useDesign } from '../../stores/design';
import SpinnerButton from '../SpinnerButton.vue';

const book = useBook();
const design = useDesign();
const brief = ref('');
</script>

<template>
  <section class="flex flex-col gap-2 rounded-lg border border-gold/40 bg-wash p-3" aria-label="Suggest a design">
    <h3 class="text-xs font-semibold text-gold">Suggest a design</h3>
    <template v-if="design.suggestion">
      <p v-if="design.suggestion.rationale" class="font-serif text-xs italic leading-relaxed text-ink-dim">
        “{{ design.suggestion.rationale }}”
      </p>
      <p class="text-2xs leading-snug text-ink-faint">The pages show the model's design. Keep it, or go back to how they were.</p>
      <div class="flex gap-2">
        <button type="button" class="btn btn-primary btn-sm" @click="design.keepSuggestion()">Keep</button>
        <button type="button" class="btn btn-ghost btn-sm" @click="design.undoSuggestion()">Undo</button>
      </div>
    </template>
    <template v-else>
      <p class="text-2xs leading-snug text-ink-faint">Your model picks a look for the pages from the book's genre, tone and themes.</p>
      <input v-model="brief" class="field py-1 text-xs" placeholder="Optional steer, e.g. cosy, hand-made, lots of white space" />
      <SpinnerButton size="sm" :busy="book.designing.running" :busy-label="book.designing.label" @click="design.suggest(brief.trim())">
        Design this book
      </SpinnerButton>
    </template>
  </section>
</template>
