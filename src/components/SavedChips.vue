<script setup lang="ts">
// Phrases the author keeps using, as chips: click to use, × to forget.
defineProps<{ phrases: string[]; label: string }>();
defineEmits<{ pick: [phrase: string]; forget: [phrase: string] }>();
</script>

<template>
  <div v-if="phrases.length" class="flex flex-wrap gap-1.5" role="group" :aria-label="label">
    <span v-for="p in phrases" :key="p" class="chip inline-flex items-center gap-1 pr-1">
      <button type="button" class="text-left" @click="$emit('pick', p)">{{ p }}</button>
      <button type="button" class="px-0.5 text-ink-faint hover:text-bad" :aria-label="`Forget “${p}”`" @click="$emit('forget', p)">
        ×
      </button>
    </span>
  </div>
</template>
