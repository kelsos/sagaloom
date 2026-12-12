<script setup lang="ts">
// The outline as a list: open a chapter, reorder by dragging (or the arrows,
// which also work on touch screens and with Alt+↑/↓), or delete one.
import { computed } from 'vue';
import { useReorder } from '../../composables/useReorder';
import { arrivals } from '../../lib/cast';
import { useBook } from '../../stores/book';
import Icon from '../Icon.vue';
import ActPicker from './ActPicker.vue';
import StatusPicker from './StatusPicker.vue';
import ChapterFrame from './ChapterFrame.vue';
import WordProgress from './WordProgress.vue';

defineEmits<{ open: [id: string] }>();
const book = useBook();

/** "Jo March, Beth and Laurie", or "Jo March, Beth, Laurie and 2 more". */
function listed(names: string[]) {
  const shown = names.slice(0, 3);
  const more = names.length - shown.length;
  if (more) return `${shown.join(', ')} and ${more} more`;
  return shown.length > 1 ? `${shown.slice(0, -1).join(', ')} and ${shown.at(-1)}` : shown[0];
}
const cast = (chId: string) => listed(book.castOf(chId).map((x) => x.name));
/** Who first comes into the story in each chapter. Writing keeps them out of the chapters before. */
const arriving = computed(() => arrivals(book.book?.bible.characters ?? [], book.chapters));
const reorder = useReorder(
  () => book.chapters.map((c) => c.id),
  (id, to) => book.moveChapter(id, to),
);
const action = 'btn btn-ghost btn-sm px-1.5';
</script>

<template>
  <div class="flex flex-col gap-2">
    <div
      v-for="(c, i) in book.chapters"
      :key="c.id"
      class="panel group flex items-start gap-2 p-2 pr-3 hover:border-active-line max-sm:flex-wrap"
      :class="reorder.marker(c.id)"
      v-bind="reorder.bind(c.id)"
    >
      <button
        class="flex min-w-0 flex-1 gap-4 rounded-lg p-2 text-left"
        :data-reorder="c.id"
        :title="`Open, or Alt+↑ / Alt+↓ to move`"
        @click="$emit('open', c.id)"
      >
        <span class="h-ui w-7 shrink-0 text-lg tabular-nums text-gold">{{ i + 1 }}</span>
        <span class="min-w-0 flex-1">
          <span class="block font-medium">{{ c.title || 'Untitled' }}</span>
          <span v-if="c.summary" class="mt-1 block text-sm leading-relaxed text-ink-dim">{{ c.summary }}</span>
          <span v-if="c.beats?.length" class="mt-1.5 block text-xs text-ink-faint">
            <span v-for="(b, j) in c.beats" :key="j" class="block pl-3 -indent-3">• {{ b }}</span>
          </span>
          <span v-if="book.castOf(c.id).length" class="mt-1.5 block text-xs text-ink-dim" :aria-label="`Cast of ${c.title || 'Untitled'}`">
            With {{ cast(c.id) }}
          </span>
          <span
            v-if="arriving.get(c.id)?.length"
            class="mt-1 block text-xs text-ink-dim"
            :aria-label="`First appearances in ${c.title || 'Untitled'}`"
          >
            First appearance: {{ listed(arriving.get(c.id)!) }}
          </span>
        </span>
      </button>
      <!-- On a phone the controls take a line of their own, under the title, so the title keeps its width. -->
      <div
        class="flex shrink-0 flex-col items-end gap-1.5 pt-2 text-xs text-ink-faint max-sm:order-last max-sm:basis-full max-sm:flex-row max-sm:flex-wrap max-sm:items-center max-sm:pt-0 max-sm:pb-1 max-sm:pl-13"
      >
        <WordProgress :chapter="c" />
        <span v-if="book.planDrifted(c)" class="text-amber" title="The text has moved on since this summary">summary out of date</span>
        <StatusPicker :chapter="c" />
        <ChapterFrame :chapter="c" />
        <ActPicker v-if="book.kind?.hasActs" :chapter="c" />
      </div>
      <div
        class="flex shrink-0 flex-col items-center gap-0.5 pt-1.5 opacity-60 transition-opacity group-hover:opacity-100 group-focus-within:opacity-100"
      >
        <button :class="action" :disabled="i === 0" :aria-label="`Move ${c.title || 'Untitled'} up`" @click="book.moveChapter(c.id, i - 1)">
          <Icon name="chevron-up" :size="16" />
        </button>
        <button
          :class="action"
          :disabled="i === book.chapters.length - 1"
          :aria-label="`Move ${c.title || 'Untitled'} down`"
          @click="book.moveChapter(c.id, i + 1)"
        >
          <Icon name="chevron-down" :size="16" />
        </button>
        <button
          :class="action"
          :disabled="i === book.chapters.length - 1"
          :aria-label="`Merge ${c.title || 'Untitled'} with the next`"
          :title="`Merge with the next ${book.unit('chapter')}`"
          @click="book.mergeNext(c.id)"
        >
          <Icon name="merge" :size="16" />
        </button>
        <button :class="[action, 'hover:text-bad']" :aria-label="`Delete ${c.title || 'Untitled'}`" @click="book.deleteChapter(c.id)">
          <Icon name="trash" :size="16" />
        </button>
      </div>
    </div>
  </div>
</template>
