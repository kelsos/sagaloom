<script setup lang="ts">
defineProps<{ label: string; min: number; max: number; step: number; format?: (v: number) => string; hint?: string }>();
const model = defineModel<number>({ required: true });
</script>

<template>
  <label class="block">
    <span class="flex justify-between text-xs text-ink-dim">
      <span>{{ label }}</span><b class="text-ink">{{ format ? format(model) : model }}</b>
    </span>
    <input v-model.number="model" type="range" class="w-full accent-[var(--gold)]" :min="min" :max="max" :step="step" />
    <small v-if="hint" class="text-2xs text-ink-faint">{{ hint }}</small>
  </label>
</template>
