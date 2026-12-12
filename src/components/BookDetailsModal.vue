<script setup lang="ts">
// The book's own details after it's started: what it's about and how it's
// told. Changes are saved together, and the interview, brief and prompts
// read them from then on. The kind of book stays as it was started, since
// its structure depends on it.
import { computed, reactive } from 'vue';
import { useTask } from '../composables/useTask';
import { useApp } from '../stores/app';
import { useBook } from '../stores/book';
import Dropdown from './Dropdown.vue';
import Modal from './Modal.vue';
import SpinnerButton from './SpinnerButton.vue';

const emit = defineEmits<{ close: [] }>();
const app = useApp();
const book = useBook();
const saving = useTask();

const meta = book.book!.meta;
const prose = computed(() => !!book.kind?.hasPovTense);
const form = reactive({
  title: meta.title ?? '',
  author: meta.author ?? '',
  premise: meta.premise ?? '',
  genre: meta.genre ?? '',
  pov: meta.pov || 'Third person limited',
  tense: meta.tense || 'Past',
  ageBand: meta.ageBand || 'picture',
  wordTarget: meta.wordTarget ? String(meta.wordTarget) : '',
  language: meta.language ?? '',
});
const POVS = ['First person', 'Third person limited', 'Third person omniscient', 'Second person'];

/** Only what changed is sent. */
const changes = computed(() => {
  const out: Record<string, string | number> = {};
  const set = (k: keyof typeof meta, v: string | number) => {
    if ((meta[k] ?? '') !== v) out[k] = v;
  };
  set('title', form.title.trim());
  set('author', form.author.trim());
  set('premise', form.premise.trim());
  if (prose.value) {
    set('genre', form.genre.trim());
    set('pov', form.pov);
    set('tense', form.tense);
  } else set('ageBand', form.ageBand);
  set('language', form.language);
  const target = Number(form.wordTarget.replace(/[^\d]/g, '')) || 0;
  if ((meta.wordTarget ?? 0) !== target) out.wordTarget = target;
  return out;
});
const dirty = computed(() => Object.keys(changes.value).length > 0);

const save = () =>
  saving.run(async () => {
    await book.patchMeta(changes.value);
    await app.loadBooks();
    app.toast('Book details saved.', 'ok');
    emit('close');
  });
</script>

<template>
  <Modal title="Book details" top @close="emit('close')">
    <form
      class="flex flex-col gap-4"
      aria-label="Book details"
      @submit.prevent="dirty && save()"
      @keydown.ctrl.enter.prevent="dirty && save()"
      @keydown.meta.enter.prevent="dirty && save()"
    >
      <p class="text-xs text-ink-faint">{{ book.kind?.label }}. The interview, the brief and the writing prompts use these from now on.</p>
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <label><span class="label">Title</span><input v-model="form.title" class="field" placeholder="Untitled" /></label>
        <label><span class="label">Author</span><input v-model="form.author" class="field" placeholder="Your name" /></label>
      </div>
      <label>
        <span class="label">Premise</span>
        <textarea v-model="form.premise" class="field min-h-24 resize-y font-serif text-base leading-relaxed" />
      </label>
      <template v-if="prose">
        <label
          ><span class="label">Genre</span><input v-model="form.genre" class="field" placeholder="Literary fantasy, cosy mystery…"
        /></label>
        <div class="grid grid-cols-2 gap-3">
          <label>
            <span class="label">Point of view</span>
            <Dropdown v-model="form.pov" :options="POVS.map((p) => ({ value: p, label: p }))" />
          </label>
          <label>
            <span class="label">Tense</span>
            <Dropdown
              v-model="form.tense"
              :options="[
                { value: 'Past', label: 'Past' },
                { value: 'Present', label: 'Present' },
              ]"
            />
          </label>
        </div>
      </template>
      <label v-else>
        <span class="label">Age band</span>
        <Dropdown
          v-model="form.ageBand"
          :options="app.catalog.ages.map((a) => ({ value: a.id, label: `${a.label}, about ${a.spreads} spreads` }))"
        />
      </label>
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <label>
          <span class="label">Length to aim for</span>
          <input v-model="form.wordTarget" class="field" inputmode="numeric" placeholder="80,000" />
          <span class="mt-1 block text-xs text-ink-faint">In words, for the whole book. Leave it empty for none.</span>
        </label>
        <label>
          <span class="label">Language</span>
          <Dropdown
            v-model="form.language"
            :options="app.catalog.languages.map((l) => ({ value: l.code === 'en' ? '' : l.code, label: l.name }))"
          />
          <span class="mt-1 block text-xs text-ink-faint">The model writes and answers in it.</span>
        </label>
      </div>
      <div class="flex items-center gap-2 border-t border-line-soft pt-4">
        <SpinnerButton type="submit" variant="primary" :busy="saving.running.value" :disabled="!dirty || saving.running.value"
          >Save</SpinnerButton
        >
        <button type="button" class="btn btn-ghost" @click="emit('close')">Cancel</button>
        <span class="ml-auto text-xs text-ink-faint">Ctrl+Enter saves</span>
      </div>
    </form>
  </Modal>
</template>
