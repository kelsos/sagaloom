<script setup lang="ts">
import { computed, watch } from 'vue';
import { useApp } from '../../stores/app';
import type { Chapter, WriteAction } from '../../lib/types';
import TabBar from '../TabBar.vue';
import ContextMeter from './ContextMeter.vue';
import SavedChips from '../SavedChips.vue';
import { useSavedPhrases } from '../../composables/useSavedPhrases';
import ContinuityCheck from './ContinuityCheck.vue';
import FirstReader from './FirstReader.vue';
import MarginNotes from './MarginNotes.vue';
import ProseCheck from './ProseCheck.vue';
import WhatIf from './WhatIf.vue';
import VersionsCard from './VersionsCard.vue';
import type { PetPhrase, ProseKind, ProseMark } from '../../lib/prose';
import { ACTION_LABELS, type Outcome, type Suggestion } from '../../composables/useAiWriter';

// Writing from the end of the text (or the caret), what this session's
// suggestions came to, the chapter's notes, and the read-throughs. What to
// do with a passage is on the page, over the selection.
const props = defineProps<{
  selectedWords: number;
  suggestion: Suggestion | null;
  /** This chapter's suggestions this session, newest first. */
  history: Outcome[];
  chapter: Chapter;
  noteDraft?: { start: number; end: number; text: string } | null;
  /** Three versions of a passage, offered. */
  versions?: { original: string; list: string[] } | null;
  /** How many of each prose mark the chapter has, and the book's pet phrases. */
  prose: {
    counts: Record<ProseKind, number>;
    phrases: PetPhrase[];
    slips: { from: string; to: string; count: number }[];
    /** The marks turned on, in order. */
    marks: ProseMark[];
  };
}>();
const instruction = defineModel<string>('instruction', { required: true });
const directions = useSavedPhrases('directions', 5);
const emit = defineEmits<{
  run: [action: WriteAction];
  /** Show where the open suggestion goes in the text. */
  locate: [];
  /** Select a kept suggestion's text in the chapter. */
  find: [text: string];
  close: [];
  show: [start: number, end: number];
  noteDone: [];
  useVersion: [text: string];
  dropVersions: [];
  reviseFrom: [start: number, end: number, notes: string];
}>();

// Writing, the chapter's notes, and the read-throughs each get a tab. The
// panels stay mounted, so a finished check is still there to come back to,
// and the open tab is remembered.
const TABS = [
  ['write', 'Write'],
  ['notes', 'Notes'],
  ['check', 'Check'],
] as const;
const app = useApp();
const tab = computed({ get: () => app.writingTab, set: (v) => (app.writingTab = v) });
// Whatever was just asked for is where the panel goes.
watch(
  () => props.suggestion,
  (s) => s && (tab.value = 'write'),
);
watch(
  () => props.versions,
  (v) => v && (tab.value = 'write'),
);
watch(
  () => props.noteDraft,
  (d) => d && (tab.value = 'notes'),
);

/** A suggestion let go, to paste somewhere after all. */
async function copy(text: string) {
  await navigator.clipboard.writeText(text).catch(() => null);
  app.toast('Copied.', 'ok');
}

/** A direction from "What if", written now. */
function writeThis(direction: string) {
  instruction.value = direction;
  emit('run', 'continue');
}
</script>

<template>
  <!-- The sections keep their height and the panel scrolls: squeezed, they'd overlap. -->
  <aside class="flex min-h-0 flex-col gap-3 overflow-auto border-line-soft bg-panel p-4 [&>*]:shrink-0">
    <div class="flex items-center justify-between">
      <h3 class="label mb-0">Write with Sagaloom</h3>
      <button class="btn btn-ghost btn-sm xl:hidden" @click="$emit('close')">Close</button>
    </div>
    <TabBar v-model="tab" :tabs="TABS" label="Writing tools" panel="ai-panel" class="-mx-1" />
    <div v-show="tab === 'write'" id="ai-panel" role="tabpanel" aria-label="Write" class="flex flex-col gap-3 [&>*]:shrink-0">
      <input
        v-model="instruction"
        class="field text-sm"
        placeholder="Optional direction: ‘she lies about the letter’"
        aria-label="Direction"
      />
      <SavedChips
        :phrases="directions.offered.value"
        label="Directions you use"
        @pick="(p) => (instruction = p)"
        @forget="directions.forget"
      />
      <div class="grid grid-cols-2 gap-2">
        <!-- An empty chapter has nothing to continue yet: its first words are a start. -->
        <button class="btn btn-primary" :disabled="suggestion?.streaming" title="Ctrl+Enter" @click="$emit('run', 'continue')">
          {{ props.chapter.content.trim() ? 'Continue' : 'Start' }}
        </button>
        <button class="btn" :disabled="suggestion?.streaming" title="A description, at the caret" @click="$emit('run', 'describe')">
          Describe
        </button>
      </div>
      <ContextMeter :chapter="chapter" />
      <p v-if="suggestion" class="text-xs text-ink-dim">
        <span v-if="suggestion.streaming"><span class="spin" /> Writing in the page…</span>
        <template v-else>The {{ ACTION_LABELS[suggestion.action].toLowerCase() }} is in the page.</template>
        <button class="ml-1 text-gold underline" @click="$emit('locate')">Show it</button>
      </p>
      <p v-else class="text-xs text-ink-faint">
        {{
          selectedWords
            ? 'What to do with the selection is in the page, just above it.'
            : 'Select a passage in the page to rewrite, expand, revise or note it.'
        }}
      </p>
      <VersionsCard
        v-if="versions"
        :original="versions.original"
        :versions="versions.list"
        @use="(t) => $emit('useVersion', t)"
        @close="$emit('dropVersions')"
      />
      <WhatIf :chapter="chapter" :instruction="instruction" @use="(d) => (instruction = d)" @write="writeThis" />
      <section v-if="history.length" aria-label="This session" class="flex flex-col gap-1.5">
        <h4 class="label mb-0">This session</h4>
        <ol class="flex flex-col gap-1">
          <li v-for="h in history" :key="h.at" class="rounded-r border border-line-soft bg-panel-2 px-2.5 py-1.5 text-xs">
            <div class="flex items-center gap-2">
              <span :class="h.kept ? 'text-teal' : 'text-ink-faint'">{{ h.kept ? 'Kept' : 'Let go' }}</span>
              <span class="text-ink-dim">{{ ACTION_LABELS[h.action].split(' ')[0] }}</span>
              <span class="ml-auto text-2xs text-ink-faint">{{
                new Date(h.at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
              }}</span>
            </div>
            <p class="mt-1 line-clamp-2 font-serif text-sm text-ink-dim">{{ h.text }}</p>
            <div class="mt-1 flex gap-3">
              <button v-if="h.kept" class="text-gold hover:underline" @click="$emit('find', h.text)">Find in text</button>
              <button v-else class="text-gold hover:underline" @click="copy(h.text)">Copy</button>
            </div>
          </li>
        </ol>
      </section>
    </div>
    <div v-show="tab === 'notes'" role="tabpanel" aria-label="Notes" class="flex flex-col gap-3 [&>*]:shrink-0">
      <!-- Every list of suggestions can Revise its passage, the suggestion as the notes. -->
      <MarginNotes
        :chapter="chapter"
        :draft="noteDraft ?? null"
        @show="(a, b) => $emit('show', a, b)"
        @revise="(a, b, n) => $emit('reviseFrom', a, b, n)"
        @done="$emit('noteDone')"
      />
    </div>
    <div v-show="tab === 'check'" role="tabpanel" aria-label="Check" class="flex flex-col gap-3 [&>*]:shrink-0">
      <ContinuityCheck :chapter="chapter" @show="(a, b) => $emit('show', a, b)" @revise="(a, b, n) => $emit('reviseFrom', a, b, n)" />
      <FirstReader :chapter="chapter" @show="(a, b) => $emit('show', a, b)" @revise="(a, b, n) => $emit('reviseFrom', a, b, n)" />
      <ProseCheck
        :chapter="chapter"
        :counts="prose.counts"
        :phrases="prose.phrases"
        :slips="prose.slips"
        :marks="prose.marks"
        @revise="(a, b, n) => $emit('reviseFrom', a, b, n)"
        @show="(a, b) => $emit('show', a, b)"
      />
    </div>
  </aside>
</template>
