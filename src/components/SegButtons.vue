<script setup lang="ts" generic="T extends string | number">
// A row of buttons choosing one value.
defineProps<{ options: readonly (readonly [T, string])[]; label?: string }>();
const model = defineModel<T>({ required: true });
</script>

<template>
  <div class="flex flex-wrap gap-1" role="radiogroup" :aria-label="label">
    <button
      v-for="[value, text] in options"
      :key="String(value)"
      type="button"
      role="radio"
      :aria-checked="model === value"
      class="rounded-md border px-2.5 py-1 text-xs transition-colors"
      :class="model === value ? 'chosen' : 'border-line text-ink-dim hover:text-ink'"
      @click="model = value"
    >
      {{ text }}
    </button>
  </div>
</template>
