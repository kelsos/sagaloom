<script setup lang="ts">
import { computed, ref } from 'vue';
import type { RenamePreview } from '../../lib/api';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import Modal from '../Modal.vue';
import SpinnerButton from '../SpinnerButton.vue';

// Rename a character, place or rule everywhere: see where it's named first
// (each chapter, with a sample), then change it all at once, undoably.
const props = defineProps<{ name: string }>();
const emit = defineEmits<{ close: [] }>();
const app = useApp();
const book = useBook();

const to = ref(props.name);
const preview = ref<RenamePreview | null>(null);
const busy = ref(false);
const changed = computed(() => to.value.trim() && to.value.trim() !== props.name.trim());

async function find() {
  if (!changed.value) return;
  busy.value = true;
  try {
    preview.value = await book.renameEverywhere(props.name, to.value.trim(), false);
  } catch (e) {
    app.fail(e);
  } finally {
    busy.value = false;
  }
}

async function apply() {
  busy.value = true;
  try {
    await book.renameEverywhere(props.name, to.value.trim(), true);
    emit('close');
  } catch (e) {
    app.fail(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <Modal :title="`Rename “${name}” everywhere`" @close="emit('close')">
    <form class="flex gap-2" @submit.prevent="find">
      <input v-model="to" class="field" aria-label="New name" @input="preview = null" />
      <SpinnerButton type="submit" :busy="busy && !preview">Find mentions</SpinnerButton>
    </form>
    <p class="mt-2 text-xs text-ink-faint">
      The whole name and each part of it that changes, as whole words: “{{ name.split(' ')[0] }}’s” changes, other words that start the same
      don't.
    </p>
    <template v-if="preview">
      <p v-if="!preview.total" class="mt-4 text-sm text-ink-faint">“{{ name }}” isn't named anywhere.</p>
      <template v-else>
        <ul class="mt-4 flex flex-col gap-2" aria-label="Mentions">
          <li v-for="c in preview.chapters" :key="c.id" class="text-sm">
            <span class="font-semibold">{{ c.title || 'Untitled' }}</span>
            <span class="text-ink-faint"> · {{ c.count }}</span>
            <span class="mt-0.5 block font-serif text-xs italic text-ink-dim">{{ c.sample }}</span>
          </li>
          <li v-if="preview.elsewhere" class="text-sm text-ink-dim">The bible, outline and notes · {{ preview.elsewhere }}</li>
        </ul>
      </template>
    </template>
    <template #footer>
      <button class="btn btn-ghost" @click="emit('close')">Cancel</button>
      <SpinnerButton v-if="preview?.total" variant="primary" :busy="busy" @click="apply">
        Rename {{ preview.total }} {{ preview.total === 1 ? 'mention' : 'mentions' }}
      </SpinnerButton>
    </template>
  </Modal>
</template>
