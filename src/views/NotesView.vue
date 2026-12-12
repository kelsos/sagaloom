<script setup lang="ts">
// The book's own notebook (notes.md beside the book): research, ideas,
// things to fix. Beside it, the margin notes left on passages in the
// chapters, which live with their text and are listed here to find.
import { computed, nextTick, ref } from 'vue';
import { useRouter } from 'vue-router';
import Icon from '../components/Icon.vue';
import { nf } from '../lib/text';
import { useApp } from '../stores/app';
import { useBook } from '../stores/book';

const app = useApp();
const book = useBook();
const router = useRouter();
const box = ref<HTMLTextAreaElement>();

const text = computed(() => book.book?.notes ?? '');
/** Words written, not counting the marks that start a heading. */
const words = computed(() => {
  const plain = text.value.replace(/^#+\s*/gm, '').trim();
  return plain ? plain.split(/\s+/).length : 0;
});

const SECTIONS = ['Research', 'Ideas', 'To fix', 'Questions'];
/** Sections already started, so each is offered once. */
const started = computed(() => new Set(text.value.split('\n').map((l) => l.replace(/^#+\s*/, '').trim())));

/** Add a section heading at the end, and put the cursor under it. */
async function startSection(name: string) {
  const before = text.value.replace(/\s+$/, '');
  const next = `${before}${before ? '\n\n' : ''}## ${name}\n\n`;
  book.saveNotes(next);
  await nextTick();
  const el = box.value!;
  el.focus();
  el.setSelectionRange(next.length, next.length);
  el.scrollTop = el.scrollHeight;
}

const margin = computed(() =>
  book.chapters
    .map((c, i) => ({ id: c.id, n: i + 1, title: c.title || 'Untitled', notes: c.marginNotes ?? [] }))
    .filter((c) => c.notes.length),
);
const marginCount = computed(() => margin.value.reduce((k, c) => k + c.notes.length, 0));
function openMargin(chapter: string) {
  app.writingTab = 'notes';
  void router.push({ name: 'write', params: { id: book.id, chapter } });
}
</script>

<template>
  <div class="mx-auto grid min-h-0 max-w-6xl lg:h-full gap-6 p-5 lg:grid-cols-[minmax(0,1fr)_16rem] lg:p-8">
    <section class="flex min-h-0 min-w-0 flex-col gap-3" aria-label="Your notes">
      <div>
        <h1 class="h-ui text-2xl">Notes</h1>
        <p class="text-sm text-ink-dim">Your notebook for this book, kept in notes.md beside it. The model doesn't read it.</p>
      </div>
      <textarea
        v-if="book.book"
        ref="box"
        :value="text"
        class="field min-h-[50vh] flex-1 resize-none font-serif text-md leading-relaxed"
        aria-label="Notes"
        :placeholder="`Research, ideas, things to fix later, questions to settle.\n\nStart a section from the side, or just write.`"
        @input="book.saveNotes(($event.target as HTMLTextAreaElement).value)"
        @blur="book.flushSaves()"
      />
      <div class="flex items-center gap-3 text-xs text-ink-faint">
        <span class="tabular-nums">{{ nf(words) }} word{{ words === 1 ? '' : 's' }}</span>
        <span class="flex-1" />
        <span :class="book.notesState === 'save failed' ? 'text-bad' : ''" role="status">{{ book.notesState }}</span>
      </div>
    </section>

    <aside class="flex flex-col gap-6 lg:pt-14">
      <section aria-label="Start a section">
        <h2 class="label">Start a section</h2>
        <div class="flex flex-wrap gap-1.5">
          <button
            v-for="s in SECTIONS"
            :key="s"
            class="btn btn-sm"
            :disabled="started.has(s)"
            :title="started.has(s) ? 'Already in your notes' : `Add a “${s}” heading at the end`"
            @click="startSection(s)"
          >
            <Icon name="plus" :size="12" /> {{ s }}
          </button>
        </div>
      </section>

      <section aria-label="Margin notes in the chapters">
        <h2 class="label">Margin notes</h2>
        <p class="mb-2 text-xs text-ink-faint">
          Left on passages while writing, and kept with their {{ book.unit('chapter') }}.
          <template v-if="!marginCount">None open.</template>
        </p>
        <ul v-if="marginCount" class="flex flex-col gap-1">
          <li v-for="c in margin" :key="c.id">
            <button class="flex w-full items-baseline gap-2 rounded-md px-2 py-1 text-left text-sm hover:bg-wash" @click="openMargin(c.id)">
              <span class="min-w-0 flex-1 truncate">{{ c.n }}. {{ c.title }}</span>
              <span class="shrink-0 text-xs tabular-nums text-gold">{{ c.notes.length }}</span>
            </button>
          </li>
        </ul>
      </section>
    </aside>
  </div>
</template>
