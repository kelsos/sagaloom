<script setup lang="ts">
import Icon from '../Icon.vue';
import { onMounted, ref } from 'vue';
import ChipPicker from '../ChipPicker.vue';
import Modal from '../Modal.vue';
import SavedChips from '../SavedChips.vue';
import { useSavedPhrases } from '../../composables/useSavedPhrases';
import { appendLine } from '../../lib/text';

// Editorial notes on a passage, on the last revision of it ("again"), or
// on a suggestion to fix what's wrong and keep the rest ("fix").
// `initial` starts the notes off, as when revising from a reader's note.
const props = defineProps<{ excerpt: string; again: boolean; fix?: boolean; initial?: string }>();
const emit = defineEmits<{ run: [notes: string]; close: [] }>();
const notes = ref(props.initial ?? '');
const el = ref<HTMLTextAreaElement>();
const mine = useSavedPhrases('notes', 8);
onMounted(() => el.value?.focus());

const CHIPS = [
  'Trim by a third',
  'Higher stakes',
  'Let them talk',
  'Closer to the narrator',
  'Stay in the scene',
  'Take it slower',
  'Grimmer',
  'Plainer sentences',
  'What can they see and hear?',
  'Less explaining',
];
const run = () => notes.value.trim() && emit('run', notes.value.trim());
</script>

<template>
  <Modal :title="fix ? 'What needs fixing?' : again ? 'What’s still not right?' : 'Notes for this passage'" @close="emit('close')">
    <blockquote
      class="mb-3 max-h-40 overflow-auto rounded-r border-l-2 border-gold bg-panel-2 p-3 font-serif text-sm leading-relaxed text-ink-dim"
    >
      {{ excerpt }}
    </blockquote>
    <textarea
      ref="el"
      v-model="notes"
      class="field min-h-28"
      :placeholder="
        fix
          ? 'Laurie isn’t here yet, he arrives in chapter 4. Everything else stays as it is. (Ctrl+Enter)'
          : 'Cut the exposition, make her anger cold not loud, end on the door closing… (Ctrl+Enter)'
      "
      aria-label="Your notes"
      @keydown.ctrl.enter.prevent="run"
      @keydown.meta.enter.prevent="run"
    />
    <SavedChips
      :phrases="mine.offered.value"
      label="Notes you use"
      class="mt-2"
      @pick="(p) => (notes = appendLine(notes, p))"
      @forget="mine.forget"
    />
    <!-- Style chips rework a passage; a fix names a mistake. -->
    <ChipPicker v-if="!fix" v-model="notes" :chips="CHIPS.filter((c) => !mine.offered.value.includes(c))" class="mt-2" />
    <template #footer>
      <button class="btn" @click="emit('close')">Cancel</button>
      <button class="btn btn-primary" :disabled="!notes.trim()" @click="run">
        {{ fix ? 'Fix it' : again ? 'Revise again' : 'Revise this passage' }} <Icon name="next" :size="16" />
      </button>
    </template>
  </Modal>
</template>
