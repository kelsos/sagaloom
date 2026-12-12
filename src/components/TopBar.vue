<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useRoute } from 'vue-router';
import { useAutosave } from '../composables/useAutosave';
import { useApp } from '../stores/app';
import { useBook } from '../stores/book';
import BookSwitcher from './BookSwitcher.vue';
import HealthDot from './HealthDot.vue';
import Icon from './Icon.vue';
import ProgressStrip from './ProgressStrip.vue';
import JobTray from './JobTray.vue';
import ModelSelect from './ModelSelect.vue';

const app = useApp();
const book = useBook();
const route = useRoute();

const title = ref('');
watch(
  () => book.book?.meta.title,
  (t) => (title.value = t ?? ''),
  { immediate: true },
);
const titleSave = useAutosave(
  async (t: string) => {
    await book.patchMeta({ title: t });
    await app.loadBooks();
  },
  700,
  app.fail,
);

const model = computed({ get: () => app.model, set: (v) => app.setModel(v) });
</script>

<template>
  <header class="flex min-w-0 items-center gap-3 border-b border-line-soft bg-panel px-4">
    <button
      v-if="book.book"
      class="btn btn-ghost btn-sm px-1.5"
      :aria-label="`Show or hide the ${book.unit('chapters')}`"
      :title="`Show or hide the ${book.unit('chapters')}`"
      @click="app.togglePanel('sidebar')"
    >
      <Icon name="panel-left" />
    </button>
    <BookSwitcher v-if="book.book" class="max-sm:hidden" />
    <input
      v-if="book.book"
      v-model="title"
      class="h-serif min-w-0 flex-1 truncate bg-transparent text-lg outline-none placeholder:text-ink-faint"
      placeholder="Untitled"
      aria-label="Book title"
      @input="titleSave.schedule(title)"
    />
    <div v-else class="h-ui flex-1 text-lg text-gold">Sagaloom</div>
    <ProgressStrip v-if="book.book" class="max-md:hidden" />

    <button
      v-if="book.book && route.name === 'outline'"
      class="btn btn-ghost btn-sm px-1.5"
      aria-label="Show or hide the interview"
      title="Show or hide the interview"
      @click="app.togglePanel('context')"
    >
      <Icon name="panel-right" />
    </button>
    <JobTray />
    <HealthDot />
    <ModelSelect v-model="model" class="w-auto max-w-[min(16rem,38vw)] py-1.5 text-sm" aria-label="Model" />
  </header>
</template>
