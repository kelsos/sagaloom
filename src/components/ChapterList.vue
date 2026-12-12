<script setup lang="ts">
import { computed } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useReorder } from '../composables/useReorder';
import { bookRoute, writeRoute } from '../router';
import { nf } from '../lib/text';
import { useApp } from '../stores/app';
import { useBook } from '../stores/book';
import ChapterStatusDot from './ChapterStatusDot.vue';
import Icon from './Icon.vue';

const app = useApp();
const book = useBook();
const route = useRoute();
const router = useRouter();
const reorder = useReorder(
  () => book.chapters.map((c) => c.id),
  (id, to) => book.moveChapter(id, to),
);

/** While reading, a chapter link moves through the book; anywhere else it opens the editor. */
const reading = computed(() => route.name === 'read');
const linkTo = (chId: string) => (reading.value ? `${bookRoute(book.id, 'read')}?ch=${chId}` : writeRoute(book.id, chId));
const isHere = (chId: string) => (reading.value ? route.query.ch === chId : route.name === 'write' && route.params.chapter === chId);

async function add() {
  try {
    const id = await book.addChapter();
    if (id && route.name === 'write') await router.push(writeRoute(book.id, id));
  } catch (e) {
    app.fail(e);
  }
}
</script>

<template>
  <section>
    <div class="mb-2 flex items-center justify-between">
      <h3 class="label mb-0">{{ book.unit('Chapters') }}</h3>
      <button
        class="btn btn-ghost btn-sm px-1.5"
        :title="`Add ${book.unit('chapter')}`"
        :aria-label="`Add ${book.unit('chapter')}`"
        @click="add"
      >
        <Icon name="plus" :size="16" />
      </button>
    </div>
    <RouterLink
      v-for="(c, i) in book.chapters"
      :key="c.id"
      :to="linkTo(c.id)"
      class="row block rounded-lg px-2 py-1.5"
      :class="[isHere(c.id) ? 'here' : '', reorder.marker(c.id)]"
      :aria-current="isHere(c.id) ? 'location' : undefined"
      :data-reorder="c.id"
      title="Drag to reorder, or Alt+↑ / Alt+↓"
      v-bind="reorder.bind(c.id)"
    >
      <div class="flex items-center gap-2 text-sm">
        <ChapterStatusDot :status="book.statusOf(c)" />
        <span class="truncate"><span class="num">{{ i + 1 }}.</span> {{ c.title || 'Untitled' }}</span>
      </div>
      <div class="words pl-3.5 text-2xs text-ink-faint">{{ nf(book.wordsOf(c)) }} words</div>
    </RouterLink>
    <button class="mt-1 inline-flex items-center gap-1.5 px-2 text-xs text-gold hover:underline" @click="add">
      <Icon name="plus" :size="14" /> Add {{ book.unit('chapter') }}
    </button>
  </section>
</template>

<style scoped>
.row {
  position: relative;
  transition: background-color 0.12s;
}
.row:hover {
  background: var(--color-wash);
}
.num {
  color: var(--color-ink-faint);
  font-variant-numeric: tabular-nums;
}
/* The chapter open now: a gold edge, as the rail marks its page, and a firmer fill. */
.row.here {
  background: var(--color-active);
}
.row.here::before {
  content: '';
  position: absolute;
  left: 0;
  top: 0.45rem;
  bottom: 0.45rem;
  width: 2px;
  border-radius: 2px;
  background: var(--gold);
}
.row.here .truncate {
  font-weight: 500;
  color: var(--color-ink);
}
/* Faint text drops under 4.5:1 on the open row's tint. */
.row.here .words {
  color: var(--color-ink-dim);
}
.row.here .num {
  color: var(--gold);
}
</style>
