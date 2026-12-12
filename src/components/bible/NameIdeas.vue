<script setup lang="ts">
import { computed, ref } from 'vue';
import { clash } from '../../lib/names';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import SpinnerButton from '../SpinnerButton.vue';
import Dropdown from '../Dropdown.vue';

// Names for someone or somewhere new that fit the book's setting, with the
// ones that would be mixed up with a name it has left out (and said why).
// Pick one to add it to the bible.
const app = useApp();
const book = useBook();
const kind = ref<'character' | 'place'>('character');
const what = ref('');
const offered = ref<string[] | null>(null);

const taken = computed(() => {
  const b = book.book!.bible;
  return [...b.characters, ...b.locations].map((e) => e.name).filter((n) => n.trim());
});
const ideas = computed(() => (offered.value ?? []).map((name) => ({ name, clash: clash(name, taken.value) })));
const good = computed(() => ideas.value.filter((i) => !i.clash));
const left = computed(() => ideas.value.filter((i) => i.clash));

async function ask() {
  offered.value = (await book.suggestNames(kind.value, what.value)) ?? offered.value;
}

function add(name: string) {
  const b = book.book!.bible;
  const list = kind.value === 'place' ? 'locations' : 'characters';
  b[list] = [...b[list], { name, description: what.value.trim() }];
  book.touchBible(list);
  app.toast(`Added “${name}” to the bible.`, 'ok');
}
</script>

<template>
  <section class="panel p-4" aria-label="Names">
    <h2 class="label">Need a name?</h2>
    <form class="flex flex-wrap gap-2" @submit.prevent="ask">
      <Dropdown
        v-model="kind"
        :options="[
          { value: 'character', label: 'For someone' },
          { value: 'place', label: 'For a place' },
        ]"
        class="w-auto text-sm"
        aria-label="A name for"
      />
      <input
        v-model="what"
        class="field min-w-40 flex-1 text-sm"
        :placeholder="kind === 'place' ? 'A fishing village on the north coast' : 'The postmaster’s daughter'"
        aria-label="Who or what it's for"
      />
      <SpinnerButton type="submit" :busy="book.naming.running">Suggest names</SpinnerButton>
    </form>
    <template v-if="offered">
      <div v-if="good.length" class="mt-3 flex flex-wrap gap-1.5" role="group" aria-label="Suggested names">
        <button v-for="i in good" :key="i.name" class="chip" :title="`Add ${i.name} to the bible`" @click="add(i.name)">
          {{ i.name }}
        </button>
      </div>
      <p v-else class="mt-3 text-sm text-ink-faint">Every name offered was too close to one you have. Ask again.</p>
      <p v-if="left.length" class="mt-2 text-2xs text-ink-faint">Left out: {{ left.map((i) => `${i.name} (${i.clash})`).join(', ') }}.</p>
    </template>
    <p v-else class="mt-2 text-xs text-ink-faint">
      Names that belong in the book's setting and look and sound unlike the ones it has, so readers never mix them up.
    </p>
  </section>
</template>
