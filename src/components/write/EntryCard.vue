<script setup lang="ts">
import { computed } from 'vue';
import { useRouter } from 'vue-router';
import type { BibleEntry } from '../../lib/types';
import { useBook } from '../../stores/book';

// A bible entry shown over the manuscript where its name is hovered.
const props = defineProps<{ entry: BibleEntry; kind: string; x: number; y: number }>();
defineEmits<{ enter: []; leave: [] }>();
const book = useBook();
const router = useRouter();

const about = computed(() => {
  const d = (props.entry.description ?? '').trim();
  return d.length > 280 ? `${d.slice(0, 280).replace(/\s+\S*$/, '')}…` : d;
});
/** Above the name if there's room, else below; never off the right edge. */
const style = computed(() => ({
  left: `${Math.min(props.x, window.innerWidth - 336)}px`,
  ...(props.y > 260 ? { bottom: `${window.innerHeight - props.y + 12}px` } : { top: `${props.y + 24}px` }),
}));
const open = () => router.push({ name: 'bible', params: { id: book.id }, query: { q: props.entry.name } });
</script>

<template>
  <div
    class="panel fixed z-40 w-80 p-3 text-sm shadow-2xl"
    :style="style"
    role="tooltip"
    :aria-label="entry.name"
    @mouseenter="$emit('enter')"
    @mouseleave="$emit('leave')"
  >
    <p class="flex items-baseline gap-2">
      <span class="h-ui text-sm">{{ entry.name }}</span>
      <span class="text-2xs uppercase tracking-wide text-ink-faint">{{ entry.role || kind }}</span>
    </p>
    <p v-if="entry.aliases?.length" class="text-2xs text-ink-faint">Also: {{ entry.aliases.join(', ') }}</p>
    <p v-if="about" class="mt-1.5 text-ink-dim">{{ about }}</p>
    <ul v-if="entry.relationships?.length" class="mt-1.5 text-xs text-ink-dim">
      <li v-for="r in entry.relationships.slice(0, 4)" :key="r.with">{{ r.with }}: {{ r.is }}</li>
    </ul>
    <button class="btn btn-ghost btn-sm mt-2 px-0" @click="open">Open in the bible</button>
  </div>
</template>
