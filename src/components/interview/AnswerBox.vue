<script setup lang="ts">
import { onMounted, ref } from 'vue';

// The author's answer to the pending question. Ctrl/Cmd+Enter sends. An
// offered answer fills the box to send as it is or to change first.
defineProps<{ options?: string[] }>();
const emit = defineEmits<{ send: [text: string, clear: () => void] }>();
const answer = ref('');
const el = ref<HTMLTextAreaElement>();
onMounted(() => el.value?.focus());

// The parent clears the box only once the answer has been saved.
const send = () => answer.value.trim() && emit('send', answer.value, () => (answer.value = ''));
const take = (o: string) => {
  answer.value = o;
  el.value?.focus();
};
const leaveIt = () => emit('send', 'You decide.', () => (answer.value = ''));
</script>

<template>
  <div class="flex flex-col gap-2">
    <div v-if="options?.length" class="flex flex-wrap gap-1.5" role="group" aria-label="Answers to pick from">
      <button
        v-for="o in options"
        :key="o"
        class="chip text-left"
        :class="{ chosen: answer === o }"
        :aria-pressed="answer === o"
        @click="take(o)"
      >
        {{ o }}
      </button>
      <button class="chip" title="Let the plan choose, and carry on" @click="leaveIt">You decide</button>
    </div>
    <textarea
      ref="el"
      v-model="answer"
      class="field min-h-24 resize-y text-sm"
      :placeholder="
        options?.length ? 'Pick one above, change it, or write your own… (Ctrl+Enter to send)' : 'Your answer… (Ctrl+Enter to send)'
      "
      aria-label="Your answer"
      @keydown.ctrl.enter.prevent="send"
      @keydown.meta.enter.prevent="send"
    />
    <button class="btn btn-primary self-end" :disabled="!answer.trim()" @click="send">Send answer</button>
  </div>
</template>
