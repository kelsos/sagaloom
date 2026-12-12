<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { useBook } from '../stores/book';
import Icon from './Icon.vue';

// The model jobs running now, wherever they were started: each one's
// title, what it's doing, and a Stop for those that can stop.
const book = useBook();
const open = ref(false);
const onKey = (e: KeyboardEvent) => e.key === 'Escape' && (open.value = false);
onMounted(() => window.addEventListener('keydown', onKey));
onBeforeUnmount(() => window.removeEventListener('keydown', onKey));
</script>

<template>
  <div v-if="book.jobs.length" class="relative">
    <button class="btn btn-ghost btn-sm text-gold" :aria-expanded="open" aria-label="Running jobs" @click="open = !open">
      <span class="spin" /> {{ book.jobs.length }} running
    </button>
    <div v-if="open" class="fixed inset-0 z-40" @click="open = false" />
    <div
      v-if="open"
      class="panel absolute right-0 top-full z-50 mt-1 w-80 max-w-[90vw] p-2 shadow-2xl"
      role="dialog"
      aria-label="Running jobs"
    >
      <h3 class="label mb-2 flex items-center px-1">
        Running now <span class="ml-auto font-normal normal-case tracking-normal">{{ book.jobs.length }}</span>
      </h3>
      <!-- Each job its own card, so two at once read as two. -->
      <ul class="flex flex-col gap-1.5">
        <li
          v-for="j in book.jobs"
          :key="j.title"
          class="flex items-center gap-2.5 rounded-lg border border-line-soft bg-panel-2 px-2.5 py-2"
        >
          <span class="spin shrink-0 text-gold" aria-hidden="true" />
          <div class="min-w-0 flex-1">
            <div class="truncate text-sm font-medium">{{ j.title }}</div>
            <div v-if="j.label" class="truncate text-xs text-ink-faint" :title="j.label">{{ j.label }}</div>
          </div>
          <button v-if="j.stop" class="btn btn-ghost btn-sm -mr-1" :aria-label="`Stop ${j.title}`" @click="j.stop()">
            <Icon name="stop" :size="12" /> Stop
          </button>
        </li>
      </ul>
      <p class="px-1 pt-2 text-2xs text-ink-faint">They carry on while you write. You'll hear when one finishes elsewhere.</p>
    </div>
  </div>
</template>
