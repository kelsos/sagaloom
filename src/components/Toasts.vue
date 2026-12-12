<script setup lang="ts">
import { useApp } from '../stores/app';
const app = useApp();
</script>

<template>
  <div class="pointer-events-none fixed bottom-5 left-1/2 z-50 flex -translate-x-1/2 flex-col items-center gap-2" aria-live="polite">
    <div
      v-for="t in app.toasts"
      :key="t.id"
      class="pointer-events-auto flex max-w-[min(92vw,560px)] items-center gap-3 rounded-lg border bg-card px-4 py-2.5 text-sm shadow-xl"
      :class="t.kind === 'err' ? 'border-bad text-ink' : t.kind === 'ok' ? 'border-green' : 'border-line'"
    >
      <span>{{ t.text }}</span>
      <button v-if="t.action" class="btn btn-sm -my-1 shrink-0" @click="(app.dismiss(t.id), t.action.run())">
        {{ t.action.label }}
      </button>
    </div>
  </div>
</template>
