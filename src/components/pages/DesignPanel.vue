<script setup lang="ts">
// The page designer: which look the book has, then one tab per part of the
// design. Looks holds the presets and the model's design; the other tabs
// hold every setting of design.json.
import { computed, useId } from 'vue';
import { useStoredRef } from '../../composables/useStoredRef';
import { contrastRatio, READABLE } from '../../lib/colour';
import { useDesign } from '../../stores/design';
import SegButtons from '../SegButtons.vue';
import TabBar from '../TabBar.vue';
import DesignControl from './DesignControl.vue';
import ModelDesigner from './ModelDesigner.vue';
import PresetThumb from './PresetThumb.vue';
import { designControls, valueAt, type GroupId, type MarginUnit } from './controls';

const store = useDesign();
const catalog = computed(() => store.catalog!);
const design = computed(() => store.design);

type Tab = 'looks' | GroupId;
const tab = useStoredRef<Tab>('sagaloom.designTab', 'looks');
const panelId = useId();
// Millimetres unless the browser says this is a country that measures in inches.
const unit = useStoredRef<MarginUnit>('sagaloom.marginUnit', /^en-(US|LR)|-MM$/.test(navigator.language) ? 'in' : 'mm');

const groups = computed(() => designControls(catalog.value, unit.value));
const group = computed(() => groups.value.find((g) => g.id === tab.value));
const tabs = computed(() => [['looks', 'Looks'] as const, ...groups.value.map((g) => [g.id, g.short] as const)]);

const custom = computed(() => design.value.preset === 'custom');
const contrast = computed(() => contrastRatio(design.value.paper.tint, design.value.paper.ink));
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col">
    <div class="flex items-center gap-2 px-4 py-2.5 text-xs" role="status">
      <span class="min-w-0 flex-1 truncate text-ink-dim">
        <template v-if="!custom">Look: <b class="text-ink">{{ store.origin?.label ?? 'Custom' }}</b></template>
        <template v-else-if="store.origin">Custom, based on <b class="text-ink">{{ store.origin.label }}</b></template>
        <template v-else>Custom look</template>
      </span>
      <button v-if="custom && store.origin" type="button" class="btn btn-ghost btn-sm" @click="store.applyPreset(store.origin.id)">
        Back to {{ store.origin.label }}
      </button>
    </div>
    <TabBar v-model="tab" :tabs="tabs" label="Design" :panel="panelId" dense class="px-3" />

    <div :id="panelId" role="tabpanel" class="min-h-0 flex-1 overflow-y-auto px-4 pb-6 pt-3">
      <div v-if="tab === 'looks'" class="flex flex-col gap-4">
        <div class="grid grid-cols-2 gap-2">
          <button
            v-for="p in catalog.presets"
            :key="p.id"
            type="button"
            class="flex flex-col items-center gap-2 rounded-lg border p-2.5 text-left"
            :class="design.preset === p.id ? 'border-gold bg-wash' : 'border-line-soft hover:border-line'"
            :aria-pressed="design.preset === p.id"
            @click="store.applyPreset(p.id)"
          >
            <span class="grid h-[132px] place-items-center"><PresetThumb :design="p.design" :width="p.design.trim.w > 7 ? 96 : 80" /></span>
            <span class="w-full">
              <b class="block text-xs font-semibold text-ink">{{ p.label }}</b>
              <span class="block text-2xs leading-snug text-ink-dim">{{ p.hint }}</span>
            </span>
          </button>
        </div>
        <ModelDesigner />
      </div>

      <div v-else-if="group" class="flex flex-col gap-2.5">
        <h3 class="label mb-0">{{ group.title }}</h3>
        <SegButtons
          v-if="group.id === 'page'"
          v-model="unit"
          :options="[
            ['in', 'Inches'],
            ['mm', 'Millimetres'],
          ]"
          label="Margins in"
          class="self-end"
        />
        <template v-for="c in group.controls" :key="c.t === 'font-upload' ? c.t : c.path">
          <button v-if="c.t === 'font-upload'" type="button" class="btn btn-ghost btn-sm self-start" @click="store.uploadFont()">
            Upload a font file…
          </button>
          <DesignControl
            v-else-if="!c.when || c.when(design)"
            :control="c"
            :value="valueAt(design, c.path)"
            @change="store.change(c.path, $event)"
          />
        </template>
        <p
          v-if="group.id === 'paper' && contrast < READABLE"
          class="rounded-md border border-bad/40 bg-wash px-2.5 py-2 text-2xs text-ink"
          role="alert"
        >
          The text and paper are close in colour ({{ contrast.toFixed(1) }} to 1). Aim for {{ READABLE }} to 1 or more so it reads
          comfortably.
        </p>
      </div>
    </div>
  </div>
</template>
