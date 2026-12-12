<script setup lang="ts">
import { computed, nextTick, ref, watch, watchEffect } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import Icon from '../components/Icon.vue';
import BibleEntryList from '../components/bible/BibleEntryList.vue';
import BibleFromChapter from '../components/bible/BibleFromChapter.vue';
import RelationshipMap from '../components/bible/RelationshipMap.vue';
import NameIdeas from '../components/bible/NameIdeas.vue';
import CharacterChat from '../components/bible/CharacterChat.vue';
import WikiImport from '../components/bible/WikiImport.vue';
import TimelineList from '../components/bible/TimelineList.vue';
import VoiceLearner from '../components/bible/VoiceLearner.vue';
import SpinnerButton from '../components/SpinnerButton.vue';
import TabBar from '../components/TabBar.vue';
import { normalize, splitList } from '../lib/bible';
import type { Bible } from '../lib/types';
import { useBook } from '../stores/book';

// Edits go straight into the book and save themselves, a field at a time,
// so a fold writing the running summary never clashes with them.
const book = useBook();
const bible = computed(() => book.book!.bible);
// A bible from an older book (or synced from elsewhere) may lack lists.
watchEffect(() => normalize(bible.value));

const touch = (...keys: (keyof Bible)[]) => book.touchBible(...keys);

// Rework a character in the chat, brought into view; fleshing them out
// sends the first request straight away.
const chats = ref<InstanceType<typeof CharacterChat>>();
const FLESH = {
  character:
    'Flesh them out: fill in what their entry leaves empty (look, voice, lines, arc, relationships) and deepen the rest, keeping everything the entry and the manuscript already say.',
  location:
    'Flesh it out: fill in what its entry leaves out (what sort of place it is, how it looks, sounds and smells, the details a scene could use, who it matters to) and deepen the rest, keeping everything the entry and the manuscript already say.',
};
function rework(name: string, flesh?: boolean, kind: 'character' | 'location' = 'character') {
  tab.value = 'entries';
  chats.value?.start(name, flesh ? FLESH[kind] : undefined, kind);
  void nextTick(() => document.querySelector('[aria-label="Character chat"]')?.scrollIntoView({ behavior: 'smooth', block: 'start' }));
}
const route = useRoute();
const router = useRouter();

// The entries come first; the rest of the bible sits behind tabs. The tab is
// in the address, so a link can open the wiki import or the summary.
const TABS = [
  ['entries', 'Entries'],
  ['relationships', 'Relationships'],
  ['style', 'Style'],
  ['summary', 'Story so far'],
  ['sources', 'Add from…'],
] as const;
type Tab = (typeof TABS)[number][0];
const shownTab = ref<Tab>('entries');
const tab = computed<Tab>({
  get: () => (TABS.some(([v]) => v === route?.query.tab) ? (route.query.tab as Tab) : shownTab.value),
  set: (v) => {
    shownTab.value = v;
    void router?.replace({ query: { ...route?.query, tab: v === 'entries' ? undefined : v } });
  },
});

// The command palette opens an entry by searching for it.
const query = ref(String(route?.query.q ?? ''));
watch(
  () => route?.query.q,
  (q) => {
    if (q === undefined) return;
    query.value = String(q);
    tab.value = 'entries';
  },
);
const fanfic = computed(() => !!bible.value.fandom?.trim());

function setList(key: 'themes' | 'palette', text: string) {
  bible.value[key] = splitList(text);
  touch(key);
}

/** Chapters with a recap, in book order: the story so far is made of these. */
const recapped = computed(() => book.chapters.filter((c) => c.recap != null));

const coverage = computed(() => {
  const { written, folded } = book.memoryCoverage;
  if (!written) return `No ${book.unit('chapters')} have enough text for a recap yet.`;
  return folded >= written
    ? `Up to date: all ${written} written ${book.units(written)} are in here.`
    : `${written - folded} written ${book.units(written - folded)} not in the story so far yet.`;
});
</script>

<template>
  <div class="mx-auto flex max-w-5xl flex-col gap-6 p-5 lg:p-8">
    <div class="flex flex-wrap items-end gap-3">
      <div class="mr-auto">
        <h1 class="h-ui text-2xl">Story bible</h1>
        <p class="text-sm text-ink-dim">Who and what is in your book. Everything written is checked against it.</p>
      </div>
      <span class="text-xs" :class="book.bibleState === 'save failed' ? 'text-bad' : 'text-ink-faint'">{{ book.bibleState }}</span>
    </div>

    <TabBar v-model="tab" :tabs="TABS" label="Bible sections" panel="bible-panel" />
    <CharacterChat ref="chats" />

    <div id="bible-panel" role="tabpanel" class="flex flex-col gap-6" :aria-label="TABS.find(([v]) => v === tab)![1]">
      <div v-show="tab === 'entries'" class="flex flex-col gap-6">
        <label class="relative">
          <Icon name="search" :size="14" class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-ink-faint" />
          <input
            v-model="query"
            type="search"
            class="field pl-8"
            placeholder="Find a character, place, rule or event"
            aria-label="Search the bible"
          />
        </label>

        <div class="grid gap-6 lg:grid-cols-2">
          <BibleEntryList
            v-model="bible.characters"
            label="Characters"
            kind="character"
            :with-look="book.kind?.illustrated"
            :fanfic="fanfic"
            :query="query"
            @touch="touch('characters')"
            @chat="rework"
          />
          <div class="flex flex-col gap-6">
            <BibleEntryList
              v-model="bible.locations"
              label="Locations"
              kind="location"
              :fanfic="fanfic"
              :query="query"
              @touch="touch('locations')"
              @chat="(name, flesh) => rework(name, flesh, 'location')"
            />
            <BibleEntryList
              v-model="bible.lore as never"
              label="Lore and rules"
              kind="lore"
              :fanfic="fanfic"
              :query="query"
              @touch="touch('lore')"
            />
          </div>
        </div>

        <TimelineList
          v-model="bible.timeline!"
          :chapters="book.chapters"
          :unit="book.unit('chapter')"
          :query="query"
          @touch="touch('timeline')"
        />
      </div>

      <div v-show="tab === 'relationships'" class="flex flex-col gap-6">
        <RelationshipMap :characters="bible.characters" />
      </div>

      <div v-show="tab === 'style'" class="flex flex-col gap-6">
        <section class="grid gap-4 lg:grid-cols-2">
          <label
            ><span class="label">Themes (comma separated)</span
            ><input :value="bible.themes.join(', ')" class="field" @change="setList('themes', ($event.target as HTMLInputElement).value)"
          /></label>
          <label
            ><span class="label">Tone</span
            ><input v-model="bible.tone" class="field" placeholder="Wry, wintry, tender under the frost…" @input="touch('tone')"
          /></label>
          <label class="lg:col-span-2"
            ><span class="label">Style guide</span
            ><textarea v-model="bible.styleGuide" rows="3" class="field field-grow" @input="touch('styleGuide')" />
          </label>
          <VoiceLearner
            v-if="!book.kind?.illustrated"
            class="lg:col-span-2"
            :current="bible.styleGuide"
            @use="(g) => ((bible.styleGuide = g), touch('styleGuide'))"
          />
        </section>

        <section v-if="book.kind?.illustrated" class="panel grid gap-4 p-4 lg:grid-cols-2">
          <div class="flex items-center justify-between lg:col-span-2">
            <h2 class="label mb-0">Picture guide</h2>
            <SpinnerButton size="sm" :busy="book.visual.running" @click="book.buildVisualBible()">Art-direct it for me</SpinnerButton>
          </div>
          <label class="lg:col-span-2"
            ><span class="label">Style line (on every picture)</span
            ><input v-model="bible.visualStyle" class="field" @input="touch('visualStyle')"
          /></label>
          <label
            ><span class="label">Palette</span
            ><input
              :value="(bible.palette ?? []).join(', ')"
              class="field"
              @change="setList('palette', ($event.target as HTMLInputElement).value)"
          /></label>
          <label><span class="label">Refrain</span><input v-model="bible.refrain" class="field" @input="touch('refrain')" /></label>
        </section>
      </div>

      <div v-show="tab === 'summary'" class="flex flex-col gap-6">
        <section class="flex flex-col gap-2">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 class="label mb-0">Story so far</h2>
              <p class="text-xs text-ink-faint">{{ coverage }}</p>
            </div>
            <SpinnerButton size="sm" :busy="book.folding.running" :busy-label="book.folding.label" @click="book.foldEverything()">
              <Icon name="refresh" :size="14" /> Update from written {{ book.unit('chapters') }}
            </SpinnerButton>
          </div>
          <template v-if="recapped.length">
            <p class="text-xs text-ink-dim">
              What the model knows of each {{ book.unit('chapter') }} when it writes the ones after it. Change any of them: your wording
              stays until that {{ book.unit('chapter') }} grows and is summarised again.
            </p>
            <ol class="flex flex-col gap-3" aria-label="Story so far">
              <li v-for="ch in recapped" :key="ch.id">
                <label>
                  <span class="label">{{ ch.title || 'Untitled' }}</span>
                  <textarea
                    :value="ch.recap"
                    rows="3"
                    class="field field-grow resize-y font-serif leading-relaxed"
                    :aria-label="`Recap of ${ch.title || 'Untitled'}`"
                    @input="book.setRecap(ch, ($event.target as HTMLTextAreaElement).value)"
                  />
                </label>
              </li>
            </ol>
          </template>
          <textarea
            v-else
            v-model="bible.runningSummary"
            rows="8"
            class="field resize-y font-serif leading-relaxed"
            aria-label="Story so far"
            @input="touch('runningSummary')"
          />
        </section>
      </div>

      <div v-show="tab === 'sources'" class="flex flex-col gap-6">
        <section class="panel grid gap-3 p-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,2fr)]" aria-label="Fan fiction">
          <label
            ><span class="label">Fan fiction of</span
            ><input v-model="bible.fandom" class="field" placeholder="Leave empty for an original story" @input="touch('fandom')"
          /></label>
          <label v-if="fanfic"
            ><span class="label">Where this story departs from canon</span
            ><textarea
              v-model="bible.divergence"
              rows="1"
              class="field field-grow"
              placeholder="As what is true in your story: “Snape is alive and teaches Defence”, “they all work in a coffee shop”"
              @input="touch('divergence')"
            />
          </label>
          <p v-else class="self-end pb-2 text-xs text-ink-faint">
            For fan fiction, name the canon. Sagaloom then uses what the model knows of it, but treats your bible as right wherever they
            differ.
          </p>
        </section>

        <div class="grid gap-6 lg:grid-cols-2">
          <WikiImport :touch="() => touch('wiki')" />
          <BibleFromChapter />
        </div>
        <NameIdeas />
      </div>
    </div>
  </div>
</template>
