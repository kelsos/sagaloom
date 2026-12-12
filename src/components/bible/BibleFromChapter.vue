<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { BibleProposal } from '../../lib/api';
import { entryKey } from '../../lib/bible';
import ProposalCard from './ProposalCard.vue';
import { useBook } from '../../stores/book';
import Icon from '../Icon.vue';
import SpinnerButton from '../SpinnerButton.vue';
import Dropdown from '../Dropdown.vue';

// Read a written chapter for what it adds to the bible, and take the
// proposals one at a time. Each new fact shows the sentence it came from and
// can be left out on its own. Nothing changes until one is accepted.
const book = useBook();
const written = computed(() => book.writtenChapters);
const chosen = ref(
  book.chapterId && written.value.some((c) => c.id === book.chapterId) ? book.chapterId : (written.value.at(-1)?.id ?? ''),
);
watch(written, (w) => {
  if (!w.some((c) => c.id === chosen.value)) chosen.value = w.at(-1)?.id ?? '';
});

const proposals = ref<BibleProposal[] | null>(null);
const from = ref('');
/** The cards: "Accept all" takes what each has ticked. */
const cards = ref<InstanceType<typeof ProposalCard>[]>([]);

async function read() {
  const ch = book.chapter(chosen.value);
  if (!ch) return;
  const p = await book.readBibleUpdates(ch);
  if (!p) return;
  proposals.value = p;
  from.value = ch.title || 'Untitled';
}

function take(p: BibleProposal, kept: BibleProposal) {
  if (kept.kind === 'event' || kept.kind === 'thread' || kept.facts.length) book.acceptProposal(kept);
  drop(p);
}
function drop(p: BibleProposal) {
  proposals.value = proposals.value!.filter((x) => x !== p);
}
function takeAll() {
  // Each take removes its card, so go through a copy.
  for (const card of cards.value.slice()) card.take();
}
</script>

<template>
  <section class="panel flex flex-col gap-3 p-4" aria-label="Update from a chapter">
    <div class="flex flex-wrap items-center gap-2">
      <h2 class="label mb-0 mr-auto">Update from a {{ book.unit('chapter') }}</h2>
      <template v-if="written.length">
        <Dropdown
          v-model="chosen"
          :options="written.map((c) => ({ value: c.id, label: c.title || 'Untitled' }))"
          class="w-auto text-sm"
          :aria-label="`${book.unit('chapter')} to read`"
        />
        <SpinnerButton size="sm" :busy="book.bibleReading.running" :busy-label="book.bibleReading.label" @click="read">
          <Icon name="refresh" :size="14" /> Read it
        </SpinnerButton>
        <button v-if="book.bibleReading.running" class="btn btn-ghost btn-sm" @click="book.stop('bibleReading')">Stop</button>
      </template>
      <span v-else class="text-xs text-ink-faint">Write a {{ book.unit('chapter') }} first.</span>
    </div>
    <p v-if="!proposals" class="text-xs text-ink-faint">
      Sagaloom reads the text for new people, places and rules, new facts about the ones you have, and events to remember. You choose what
      goes in.
    </p>
    <template v-else>
      <div class="flex items-center gap-2 text-xs text-ink-faint">
        <span class="mr-auto">
          {{ proposals.length ? `From “${from}”: ${proposals.length} to review.` : `Nothing left to review from “${from}”.` }}
        </span>
        <button v-if="proposals.length > 1" class="btn btn-sm" @click="takeAll">Accept all</button>
        <button class="btn btn-ghost btn-sm" @click="proposals = null">Close</button>
      </div>
      <ul class="flex flex-col gap-2">
        <ProposalCard v-for="p in proposals" :key="entryKey(p)" ref="cards" :proposal="p" @take="(kept) => take(p, kept)" @skip="drop(p)" />
      </ul>
    </template>
  </section>
</template>
