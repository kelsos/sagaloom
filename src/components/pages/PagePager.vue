<script setup lang="ts">
import Icon from '../Icon.vue';
// Page navigation: previous/next, a slider over the whole flow, and ticks
// where each chapter starts.
import { computed } from 'vue';
import { visiblePages, type Mark } from '../../lib/pages';

const props = defineProps<{ pages: number; spread: boolean; marks: Mark[] }>();
const page = defineModel<number>({ required: true });
const emit = defineEmits<{ step: [dir: 1 | -1] }>();

const label = computed(() => {
  const shown = visiblePages(page.value, props.spread).filter((p): p is number => p !== null && p < props.pages);
  return `${shown.map((p) => p + 1).join('–')} / ${props.pages}`;
});
</script>

<template>
  <div class="flex items-center gap-3 border-t border-line-soft bg-panel px-4 py-2 max-md:px-2.5">
    <button class="btn btn-ghost btn-sm text-lg leading-none" :disabled="page <= 0" aria-label="Previous page" @click="emit('step', -1)">
      <Icon name="chevron-left" />
    </button>
    <div class="relative flex flex-1 items-center">
      <input
        v-model.number="page"
        type="range"
        class="w-full accent-[var(--violet)]"
        min="0"
        :max="Math.max(0, pages - 1)"
        aria-label="Page"
      />
      <div v-if="marks.length > 1 && pages > 1" class="pointer-events-none absolute inset-0">
        <button
          v-for="m in marks"
          :key="m.chapterId"
          type="button"
          class="pointer-events-auto absolute top-1/2 -mt-3 -ml-px h-[11px] w-[2px] rounded-sm bg-gold opacity-65 hover:opacity-100"
          :style="{ left: `${(m.page / (pages - 1)) * 100}%` }"
          :title="`${m.title}, page ${m.page + 1}`"
          :aria-label="`Go to ${m.title}`"
          @click="page = m.page"
        />
      </div>
    </div>
    <span class="min-w-[76px] text-right text-xs text-ink-dim tabular-nums" data-testid="page-number">{{ label }}</span>
    <button class="btn btn-ghost btn-sm text-lg leading-none" :disabled="page >= pages - 1" aria-label="Next page" @click="emit('step', 1)">
      <Icon name="chevron-right" />
    </button>
  </div>
</template>
