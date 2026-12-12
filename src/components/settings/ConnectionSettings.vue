<script setup lang="ts">
import { useApp } from '../../stores/app';

const app = useApp();
const host = defineModel<string>({ required: true });
</script>

<template>
  <section class="flex flex-col gap-3" aria-label="Connection">
    <h4 class="h-sub">Ollama</h4>
    <label>
      <span class="mb-1 block text-xs text-ink-dim">Ollama address</span>
      <input v-model.trim="host" class="field" placeholder="Leave empty for Ollama on this computer" />
    </label>
    <div class="text-xs leading-relaxed text-ink-dim">
      Host <b class="text-ink">{{ app.health?.host }}</b> ·
      <span :class="app.health?.ollama ? 'text-green' : 'text-bad'">{{ app.health?.ollama ? '● connected' : "● can't reach it" }}</span>
      · {{ app.localModels.length }} models
      <div v-if="app.health && !app.health.ollama" class="text-ink-faint">{{ app.health.reason }}</div>
    </div>
    <button class="btn btn-sm self-start" @click="app.refreshModels()">Refresh models</button>
  </section>
</template>
