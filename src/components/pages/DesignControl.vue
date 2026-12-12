<script setup lang="ts">
// One Design panel control, editing one design value.
import { computed } from 'vue';
import CheckField from '../CheckField.vue';
import Dropdown from '../Dropdown.vue';
import SegButtons from '../SegButtons.vue';
import SliderField from '../SliderField.vue';
import type { DropdownOption } from '../Dropdown.vue';
import { useBook } from '../../stores/book';
import { useDesign } from '../../stores/design';
import type { Control } from './controls';

const props = defineProps<{ control: Exclude<Control, { t: 'font-upload' }>; value: unknown }>();
const emit = defineEmits<{ change: [value: unknown] }>();

const model = computed({
  get: () => props.value as never,
  set: (v: unknown) => emit('change', v),
});
const c = computed(() => props.control);

// Typefaces, each named in its own face: the bundled ones first, then those
// that need installing, then the book's own uploads.
const book = useBook();
const design = useDesign();
const faces = computed<DropdownOption<string>[]>(() => [
  ...(design.catalog?.fonts ?? []).map((f) => ({
    value: f.id,
    label: f.label,
    style: `font-family: ${f.stack}`,
    group: f.bundled ? 'Comes with Sagaloom' : 'Uses your computer’s copy',
    note: design.missingFonts.has(f.id) ? 'not installed' : undefined,
  })),
  ...book
    .book!.assets.filter((a) => a.kind === 'font')
    .map((a) => ({ value: `upload:${a.id}`, label: a.name, style: `font-family: 'up-${a.id}', serif`, group: 'Uploaded to this book' })),
]);
const shown = (v: number) => {
  const r = c.value;
  return r.t === 'range' && r.fmt ? r.fmt(v) : `${Math.round(v * 1000) / 1000}${r.t === 'range' ? (r.unit ?? '') : ''}`;
};
</script>

<template>
  <SliderField v-if="c.t === 'range'" v-model="model" :label="c.label" :min="c.min" :max="c.max" :step="c.step" :format="shown" />
  <CheckField v-else-if="c.t === 'check'" v-model="model" :label="c.label" />
  <label v-else class="flex items-center gap-3 text-xs text-ink-dim">
    <span class="w-28 shrink-0">{{ c.label }}</span>
    <Dropdown v-if="c.t === 'font'" v-model="model" :options="faces" size="sm" class="flex-1" :aria-label="c.label" />
    <Dropdown
      v-else-if="c.t === 'select'"
      v-model="model"
      :options="c.options.map(([v, text]) => ({ value: v, label: text }))"
      size="sm"
      class="flex-1"
      :aria-label="c.label"
    />
    <SegButtons v-else-if="c.t === 'seg'" v-model="model" :options="c.options" :label="c.label" class="flex-1" />
    <span v-else-if="c.t === 'glyph'" class="flex flex-1 flex-wrap gap-1" role="radiogroup" :aria-label="c.label">
      <button
        v-for="g in c.glyphs"
        :key="g"
        type="button"
        role="radio"
        :aria-checked="value === g"
        class="h-7 min-w-8 rounded-md border px-1.5 text-sm"
        :class="value === g ? 'chosen' : 'border-line text-ink-dim hover:text-ink'"
        @click="model = g"
      >
        {{ g }}
      </button>
    </span>
    <template v-else-if="c.t === 'color'">
      <input v-model="model" type="color" class="h-7 w-11 cursor-pointer rounded border border-line bg-transparent p-0" />
      <output class="text-2xs text-ink">{{ value }}</output>
    </template>
    <input
      v-else
      v-model.lazy="model"
      type="text"
      class="field min-w-0 flex-1 py-1 text-xs"
      :placeholder="'placeholder' in c ? c.placeholder : ''"
    />
  </label>
</template>
