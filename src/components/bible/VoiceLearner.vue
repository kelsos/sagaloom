<script setup lang="ts">
import { ref } from 'vue';
import type { Voice } from '../../lib/api';
import { useBook } from '../../stores/book';
import SpinnerButton from '../SpinnerButton.vue';

// The author's voice read from their chapters, offered as a style guide:
// to use instead of what's there, to add to it, or to leave.
const props = defineProps<{ current: string }>();
const emit = defineEmits<{ use: [guide: string] }>();
const book = useBook();
const found = ref<Voice | null>(null);

async function learn() {
  found.value = (await book.learnVoice()) ?? null;
}

function use(add: boolean) {
  const guide = found.value!.guide;
  emit('use', add && props.current.trim() ? `${props.current.trim()}\n${guide}` : guide);
  found.value = null;
}
</script>

<template>
  <div class="flex flex-col gap-2">
    <div class="flex flex-wrap items-center gap-2">
      <SpinnerButton size="sm" :busy="book.voicing.running" :busy-label="book.voicing.label" @click="learn">
        Learn from my chapters
      </SpinnerButton>
      <span v-if="!found" class="text-2xs text-ink-faint">Reads how you write, so the AI's suggestions sound like you.</span>
    </div>
    <section v-if="found" class="rounded-r border border-line-soft bg-panel-2 p-3" aria-label="Your voice">
      <ul class="flex flex-col gap-0.5 text-2xs text-ink-faint">
        <li v-for="m in found.measures" :key="m">{{ m }}</li>
      </ul>
      <ul class="mt-2 flex flex-col gap-1.5 text-sm">
        <li v-for="r in found.rules" :key="r.rule">
          {{ r.rule }}
          <span v-if="r.example" class="font-serif text-xs italic text-ink-dim">“{{ r.example }}”</span>
        </li>
      </ul>
      <div class="mt-3 flex flex-wrap gap-2">
        <button class="btn btn-primary btn-sm" @click="use(false)">{{ current.trim() ? 'Use instead' : 'Use this' }}</button>
        <button v-if="current.trim()" class="btn btn-sm" @click="use(true)">Add to mine</button>
        <button class="btn btn-ghost btn-sm" @click="found = null">Dismiss</button>
      </div>
    </section>
  </div>
</template>
