<script setup lang="ts" generic="T extends string">
// A group of selectable cards: a label, a hint, and optional extra content
// (a swatch) above them.
defineProps<{ options: { id: T; label: string; hint: string }[]; label: string; columns?: string }>();
const model = defineModel<T>({ required: true });
</script>

<template>
  <div class="grid gap-2" :class="columns ?? 'grid-cols-2'" role="radiogroup" :aria-label="label">
    <button
      v-for="o in options"
      :key="o.id"
      type="button"
      role="radio"
      :aria-checked="model === o.id"
      class="rounded-r border p-2.5 text-left"
      :class="model === o.id ? 'border-gold bg-wash' : 'border-line hover:border-active-line'"
      @click="model = o.id"
    >
      <slot name="extra" :option="o" />
      <b class="block text-sm">{{ o.label }}</b>
      <!-- Faint text doesn't hold 4.5:1 on the chosen card's tint; dim does. -->
      <small class="text-2xs leading-snug" :class="model === o.id ? 'text-ink-dim' : 'text-ink-faint'">{{ o.hint }}</small>
    </button>
  </div>
</template>
