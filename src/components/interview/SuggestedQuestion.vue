<script setup lang="ts">
import { computed } from 'vue';
import type { Suggested } from '../../lib/types';
import { useBook } from '../../stores/book';
import SpinnerButton from '../SpinnerButton.vue';

const props = defineProps<{ suggestion: Suggested; thinking: boolean }>();
defineEmits<{ ask: []; skip: [] }>();
const book = useBook();
const area = computed(() => book.areas.find((a) => a.id === props.suggestion.probing)?.label ?? '');
</script>

<template>
  <div class="rounded-r border border-active-line bg-wash p-3">
    <p v-if="suggestion.readBack" class="mb-2 text-xs leading-relaxed text-ink-dim">{{ suggestion.readBack }}</p>
    <div class="label text-gold">Suggested next{{ area ? ` · ${area}` : '' }}</div>
    <p class="text-sm leading-relaxed">{{ suggestion.question }}</p>
    <div class="mt-2.5 flex gap-2">
      <button class="btn btn-primary btn-sm" @click="$emit('ask')">Ask this</button>
      <SpinnerButton size="sm" :busy="thinking" @click="$emit('skip')">Skip</SpinnerButton>
    </div>
  </div>
</template>
