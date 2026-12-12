<script setup lang="ts">
// A chapter's plan (summary and beats) above its prose: edit it by hand, or
// have it read from the text and accept what's proposed. The model is told
// to hit these beats when writing, so they should say what the chapter is.
import { computed, ref, watch } from 'vue';
import type { ChapterPlan } from '../../lib/api';
import type { Chapter } from '../../lib/types';
import { useBook } from '../../stores/book';
import Icon from '../Icon.vue';
import DiffView from './DiffView.vue';

const props = defineProps<{ chapter: Chapter }>();
const book = useBook();

const mode = ref<'view' | 'edit' | 'proposal'>('view');
/** The plan folds to two lines of summary, so the prose starts high. */
const unfolded = ref(false);
const draft = ref({ summary: '', beats: '' });
const proposal = ref<ChapterPlan | null>(null);
// Another chapter opened: drop whatever was open for this one.
watch(
  () => props.chapter.id,
  () => {
    mode.value = 'view';
    proposal.value = null;
  },
);

const readable = computed(() => book.kind?.hasActs && book.wordsOf(props.chapter) > 0);
const drifted = computed(() => book.planDrifted(props.chapter));
const empty = computed(() => !props.chapter.summary && !props.chapter.beats?.length);

function edit(from: { summary: string; beats: string[] } = props.chapter) {
  draft.value = { summary: from.summary ?? '', beats: (from.beats ?? []).join('\n') };
  mode.value = 'edit';
}

function save() {
  book.setPlan(props.chapter, draft.value.summary, draft.value.beats.split('\n'));
  mode.value = 'view';
}

async function read() {
  const p = await book.readPlan(props.chapter);
  if (!p) return;
  proposal.value = p;
  mode.value = 'proposal';
}

function accept() {
  book.setPlan(props.chapter, proposal.value!.summary, proposal.value!.beats);
  proposal.value = null;
  mode.value = 'view';
}

const link = 'inline-flex items-center gap-1.5 hover:text-ink disabled:cursor-default disabled:opacity-100';
</script>

<template>
  <section class="mt-2 font-sans" aria-label="Chapter plan">
    <template v-if="mode === 'edit'">
      <span class="label mt-1">Summary</span>
      <textarea v-model="draft.summary" rows="2" class="field field-grow text-sm" aria-label="Summary" />
      <span class="label mt-2">Beats, one per line</span>
      <textarea v-model="draft.beats" rows="4" class="field field-grow text-xs" aria-label="Beats" />
      <div class="mt-2 flex gap-2">
        <button class="btn btn-primary btn-sm" @click="save">Save plan</button>
        <button class="btn btn-ghost btn-sm" @click="mode = 'view'">Cancel</button>
      </div>
    </template>

    <div v-else-if="mode === 'proposal' && proposal" class="rounded-r border border-active-line bg-card p-3">
      <h3 class="label">Read from the text</h3>
      <DiffView class="text-sm leading-relaxed" :before="chapter.summary ?? ''" :after="proposal.summary" />
      <ul class="mt-2 list-disc pl-4 text-xs text-ink-dim">
        <li v-for="(b, i) in proposal.beats" :key="i">{{ b }}</li>
      </ul>
      <div class="mt-3 flex flex-wrap gap-2">
        <button class="btn btn-primary btn-sm" @click="accept">Use this</button>
        <button class="btn btn-sm" @click="edit(proposal)">Edit it first</button>
        <button class="btn btn-ghost btn-sm" @click="mode = 'view'">Keep mine</button>
      </div>
    </div>

    <template v-else>
      <p v-if="chapter.summary" class="text-sm italic leading-relaxed text-ink-dim" :class="unfolded ? '' : 'line-clamp-2'">
        {{ chapter.summary }}
      </p>
      <ul v-if="unfolded && chapter.beats?.length" class="mt-1 list-disc pl-4 text-xs text-ink-faint">
        <li v-for="(b, i) in chapter.beats" :key="i">{{ b }}</li>
      </ul>
      <p v-if="empty" class="text-sm text-ink-faint">No summary yet.</p>
      <div class="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-ink-faint">
        <span v-if="drifted" class="text-amber">The text has moved on since this summary.</span>
        <button v-if="!empty" :class="link" :aria-expanded="unfolded" @click="unfolded = !unfolded">
          <Icon :name="unfolded ? 'chevron-up' : 'chevron-down'" :size="12" />
          {{ unfolded ? 'Fold the plan' : chapter.beats?.length ? `Show the ${chapter.beats.length} beats` : 'Show it all' }}
        </button>
        <button :class="link" @click="edit()">Edit plan</button>
        <button v-if="readable" :class="link" :disabled="book.planning.running" :aria-busy="book.planning.running" @click="read">
          <template v-if="book.planning.running">
            <span class="spin size-3 border-[1.5px] text-gold" />
            <span class="text-gold">{{ book.planning.label }}</span>
          </template>
          <template v-else><Icon name="refresh" :size="12" /> Update from the text</template>
        </button>
      </div>
    </template>
  </section>
</template>
