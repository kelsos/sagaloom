<script setup lang="ts">
import type { Conflict } from '../composables/useConflicts';
import Modal from './Modal.vue';
import DiffView from './write/DiffView.vue';

defineProps<{ conflict: Conflict }>();
</script>

<template>
  <Modal title="Changed somewhere else" :wide="!!conflict.prose" persistent>
    <p class="text-base"><strong>{{ conflict.label }}</strong> was changed in another tab, window or device after you opened it here.</p>
    <template v-if="conflict.prose">
      <p class="mt-1 text-sm text-ink-dim">Struck through is only in the other version; underlined is only in yours.</p>
      <DiffView
        class="mt-3 max-h-[50vh] overflow-auto rounded-md border border-line-soft p-3 font-serif"
        :before="conflict.prose.theirs"
        :after="conflict.prose.mine"
      />
    </template>
    <p v-else class="mt-2 text-sm text-ink-dim">
      Keeping yours replaces the other version. Using the other version drops the changes you made here.
    </p>
    <template #footer>
      <button class="btn" @click="conflict.resolve('theirs')">Use the other version</button>
      <button class="btn btn-primary" @click="conflict.resolve('mine')">Keep mine</button>
    </template>
  </Modal>
</template>
