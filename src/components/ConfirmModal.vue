<script setup lang="ts">
// The app's own confirm dialog (see `useApp().confirm`). Escape, the
// backdrop and the close button all mean no.
import { onMounted, ref } from 'vue';
import type { Confirmation } from '../stores/app';
import Modal from './Modal.vue';

const props = defineProps<{ ask: Confirmation }>();
const cancel = ref<HTMLButtonElement>();
// Focus the safe choice, so Enter can't delete by accident.
onMounted(() => cancel.value?.focus());
</script>

<template>
  <Modal :title="ask.title" @close="props.ask.answer(false)">
    <p class="text-sm leading-relaxed text-ink-dim">{{ ask.message }}</p>
    <template #footer>
      <button ref="cancel" class="btn" @click="ask.answer(false)">Cancel</button>
      <button class="btn" :class="ask.danger ? 'border-bad bg-bad text-white hover:bg-bad/85' : 'btn-primary'" @click="ask.answer(true)">
        {{ ask.action }}
      </button>
    </template>
  </Modal>
</template>
