<script setup lang="ts">
// The model picker, grouped so it's always obvious which models cost money.
import { computed } from 'vue';
import { modelHint, modelLabel, useApp } from '../stores/app';
import Dropdown, { type DropdownOption } from './Dropdown.vue';

const app = useApp();
const model = defineModel<string>({ required: true });
const props = defineProps<{ allowBlank?: string }>();
const hint = computed(() => modelHint(app.models.find((m) => m.name === model.value)));
const options = computed<DropdownOption[]>(() => [
  ...(props.allowBlank !== undefined
    ? [{ value: '', label: props.allowBlank }]
    : app.models.length
      ? []
      : [{ value: '', label: 'No models' }]),
  ...app.localModels.map((m) => ({ value: m.name, label: modelLabel(m), group: 'On your machine' })),
  ...app.cloudModels.map((m) => ({ value: m.name, label: modelLabel(m), group: 'Cloud · paid by use' })),
]);
</script>

<template>
  <Dropdown :model-value="model" :options="options" :title="hint" @update:model-value="model = $event ?? ''" />
</template>
