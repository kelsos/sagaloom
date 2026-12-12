<script setup lang="ts">
import { computed } from 'vue';
import { useApp } from '../stores/app';

const app = useApp();
const status = computed(() => {
  const h = app.health;
  if (!h) return { cls: 'bg-ink-faint', text: 'Checking…' };
  if (h.ollama) return { cls: 'bg-green', text: `Ollama connected (${h.host})` };
  if (h.cloud.enabled && h.cloud.ok) return { cls: 'bg-amber', text: `Ollama not running; cloud (${h.cloud.service}) is available` };
  return { cls: 'bg-bad', text: h.reason || `Ollama not reachable at ${h.host}` };
});
</script>

<template>
  <span class="size-2.5 shrink-0 rounded-full" :class="status.cls" :title="status.text" role="img" :aria-label="status.text" />
</template>
