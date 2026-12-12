<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import type { KitPieceName } from '../../lib/api';
import { wc } from '../../lib/text';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import Modal from '../Modal.vue';
import SpinnerButton from '../SpinnerButton.vue';

// A synopsis, a back-cover blurb and a query letter, written from the
// outline, the arcs and the story so far, and read against the bible: what
// it found is listed under each, with any name the book never uses.
const emit = defineEmits<{ close: [] }>();
const app = useApp();
const book = useBook();
const tab = ref<KitPieceName>('synopsis');
const TABS: { id: KitPieceName; label: string }[] = [
  { id: 'synopsis', label: 'Synopsis' },
  { id: 'blurb', label: 'Blurb' },
  { id: 'query', label: 'Query letter' },
];

const summaries = computed(() => book.chapters.filter((c) => c.summary?.trim()).length);
const piece = computed(() => book.kit?.pieces.find((p) => p.piece === tab.value));

// Opening it again on an unchanged book brings back the last kit at once.
onMounted(() => {
  if (!book.kit && summaries.value >= 2 && !book.kitWriting.running) void book.writeKit();
});

async function copy() {
  try {
    await navigator.clipboard.writeText(piece.value!.text);
    app.toast('Copied.', 'ok');
  } catch {
    app.toast('Copying was blocked. Select the text and copy it instead.', 'err');
  }
}
</script>

<template>
  <Modal title="Submission kit" wide @close="emit('close')">
    <p v-if="summaries < 2" class="text-sm text-ink-dim">
      The kit is written from the outline. Give at least two {{ book.unit('chapters') }} a summary first (the outline can read one from each
      {{ book.unit('chapter') }}'s text).
    </p>
    <template v-else>
      <div class="mb-3 flex flex-wrap items-center gap-2">
        <div class="flex overflow-hidden rounded-lg border border-line" role="tablist" aria-label="Pieces">
          <button
            v-for="t in TABS"
            :key="t.id"
            role="tab"
            class="px-3 py-1 text-xs"
            :class="tab === t.id ? 'chosen' : 'text-ink-dim hover:text-ink'"
            :aria-selected="tab === t.id"
            @click="tab = t.id"
          >
            {{ t.label }}
          </button>
        </div>
        <span v-if="book.kitWriting.running" class="text-sm text-gold"><span class="spin" /> {{ book.kitWriting.label }}</span>
        <span v-else-if="book.kit?.cached" class="text-xs text-ink-faint">As last time: the outline and bible haven't changed.</span>
      </div>
      <div v-if="piece" role="tabpanel">
        <p class="whitespace-pre-wrap rounded-r border border-line-soft bg-panel-2 p-4 font-serif text-[15px] leading-relaxed">
          {{ piece.text }}
        </p>
        <p class="mt-1 text-2xs text-ink-faint">{{ wc(piece.text) }} words</p>
        <div v-if="piece.issues.length || piece.strangers.length" class="mt-3 flex flex-col gap-2" aria-label="To check">
          <p v-if="piece.strangers.length" class="text-sm text-amber">
            Names the book never uses: {{ piece.strangers.join(', ') }}. The model may have made them up.
          </p>
          <div v-for="i in piece.issues" :key="i.quote" class="text-sm">
            <p class="text-amber">{{ i.problem }}</p>
            <p class="mt-0.5 font-serif text-xs italic text-ink-dim">“{{ i.quote }}”</p>
          </div>
        </div>
        <p v-else-if="book.kit?.unchecked" class="mt-3 text-xs text-amber">
          Couldn't check it against the bible: {{ book.kit.unchecked.replace(/^Couldn't [^:]*: /, '') }}
        </p>
        <p v-else class="mt-3 text-xs text-ink-faint">Checked against the bible: nothing contradicts it.</p>
      </div>
    </template>
    <template #footer>
      <button v-if="book.kitWriting.running" class="btn btn-ghost" @click="book.stop('kitWriting')">Stop</button>
      <button class="btn btn-ghost" @click="emit('close')">Close</button>
      <button v-if="piece" class="btn" @click="copy">Copy</button>
      <SpinnerButton v-if="summaries >= 2" variant="primary" :busy="book.kitWriting.running" @click="book.writeKit(!!book.kit)">
        {{ book.kit ? 'Write it again' : 'Write the kit' }}
      </SpinnerButton>
    </template>
  </Modal>
</template>
