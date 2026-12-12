<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useCommands } from '../composables/useCommands';
import { blocks, locateRead } from '../lib/read';
import { nf } from '../lib/text';
import type { Chapter } from '../lib/types';
import { writeRoute } from '../router';
import { useApp } from '../stores/app';
import { useBook } from '../stores/book';

// The whole book on one quiet page, read straight through as a reader
// would. Selecting a passage offers to mark it to come back to: a margin
// note on its chapter, shown here beside it and in the editor.
const app = useApp();
const book = useBook();
const router = useRouter();
const route = useRoute();

// A chapter link from the sidebar (?ch=) brings that chapter up.
watch(
  () => route.query.ch,
  async (ch) => {
    if (typeof ch !== 'string') return;
    await nextTick();
    document.getElementById(`read-${ch}`)?.scrollIntoView({ block: 'start' });
  },
  { immediate: true },
);

const chapters = computed(() => book.writtenChapters.map((c) => ({ chapter: c, blocks: blocks(c.content) })));
const words = computed(() => book.writtenChapters.reduce((n, c) => n + book.wordsOf(c), 0));
const hours = computed(() => {
  const m = Math.max(1, Math.round(words.value / 230));
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`;
});

/** A passage selected on the page, and where to offer to mark it. */
const picked = ref<{ chapter: Chapter; start: number; end: number; x: number; y: number } | null>(null);
const note = ref('');
const writing = ref(false);
const noteField = ref<HTMLInputElement>();

function onSelect() {
  if (writing.value) return;
  const sel = window.getSelection();
  const text = sel?.toString() ?? '';
  const node = sel?.anchorNode;
  const el = node instanceof Element ? node : node?.parentElement;
  const chId = el?.closest<HTMLElement>('[data-chapter]')?.dataset.chapter;
  const ch = book.chapter(chId);
  const at = ch && text.trim() ? locateRead(ch.content, text) : null;
  if (!ch || !at || !sel?.rangeCount) {
    picked.value = null;
    return;
  }
  const r = sel.getRangeAt(0).getBoundingClientRect();
  picked.value = { chapter: ch, start: at[0], end: at[1], x: r.left + r.width / 2, y: r.bottom };
}

async function startNote() {
  writing.value = true;
  await nextTick();
  noteField.value?.focus();
}

function mark() {
  const p = picked.value;
  if (!p) return;
  book.addNote(p.chapter, {
    quote: p.chapter.content.slice(p.start, p.end),
    start: p.start,
    end: p.end,
    text: note.value.trim() || 'To come back to.',
  });
  app.toast('Marked. It waits in the margin, here and in the editor.', 'ok');
  drop();
}

function drop() {
  picked.value = null;
  writing.value = false;
  note.value = '';
  window.getSelection()?.removeAllRanges();
}

const open = (c: Chapter) => router.push(writeRoute(book.id, c.id));
const onKey = (e: KeyboardEvent) => e.key === 'Escape' && picked.value && drop();
onMounted(() => {
  document.addEventListener('selectionchange', onSelect);
  window.addEventListener('keydown', onKey);
});
onBeforeUnmount(() => {
  document.removeEventListener('selectionchange', onSelect);
  window.removeEventListener('keydown', onKey);
});

useCommands(() =>
  chapters.value.map(({ chapter: c }) => ({
    id: `r:${c.id}`,
    label: `Read from “${c.title || 'Untitled'}”`,
    group: 'Action',
    run: () => document.getElementById(`read-${c.id}`)?.scrollIntoView({ behavior: 'smooth' }),
  })),
);
</script>

<template>
  <div class="mx-auto max-w-6xl px-5 py-8 lg:px-10">
    <header class="mx-auto mb-10 max-w-[var(--ed-measure,68ch)] text-center">
      <h1 class="h-serif text-4xl">{{ book.book?.meta.title }}</h1>
      <p v-if="book.book?.meta.author" class="mt-1 text-ink-dim">{{ book.book.meta.author }}</p>
      <p class="mt-3 text-xs text-ink-faint">
        {{ nf(words) }} words · about {{ hours }} to read · select a passage to mark it to come back to
      </p>
    </header>
    <p v-if="!chapters.length" class="text-center text-ink-dim">Nothing written yet.</p>
    <article
      v-for="{ chapter: c, blocks: parts } in chapters"
      :id="`read-${c.id}`"
      :key="c.id"
      class="mb-16 grid gap-6"
      :class="c.marginNotes?.length ? 'xl:grid-cols-[minmax(0,1fr)_16rem]' : ''"
      :data-chapter="c.id"
      :aria-label="c.title || 'Untitled'"
    >
      <div
        v-bind="book.langAttrs"
        class="mx-auto w-full max-w-[var(--ed-measure,68ch)] font-serif text-[length:var(--ed-size,18px)] leading-[var(--ed-lh,1.78)]"
      >
        <h2 class="h-serif mb-6 text-center text-2xl">
          <button class="hover:text-gold" title="Open in the editor" @click="open(c)">{{ c.title || 'Untitled' }}</button>
        </h2>
        <template v-for="(b, i) in parts" :key="i">
          <p v-if="b.kind === 'break'" class="my-4 text-center text-ink-faint" aria-hidden="true">* * *</p>
          <!-- eslint-disable-next-line vue/no-v-html -- escaped by blocks(): only <em>, <strong> and <br> are made -->
          <p v-else class="read-para" v-html="b.html" />
        </template>
      </div>
      <aside v-if="c.marginNotes?.length" class="flex flex-col gap-2 font-sans text-sm" :aria-label="`Notes on ${c.title || 'Untitled'}`">
        <div v-for="n in c.marginNotes" :key="n.id" class="rounded-r border border-line-soft bg-panel-2 p-2.5">
          <p>{{ n.text }}</p>
          <p class="mt-0.5 line-clamp-3 font-serif text-xs italic text-ink-faint">“{{ n.quote }}”</p>
        </div>
      </aside>
    </article>

    <div
      v-if="picked"
      class="panel fixed z-30 flex -translate-x-1/2 items-center gap-2 p-1.5 shadow-xl"
      :style="{ left: `${picked.x}px`, top: `${picked.y + 8}px` }"
      role="dialog"
      aria-label="Mark this passage"
      @mousedown.prevent.self
    >
      <template v-if="!writing">
        <button class="btn btn-sm" @mousedown.prevent @click="startNote">Mark to come back to</button>
      </template>
      <form v-else class="flex items-center gap-2" @submit.prevent="mark">
        <input ref="noteField" v-model="note" class="field w-64 py-1 text-sm" placeholder="Why? (optional)" aria-label="Note" />
        <button class="btn btn-primary btn-sm" type="submit">Mark</button>
        <button class="btn btn-ghost btn-sm" type="button" @click="drop">Cancel</button>
      </form>
    </div>
  </div>
</template>

<style scoped>
.read-para + .read-para {
  text-indent: 1.5em;
}
</style>
