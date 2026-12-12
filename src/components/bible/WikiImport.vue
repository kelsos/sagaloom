<script setup lang="ts">
import { computed, ref, toRaw } from 'vue';
import type { BibleProposal, WikiResult } from '../../lib/api';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import Icon from '../Icon.vue';
import SpinnerButton from '../SpinnerButton.vue';
import Dropdown from '../Dropdown.vue';
import ProposalCard from './ProposalCard.vue';

// Bring characters, places or rules in from a wiki (a Fandom wiki,
// Wikipedia, any MediaWiki site): search it, read a page (or several, one
// after another), and take what's worth keeping. The infobox comes as it
// stands; the model reads the page's opening and the sections about what
// they're like, and for a character who they are to the people in their
// life. Lines the page shows them saying come too.
const props = defineProps<{ touch: () => void }>();
const app = useApp();
const book = useBook();
const bible = computed(() => book.book!.bible);

const query = ref('');
const kind = ref<'character' | 'location' | 'lore'>('character');
const results = ref<WikiResult[] | null>(null);
const searching = ref(false);
/** Results ticked for reading. */
const picked = ref<string[]>([]);
/** Pages read, waiting for the author. */
const proposals = ref<BibleProposal[]>([]);
const nothing = ref<string[]>([]);
/** Where a batch of reads is: "2 of 3". */
const batch = ref<{ at: number; of: number } | null>(null);
/** The page each card came from, and the pages whose card was added. */
const pageOf = new WeakMap<BibleProposal, string>();
const added = ref<string[]>([]);

async function search() {
  if (!query.value.trim() || !bible.value.wiki?.trim()) return;
  searching.value = true;
  nothing.value = [];
  picked.value = [];
  try {
    results.value = await book.searchWiki(query.value.trim());
  } catch (e) {
    app.fail(e);
  } finally {
    searching.value = false;
  }
}

/**
 * Read pages one after another; stopping one stops the rest. The results
 * stay, hidden while there are cards, so the next page is a click away.
 */
async function read(titles: string[]) {
  nothing.value = [];
  for (const [i, title] of titles.entries()) {
    batch.value = titles.length > 1 ? { at: i + 1, of: titles.length } : null;
    const r = await book.readWiki(title, kind.value);
    if (!r) break;
    if (r.proposal) {
      pageOf.set(r.proposal, title);
      proposals.value.push(r.proposal);
    } else nothing.value.push(r.title);
  }
  batch.value = null;
  picked.value = [];
}

/** `kept` is the card's copy with only what's ticked; `p` is the card itself, to remove. */
function take(p: BibleProposal, kept: BibleProposal) {
  book.acceptProposal(kept);
  app.toast(`Added to “${kept.kind === 'event' ? 'the timeline' : kept.name}”.`, 'ok');
  const title = pageOf.get(toRaw(p));
  if (title && !added.value.includes(title)) added.value.push(title);
  drop(p);
}
const drop = (p: BibleProposal) => (proposals.value = proposals.value.filter((x) => x !== p));
</script>

<template>
  <section class="panel flex flex-col gap-3 p-4" aria-label="From a wiki">
    <div class="flex flex-wrap items-end gap-2">
      <h2 class="label mb-0 mr-auto self-center">From a wiki</h2>
      <label class="w-56"
        ><span class="sr-only">Wiki</span
        ><input
          v-model="bible.wiki"
          class="field py-1 text-sm"
          placeholder="harrypotter.fandom.com"
          aria-label="Wiki"
          @input="props.touch()"
      /></label>
    </div>
    <form class="flex flex-wrap gap-2" @submit.prevent="search">
      <input v-model="query" class="field min-w-40 flex-1 text-sm" placeholder="A name to look up" aria-label="Look up on the wiki" />
      <Dropdown
        v-model="kind"
        :options="[
          { value: 'character', label: 'Character' },
          { value: 'location', label: 'Location' },
          { value: 'lore', label: 'Lore' },
        ]"
        class="w-auto text-sm"
        aria-label="Import as"
      />
      <SpinnerButton type="submit" :busy="searching"> <Icon name="search" :size="14" /> Search </SpinnerButton>
    </form>
    <p v-if="!bible.wiki?.trim()" class="text-xs text-ink-faint">
      Name a wiki to import from: a Fandom wiki, Wikipedia, or any MediaWiki site. Facts come with their source and link, and you pick which
      to keep.
    </p>
    <div v-if="book.wikiReading.running" class="flex items-center gap-2 text-xs text-gold" role="status">
      <span class="spin size-3 shrink-0 border-[1.5px]" />
      <span class="mr-auto">
        <template v-if="batch">{{ batch.at }} of {{ batch.of }}: </template>{{ book.wikiReading.label }} A local model takes a minute or
        two.
      </span>
      <button class="btn btn-ghost btn-sm" @click="book.stop('wikiReading')">Stop</button>
    </div>
    <template v-else-if="results && !proposals.length">
      <ul class="flex flex-col gap-1" aria-label="Wiki results">
        <li v-if="!results.length" class="text-sm text-ink-faint">Nothing found.</li>
        <li v-for="r in results" :key="r.title" class="flex items-start gap-2 rounded-r border border-line-soft bg-panel-2 p-2">
          <input v-model="picked" type="checkbox" :value="r.title" class="mt-1 shrink-0" :aria-label="`Pick ${r.title}`" />
          <div class="min-w-0 flex-1">
            <div class="text-sm">{{ r.title }}<span v-if="added.includes(r.title)" class="ml-2 text-xs text-green">Added</span></div>
            <div v-if="r.snippet" class="line-clamp-2 text-xs text-ink-faint">{{ r.snippet }}</div>
          </div>
          <button class="btn btn-sm shrink-0" :aria-label="`Read ${r.title}`" @click="read([r.title])">Read</button>
        </li>
      </ul>
      <button v-if="picked.length > 1" class="btn btn-sm self-start" @click="read(picked)">Read the {{ picked.length }} picked</button>
    </template>
    <p v-for="n in nothing" :key="n" class="text-sm text-ink-faint">Nothing new about “{{ n }}” on that page.</p>
    <ul v-if="proposals.length" class="flex flex-col gap-2">
      <ProposalCard
        v-for="p in proposals"
        :key="p.kind === 'event' ? p.what : p.name"
        :proposal="p"
        @take="(kept) => take(p, kept)"
        @skip="drop(p)"
      />
    </ul>
  </section>
</template>
