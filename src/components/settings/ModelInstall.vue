<script setup lang="ts">
import { computed, ref } from 'vue';
import { api } from '../../lib/api';
import { useTask } from '../../composables/useTask';
import { useApp } from '../../stores/app';

// Install models without a terminal: the ones that suit Sagaloom, or any
// other from the Ollama library by name, through Ollama, with the download
// shown as it goes.
const app = useApp();
const task = useTask();
const other = ref('');
const pulling = ref('');

/** Models for an ordinary computer, by the job they suit (checked December 2026). */
type Role = 'writing' | 'helper';
const SUGGESTED: { name: string; size: string; role: Role; why: string }[] = [
  { name: 'gemma4:e4b', size: '6.6 GB', role: 'writing', why: 'The best prose of the small models. Wants about 8 GB of free memory.' },
  { name: 'gemma3:4b', size: '3.3 GB', role: 'writing', why: 'Good prose on a smaller machine.' },
  { name: 'gemma4:12b', size: '8.0 GB', role: 'writing', why: 'Richer prose, with 16 GB of memory or more.' },
  { name: 'qwen3.5:9b', size: '6.6 GB', role: 'writing', why: 'Steady at planning: interviews and outlines come back whole.' },
  { name: 'qwen3.5:4b', size: '3.3 GB', role: 'helper', why: 'Small and careful: a helper for reading and checking.' },
];
const writing = defineModel<string>('writing');
const helper = defineModel<string>('helper');
const inUse = (m: { name: string; role: Role }) => (m.role === 'writing' ? writing.value : helper.value) === m.name;
const use = (m: { name: string; role: Role }) => (m.role === 'writing' ? (writing.value = m.name) : (helper.value = m.name));
const installed = computed(() => new Set(app.models.map((m) => m.name)));
const has = (name: string) => installed.value.has(name) || installed.value.has(`${name}:latest`);

async function install(name: string) {
  const model = name.trim();
  if (!model) return;
  pulling.value = model;
  const r = await task.run(async (setLabel) => {
    const job = api.pullModel(model, (_, detail) => detail && setLabel(detail));
    return job.result;
  }, `Asking Ollama for ${model}…`);
  pulling.value = '';
  if (r) {
    await app.refreshProvider();
    app.toast(`${model} is installed.`, 'ok');
    other.value = '';
  }
}
</script>

<template>
  <section class="flex flex-col gap-3" aria-label="Install models">
    <h4 class="h-sub">Install models</h4>
    <ul class="grid gap-2 md:grid-cols-2">
      <li v-for="m in SUGGESTED" :key="m.name" class="flex items-center gap-3 rounded-r border border-line-soft p-2.5">
        <div class="min-w-0 flex-1">
          <div class="text-sm">{{ m.name }} <span class="text-xs text-ink-faint">· {{ m.size }}</span></div>
          <div class="text-xs text-ink-faint">{{ m.why }}</div>
        </div>
        <template v-if="has(m.name)">
          <span v-if="inUse(m)" class="text-xs text-green">{{ m.role === 'writing' ? 'Writing with it' : 'The helper' }}</span>
          <button v-else class="btn btn-sm" @click="use(m)">{{ m.role === 'writing' ? 'Write with it' : 'Use as helper' }}</button>
        </template>
        <button v-else class="btn btn-sm" :disabled="task.running.value" @click="install(m.name)">Install</button>
      </li>
    </ul>
    <form class="flex gap-2" @submit.prevent="install(other)">
      <input
        v-model="other"
        class="field flex-1 text-sm"
        placeholder="Another model from ollama.com/library, such as mistral-nemo:12b"
        aria-label="Model to install"
      />
      <button class="btn btn-sm" type="submit" :disabled="!other.trim() || task.running.value">Install</button>
    </form>
    <p v-if="task.running.value" class="text-sm text-gold" role="status">
      <span class="spin" /> {{ task.label.value || `Installing ${pulling}…` }}
    </p>
  </section>
</template>
