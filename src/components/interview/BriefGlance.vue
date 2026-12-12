<script setup lang="ts">
// The story brief at a glance, beside the interview: which parts it
// settles, which the last version changed, and whether answers given since
// are in it yet. The brief itself is on the outline page.
import { computed } from 'vue';
import { useRouter } from 'vue-router';
import { briefSections, changedSections } from '../../lib/brief';
import { useBook } from '../../stores/book';

const book = useBook();
const router = useRouter();

const parts = computed(() => briefSections(book.briefText).sections);
const changed = computed(() => changedSections(book.briefVersions[book.briefAt - 1] ?? '', book.briefText));
const open = () => void router.push({ name: 'outline', params: { id: book.id }, query: { brief: '1' } });
</script>

<template>
  <section aria-label="The brief at a glance">
    <div class="flex items-baseline justify-between">
      <h3 class="label">Story brief</h3>
      <button class="text-2xs text-gold hover:underline" @click="open">{{ book.briefText ? 'Open' : 'Draft it' }}</button>
    </div>
    <p v-if="!book.briefText" class="text-xs text-ink-dim">
      Your answers become the whole story in a few parts, to settle before the outline is built.
    </p>
    <template v-else>
      <ul class="flex flex-col gap-0.5 text-xs">
        <li v-for="p in parts" :key="p.heading" class="flex items-center gap-2">
          <span :class="p.body ? 'text-green' : 'text-ink-faint'" aria-hidden="true">{{ p.body ? '●' : '○' }}</span>
          <span class="flex-1" :class="p.body ? 'text-ink-dim' : 'text-ink-faint'">{{ p.heading }}</span>
          <span v-if="changed.has(p.heading)" class="text-2xs text-gold">changed</span>
          <span class="sr-only">{{ p.body ? 'settled' : 'not settled yet' }}</span>
        </li>
      </ul>
      <p v-if="book.briefBehind" class="mt-2 text-xs text-amber">
        {{ book.briefBehind }} answer{{ book.briefBehind === 1 ? ' isn’t' : 's aren’t' }} in the brief yet.
        <button class="underline" @click="open">Fold {{ book.briefBehind === 1 ? 'it' : 'them' }} in</button>
      </p>
    </template>
  </section>
</template>
