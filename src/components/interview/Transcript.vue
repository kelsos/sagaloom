<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue';
import type { PlanMessage } from '../../lib/types';

const props = defineProps<{ messages: PlanMessage[] }>();
const el = ref<HTMLElement>();
// The latest question and answer are what matter while answering; what
// came before is a click away, and its sum is the brief.
// Starting at a question: the last answered one, and the open one after it.
const start = computed(() => {
  const asks = props.messages.flatMap((m, i) => (m.role === 'assistant' ? [i] : []));
  const open = props.messages.at(-1)?.role === 'assistant';
  return asks.at(open ? -2 : -1) ?? 0;
});
const all = ref(false);
/** Questions before the ones shown. */
const earlier = computed(() => props.messages.slice(0, start.value).filter((m) => m.role === 'assistant').length);
const shown = computed(() => (all.value ? props.messages : props.messages.slice(start.value)));

// Keep the newest message in view.
watch(
  () => props.messages.length,
  async () => {
    await nextTick();
    el.value?.scrollTo({ top: el.value.scrollHeight });
  },
  { immediate: true },
);
</script>

<template>
  <div ref="el" class="flex max-h-[42vh] min-h-24 flex-col gap-2 overflow-auto" aria-live="polite">
    <div v-if="!messages.length" class="rounded-r bg-panel-2 p-3 text-sm leading-relaxed">
      Tell me what your book is about. I'll ask one thing at a time, and we'll work the story out together.
    </div>
    <button v-if="earlier" class="self-center text-2xs text-ink-faint hover:text-ink" :aria-expanded="all" @click="all = !all">
      {{ all ? 'Show only the latest' : `Earlier in the interview (${earlier})` }}
    </button>
    <div
      v-for="(m, i) in shown"
      :key="i"
      class="max-w-[92%] rounded-r p-2.5 text-sm leading-relaxed"
      :class="m.role === 'user' ? 'self-end bg-active' : 'self-start bg-panel-2'"
    >
      <p v-if="m.readBack" class="mb-1.5 text-xs text-ink-dim">{{ m.readBack }}</p>
      <span class="whitespace-pre-wrap">{{ m.content }}</span>
    </div>
  </div>
</template>
