<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue';
import { useRouter } from 'vue-router';
import { matchCommands, offeredCommands, type Command } from '../composables/useCommands';
import { api } from '../lib/api';
import { resumeRoute, writeRoute } from '../router';
import { useApp } from '../stores/app';
import { useBook } from '../stores/book';

// Ctrl+K (⌘K): go anywhere and do anything by typing a few letters. The
// open book's views, chapters and bible entries, the library's books, and
// whatever the view on screen offers.
const emit = defineEmits<{ close: [] }>();
const app = useApp();
const book = useBook();
const router = useRouter();
const query = ref('');
const at = ref(0);
const input = ref<HTMLInputElement>();
const list = ref<HTMLElement>();

const go = (name: string) => () => router.push({ name, params: { id: book.id } });

const commands = computed<Command[]>(() => {
  const out: Command[] = [...offeredCommands()];
  if (book.book) {
    const views: [string, string][] = [
      ['outline', book.kind?.structureTitle ?? 'Outline'],
      ['write', 'Write'],
      ['read', 'Read the book through'],
      ['bible', 'Story bible'],
      ['notes', 'Notes'],
      ['export', 'Export'],
    ];
    if (book.kind?.illustrated) views.push(['pages', 'Pages']);
    for (const [name, label] of views) out.push({ id: `view:${name}`, label, group: 'Go to', run: go(name) });
    book.chapters.forEach((c, i) =>
      out.push({
        id: `ch:${c.id}`,
        label: `${i + 1}. ${c.title || 'Untitled'}`,
        group: book.unit('Chapter'),
        run: () => router.push(writeRoute(book.id, c.id)),
      }),
    );
    const bible = book.book.bible;
    for (const [entries, group] of [
      [bible.characters, 'Character'],
      [bible.locations, 'Place'],
      [bible.lore ?? [], 'Lore'],
    ] as const)
      for (const e of entries)
        if (typeof e === 'object' && e.name?.trim())
          out.push({
            id: `bible:${group}:${e.name}`,
            label: e.name,
            group,
            run: () => router.push({ name: 'bible', params: { id: book.id }, query: { q: e.name } }),
          });
  }
  out.push(
    { id: 'home', label: 'Library', group: 'Go to', run: () => router.push('/') },
    { id: 'settings', label: 'Settings', group: 'Go to', run: () => (app.settingsOpen = true) },
    ...(book.book ? [{ id: 'details', label: 'Book details', group: 'Action', run: () => (app.detailsOpen = true) }] : []),
    {
      id: 'import',
      label: 'Import a book or manuscript',
      group: 'Action',
      run: () =>
        router
          .push('/')
          .then(() => api.importBooks())
          .then((r) => r && app.loadBooks()),
    },
  );
  for (const b of app.books)
    if (b.id !== book.id)
      out.push({ id: `book:${b.id}`, label: b.title || 'Untitled', group: 'Book', run: () => router.push(resumeRoute(b.id)) });
  return out;
});

const found = computed(() => matchCommands(commands.value, query.value).slice(0, 50));
watch(query, () => (at.value = 0));
watch(at, () => nextTick(() => list.value?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' })));
void nextTick(() => input.value?.focus());

function run(c: Command | undefined) {
  if (!c) return;
  emit('close');
  void Promise.resolve(c.run()).catch(app.fail);
}

function key(e: KeyboardEvent) {
  const n = found.value.length;
  if (e.key === 'ArrowDown') at.value = (at.value + 1) % Math.max(n, 1);
  else if (e.key === 'ArrowUp') at.value = (at.value - 1 + n) % Math.max(n, 1);
  else if (e.key === 'Enter') run(found.value[at.value]);
  else if (e.key === 'Escape') emit('close');
  else return;
  e.preventDefault();
}
</script>

<template>
  <div class="dialog-backdrop fixed inset-0 z-50 flex items-start justify-center bg-black/55 p-4 pt-[12vh]" @click.self="emit('close')">
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Command palette"
      class="dialog-panel panel flex max-h-[70vh] w-full max-w-xl flex-col shadow-2xl"
    >
      <input
        ref="input"
        v-model="query"
        class="border-b border-line-soft bg-transparent px-4 py-3 text-base outline-none placeholder:text-ink-faint"
        placeholder="Go to, or do…"
        role="combobox"
        aria-expanded="true"
        aria-controls="palette-list"
        aria-label="Command"
        :aria-activedescendant="found[at] ? `cmd-${at}` : undefined"
        @keydown="key"
      />
      <ul id="palette-list" ref="list" role="listbox" aria-label="Commands" class="min-h-0 flex-1 overflow-auto py-1">
        <li
          v-for="(c, i) in found"
          :id="`cmd-${i}`"
          :key="c.id"
          role="option"
          :aria-selected="i === at"
          class="flex cursor-pointer items-center gap-3 px-4 py-1.5 text-sm"
          :class="i === at ? 'bg-active text-ink' : 'text-ink-dim'"
          @mousemove="at = i"
          @click="run(c)"
        >
          <span class="min-w-0 flex-1 truncate">{{ c.label }}</span>
          <kbd v-if="c.keys" class="text-2xs text-ink-faint">{{ c.keys }}</kbd>
          <span class="w-20 shrink-0 text-right text-2xs text-ink-faint">{{ c.group }}</span>
        </li>
        <li v-if="!found.length" class="px-4 py-3 text-sm text-ink-faint">Nothing matches.</li>
      </ul>
      <p class="border-t border-line-soft px-4 py-2 text-2xs text-ink-faint">↑↓ to choose · Enter to go · Esc to close</p>
    </div>
  </div>
</template>
