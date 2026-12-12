<script setup lang="ts">
import { computed } from 'vue';
import { timeline } from '../../lib/storytime';
import { useBook } from '../../stores/book';
import ChapterFrame from './ChapterFrame.vue';

// The book in reading order against story time: when each chapter happens,
// the bible's events under the chapter they belong to, and notes where the
// times seem out of order. A chapter's time is edited right here.
defineEmits<{ open: [id: string] }>();
const book = useBook();
const view = computed(() => timeline(book.chapters, book.book?.bible.timeline ?? []));
</script>

<template>
  <section class="panel p-4" aria-label="Timeline">
    <p class="mb-3 text-xs text-ink-faint">
      Give each {{ book.unit('chapter') }} a time (“Day 3”, “March 1913”) and the bible's events appear under the
      {{ book.unit('chapter') }} they belong to. Times that can be compared are checked for order.
    </p>
    <div v-if="view.loose.length" class="mb-4 border-b border-line-soft pb-3">
      <h3 class="label">Not tied to a {{ book.unit('chapter') }}</h3>
      <ul class="flex flex-col gap-1 text-sm">
        <li v-for="(e, i) in view.loose" :key="i"><span v-if="e.when" class="text-ink-dim">{{ e.when }} · </span>{{ e.what }}</li>
      </ul>
    </div>
    <ol class="relative flex flex-col gap-4 border-l border-line pl-5">
      <li v-for="(row, i) in view.rows" :key="row.chapter.id" class="relative">
        <span
          class="absolute -left-[1.6rem] top-1.5 h-2.5 w-2.5 rounded-full border-2"
          :class="row.flag ? 'border-amber bg-panel' : row.chapter.when ? 'border-gold bg-gold' : 'border-line bg-panel'"
          aria-hidden="true"
        />
        <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
          <button class="h-serif text-left text-base hover:text-gold" @click="$emit('open', row.chapter.id)">
            <span class="text-ink-faint">{{ i + 1 }}.</span> {{ row.chapter.title || 'Untitled' }}
          </button>
          <ChapterFrame :chapter="row.chapter" />
        </div>
        <p v-if="row.flag" class="mt-1 text-xs text-amber">{{ row.flag }}</p>
        <ul v-if="row.events.length" class="mt-1.5 flex flex-col gap-1 text-sm" :aria-label="`Events in ${row.chapter.title}`">
          <li v-for="(e, j) in row.events" :key="j" class="flex flex-col">
            <span><span v-if="e.when" class="text-ink-dim">{{ e.when }} · </span>{{ e.what }}</span>
            <span v-if="row.eventFlags[j]" class="text-xs text-amber">{{ row.eventFlags[j] }}</span>
          </li>
        </ul>
      </li>
    </ol>
  </section>
</template>
