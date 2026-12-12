<script setup lang="ts">
// The open suggestion, drawn in the page where it would go. It sits on a
// copy of the chapter laid over the textarea: the copy's words are
// invisible and wrap exactly as the textarea's, so a continuation starts
// right after the last word, and a card for a passage opens on the line
// below it. Only the suggestion and its buttons take the pointer, so typing
// in the text goes on underneath.
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { ACTION_LABELS, type Suggestion } from '../../composables/useAiWriter';
import { tokensAsWords } from '../../lib/text';
import Icon from '../Icon.vue';
import DiffView from './DiffView.vue';

const props = defineProps<{ suggestion: Suggestion; content: string }>();
const emit = defineEmits<{
  accept: [];
  retry: [];
  more: [];
  fix: [];
  discard: [];
  locate: [];
  /** How far down the text the page must reach, in pixels from its top. */
  reach: [px: number];
}>();

const s = computed(() => props.suggestion);
/** A continuation runs on from the text; anything else is a card under its passage. */
const inline = computed(() => s.value.action === 'continue');

/** The text before the suggestion, as the copy lays it out. */
const before = computed(() => {
  if (!inline.value) return props.content.slice(0, s.value.where.end);
  const head = props.content.trimEnd();
  // As accept() joins it: on the same line mid-sentence, else a new paragraph.
  return head + (/^[a-z,;:—–)]/.test(s.value.text) ? ' ' : head ? '\n\n' : '');
});

const showDiff = computed(() => (s.value.action === 'rewrite' || s.value.action === 'revise') && !!s.value.selection && !s.value.streaming);
const showFix = computed(() => !!s.value.fixedFrom && !s.value.streaming);
const room = computed(() => {
  const c = s.value.context;
  return c?.tokens && c.limit ? `The model read about ${tokensAsWords(c.tokens)} of the ${tokensAsWords(c.limit)} words it can take.` : '';
});

// The page grows so the suggestion's buttons can be scrolled up to the
// middle of the screen, however near the end of the text they are: at the
// very bottom, they'd sit against its edge (or a phone's bottom bar). It's
// measured from the top, which the page growing doesn't move.
const layer = ref<HTMLElement>();
const tail = ref<HTMLElement>();
let watcher: ResizeObserver | undefined;
function measure() {
  const l = layer.value;
  const t = tail.value;
  if (!l || !t) return;
  emit('reach', Math.round(t.offsetTop + t.offsetHeight + window.innerHeight / 2));
}
onMounted(() => {
  watcher = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(measure);
  if (tail.value) watcher?.observe(tail.value);
  if (layer.value) watcher?.observe(layer.value);
  measure();
});
onBeforeUnmount(() => {
  watcher?.disconnect();
  emit('reach', 0);
});
</script>

<template>
  <div
    ref="layer"
    class="manuscript-mirror pointer-events-none absolute inset-0 z-10 font-serif text-[length:var(--ed-size,18px)] leading-[var(--ed-lh,1.78)]"
    data-testid="suggestion"
  >
    <span class="text-transparent" aria-hidden="true">{{ before }}</span>
    <template v-if="inline">
      <span class="ghost" aria-live="polite"
        ><DiffView v-if="showFix" :before="s.fixedFrom!" :after="s.text" /><template v-else>{{ s.text }}</template></span
      >
      <span v-if="s.streaming" class="spin ml-1 align-middle" />
    </template>
    <div
      ref="tail"
      class="pointer-events-auto font-sans text-sm"
      :class="inline ? 'mt-3' : 'suggestion-card mt-2 rounded-r border border-active-line bg-card pb-2.5 shadow-xl [&>p]:px-3'"
    >
      <template v-if="!inline">
        <div class="flex items-center gap-2 border-b border-line-soft px-3 py-1.5 text-xs">
          <span class="text-gold"><span v-if="s.streaming" class="spin" /> {{ ACTION_LABELS[s.action] }}</span>
        </div>
        <div class="max-h-[45vh] overflow-auto whitespace-pre-wrap p-3 font-serif text-base leading-relaxed" aria-live="polite">
          <DiffView v-if="showFix" :before="s.fixedFrom!" :after="s.text" />
          <DiffView v-else-if="showDiff" :before="s.selection" :after="s.text" />
          <template v-else>{{ s.text }}</template>
        </div>
      </template>
      <p v-if="s.waiting && !s.text" class="mt-1 text-xs text-ink-faint">
        Waiting for the model. After a pause it has to load again first, which can take a minute on a computer without a graphics card.
      </p>
      <p v-if="s.context?.bible.length" class="mt-1 text-2xs text-ink-faint">
        From the bible: {{ s.context.bible.join(', ') }}
        <template v-if="s.context.of > s.context.bible.length">
          ({{ s.context.bible.length }} of {{ s.context.of }}, the ones this scene names or you pinned)
        </template>
      </p>
      <p v-if="room || s.context?.leftOut?.length" class="mt-0.5 text-2xs text-ink-faint">
        {{ room }}
        <span v-if="s.context?.leftOut?.length" class="text-amber">Left out to fit: {{ s.context.leftOut.join(', ') }}.</span>
      </p>
      <div
        class="suggestion-bar mt-1.5 flex flex-wrap items-center gap-1.5"
        :class="!inline && 'px-2.5'"
        role="toolbar"
        :aria-label="ACTION_LABELS[s.action]"
      >
        <template v-if="!s.streaming">
          <button class="btn btn-primary btn-sm" :disabled="!s.text" title="Ctrl+Enter" @click="emit('accept')">Accept</button>
          <button class="btn btn-sm" @click="emit('retry')"><Icon name="refresh" :size="14" /> Retry</button>
          <button class="btn btn-sm" :disabled="!s.text" title="Say what's wrong; the rest is kept word for word" @click="emit('fix')">
            Fix with notes
          </button>
          <button v-if="s.action === 'revise'" class="btn btn-sm" @click="emit('more')">More notes</button>
          <button v-if="!inline" class="btn btn-sm" @click="emit('locate')">Show in text</button>
        </template>
        <!-- While it's still writing, this stops it. -->
        <button class="btn btn-ghost btn-sm" title="Escape" @click="emit('discard')">Discard</button>
        <span v-if="!s.streaming" class="ml-1 text-2xs text-ink-faint max-md:hidden">Ctrl+Enter keeps it, Esc lets it go</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ghost {
  color: color-mix(in srgb, var(--ink) 55%, transparent);
  background: color-mix(in srgb, var(--gold) 10%, transparent);
  border-radius: 2px;
  box-decoration-break: clone;
}
.suggestion-card {
  white-space: normal;
}
.suggestion-bar {
  white-space: normal;
}
</style>
