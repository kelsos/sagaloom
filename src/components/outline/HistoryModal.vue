<script setup lang="ts">
// The book's structural history: each rebuild, accepted refine, deleted
// chapter or removed act, newest first, any of which can be restored.
import { onMounted, ref } from 'vue';
import { api, type Snapshot } from '../../lib/api';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import Modal from '../Modal.vue';

const emit = defineEmits<{ close: [] }>();
const app = useApp();
const book = useBook();
const snapshots = ref<Snapshot[] | null>(null);

onMounted(async () => {
  try {
    snapshots.value = (await api.history(book.id)).history;
  } catch (e) {
    app.fail(e);
    emit('close');
  }
});

const when = (at: string) => new Date(at).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });

async function restore(s: Snapshot) {
  const yes = await app.confirm({
    title: 'Restore this outline?',
    message: `The outline goes back to how it was before “${s.label}” (${s.chapters} ${book.units(s.chapters)}). Anything that change removed comes back; prose you've written since is kept. You can undo the restore.`,
    action: 'Restore',
  });
  if (!yes) return;
  emit('close');
  await book.restore(s.id).catch(app.fail);
}
</script>

<template>
  <Modal title="Outline history" @close="emit('close')">
    <p class="mb-3 text-sm text-ink-dim">
      Kept before each rebuild, refine, deleted {{ book.unit('chapter') }} or removed act. The last ten are kept.
    </p>
    <p v-if="!snapshots" class="text-sm text-ink-faint"><span class="spin" /> Loading…</p>
    <p v-else-if="!snapshots.length" class="text-sm text-ink-faint">Nothing yet. Structural changes will show up here.</p>
    <ul v-else class="flex flex-col divide-y divide-line-soft" aria-label="Snapshots">
      <li v-for="s in snapshots" :key="s.id" class="flex items-center gap-3 py-2.5">
        <div class="min-w-0 flex-1">
          <div class="truncate text-sm">Before: {{ s.label }}</div>
          <div class="text-xs text-ink-faint">{{ when(s.at) }} · {{ s.chapters }} {{ book.units(s.chapters) }}</div>
        </div>
        <button class="btn btn-sm" @click="restore(s)">Restore</button>
      </li>
    </ul>
  </Modal>
</template>
