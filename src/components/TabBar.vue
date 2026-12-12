<script setup lang="ts" generic="T extends string">
// A row of tabs over one panel: the tabs pattern. The arrows move between
// tabs and choose as they go. The page renders the chosen panel under the
// id given as `panel`.
import { useId } from 'vue';

const props = defineProps<{
  tabs: readonly (readonly [T, string])[];
  label: string;
  panel: string;
  /** Smaller tabs, for a narrow side panel. */
  dense?: boolean;
}>();
const model = defineModel<T>({ required: true });
const id = useId();

function onKey(e: KeyboardEvent) {
  const at = props.tabs.findIndex(([v]) => v === model.value);
  const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
  const to =
    e.key === 'Home' ? 0 : e.key === 'End' ? props.tabs.length - 1 : step ? (at + step + props.tabs.length) % props.tabs.length : -1;
  if (to < 0) return;
  e.preventDefault();
  model.value = props.tabs[to]![0];
  (e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('[role="tab"]')[to]?.focus();
}
</script>

<template>
  <div
    class="flex gap-1 overflow-x-auto overflow-y-hidden border-b border-line-soft"
    role="tablist"
    :aria-label="props.label"
    @keydown="onKey"
  >
    <button
      v-for="[value, text] in props.tabs"
      :id="`${id}-${value}`"
      :key="value"
      type="button"
      role="tab"
      :aria-selected="model === value"
      :aria-controls="props.panel"
      :tabindex="model === value ? 0 : -1"
      class="-mb-px whitespace-nowrap border-b-2 transition-colors"
      :class="[
        props.dense ? 'px-1.5 py-1.5 text-xs' : 'px-3 py-2 text-sm',
        model === value ? 'border-gold text-ink' : 'border-transparent text-ink-dim hover:text-ink',
      ]"
      @click="model = value"
    >
      {{ text }}
    </button>
  </div>
</template>
