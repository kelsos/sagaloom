<script setup lang="ts">
import { computed } from 'vue';
import { friendlyError } from '../lib/errors';
import { useApp } from '../stores/app';
import { useBook, type PlanError } from '../stores/book';

const props = defineProps<{ scope: PlanError['scope'] }>();
const app = useApp();
const book = useBook();
const err = computed(() => (book.planError?.scope === props.scope ? book.planError : null));
const f = computed(() => (err.value ? friendlyError(err.value.error) : null));

function retry() {
  const r = err.value?.retry;
  book.planError = null;
  r?.();
}
</script>

<template>
  <div v-if="f" role="alert" class="rounded-lg border border-bad/60 bg-bad/10 p-3 text-sm leading-relaxed">
    {{ f.message }}
    <code v-if="f.command" class="mt-2 block rounded bg-panel-2 px-2 py-1">{{ f.command }}</code>
    <div class="mt-2 flex gap-2">
      <button class="btn btn-sm" @click="retry">Retry</button>
      <button v-if="f.kind !== 'generic'" class="btn btn-sm" @click="app.refreshModels()">Refresh models</button>
    </div>
  </div>
</template>
