<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import type { Milestone } from '../../lib/api';
import { nf } from '../../lib/text';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import Modal from '../Modal.vue';

// The book marked as it was at points the author names ("First draft
// done"), and what has changed since one: words by chapter, chapters
// added and cut.
const emit = defineEmits<{ close: [] }>();
const app = useApp();
const book = useBook();
const list = ref<Milestone[] | null>(null);
const picked = ref<Milestone | null>(null);
const name = ref('');

onMounted(async () => {
  try {
    list.value = await book.listMilestones();
    picked.value = list.value.at(-1) ?? null;
  } catch (e) {
    app.fail(e);
    emit('close');
  }
});

async function mark() {
  if (!name.value.trim()) return;
  try {
    const m = await book.addMilestone(name.value.trim());
    list.value = [...(list.value ?? []), m];
    name.value = '';
    app.toast(`Marked “${m.name}”.`, 'ok');
  } catch (e) {
    app.fail(e);
  }
}

async function remove(m: Milestone) {
  const yes = await app.confirm({
    title: 'Remove this milestone?',
    message: `“${m.name}” goes; the book doesn't change.`,
    action: 'Remove',
  });
  if (!yes) return;
  await book.removeMilestone(m.id).catch(app.fail);
  list.value = (list.value ?? []).filter((x) => x.id !== m.id);
  if (picked.value?.id === m.id) picked.value = list.value.at(-1) ?? null;
}

/** Each chapter then and now, in today's order, then those cut since. */
const rows = computed(() => {
  const m = picked.value;
  if (!m) return [];
  const before = new Map(m.chapters.map((c) => [c.id, c]));
  const kept = book.chapters.map((c) => ({ id: c.id, title: c.title, was: before.get(c.id)?.words ?? null, is: book.wordsOf(c) }));
  const cut = m.chapters.filter((c) => !book.chapter(c.id)).map((c) => ({ id: c.id, title: c.title, was: c.words, is: null }));
  return [...kept, ...cut];
});
const nowTotal = computed(() => book.chapters.reduce((n, c) => n + book.wordsOf(c), 0));
const sign = (n: number) => (n > 0 ? `+${nf(n)}` : n < 0 ? `−${nf(-n)}` : '±0');
const when = (iso: string) => new Date(iso).toLocaleDateString([], { dateStyle: 'medium' });
</script>

<template>
  <Modal title="Milestones" wide @close="emit('close')">
    <form class="mb-4 flex gap-2" @submit.prevent="mark">
      <input
        v-model="name"
        class="field flex-1 text-sm"
        maxlength="80"
        placeholder="Mark the book as it is now: ‘First draft done’"
        aria-label="Milestone name"
      />
      <button class="btn" type="submit" :disabled="!name.trim()">Mark it</button>
    </form>
    <p v-if="list && !list.length" class="text-sm text-ink-faint">
      No milestones yet. Mark one when you reach a point worth coming back to, and see what changed since.
    </p>
    <div v-else-if="list" class="grid gap-4 md:grid-cols-[13rem_minmax(0,1fr)]">
      <ul class="flex flex-col gap-1" aria-label="Milestones">
        <li v-for="m in [...list].reverse()" :key="m.id" class="flex items-center gap-1">
          <button
            class="min-w-0 flex-1 rounded-lg border px-2.5 py-1.5 text-left text-sm hover:border-active-line"
            :class="picked?.id === m.id ? 'border-active-line bg-card' : 'border-line-soft'"
            @click="picked = m"
          >
            <span class="block truncate">{{ m.name }}</span>
            <span class="block text-xs text-ink-faint">{{ when(m.at) }} · {{ nf(m.words) }} words</span>
          </button>
          <button class="btn btn-ghost btn-sm" :aria-label="`Remove ${m.name}`" @click="remove(m)">×</button>
        </li>
      </ul>
      <div v-if="picked" class="min-w-0" aria-label="Since then">
        <p class="label">Since “{{ picked.name }}”</p>
        <p class="mb-2 text-sm">
          {{ nf(picked.words) }} → {{ nf(nowTotal) }} words
          <span :class="nowTotal >= picked.words ? 'text-green' : 'text-amber'">({{ sign(nowTotal - picked.words) }})</span>
        </p>
        <table class="w-full text-sm">
          <thead>
            <tr class="text-left text-2xs uppercase tracking-wide text-ink-faint">
              <th class="pb-1 pr-2 font-normal">{{ book.unit('Chapter') }}</th>
              <th class="pb-1 pr-2 text-right font-normal">Then</th>
              <th class="pb-1 pr-2 text-right font-normal">Now</th>
              <th class="pb-1 text-right font-normal">Change</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="r in rows" :key="r.id" class="border-t border-line-soft">
              <td class="py-1 pr-2">{{ r.title || 'Untitled' }}</td>
              <td class="py-1 pr-2 text-right text-ink-faint">{{ r.was === null ? 'new' : nf(r.was) }}</td>
              <td class="py-1 pr-2 text-right">{{ r.is === null ? 'cut' : nf(r.is) }}</td>
              <td class="py-1 text-right" :class="r.is === null ? 'text-amber' : 'text-ink-dim'">
                {{ r.is === null ? '' : sign(r.is - (r.was ?? 0)) }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>
  </Modal>
</template>
