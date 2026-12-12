<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { useRouter } from 'vue-router';
import { useTask } from '../../composables/useTask';
import { api, type TrashedBook } from '../../lib/api';
import { allTags, findBooks, parseTags, sortBooks, type BookOrder } from '../../lib/library';
import type { BookSummary } from '../../lib/types';
import { useStoredRef } from '../../composables/useStoredRef';
import { bookRoute, placeIn, resumeRoute } from '../../router';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import Icon from '../Icon.vue';
import Dropdown from '../Dropdown.vue';
import Modal from '../Modal.vue';
import NewBookForm from './NewBookForm.vue';
import WritingTally from './WritingTally.vue';

const app = useApp();
const book = useBook();
const router = useRouter();
const task = useTask();

/** The new-book form, in a dialog once there's a library to show. */
const starting = ref(false);
const query = ref('');
const order = useStoredRef<BookOrder>('sagaloom.libraryOrder', 'recent');
const tag = ref('');
const tags = computed(() => allTags(app.books));
const found = computed(() =>
  sortBooks(
    findBooks(app.books, query.value).filter((b) => !tag.value || b.tags?.includes(tag.value)),
    order.value,
  ),
);
/** When a book was last edited, as a person would say it. */
/** Where a book is, from its chapters: planning, drafting, revising or done. */
function stage(b: BookSummary) {
  const n = b.chapterCount;
  const begun = b.begunCount ?? 0;
  const done = b.doneCount ?? 0;
  const units = app.unitsOf(b.kind, n);
  if (!n || !begun) return { text: 'Planning', done: false };
  if (done >= n) return { text: 'Done', done: true };
  if (done) return { text: `Revising: ${done} of ${n} done`, done: false };
  return { text: `Drafting: ${begun} of ${n} ${units} begun`, done: false };
}

function edited(iso: string) {
  const days = Math.floor((Date.now() - new Date(iso).getTime()) / 86_400_000);
  if (days < 1) return 'today';
  if (days === 1) return 'yesterday';
  if (days < 7) return `${days} days ago`;
  return new Date(iso).toLocaleDateString();
}
/** The book last open (or else the last edited), to pick up where it was left. */
const PAGE_NAMES: Record<string, string> = {
  outline: 'the outline',
  write: 'writing',
  read: 'reading',
  pages: 'the pages',
  bible: 'the bible',
  notes: 'the notes',
  export: 'export',
};
const resume = computed(() => {
  const last = book.lastBook();
  const b = app.books.find((x) => x.id === last) ?? app.books.toSorted((x, y) => y.updatedAt.localeCompare(x.updatedAt))[0];
  if (!b) return null;
  const page = placeIn(b.id).split('/')[3]?.split('?')[0] ?? 'outline';
  return { book: b, where: PAGE_NAMES[page] ?? 'the outline' };
});
const narrowed = computed(() => !!query.value.trim() || !!tag.value);

/** The book whose tags are being edited, and what's typed. */
const tagging = ref<{ id: string; text: string } | null>(null);
function editTags(b: BookSummary) {
  tagging.value = { id: b.id, text: (b.tags ?? []).join(', ') };
}
const saveTags = () =>
  task.run(async () => {
    const t = tagging.value;
    if (!t) return;
    tagging.value = null;
    await api.patchMeta(t.id, { tags: parseTags(t.text) });
    await app.loadBooks();
    if (tag.value && !tags.value.includes(tag.value)) tag.value = '';
  });

/** Deleted books, kept for a while; loaded when the library opens and after a delete. */
const trash = ref<TrashedBook[]>([]);
const trashDays = ref(30);
const loadTrash = async () => {
  try {
    const t = await api.trash();
    trash.value = t.books;
    trashDays.value = t.days;
  } catch {
    /* an older server without a trash */
  }
};
onMounted(loadTrash);

function remove(id: string, title: string) {
  void task.run(async () => {
    const { trashId } = await api.deleteBook(id);
    if (book.lastBook() === id) book.forgetLastBook();
    await Promise.all([app.loadBooks(), loadTrash()]);
    app.toast(
      `Moved “${title || 'Untitled'}” to recently deleted.`,
      '',
      trashId ? { label: 'Undo', run: () => void restore(trashId) } : undefined,
    );
  });
}

const restore = (trashId: string) =>
  task.run(async () => {
    const meta = await api.restoreTrash(trashId);
    await Promise.all([app.loadBooks(), loadTrash()]);
    app.toast(`Brought back “${meta.title || 'Untitled'}”.`, 'ok');
  });

async function purge(t: TrashedBook) {
  const title = `Delete “${t.title || 'Untitled'}” for good?`;
  if (!(await app.confirm({ title, message: "This can't be undone.", action: 'Delete for good', danger: true }))) return;
  void task.run(async () => {
    await api.purgeTrash(t.trashId);
    await loadTrash();
  });
}

const importBooks = () =>
  task.run(async () => {
    const r = await api.importBooks();
    if (!r) return;
    await app.loadBooks();
    const n = r.chapters;
    app.toast(
      n === undefined
        ? `Imported ${r.books.length} book${r.books.length === 1 ? '' : 's'}.`
        : `Imported “${r.books[0]!.title}” in ${n} chapter${n === 1 ? '' : 's'}.`,
      'ok',
    );
    if (r.books.length === 1) await router.push(bookRoute(r.books[0]!.id));
  });
</script>

<template>
  <section>
    <div class="mb-5 flex flex-wrap items-end justify-between gap-3">
      <div>
        <h1 class="h-ui text-2xl">Your library</h1>
        <p class="mt-1 text-ink-dim">Local, private, yours. Every book is an ordinary folder on your computer.</p>
      </div>
      <div class="flex gap-2">
        <button class="btn" title="A Sagaloom book zip, or a manuscript: Word, Markdown or plain text" @click="importBooks">
          <Icon name="import" :size="16" /> Import
        </button>
        <!-- With no books yet, the form below is already the new book. -->
        <button v-if="app.books.length" class="btn btn-primary" @click="starting = true"><Icon name="plus" :size="16" /> New book</button>
      </div>
    </div>
    <!-- A first book: the form is the page. -->
    <div v-if="!app.books.length && !starting" class="panel p-5">
      <h2 class="h-ui mb-1 text-lg">Start your first book</h2>
      <p class="mb-4 text-sm text-ink-dim">Or import a manuscript (Word, Markdown or plain text) or a Sagaloom book zip.</p>
      <NewBookForm />
    </div>
    <template v-else>
      <div
        v-if="resume"
        class="panel mb-5 flex flex-wrap items-center gap-x-4 gap-y-2 p-4"
        aria-label="Pick up where you left off"
        role="region"
      >
        <div class="min-w-0 flex-1">
          <p class="text-xs font-medium text-ink-dim">Pick up where you left off</p>
          <p class="h-serif truncate text-xl">{{ resume.book.title || 'Untitled' }}</p>
          <p class="text-sm text-ink-dim">Back to {{ resume.where }} · edited {{ edited(resume.book.updatedAt) }}</p>
        </div>
        <RouterLink :to="resumeRoute(resume.book.id)" class="btn btn-primary"> Continue <Icon name="next" :size="16" /> </RouterLink>
      </div>
      <WritingTally class="mb-5" />
      <div class="mb-3 flex flex-wrap items-center gap-3">
        <label class="relative min-w-48 flex-1">
          <Icon name="search" :size="14" class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-ink-faint" />
          <input
            v-model="query"
            type="search"
            class="field pl-8"
            placeholder="Find a book by title, author, genre, premise or tag"
            aria-label="Search your library"
            @keydown.esc="query = ''"
          />
        </label>
        <Dropdown
          v-model="order"
          :options="[
            { value: 'recent', label: 'Most recent' },
            { value: 'title', label: 'Title' },
            { value: 'author', label: 'Author' },
          ]"
          class="w-auto text-sm"
          aria-label="Sort books"
        />
        <span class="shrink-0 text-xs text-ink-faint" aria-live="polite">
          {{ narrowed ? `${found.length} of ${app.books.length}` : `${app.books.length} ${app.books.length === 1 ? 'book' : 'books'}` }}
        </span>
      </div>
      <div v-if="tags.length" class="mb-3 flex flex-wrap gap-1.5" role="group" aria-label="Tags">
        <button
          v-for="t in tags"
          :key="t"
          class="rounded-full border px-2.5 py-0.5 text-xs"
          :class="tag === t ? 'chosen' : 'border-line text-ink-dim hover:text-ink'"
          :aria-pressed="tag === t"
          @click="tag = tag === t ? '' : t"
        >
          {{ t }}
        </button>
      </div>
      <div v-if="!found.length" class="panel p-6 text-center text-ink-dim">
        No books match{{ query.trim() ? ` “${query.trim()}”` : '' }}{{ tag ? ` tagged “${tag}”` : '' }}.
        <button class="btn btn-ghost btn-sm ml-1" @click="((query = ''), (tag = ''))">Show all</button>
      </div>
      <div v-else class="grid gap-2.5 md:grid-cols-2">
        <div v-for="b in found" :key="b.id" class="panel group flex flex-col gap-2 p-4 hover:border-active-line">
          <div class="flex items-center gap-3">
            <RouterLink :to="resumeRoute(b.id)" class="min-w-0 flex-1">
              <h4 class="h-serif truncate text-lg">{{ b.title || 'Untitled' }}</h4>
              <div class="mt-0.5 text-xs text-ink-faint">
                {{
                  [b.author, `${b.chapterCount} ${app.unitsOf(b.kind, b.chapterCount)}`, `edited ${edited(b.updatedAt)}`]
                    .filter(Boolean)
                    .join(' · ')
                }}
              </div>
            </RouterLink>
            <button
              class="btn btn-ghost btn-sm opacity-60 group-hover:opacity-100"
              :aria-label="`Tags for ${b.title}`"
              title="Tags"
              @click="editTags(b)"
            >
              <Icon name="tag" :size="16" />
            </button>
            <button
              class="btn btn-ghost btn-sm opacity-60 group-hover:opacity-100"
              :aria-label="`Delete ${b.title}`"
              @click="remove(b.id, b.title)"
            >
              <Icon name="trash" :size="16" />
            </button>
          </div>
          <form v-if="tagging?.id === b.id" class="flex gap-2" @submit.prevent="saveTags">
            <!-- oxlint-disable-next-line jsx-a11y/no-autofocus -->
            <input
              v-model="tagging.text"
              class="field py-1 text-sm"
              placeholder="Comma-separated: draft, series: Low Light"
              :aria-label="`Tags for ${b.title}`"
              autofocus
              @keydown.esc="tagging = null"
            />
            <button class="btn btn-sm" type="submit">Save</button>
          </form>
          <p
            class="line-clamp-2 min-h-[2lh] font-serif text-sm leading-snug"
            :class="b.premise?.trim() ? 'text-ink-dim' : 'italic text-ink-faint'"
          >
            {{ b.premise?.trim() || 'No premise yet.' }}
          </p>
          <div class="mt-auto flex items-center gap-3">
            <span class="shrink-0 text-xs" :class="stage(b).done ? 'text-green' : 'text-ink-dim'">{{ stage(b).text }}</span>
            <!-- Begun, and of those, done. -->
            <div
              v-if="b.chapterCount"
              class="relative h-1 flex-1 overflow-hidden rounded-full bg-wash"
              role="meter"
              :aria-label="`${b.title || 'Untitled'}: ${b.begunCount ?? 0} of ${b.chapterCount} begun, ${b.doneCount ?? 0} done`"
              :aria-valuenow="b.begunCount ?? 0"
              aria-valuemin="0"
              :aria-valuemax="b.chapterCount"
              :title="`${b.begunCount ?? 0} of ${b.chapterCount} ${app.unitsOf(b.kind, b.chapterCount)} begun, ${b.doneCount ?? 0} done`"
            >
              <div class="absolute inset-y-0 left-0 bg-gold/70" :style="{ width: `${(100 * (b.begunCount ?? 0)) / b.chapterCount}%` }" />
              <div class="absolute inset-y-0 left-0 bg-green" :style="{ width: `${(100 * (b.doneCount ?? 0)) / b.chapterCount}%` }" />
            </div>
          </div>
          <div v-if="tagging?.id !== b.id && b.tags?.length" class="flex flex-wrap gap-1">
            <span v-for="t in b.tags" :key="t" class="rounded-full bg-wash px-2 py-0.5 text-2xs text-ink-dim">{{ t }}</span>
          </div>
        </div>
      </div>
    </template>
    <details v-if="trash.length" class="mt-4" aria-label="Recently deleted">
      <summary class="cursor-pointer text-sm text-ink-dim">Recently deleted ({{ trash.length }})</summary>
      <p class="mt-2 text-xs text-ink-faint">Deleted books are kept for {{ trashDays }} days, then removed for good.</p>
      <ul class="mt-2 flex flex-col gap-1.5">
        <li v-for="t in trash" :key="t.trashId" class="flex flex-wrap items-center gap-2 rounded-r border border-line-soft px-3 py-2">
          <span class="min-w-0 flex-1">
            <span class="h-serif">{{ t.title || 'Untitled' }}</span>
            <span class="ml-2 text-2xs text-ink-faint">deleted {{ new Date(t.deletedAt).toLocaleDateString() }}</span>
          </span>
          <button class="btn btn-sm" :aria-label="`Restore ${t.title}`" @click="restore(t.trashId)">Restore</button>
          <button class="btn btn-ghost btn-sm hover:text-bad" :aria-label="`Delete ${t.title} for good`" @click="purge(t)">
            Delete for good
          </button>
        </li>
      </ul>
    </details>
    <Modal v-if="starting" title="Start a new book" wide top @close="starting = false"><NewBookForm class="py-1 md:p-2" /></Modal>
  </section>
</template>
