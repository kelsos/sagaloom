<script setup lang="ts">
import { computed, ref } from 'vue';
import { wc } from '../../lib/text';
import { useBook } from '../../stores/book';

// After a manuscript import (or any writing done before the outline), the
// chapters have text but no summary or beats: read them all, one by one.
const book = useBook();

const unread = computed(() => book.chapters.filter((c) => wc(c.content) > 0 && !c.summary?.trim()));
const done = ref(0);
const total = ref(0);
const running = ref(false);
const stopping = ref(false);

async function readAll() {
  const queue = [...unread.value];
  total.value = queue.length;
  done.value = 0;
  running.value = true;
  stopping.value = false;
  try {
    for (const ch of queue) {
      if (stopping.value) break;
      const p = await book.readPlan(ch);
      // An error is already shown; don't press on through the rest.
      if (!p) break;
      book.setPlan(ch, p.summary, p.beats);
      done.value++;
    }
  } finally {
    running.value = false;
  }
}
</script>

<template>
  <div v-if="book.kind?.hasActs && (unread.length || running)" class="panel flex flex-wrap items-center gap-3 p-4">
    <p class="min-w-0 flex-1 text-sm text-ink-dim">
      <template v-if="running">Reading {{ Math.min(done + 1, total) }} of {{ total }}…</template>
      <template v-else>
        {{ unread.length }} {{ book.units(unread.length) }} {{ unread.length === 1 ? 'has' : 'have' }} text but no summary. Read
        {{ unread.length === 1 ? 'it' : 'them' }} to fill in the summary and beats from what's written.
      </template>
    </p>
    <button v-if="running" class="btn btn-sm" :disabled="stopping" @click="stopping = true">
      {{ stopping ? 'Stopping after this one…' : 'Stop' }}
    </button>
    <button v-else class="btn btn-primary btn-sm" @click="readAll">Read {{ unread.length === 1 ? 'it' : `all ${unread.length}` }}</button>
  </div>
</template>
