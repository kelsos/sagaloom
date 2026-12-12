<script setup lang="ts">
import { computed } from 'vue';
import { useRouter } from 'vue-router';
import { useApp } from '../../stores/app';
import { writeRoute } from '../../router';
import { useBook } from '../../stores/book';
import type { Chapter } from '../../lib/types';
import type { ContinuityIssue } from '../../lib/api';
import { fromIssue } from '../../lib/revise';
import Modal from '../Modal.vue';

// Continuity and point of view checked over the whole book, chapter by
// chapter: what each check found, grouped under its chapter, and a way to
// open it. The check runs in the store, so this can close while it works.
const book = useBook();
const router = useRouter();

const s = computed(() => book.sweep);
const rows = computed(() =>
  (s.value?.ids ?? [])
    .map((id) => book.chapter(id))
    .filter((c): c is Chapter => !!c)
    .map((c) => ({ chapter: c, check: book.continuityOf(c), failed: s.value!.failed.includes(c.id) }))
    .filter((r) => r.failed || r.check?.issues.length || r.check?.threads?.length),
);
const issues = computed(() => rows.value.reduce((n, r) => n + (r.check?.issues.length ?? 0), 0));
const outcome = computed(() => {
  const { done, total } = s.value!;
  const found = issues.value ? `${issues.value} possible ${issues.value === 1 ? 'issue' : 'issues'}` : 'nothing found';
  return `Checked ${done} of ${total} ${book.units(total)}: ${found}.`;
});

/** The chapter, with its findings open beside it. */
function open(c: Chapter) {
  book.sweepShown = false;
  useApp().writingTab = 'check';
  void router.push(writeRoute(book.id, c.id));
}

/** Open the chapter with the issue's passage up for revising, the issue as the notes. */
function revise(c: Chapter, i: ContinuityIssue) {
  book.pendingRevise = { chapterId: c.id, quote: i.quote, start: i.start, end: i.end, notes: fromIssue(i) };
  open(c);
}
</script>

<template>
  <Modal title="The whole book" wide @close="book.sweepShown = false">
    <p v-if="!s" class="text-sm text-ink-dim">
      Checks every written {{ book.unit('chapter') }} in order against the bible, the story so far and its point of view. Ones that haven't
      changed since their last check come back at once.
    </p>
    <template v-else>
      <div v-if="s.running" class="mb-3 flex items-center gap-3 text-sm text-gold" role="status">
        <span><span class="spin" /> {{ s.done + 1 }} of {{ s.total }}: “{{ s.current }}”</span>
        <div class="h-1.5 flex-1 overflow-hidden rounded bg-line-soft">
          <div class="h-full bg-gold transition-all" :style="{ width: `${(100 * s.done) / Math.max(1, s.total)}%` }" />
        </div>
      </div>
      <p v-else class="mb-3 text-sm text-ink-dim" role="status">{{ outcome }}</p>
      <ul class="flex flex-col gap-3" aria-label="Found by chapter">
        <li v-for="r in rows" :key="r.chapter.id" class="rounded-r border border-line-soft bg-panel-2 p-3">
          <div class="flex items-center gap-2">
            <h3 class="h-serif mr-auto text-base">{{ r.chapter.title || 'Untitled' }}</h3>
            <span v-if="r.check?.stale" class="text-2xs text-ink-faint">changed since</span>
            <button class="btn btn-sm" @click="open(r.chapter)">Open</button>
          </div>
          <p v-if="r.failed" class="mt-1 text-sm text-bad">This one couldn't be checked. Try it on its own.</p>
          <p v-for="t in r.check?.threads ?? []" :key="t.name" class="mt-1 text-sm text-amber">
            Planned to {{ t.role === 'setup' ? 'set up' : 'pay off' }} “{{ t.name }}” here, but the text doesn't seem to touch it.
          </p>
          <div v-for="i in r.check?.issues ?? []" :key="i.quote" class="mt-2 flex items-start gap-2 text-sm">
            <div class="min-w-0 flex-1">
              <p>{{ i.problem }}</p>
              <p class="mt-0.5 font-serif text-xs italic text-ink-dim">“{{ i.quote }}”</p>
            </div>
            <button class="btn btn-sm" @click="revise(r.chapter, i)">Revise</button>
          </div>
        </li>
      </ul>
    </template>
    <template #footer>
      <button v-if="s?.running" class="btn btn-ghost" @click="book.stopSweep()">Stop</button>
      <button class="btn btn-ghost" @click="book.sweepShown = false">{{ s?.running ? 'Hide' : 'Close' }}</button>
      <button v-if="!s?.running" class="btn btn-primary" :disabled="!book.writtenChapters.length" @click="book.checkBook()">
        {{ s ? 'Check again' : 'Check the book' }}
      </button>
    </template>
  </Modal>
</template>
