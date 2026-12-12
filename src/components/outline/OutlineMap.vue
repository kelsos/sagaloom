<script setup lang="ts">
import { computed } from 'vue';
import { useMapDrag } from '../../composables/useMapDrag';
import { nf } from '../../lib/text';
import { useBook } from '../../stores/book';
import ChapterStatusDot from '../ChapterStatusDot.vue';

const emit = defineEmits<{ open: [id: string] }>();
const book = useBook();

// The map, for books without acts (a book with acts has the board): cards
// start on a grid and can be placed anywhere; a drag stores their position.
const CARD_W = 200;
const CARD_H = 96;
const GAP_X = 46;
const GAP_Y = 42;
const COLS = 3;

const cards = computed(() =>
  book.chapters.map((c, i) => {
    const auto = { x: (i % COLS) * (CARD_W + GAP_X), y: Math.floor(i / COLS) * (CARD_H + GAP_Y) };
    return { c, x: c.x ?? auto.x, y: c.y ?? auto.y };
  }),
);

const drag = useMapDrag(
  () => book.saveOutline(),
  (ch) => emit('open', ch.id),
);
const actColor = computed(() => new Map(book.acts.map((a) => [a.id, a.color])));

const size = computed(() => ({
  w: Math.max(0, ...cards.value.map((k) => k.x + CARD_W)) + 20,
  h: Math.max(0, ...cards.value.map((k) => k.y + CARD_H)) + 20,
}));

/** Wires between consecutive chapters: straight along a row, curved between rows. */
const wires = computed(() =>
  cards.value.slice(0, -1).map((a, i) => {
    const b = cards.value[i + 1]!;
    if (Math.abs(a.y - b.y) < 4 && b.x > a.x) {
      const y = a.y + CARD_H / 2;
      return { d: `M${a.x + CARD_W} ${y} L${b.x - 6} ${y}`, soft: false };
    }
    const [x1, y1, x2, y2] = [a.x + CARD_W / 2, a.y + CARD_H, b.x + CARD_W / 2, b.y];
    return { d: `M${x1} ${y1} C${x1} ${y1 + 34}, ${x2} ${y2 - 34}, ${x2} ${y2 - 4}`, soft: true };
  }),
);
</script>

<template>
  <div class="relative overflow-auto rounded-r border border-line-soft bg-panel p-4" :style="{ height: `${Math.min(size.h + 40, 640)}px` }">
    <div class="relative min-w-full" :style="{ width: `${size.w}px`, height: `${size.h}px` }">
      <svg class="pointer-events-none absolute inset-0" :width="size.w" :height="size.h" :viewBox="`0 0 ${size.w} ${size.h}`">
        <defs>
          <marker id="ah" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="6" markerHeight="6" orient="auto">
            <path d="M0 1l6 3-6 3z" fill="var(--line)" />
          </marker>
        </defs>
        <path
          v-for="(w, i) in wires"
          :key="i"
          :d="w.d"
          fill="none"
          stroke="var(--line)"
          stroke-width="1.5"
          :stroke-dasharray="w.soft ? '4 4' : undefined"
          :marker-end="w.soft ? undefined : 'url(#ah)'"
        />
      </svg>
      <div
        v-for="(k, i) in cards"
        :key="k.c.id"
        class="absolute flex cursor-grab touch-none select-none flex-col rounded-r border border-l-4 border-line border-l-[var(--act)] bg-card p-2.5 shadow-md transition-shadow hover:border-active-line"
        :class="drag.dragging.value === k.c.id ? 'z-10 cursor-grabbing shadow-xl' : ''"
        :style="{
          left: `${k.x}px`,
          top: `${k.y}px`,
          width: `${CARD_W}px`,
          height: `${CARD_H}px`,
          '--act': `var(--${actColor.get(k.c.actId) ?? 'violet'})`,
        }"
        role="button"
        tabindex="0"
        :aria-label="`${i + 1}. ${k.c.title}`"
        @pointerdown="drag.down($event, k.c, k)"
        @pointermove="drag.move"
        @pointerup="drag.up"
        @pointercancel="drag.cancel"
        @keydown.enter="emit('open', k.c.id)"
      >
        <ChapterStatusDot v-if="book.statusOf(k.c) !== 'planned'" :status="book.statusOf(k.c)" class="absolute right-2 top-2 size-2" />
        <div class="text-2xs text-ink-faint">{{ i + 1 }}</div>
        <div class="line-clamp-2 text-sm font-medium leading-snug">{{ k.c.title || 'Untitled' }}</div>
        <div v-if="book.castOf(k.c.id).length" class="line-clamp-1 text-2xs text-ink-dim">
          {{
            book
              .castOf(k.c.id)
              .slice(0, 3)
              .map((x) => x.name.split(' ')[0])
              .join(', ')
          }}
        </div>
        <div class="mt-auto text-2xs text-ink-faint">{{ nf(book.wordsOf(k.c)) }} words</div>
      </div>
    </div>
  </div>
</template>
