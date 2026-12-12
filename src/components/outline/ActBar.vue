<script setup lang="ts">
// The book's acts: name them, colour them, add one, or remove one (its
// chapters join the act before). Each shows how many chapters it holds.
import { ref } from 'vue';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import Icon from '../Icon.vue';

const app = useApp();
const book = useBook();
const ROMAN = ['I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX', 'X'];
const MAX_ACTS = 8;
const picking = ref<string | null>(null);

const count = (actId: string) => book.chapters.filter((c) => c.actId === actId).length;
</script>

<template>
  <section>
    <div class="mb-1.5 flex items-center justify-between">
      <h2 class="label mb-0">Acts</h2>
      <button v-if="book.acts.length < MAX_ACTS" class="btn btn-ghost btn-sm" @click="book.addAct()">
        <Icon name="plus" :size="14" /> Add act
      </button>
    </div>
    <div class="grid grid-cols-2 gap-2 sm:grid-cols-4" role="list" aria-label="Acts">
      <div
        v-for="(a, i) in book.acts"
        :key="a.id"
        role="listitem"
        class="panel group flex flex-col p-2.5"
        :style="{ '--act': `var(--${a.color})` }"
      >
        <div class="flex items-center gap-2 text-2xs uppercase tracking-wider text-ink-faint">
          <span>Act {{ ROMAN[i] ?? i + 1 }}</span>
          <span class="normal-case tracking-normal">· {{ count(a.id) }} {{ book.units(count(a.id)) }}</span>
          <button
            v-if="book.acts.length > 1"
            class="ml-auto opacity-0 transition-opacity group-hover:opacity-100 focus:opacity-100 hover:text-bad"
            :aria-label="`Remove act ${ROMAN[i] ?? i + 1}`"
            @click="book.removeAct(a.id)"
          >
            <Icon name="close" :size="14" />
          </button>
        </div>
        <input
          :value="a.subtitle"
          class="mb-2 w-full rounded bg-transparent text-sm leading-snug outline-none placeholder:text-ink-faint focus:bg-panel-2"
          placeholder="Name this act"
          :aria-label="`Name of act ${ROMAN[i] ?? i + 1}`"
          @change="book.updateAct(a.id, { subtitle: ($event.target as HTMLInputElement).value.trim() })"
        />
        <!-- A fixed-height row for the bar or the swatches, so choosing a
           colour never changes the card's height. -->
        <div class="mt-auto flex h-4 items-center">
          <div v-if="picking === a.id" class="flex gap-1.5" role="radiogroup" :aria-label="`Colour of act ${ROMAN[i] ?? i + 1}`">
            <button
              v-for="c in app.catalog.actColors"
              :key="c"
              role="radio"
              :aria-checked="a.color === c"
              :aria-label="c"
              class="size-3.5 rounded-full ring-offset-2 ring-offset-panel"
              :class="a.color === c ? 'ring-2 ring-ink-dim' : ''"
              :style="{ background: `var(--${c})` }"
              @click="(book.updateAct(a.id, { color: c }), (picking = null))"
            />
          </div>
          <button
            v-else
            class="h-1 w-full rounded-full bg-[var(--act)] transition-transform hover:scale-y-200"
            :aria-label="`Change the colour of act ${ROMAN[i] ?? i + 1}`"
            title="Change colour"
            @click="picking = a.id"
          />
        </div>
      </div>
    </div>
  </section>
</template>
