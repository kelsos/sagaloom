<script setup lang="ts">
import { computed } from 'vue';
import { useBook } from '../stores/book';
import AnswerBox from './interview/AnswerBox.vue';
import BriefGlance from './interview/BriefGlance.vue';
import BiblePeek from './interview/BiblePeek.vue';
import MemorySnapshot from './interview/MemorySnapshot.vue';
import StoryCompass from './interview/StoryCompass.vue';
import SuggestedQuestion from './interview/SuggestedQuestion.vue';
import Transcript from './interview/Transcript.vue';
import PlanError from './PlanError.vue';
import SpinnerButton from './SpinnerButton.vue';

const book = useBook();
const thinking = computed(() => book.interview.running);

async function send(text: string, clear: () => void) {
  if (await book.sendAnswer(text)) clear();
}
</script>

<template>
  <aside class="flex min-h-0 flex-col gap-4 overflow-auto border-l border-line-soft bg-panel p-4">
    <StoryCompass />
    <Transcript :messages="book.plan.messages" />
    <PlanError scope="interview" />
    <AnswerBox v-if="book.pending" :key="book.plan.messages.length" :options="book.plan.messages.at(-1)?.options" @send="send" />
    <SuggestedQuestion
      v-else-if="book.plan.suggested?.question"
      :suggestion="book.plan.suggested"
      :thinking
      @ask="book.askThis()"
      @skip="book.askNext()"
    />
    <SpinnerButton v-else variant="primary" :busy="thinking" busy-label="Thinking…" @click="book.askNext()">
      {{ book.plan.messages.length ? 'Next question' : 'Begin the interview' }}
    </SpinnerButton>
    <BriefGlance />
    <MemorySnapshot />
    <BiblePeek />
  </aside>
</template>
