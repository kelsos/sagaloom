<script setup lang="ts">
// A character's arc across the outline: their arc in a line, then where
// they stand by the end of each chapter. Writing a chapter tells the model
// where its characters should stand. "Read from the text" goes through the
// written chapters and fills what's empty; where a step is already set and
// the text reads differently, it's offered beside it.
import { computed, ref, watch } from 'vue';
import type { ArcStep } from '../../lib/api';
import { wc } from '../../lib/text';
import type { BibleEntry } from '../../lib/types';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import Dropdown from '../Dropdown.vue';

const app = useApp();
const book = useBook();
const characters = computed(() => (book.book?.bible.characters ?? []).filter((c) => c.name.trim()));
/** The lead first: the protagonist, then anyone with steps, then the rest. */
const ordered = computed(() => characters.value.toSorted((a, b) => rank(a) - rank(b)));
const rank = (c: BibleEntry) => (c.role === 'protagonist' ? 0 : Object.keys(c.arcSteps ?? {}).length ? 1 : c.role === 'antagonist' ? 2 : 3);
const chosen = ref('');
watch(
  ordered,
  (list) => {
    if (!list.some((c) => c.name === chosen.value)) chosen.value = list[0]?.name ?? '';
  },
  { immediate: true },
);
const who = computed(() => characters.value.find((c) => c.name === chosen.value));

/** Readings that differ from a step already set: character → chapter → step. */
const offered = ref<Record<string, Record<string, ArcStep>>>({});
const progress = ref('');
const stopping = ref(false);

function setArc(value: string) {
  who.value!.arc = value;
  book.touchBible('characters');
}

async function readAll() {
  const written = book.chapters.filter((c) => wc(c.content) > 0);
  if (!written.length) return app.toast(`Write some of a ${book.unit('chapter')} first.`);
  stopping.value = false;
  let filled = 0;
  try {
    for (const [n, ch] of written.entries()) {
      if (stopping.value) break;
      progress.value = `Reading ${n + 1} of ${written.length}…`;
      const steps = await book.readArcs(ch).catch(() => undefined);
      for (const step of steps ?? []) {
        const c = characters.value.find((x) => x.name === step.name);
        if (!c) continue;
        const had = c.arcSteps?.[ch.id]?.trim();
        if (!had) {
          book.setArcStep(c, ch.id, step.stands);
          filled++;
        } else if (had !== step.stands) {
          offered.value = { ...offered.value, [c.name]: { ...offered.value[c.name], [ch.id]: step } };
        }
      }
    }
  } finally {
    progress.value = '';
  }
  app.toast(filled ? `Filled ${filled} step${filled === 1 ? '' : 's'} from the text.` : 'Nothing new to fill in.');
}

function take(chId: string) {
  const step = offered.value[chosen.value]?.[chId];
  if (step && who.value) book.setArcStep(who.value, chId, step.stands);
  drop(chId);
}
function drop(chId: string) {
  const mine = { ...offered.value[chosen.value] };
  delete mine[chId];
  offered.value = { ...offered.value, [chosen.value]: mine };
}
</script>

<template>
  <section class="panel flex flex-col gap-3 p-4" aria-label="Character arcs">
    <div class="flex flex-wrap items-center gap-2">
      <h2 class="label mb-0 mr-auto">Character arcs</h2>
      <Dropdown
        v-if="ordered.length"
        v-model="chosen"
        :options="ordered.map((c) => ({ value: c.name, label: c.name }))"
        class="w-auto text-sm"
        aria-label="Character"
      />
      <template v-if="progress">
        <span class="text-xs text-ink-dim">{{ progress }}</span>
        <button class="btn btn-ghost btn-sm" :disabled="stopping" @click="stopping = true">{{ stopping ? 'Stopping…' : 'Stop' }}</button>
      </template>
      <button v-else-if="ordered.length" class="btn btn-sm" @click="readAll">Read from the text</button>
    </div>
    <p v-if="!ordered.length" class="text-sm text-ink-faint">Add characters to the bible to follow their arcs here.</p>
    <template v-else-if="who">
      <label>
        <span class="mb-1 block text-xs text-ink-dim">{{ who.name }}'s arc</span>
        <input
          :value="who.arc ?? ''"
          class="field py-1 text-sm"
          placeholder="From loyal to the club to free of it"
          :aria-label="`${who.name}'s arc`"
          @input="setArc(($event.target as HTMLInputElement).value)"
        />
      </label>
      <ol class="flex flex-col gap-2">
        <li v-for="(c, n) in book.chapters" :key="c.id" class="grid gap-1 sm:grid-cols-[12rem_1fr] sm:items-start">
          <span class="truncate pt-1.5 text-sm text-ink-dim" :title="c.title"
            ><span class="text-ink-faint">{{ n + 1 }}.</span> {{ c.title || 'Untitled' }}</span
          >
          <div class="flex flex-col gap-1">
            <input
              :value="who.arcSteps?.[c.id] ?? ''"
              class="field py-1 text-sm"
              placeholder="Where they stand by the end of it"
              :aria-label="`${who.name} in ${c.title || 'Untitled'}`"
              @change="book.setArcStep(who, c.id, ($event.target as HTMLInputElement).value)"
            />
            <div v-if="offered[who.name]?.[c.id]" class="flex flex-wrap items-center gap-2 text-xs">
              <span class="text-ink-dim" :title="`“${offered[who.name]![c.id]!.quote}”`"
                >The text reads: {{ offered[who.name]![c.id]!.stands }}</span
              >
              <button class="btn btn-sm" @click="take(c.id)">Use</button>
              <button class="btn btn-ghost btn-sm" @click="drop(c.id)">Keep mine</button>
            </div>
          </div>
        </li>
      </ol>
    </template>
  </section>
</template>
