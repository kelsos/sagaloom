<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue';
import { findAll, nearest, replaceAll } from '../../lib/find';
import Icon from '../Icon.vue';

// Find (and replace) in the open chapter. Every match is marked in the
// text and the current one more strongly; Enter and Shift+Enter step
// through them, Escape closes and leaves the current match selected.
// Replacing goes through the editor like typing does, so Ctrl+Z undoes it.
const props = defineProps<{
  text: string;
  /** Where to start looking: the caret. */
  from: number;
  /** A short selection to search for straight away. */
  initial?: string;
}>();
const emit = defineEmits<{
  /** The matches to mark, and which is current (-1 for none). */
  found: [matches: [number, number][], current: number];
  /** Bring a match into view without leaving the find box. */
  show: [start: number, end: number];
  /** Close, selecting this match in the editor if there is one. */
  close: [at?: [number, number]];
  /** Replace a passage, as typing would. */
  replace: [start: number, end: number, text: string];
}>();

const query = ref(props.initial ?? '');
const by = ref('');
const matchCase = ref(false);
const wholeWords = ref(false);
const replacing = ref(false);
const input = ref<HTMLInputElement>();

const matches = computed(() => findAll(props.text, query.value, { matchCase: matchCase.value, wholeWords: wholeWords.value }));
const current = ref(-1);
const count = computed(() => (!query.value ? '' : matches.value.length ? `${current.value + 1} of ${matches.value.length}` : 'No matches'));

// A new search starts at the caret; an edit keeps the place as near as it can.
watch([query, matchCase, wholeWords], () => go(nearest(matches.value, props.from)), { immediate: true });
watch(
  () => props.text,
  () => {
    const at = matches.value[current.value]?.[0] ?? props.from;
    current.value = nearest(matches.value, at);
    emit('found', matches.value, current.value);
  },
);

function go(i: number) {
  current.value = i;
  emit('found', matches.value, i);
  const m = matches.value[i];
  if (m) emit('show', ...m);
}

function step(dir: 1 | -1) {
  const n = matches.value.length;
  if (n) go((current.value + dir + n) % n);
}

/** Replace through the editor (which takes focus to do it), then come back here. */
function replace(start: number, end: number, text: string) {
  const back = document.activeElement as HTMLElement | null;
  emit('replace', start, end, text);
  return nextTick(() => back?.focus());
}

async function replaceOne() {
  const m = matches.value[current.value];
  if (!m) return;
  await replace(m[0], m[1], by.value);
  // The next match is the first at or after the replaced text.
  go(nearest(matches.value, m[0] + by.value.length));
}

function replaceEvery() {
  if (matches.value.length) void replace(0, props.text.length, replaceAll(props.text, matches.value, by.value));
}

function close() {
  emit('close', matches.value[current.value]);
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    e.preventDefault();
    e.stopPropagation();
    close();
  } else if (e.key === 'Enter' && e.target === input.value) {
    e.preventDefault();
    step(e.shiftKey ? -1 : 1);
  }
}

onMounted(() => {
  input.value?.focus();
  input.value?.select();
});
defineExpose({
  focus: () => {
    input.value?.focus();
    input.value?.select();
  },
});
</script>

<template>
  <div class="panel flex flex-col gap-1.5 p-2 font-sans shadow-xl" role="search" aria-label="Find in this chapter" @keydown="onKey">
    <div class="flex flex-wrap items-center gap-1.5">
      <button
        class="btn btn-ghost btn-sm w-7 px-0"
        :aria-expanded="replacing"
        :aria-label="replacing ? 'Hide replace' : 'Show replace'"
        @click="replacing = !replacing"
      >
        <Icon :name="replacing ? 'chevron-down' : 'chevron-right'" :size="14" />
      </button>
      <input ref="input" v-model="query" class="field field-sm min-w-40 flex-1" placeholder="Find" aria-label="Find" />
      <span class="min-w-16 text-center text-2xs tabular-nums text-ink-faint" role="status">{{ count }}</span>
      <button
        class="btn btn-sm w-8 px-0"
        :class="['btn-ghost', matchCase && 'chosen']"
        :aria-pressed="matchCase"
        title="Match case"
        aria-label="Match case"
        @click="matchCase = !matchCase"
      >
        Aa
      </button>
      <button
        class="btn btn-sm w-8 px-0"
        :class="['btn-ghost', wholeWords && 'chosen']"
        :aria-pressed="wholeWords"
        title="Whole words"
        aria-label="Whole words"
        @click="wholeWords = !wholeWords"
      >
        <span class="underline underline-offset-2">ab</span>
      </button>
      <button
        class="btn btn-ghost btn-sm w-7 px-0"
        :disabled="!matches.length"
        aria-label="Previous match"
        title="Previous (Shift+Enter)"
        @click="step(-1)"
      >
        <Icon name="chevron-up" :size="14" />
      </button>
      <button
        class="btn btn-ghost btn-sm w-7 px-0"
        :disabled="!matches.length"
        aria-label="Next match"
        title="Next (Enter)"
        @click="step(1)"
      >
        <Icon name="chevron-down" :size="14" />
      </button>
      <button class="btn btn-ghost btn-sm w-7 px-0" aria-label="Close find" title="Close (Escape)" @click="close">
        <Icon name="close" :size="14" />
      </button>
    </div>
    <div v-if="replacing" class="flex flex-wrap items-center gap-1.5 pl-[34px]">
      <input
        v-model="by"
        class="field field-sm min-w-40 flex-1"
        placeholder="Replace with"
        aria-label="Replace with"
        @keydown.enter.prevent="replaceOne"
      />
      <button class="btn btn-sm" :disabled="!matches.length" @click="replaceOne">Replace</button>
      <button class="btn btn-sm" :disabled="!matches.length" @click="replaceEvery">Replace all</button>
    </div>
  </div>
</template>
