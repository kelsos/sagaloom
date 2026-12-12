<script setup lang="ts">
import { computed } from 'vue';
import { themeOf } from '../stores/app';
import RadioCards from './RadioCards.vue';

// Catppuccin's four flavours (catppuccin.com); choosing one previews it.
const THEMES = [
  { id: 'latte', label: 'Latte', hint: 'Light', swatch: ['#eff1f5', '#8839ef', '#179299'] },
  { id: 'frappe', label: 'Frappé', hint: 'Soft dark, the default', swatch: ['#303446', '#ca9ee6', '#81c8be'] },
  { id: 'macchiato', label: 'Macchiato', hint: 'Deeper dark', swatch: ['#24273a', '#c6a0f6', '#8bd5ca'] },
  { id: 'mocha', label: 'Mocha', hint: 'Darkest', swatch: ['#1e1e2e', '#cba6f7', '#94e2d5'] },
];
const stored = defineModel<string>({ required: true });
// An unknown stored theme shows as the default.
const model = computed({ get: () => themeOf(stored.value), set: (v) => (stored.value = v) });
const swatch = (id: string) => THEMES.find((t) => t.id === id)!.swatch;
</script>

<template>
  <RadioCards v-model="model" :options="THEMES" label="Theme" columns="grid-cols-2 sm:grid-cols-4">
    <template #extra="{ option }">
      <span class="mb-2 flex h-6 overflow-hidden rounded">
        <i v-for="c in swatch(option.id)" :key="c" class="flex-1" :style="{ background: c }" />
      </span>
    </template>
  </RadioCards>
</template>
