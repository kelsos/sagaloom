<script setup lang="ts">
// One-click preset notes that append to a notes box.
import { appendLine } from '../lib/text';

defineProps<{ chips: string[] }>();
const model = defineModel<string>({ required: true });
</script>

<template>
  <div class="flex flex-wrap gap-1.5">
    <button v-for="c in chips" :key="c" type="button" class="chip" @click="model = appendLine(model, c)">{{ c }}</button>
  </div>
</template>
