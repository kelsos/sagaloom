<script setup lang="ts">
import type { Stat } from '../composables/useBookStats';

defineProps<{ stats: Stat[] }>();
// Written out whole, so Tailwind sees each class.
const COLS: Record<number, string> = { 4: 'lg:grid-cols-4', 5: 'lg:grid-cols-5', 6: 'lg:grid-cols-6' };
</script>

<template>
  <!-- One row on a wide screen, whatever the count. -->
  <div class="grid grid-cols-2 gap-2 sm:grid-cols-3" :class="COLS[stats.length] ?? 'lg:grid-cols-4'">
    <div v-for="s in stats" :key="s.label" class="panel p-3">
      <div class="h-ui text-xl tabular-nums">{{ s.value }}</div>
      <div class="text-2xs text-ink-faint">{{ s.label }}</div>
    </div>
  </div>
</template>
