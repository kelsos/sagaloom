<script setup lang="ts">
// Starting a book: the idea first (what kind, and the premise in a
// sentence or two), the rest optional and folded away. Beside it, the book
// as it's being described, and what happens after Create: the interview,
// the story brief, the outline.
import { computed, reactive } from 'vue';
import { useRouter } from 'vue-router';
import { useTask } from '../../composables/useTask';
import { api } from '../../lib/api';
import type { Kind } from '../../lib/types';
import { bookRoute } from '../../router';
import { useApp } from '../../stores/app';
import Dropdown from '../Dropdown.vue';
import Icon from '../Icon.vue';
import SpinnerButton from '../SpinnerButton.vue';
import KindPicker from './KindPicker.vue';

const app = useApp();
const router = useRouter();
const creating = useTask();
// Left blank, POV, tense and age band take the server's defaults.
const form = reactive({
  kind: 'novel' as Kind,
  title: '',
  author: '',
  genre: '',
  premise: '',
  pov: '',
  tense: '',
  ageBand: '',
  language: '',
});
const POVS = ['First person', 'Third person limited', 'Third person omniscient', 'Second person'];

const kind = computed(() => app.kindInfo(form.kind));
const prose = computed(() => !!kind.value?.hasPovTense);
const age = computed(() => app.catalog.ages.find((a) => a.id === (form.ageBand || 'picture')));
const premise = computed(() => form.premise.trim());
const words = computed(() => (premise.value ? premise.value.split(/\s+/).length : 0));

/** The line under the title on the card: kind, genre or age, voice. */
const facts = computed(() =>
  prose.value
    ? [kind.value?.label, form.genre.trim(), form.pov || 'Third person limited', form.tense || 'Past'].filter(Boolean).join(' · ')
    : [kind.value?.label, age.value?.label.split(' · ')[1], age.value && `about ${age.value.spreads} spreads`].filter(Boolean).join(' · '),
);
/** What happens after Create, as three steps; the first depends on whether there's a premise. */
const next = computed(() => [
  {
    title: 'The interview',
    text: premise.value
      ? 'Its first question arrives on its own, drawn from your premise. One question at a time.'
      : 'Start it when you are ready. Without a premise, it opens by asking what the book is about.',
  },
  { title: 'The story brief', text: 'Your answers become the whole story in a few parts, reworked together until it is right.' },
  {
    title: kind.value?.hasActs ? 'The outline' : 'The spreads',
    text: kind.value?.hasActs
      ? 'Chapters across acts, built from the brief, on a board you can rearrange.'
      : 'A spread per page turn, with its words.',
  },
]);

const create = () =>
  creating.run(async () => {
    const meta = await api.createBook({ ...form, title: form.title.trim() });
    Object.assign(form, { title: '', author: '', genre: '', premise: '' });
    void app.loadBooks();
    // A premise is enough for the first interview question.
    await router.push({ path: bookRoute(meta.id), query: meta.premise ? { interview: '1' } : {} });
  });
</script>

<template>
  <section
    class="grid gap-6 md:grid-cols-[minmax(0,1fr)_17rem]"
    aria-label="Start a new book"
    @keydown.ctrl.enter.prevent="create"
    @keydown.meta.enter.prevent="create"
  >
    <div class="flex min-w-0 flex-col gap-4">
      <KindPicker v-model="form.kind" />

      <label>
        <span class="label">Premise</span>
        <span class="mb-1.5 block text-xs text-ink-faint">
          Who, what they want, and what's in the way. A sentence or two is plenty; the interview finds the rest.
        </span>
        <textarea
          v-model="form.premise"
          class="field min-h-28 resize-y font-serif text-base leading-relaxed"
          :placeholder="
            prose
              ? 'A young writer finds that the plays she writes for her sisters are starting to come true…'
              : 'A rabbit told never to go into Mr. McGregor’s garden goes in anyway, and leaves without his jacket…'
          "
        />
      </label>

      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <label><span class="label">Title</span><input v-model="form.title" class="field" placeholder="Untitled" /></label>
        <label><span class="label">Author</span><input v-model="form.author" class="field" /></label>
      </div>

      <!-- Always shown, and as tall for either kind, so switching kinds moves nothing. -->
      <fieldset class="flex min-w-0 flex-col gap-3 rounded-r border border-line-soft p-3">
        <legend class="px-1 text-sm font-medium">{{ prose ? 'Voice and genre' : 'Reader' }}</legend>
        <!-- Both kinds' fields in one cell, the other one hidden: the cell is as tall as the taller, whichever shows. -->
        <div class="grid grid-cols-[minmax(0,1fr)]">
          <div class="flex min-w-0 flex-col gap-3 [grid-area:1/1]" :class="prose ? '' : 'invisible'" :inert="!prose">
            <label
              ><span class="label">Genre</span><input v-model="form.genre" class="field" placeholder="Literary fantasy, cosy mystery…"
            /></label>
            <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
              <label>
                <span class="label">Point of view</span>
                <Dropdown
                  v-model="form.pov"
                  :options="[
                    { value: '', label: 'Third person limited' },
                    ...POVS.filter((x) => x !== 'Third person limited').map((p) => ({ value: p, label: p })),
                  ]"
                />
              </label>
              <label>
                <span class="label">Tense</span>
                <Dropdown
                  v-model="form.tense"
                  :options="[
                    { value: '', label: 'Past' },
                    { value: 'Present', label: 'Present' },
                  ]"
                />
              </label>
            </div>
          </div>
          <label class="min-w-0 [grid-area:1/1]" :class="prose ? 'invisible' : ''" :inert="prose">
            <span class="label">Age band</span>
            <Dropdown
              v-model="form.ageBand"
              :options="
                app.catalog.ages.map((a) => ({ value: a.id === 'picture' ? '' : a.id, label: `${a.label}, about ${a.spreads} spreads` }))
              "
            />
            <span v-if="age" class="mt-2 block text-xs leading-snug text-ink-dim">
              About {{ age.words }} words a spread, so around {{ age.spreads * age.words }} in all: every turn of the page brings a new
              picture and a sentence or two.
            </span>
          </label>
        </div>
        <label class="max-w-56">
          <span class="label">Language</span>
          <Dropdown
            v-model="form.language"
            :options="app.catalog.languages.map((l) => ({ value: l.code === 'en' ? '' : l.code, label: l.name }))"
          />
        </label>
        <p class="mt-auto text-xs text-ink-faint">Optional, and all of it can change later in Book details.</p>
      </fieldset>

      <div class="flex flex-wrap items-center gap-3">
        <SpinnerButton variant="primary" :busy="creating.running.value" @click="create"
          >Create &amp; start planning <Icon name="next" :size="16"
        /></SpinnerButton>
        <span class="text-xs text-ink-faint">Ctrl+Enter</span>
      </div>
    </div>

    <!-- The book as described so far, and what comes next. -->
    <aside class="flex flex-col gap-4" aria-label="Your new book">
      <div class="book-card" :class="prose ? '' : 'is-picture'" aria-hidden="true">
        <p class="text-2xs uppercase tracking-wider text-ink-faint">{{ facts }}</p>
        <p class="h-serif mt-3 text-xl leading-tight" :class="form.title.trim() ? '' : 'text-ink-faint'">
          {{ form.title.trim() || 'Untitled' }}
        </p>
        <p v-if="form.author.trim()" class="mt-1 text-sm text-ink-dim">{{ form.author.trim() }}</p>
        <p class="mt-4 line-clamp-6 font-serif text-sm leading-relaxed" :class="premise ? 'text-ink-dim' : 'italic text-ink-faint'">
          {{ premise || 'The premise appears here as you write it.' }}
        </p>
        <p v-if="words" class="mt-auto pt-3 text-2xs text-ink-faint">{{ words }} word{{ words === 1 ? '' : 's' }}</p>
      </div>

      <div>
        <h3 class="label">After this</h3>
        <ol class="flex flex-col gap-2.5" aria-label="What happens next">
          <li v-for="(s, i) in next" :key="s.title" class="flex gap-2.5">
            <span
              class="grid size-5 shrink-0 place-items-center rounded-full border text-2xs"
              :class="i === 0 ? 'border-gold text-gold' : 'border-line text-ink-faint'"
              >{{ i + 1 }}</span
            >
            <span class="text-xs leading-snug">
              <b class="block text-ink">{{ s.title }}</b>
              <span class="text-ink-dim">{{ s.text }}</span>
            </span>
          </li>
        </ol>
      </div>
    </aside>
  </section>
</template>

<style scoped>
/* A book seen face on: a spine edge in the accent, a page-like face. */
.book-card {
  display: flex;
  flex-direction: column;
  /* One size whatever is typed or chosen, so nothing beside it moves. */
  height: 16rem;
  overflow: hidden;
  padding: 1rem 1rem 1rem 1.25rem;
  border-radius: 4px 10px 10px 4px;
  border: 1px solid var(--color-line);
  border-left: 6px solid var(--gold);
  background: linear-gradient(160deg, var(--color-panel-2), var(--color-panel));
  box-shadow: 0 10px 24px -14px rgb(0 0 0 / 0.6);
}
/* On a phone the card sits under the form, where its height moves nothing: let it fit its words. */
@media (max-width: 767px) {
  .book-card {
    height: auto;
    min-height: 9rem;
  }
}
.book-card.is-picture {
  border-left-color: var(--teal);
}
</style>
