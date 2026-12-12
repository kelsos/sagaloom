<script setup lang="ts">
// The outline as index cards: each chapter's summary on a card. A picture
// book's spreads are storyboard tiles instead: the picture, then the words.
import { nf } from '../../lib/text';
import { writeRoute } from '../../router';
import { useBook } from '../../stores/book';

const book = useBook();
</script>

<template>
  <div v-if="book.kind?.illustrated" class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3" aria-label="Storyboard">
    <RouterLink
      v-for="(c, i) in book.chapters"
      :key="c.id"
      :to="writeRoute(book.id, c.id)"
      class="panel flex flex-col overflow-hidden transition-transform hover:-translate-y-0.5 hover:border-active-line"
    >
      <div
        class="flex aspect-[2/1] items-center justify-center border-b border-dashed border-line bg-wash p-3 text-center text-xs leading-relaxed"
        :class="c.art ? 'text-teal' : 'text-ink-faint'"
      >
        <span class="line-clamp-4">{{ c.art || 'No picture yet' }}</span>
      </div>
      <div class="flex flex-1 flex-col gap-1 p-3">
        <div class="flex items-baseline gap-2">
          <span class="shrink-0 whitespace-nowrap text-2xs uppercase tracking-wider text-ink-faint"
            >{{ book.unit('Chapter') }} {{ i + 1 }}</span
          >
          <span class="min-w-0 truncate text-sm font-medium">{{ c.title || 'Untitled' }}</span>
        </div>
        <p class="line-clamp-3 font-serif text-sm leading-relaxed" :class="c.content.trim() ? 'text-ink' : 'italic text-ink-faint'">
          {{ c.content.trim() || c.summary || 'No words yet.' }}
        </p>
      </div>
    </RouterLink>
  </div>
  <div v-else class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
    <RouterLink
      v-for="(c, i) in book.chapters"
      :key="c.id"
      :to="writeRoute(book.id, c.id)"
      class="flex min-h-44 flex-col rounded-r border border-line-soft bg-card p-4 text-ink shadow-md hover:border-active-line transition-transform hover:-translate-y-0.5"
    >
      <div class="text-2xs uppercase tracking-wider text-ink-faint">{{ book.unit('Chapter') }} {{ i + 1 }}</div>
      <div class="h-serif mt-1 text-lg">{{ c.title || 'Untitled' }}</div>
      <div class="mt-1 line-clamp-4 text-sm leading-relaxed text-ink-dim">{{ c.summary || 'No summary yet.' }}</div>
      <div class="mt-auto pt-2 text-2xs text-ink-faint">{{ nf(book.wordsOf(c)) }} words</div>
    </RouterLink>
  </div>
</template>
