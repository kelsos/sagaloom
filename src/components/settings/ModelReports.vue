<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { api, type Job, type ModelReport } from '../../lib/api';
import { errorText } from '../../lib/errors';
import { useApp } from '../../stores/app';

// Each installed model tested on what Sagaloom asks of it, so choosing the
// writing and helper models isn't guesswork. Reports are kept on the server.
const app = useApp();
const reports = ref<Record<string, ModelReport>>({});
const running = ref<{ model: string; stage: string; job: Job<unknown> } | null>(null);

onMounted(async () => {
  try {
    reports.value = (await api.modelReports()).reports;
  } catch {
    /* no reports yet, or an older server */
  }
});

async function test(model: string) {
  const job = api.testModel(model, (_, detail) => running.value && (running.value.stage = detail ?? ''));
  running.value = { model, stage: 'Starting…', job };
  try {
    const r = await job.result;
    if (r) reports.value = { ...reports.value, [r.model]: r.report };
  } catch (e) {
    app.toast(errorText(e), 'err');
  } finally {
    running.value = null;
  }
}

const TESTS = [
  ['checking', 'Checking'],
  ['reading', 'Reading'],
  ['writing', 'Writing'],
] as const;

/** What the model is good for, from its report. */
function fit(r: ModelReport) {
  const helper = r.checking.ok && r.reading.ok;
  if (r.writing.ok && helper) return 'Good for writing and as the helper';
  if (r.writing.ok) return 'Good for writing';
  if (helper) return 'Good as the helper';
  return 'Not recommended';
}
</script>

<template>
  <section class="flex flex-col gap-3" aria-label="Model report cards">
    <h4 class="h-sub">Model report cards</h4>
    <p class="text-xs text-ink-faint">
      Three short tests of each model on what Sagaloom asks of it: catching a contradiction, reading a passage for the bible without
      inventing anything, and continuing prose in the right tense. A test takes a minute or so.
    </p>
    <p v-if="!app.models.length" class="text-xs text-ink-faint">No models found. Check the address under Connection and cloud.</p>
    <ul class="flex flex-col divide-y divide-line-soft">
      <li v-for="m in app.models" :key="m.name" class="flex flex-wrap items-center gap-x-3 gap-y-1 py-2">
        <span class="min-w-40 flex-1 font-mono text-xs">{{ m.name }}</span>
        <template v-if="running?.model === m.name">
          <span class="text-xs text-ink-dim">{{ running.stage }}</span>
          <button class="btn btn-ghost btn-sm" @click="running.job.cancel()">Stop</button>
        </template>
        <template v-else-if="reports[m.name]">
          <span class="flex gap-1.5">
            <span
              v-for="[key, label] in TESTS"
              :key="key"
              class="rounded px-1.5 py-0.5 text-2xs"
              :class="reports[m.name]![key].ok ? 'bg-wash text-green' : 'bg-wash text-bad'"
              :title="reports[m.name]![key].note"
              >{{ reports[m.name]![key].ok ? '✓' : '✗' }} {{ label }}</span
            >
          </span>
          <span class="text-xs text-ink-dim">{{ fit(reports[m.name]!) }}</span>
          <span v-if="reports[m.name]!.writing.wordsPerSecond" class="text-2xs text-ink-faint"
            >{{ reports[m.name]!.writing.wordsPerSecond }} words/s</span
          >
        </template>
        <button v-if="running?.model !== m.name" class="btn btn-sm" :disabled="!!running" @click="test(m.name)">
          {{ reports[m.name] ? 'Test again' : 'Test' }}
        </button>
      </li>
    </ul>
  </section>
</template>
