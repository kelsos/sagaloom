<script setup lang="ts">
// Plot threads across the outline: a row per thread, a cell per chapter.
// Clicking a cell cycles what that chapter does with the thread (sets it
// up, moves it on, pays it off, nothing). Writing a chapter tells the
// model which threads it carries, and each thread says what's off about
// its course: never paid off, or quiet for too long.
import { computed, ref } from 'vue';
import { focusLast } from '../../lib/bible';
import { nextRole, ROLES, threadNotes } from '../../lib/threads';
import type { Thread } from '../../lib/types';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import Icon from '../Icon.vue';
import SpinnerButton from '../SpinnerButton.vue';
import RoleMark from './RoleMark.vue';

const app = useApp();
const book = useBook();
const root = ref<HTMLElement>();
/** Threads the model found, waiting for the author to add or skip them. */
const found = ref<Omit<Thread, 'id'>[] | null>(null);

const role = (id: string | undefined) => ROLES.find((r) => r.id === id);
const finding = computed(() => book.threadFinding.running);

function add() {
  book.addThread();
  void focusLast(root.value, 'input[aria-label="Thread"]');
}
function cycle(t: Thread, chapterId: string) {
  book.setThreadRole(t, chapterId, nextRole(t.chapters[chapterId]));
}
function rename(t: Thread, field: 'name' | 'note', value: string) {
  t[field] = value;
  book.touchBible('threads');
}

async function find() {
  const threads = await book.findThreads();
  if (!threads) return;
  found.value = threads;
  if (!threads.length) app.toast('No new threads found in the outline.');
}
function take(t: Omit<Thread, 'id'>) {
  book.addThread(t);
  skip(t);
}
function skip(t: Omit<Thread, 'id'>) {
  found.value = found.value!.filter((x) => x !== t);
}
/** "sets up in Playing Pilgrims · pays off in The Laurence Boy". */
function course(t: Omit<Thread, 'id'>) {
  return book.chapters
    .filter((c) => t.chapters[c.id])
    .map((c) => `${role(t.chapters[c.id])!.label.toLowerCase().replace(' it', '')} in ${c.title || 'Untitled'}`)
    .join(' · ');
}
</script>

<template>
  <section ref="root" class="panel flex flex-col gap-3 p-4" aria-label="Plot threads">
    <div class="flex flex-wrap items-center gap-2">
      <h2 class="label mb-0 mr-auto">Plot threads <span v-if="book.threads.length" class="font-normal">{{ book.threads.length }}</span></h2>
      <SpinnerButton size="sm" variant="ghost" :busy="finding" busy-label="Reading the outline…" @click="find">
        Find threads in the outline
      </SpinnerButton>
      <button class="btn btn-sm" @click="add"><Icon name="plus" :size="14" /> Add</button>
    </div>
    <p class="text-xs text-ink-faint">
      Click a {{ book.unit('chapter') }}'s cell to mark what it does with a thread:
      <template v-for="(r, n) in ROLES" :key="r.id"
        ><template v-if="n">, </template><RoleMark :role="r.id" class="text-gold" /> {{ r.label.toLowerCase() }}</template
      >. Writing a {{ book.unit('chapter') }} tells the model which threads it carries.
    </p>

    <ul v-if="found?.length" class="flex flex-col gap-2" aria-label="Threads found">
      <li v-for="t in found" :key="t.name" class="rounded-r border border-line-soft bg-panel-2 p-3" :aria-label="t.name">
        <p class="text-sm font-semibold">{{ t.name }}</p>
        <p v-if="t.note" class="text-xs text-ink-dim">{{ t.note }}</p>
        <p class="mt-1 text-2xs text-ink-faint">{{ course(t) }}</p>
        <div class="mt-2 flex gap-2">
          <button class="btn btn-primary btn-sm" @click="take(t)">Add thread</button>
          <button class="btn btn-ghost btn-sm" @click="skip(t)">Skip</button>
        </div>
      </li>
    </ul>

    <div v-if="book.threads.length" class="overflow-x-auto">
      <table class="w-full border-separate border-spacing-y-1 text-sm">
        <thead>
          <tr class="text-2xs text-ink-faint">
            <th class="text-left font-normal">Thread</th>
            <th v-for="(c, n) in book.chapters" :key="c.id" class="w-7 font-normal" :title="c.title">{{ n + 1 }}</th>
            <th />
          </tr>
        </thead>
        <tbody>
          <template v-for="t in book.threads" :key="t.id">
            <tr>
              <td class="min-w-48 pr-2">
                <input
                  :value="t.name"
                  class="field w-full py-1 text-sm"
                  placeholder="The stolen ledger"
                  aria-label="Thread"
                  @input="rename(t, 'name', ($event.target as HTMLInputElement).value)"
                />
              </td>
              <td v-for="c in book.chapters" :key="c.id" class="text-center">
                <button
                  class="grid size-7 place-items-center rounded-md border"
                  :class="t.chapters[c.id] ? 'border-active-line bg-wash text-gold' : 'border-line bg-panel-2 hover:border-active-line'"
                  :aria-label="`${t.name || 'Thread'} in ${c.title || 'Untitled'}: ${role(t.chapters[c.id])?.label.toLowerCase() ?? 'not in it'}`"
                  :title="`${c.title || 'Untitled'}: ${role(t.chapters[c.id])?.label ?? 'not in it'}`"
                  @click="cycle(t, c.id)"
                >
                  <RoleMark v-if="t.chapters[c.id]" :role="t.chapters[c.id]!" />
                </button>
              </td>
              <td class="pl-1">
                <button
                  class="btn btn-ghost btn-sm px-1.5 hover:text-bad"
                  :aria-label="`Remove ${t.name || 'thread'}`"
                  @click="book.removeThread(t)"
                >
                  <Icon name="close" :size="14" />
                </button>
              </td>
            </tr>
            <tr>
              <td :colspan="book.chapters.length + 2" class="pb-2">
                <input
                  :value="t.note ?? ''"
                  class="field w-full py-1 text-xs"
                  placeholder="What the question or tension is"
                  :aria-label="`Note on ${t.name || 'thread'}`"
                  @input="rename(t, 'note', ($event.target as HTMLInputElement).value)"
                />
                <p v-if="threadNotes(t, book.chapters).length" class="mt-1 text-2xs text-amber">
                  {{ threadNotes(t, book.chapters).join(' · ') }}
                </p>
              </td>
            </tr>
          </template>
        </tbody>
      </table>
    </div>
    <p v-else-if="!found?.length" class="text-sm text-ink-faint">None yet. Add one, or let the model find them in the outline.</p>
  </section>
</template>
