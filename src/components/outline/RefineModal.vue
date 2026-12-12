<script setup lang="ts">
import Icon from '../Icon.vue';
import { onBeforeUnmount, ref } from 'vue';
import { useTask } from '../../composables/useTask';
import type { Proposal } from '../../lib/api';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import ChipPicker from '../ChipPicker.vue';
import Modal from '../Modal.vue';
import SpinnerButton from '../SpinnerButton.vue';

// The notes, when coming back from the board to change them.
const props = defineProps<{ initialNotes?: string; initialTarget?: string }>();
/** The proposal goes to the board, to be seen where it would land. */
const emit = defineEmits<{ close: []; proposed: [proposal: Proposal, notes: string, target: string] }>();
const app = useApp();
const book = useBook();
const notes = ref(props.initialNotes ?? '');
const target = ref(props.initialTarget ?? '');
const task = useTask();

const CHIPS = [
  'Add two chapters',
  'Cut a chapter',
  'Let the middle breathe',
  'Start the trouble sooner',
  'Bring the climax forward',
  'Give a side character a thread',
  'Raise the stakes each act',
  'Give the ending room',
  'Balance the act lengths',
];

// The refine under way: closing the dialog stops its model call.
let cancel: (() => void) | null = null;
onBeforeUnmount(() => cancel?.());

function run() {
  if (!notes.value.trim()) return app.toast('Say what should change first.', 'err');
  void task.run(async () => {
    const job = await book.refine(notes.value.trim(), parseInt(target.value, 10) || undefined);
    cancel = job.cancel;
    const proposal = await job.result.finally(() => (cancel = null));
    // Nothing back means it was stopped.
    if (proposal) emit('proposed', proposal, notes.value, target.value);
  });
}

function stop() {
  if (cancel) return cancel();
  emit('close');
}
</script>

<template>
  <Modal title="Rework the outline" @close="emit('close')">
    <div>
      <p class="mb-3 text-sm text-ink-dim">
        Critique the whole outline and get a revised one, shown on the board before anything changes. Currently {{ book.chapters.length }}
        {{ book.units(book.chapters.length) }} across {{ book.acts.length }} acts. Written {{ book.unit('chapters') }} are always kept.
      </p>
      <textarea
        v-model="notes"
        class="field min-h-32"
        placeholder="Give act two more room. Let the secret out sooner…"
        aria-label="Structural notes"
        @keydown.ctrl.enter.prevent="run"
        @keydown.meta.enter.prevent="run"
      />
      <ChipPicker v-model="notes" :chips="CHIPS" class="mt-2" />
      <label class="mt-3 flex items-center gap-2 text-sm text-ink-dim">
        Aim for <input v-model="target" type="number" min="1" max="80" class="field w-20 py-1" /> {{ book.unit('chapters') }} (optional)
      </label>
    </div>
    <template #footer>
      <button class="btn" @click="stop">{{ task.running.value ? 'Stop' : 'Cancel' }}</button>
      <SpinnerButton variant="primary" :busy="task.running.value" @click="run"
        >Rework outline <Icon name="next" :size="16"
      /></SpinnerButton>
    </template>
  </Modal>
</template>
