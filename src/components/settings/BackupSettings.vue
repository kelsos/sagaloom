<script setup lang="ts">
import { ref } from 'vue';
import { api } from '../../lib/api';
import { errorText } from '../../lib/errors';
import type { Settings } from '../../lib/types';
import SliderField from '../SliderField.vue';

// Zipped copies of each changed book in a folder of the author's choosing,
// made by the app once an hour when due. "Back up now" saves these
// settings first, so a folder just typed is used.
const backup = defineModel<Settings['backup']>({ required: true });
const props = defineProps<{ save: () => Promise<unknown> }>();
const busy = ref(false);
const said = ref('');

async function now() {
  busy.value = true;
  said.value = '';
  try {
    await props.save();
    const r = await api.backUp();
    const n = r.written.length;
    said.value = n ? `Backed up ${n} ${n === 1 ? 'book' : 'books'} to ${r.folder}.` : 'Nothing has changed since the last backup.';
  } catch (e) {
    said.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <section class="flex flex-col gap-3" aria-label="Backups">
    <h4 class="h-sub">Backups</h4>
    <label>
      <span class="mb-1 block text-xs text-ink-dim">Folder</span>
      <input v-model.trim="backup.folder" class="field" placeholder="Leave empty for no backups, or a folder like /home/you/Backups" />
    </label>
    <SliderField v-model="backup.keep" label="Backups kept of each book" :min="1" :max="30" :step="1" :format="(v) => String(v)" />
    <SliderField
      v-model="backup.everyHours"
      label="Back up a changed book every"
      :min="1"
      :max="168"
      :step="1"
      :format="(v) => (v % 24 === 0 ? `${v / 24} day${v === 24 ? '' : 's'}` : `${v} hour${v === 1 ? '' : 's'}`)"
    />
    <p class="text-xs text-ink-faint">
      Each backup is a book zip, the same as an export, so Import brings it back. Only books changed since their last backup are copied.
    </p>
    <div class="flex flex-wrap items-center gap-2">
      <button class="btn btn-sm" :disabled="busy || !backup.folder" @click="now"><span v-if="busy" class="spin" /> Back up now</button>
      <span v-if="said" class="text-xs text-ink-dim" aria-live="polite">{{ said }}</span>
    </div>
  </section>
</template>
