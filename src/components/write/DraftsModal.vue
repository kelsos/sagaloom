<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { api, type Draft } from '../../lib/api';
import type { Chapter } from '../../lib/types';
import { nf } from '../../lib/text';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import Modal from '../Modal.vue';
import DiffView from './DiffView.vue';

// A chapter's earlier drafts: kept every so often, before big changes and
// before an AI suggestion goes in. Pick one to see how it differs from the
// text now, and bring it back if it was better.
const props = defineProps<{ chapter: Chapter }>();
const emit = defineEmits<{ close: [] }>();
const app = useApp();
const book = useBook();

const drafts = ref<Draft[] | null>(null);
const open = ref<(Draft & { text: string }) | null>(null);
/** A name for keeping this version by hand: "Before the ending changed". */
const name = ref('');

onMounted(async () => {
  try {
    await book.flushSaves();
    drafts.value = (await api.drafts(book.id, props.chapter.id)).drafts;
  } catch (e) {
    app.fail(e);
    emit('close');
  }
});

async function show(d: Draft) {
  try {
    open.value = await api.draft(book.id, props.chapter.id, d.id);
  } catch (e) {
    app.fail(e);
  }
}

/** Keep the text as it is now, under a name of the author's. */
async function keepNow() {
  try {
    const d = await book.keepDraft(props.chapter, name.value.trim() || 'Kept by hand');
    if (!d) return app.toast('This version is already kept.');
    drafts.value = [d, ...(drafts.value ?? [])];
    name.value = '';
    app.toast('Kept this version.', 'ok');
  } catch (e) {
    app.fail(e);
  }
}

async function bringBack() {
  if (!open.value) return;
  try {
    await book.restoreDraft(props.chapter, open.value.id);
    emit('close');
  } catch (e) {
    app.fail(e);
  }
}

const when = (iso: string) => new Date(iso).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' });
</script>

<template>
  <Modal :title="`Drafts of “${chapter.title || 'Untitled'}”`" wide @close="emit('close')">
    <form class="mb-4 flex gap-2" @submit.prevent="keepNow">
      <input
        v-model="name"
        class="field flex-1 text-sm"
        maxlength="80"
        placeholder="Keep this version as… ‘Before the ending changed’"
        aria-label="Name for this version"
      />
      <button class="btn" type="submit">Keep this version</button>
    </form>
    <p v-if="drafts && !drafts.length" class="text-sm text-ink-faint">
      No drafts yet. One is kept every so often as you write, before big changes, and before an AI suggestion goes in.
    </p>
    <div v-else-if="drafts" class="grid gap-4 md:grid-cols-[14rem_minmax(0,1fr)]">
      <ul class="flex flex-col gap-1" aria-label="Drafts">
        <li v-for="d in drafts" :key="d.id">
          <button
            class="w-full rounded-lg border px-2.5 py-1.5 text-left text-sm hover:border-active-line"
            :class="open?.id === d.id ? 'border-active-line bg-card' : 'border-line-soft'"
            @click="show(d)"
          >
            <span class="block">{{ when(d.at) }}</span>
            <span class="block text-xs text-ink-faint">{{ d.label }} · {{ nf(d.words) }} words</span>
          </button>
        </li>
      </ul>
      <div v-if="open" class="min-w-0" aria-label="Against the text now">
        <p class="label">From this draft to the text now</p>
        <DiffView class="max-h-[60vh] overflow-auto font-serif text-sm leading-relaxed" :before="open.text" :after="chapter.content" />
      </div>
      <p v-else class="self-center text-sm text-ink-faint">Pick a draft to see how it differs from the text now.</p>
    </div>
    <template #footer>
      <button class="btn btn-ghost" @click="emit('close')">Close</button>
      <button v-if="open" class="btn btn-primary" @click="bringBack">Bring this draft back</button>
    </template>
  </Modal>
</template>
