<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue';
import { api } from '../../lib/api';
import { couldNot } from '../../lib/errors';
import { useApp } from '../../stores/app';
import { EDITED_BY_HAND, useBook } from '../../stores/book';
import Icon from '../Icon.vue';
import DiffView from '../write/DiffView.vue';
import { briefSections, changedSections, withSection, type BriefHeading } from '../../lib/brief';

// The whole story as a brief, settled before the outline is built: drafted
// from the interview, then reworked in a chat ("make the ending darker",
// "drop the romance"), each reply a new version. Building the structure
// tells the model this is the agreed story. Kept in the plan with the
// interview.
//
// It reads as a document, a part per heading: the parts a new version
// changed are marked, each can be reworked or edited on its own, and
// interview answers it hasn't taken in yet can be folded in.
const app = useApp();
const book = useBook();

const input = ref('');
const streaming = ref(false);
const showChanges = ref(false);
/** The brief as the author is editing it by hand, or null when not editing. */
const editing = ref<string | null>(null);
const editor = ref<HTMLTextAreaElement>();
/** The version being looked at; follows the settled one unless the author browses. */
const viewing = ref(book.briefAt);
watch(
  () => book.briefAt,
  (at) => (viewing.value = at),
);
let cancel: (() => void) | null = null;

const versions = computed(() => book.briefVersions);
const brief = computed(() => book.book?.plan.brief);
/** What's shown: the reply coming in, else the version being looked at. */
const shown = computed(() => (streaming.value ? (brief.value?.messages.at(-1)?.content ?? '') : (versions.value[viewing.value] ?? '')));
const before = computed(() => versions.value[viewing.value - 1] ?? '');
/** What the author asked for, after the first draft. */
const asked = computed(() =>
  (brief.value?.messages ?? [])
    .filter((m, i) => m.role === 'user' && i > 0)
    .map((m) => (m.content === EDITED_BY_HAND ? 'Edited by hand.' : m.content)),
);
const premise = computed(() => book.briefSection('Premise', shown.value));
const parts = computed(() => briefSections(shown.value));
/** The parts this version changed from the one before. */
const changed = computed(() => (streaming.value ? new Set<BriefHeading>() : changedSections(before.value, shown.value)));
const partBefore = (h: BriefHeading) => book.briefSection(h, before.value);

/** One part being edited by hand. */
const editingPart = ref<{ heading: BriefHeading; text: string } | null>(null);
function savePart() {
  const p = editingPart.value!;
  book.editBrief(withSection(shown.value, p.heading, p.text));
  editingPart.value = null;
  viewing.value = book.briefAt;
}
/** Ask for a change to one part: the box, started with its name. */
function rework(h: BriefHeading) {
  input.value = `${h}: `;
  void nextTick(() => {
    box.value?.focus();
    box.value?.scrollIntoView({ block: 'center', behavior: 'smooth' });
  });
}
/** Answer the model's question: the box, empty, ready. */
function answer() {
  input.value = '';
  box.value?.focus();
  box.value?.scrollIntoView({ block: 'center', behavior: 'smooth' });
}
const foldIn = () => send(`Fold in what my newer interview answers say. Change only what they change, and keep the rest.`);
const canDraft = computed(() => !!book.book?.meta.premise?.trim() || book.answeredCount > 0);

async function send(text: string) {
  const said = text.trim();
  if (!said || streaming.value) return;
  const b = book.briefChat();
  b.messages.push({ role: 'user', content: said });
  b.messages.push({ role: 'assistant', content: '', answers: book.answeredCount });
  const reply = b.messages.at(-1)!;
  input.value = '';
  streaming.value = true;
  showChanges.value = false;
  const s = api.briefChat(book.id, { model: app.model, messages: b.messages.slice(0, -1) }, (t) => (reply.content += t));
  cancel = s.cancel;
  try {
    await s.done;
  } catch (e) {
    app.toast(couldNot('write the brief', e), 'err');
  } finally {
    cancel = null;
    streaming.value = false;
    reply.content = reply.content.trim();
    if (!reply.content) {
      // Nothing came: the request goes back in the box to send again.
      b.messages.pop();
      const back = b.messages.pop()?.content ?? '';
      if (b.messages.length) input.value = back;
    } else {
      // A new version is the settled one until another is chosen.
      delete b.chosen;
    }
    viewing.value = book.briefAt;
    void book.saveBrief();
    void nextTick(() => box.value?.focus());
  }
}

const box = ref<HTMLTextAreaElement>();
function onKey(e: KeyboardEvent) {
  if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
    e.preventDefault();
    void send(input.value);
  }
}

function edit() {
  editing.value = shown.value;
  showChanges.value = false;
  void nextTick(() => editor.value?.focus());
}
function saveEdit() {
  book.editBrief(editing.value ?? '');
  editing.value = null;
  viewing.value = book.briefAt;
}

async function startOver() {
  const yes = await app.confirm({
    title: 'Let this brief go?',
    message: 'Start again from the interview. The outline isn’t touched.',
    action: 'Start again',
  });
  if (!yes) return;
  book.clearBrief();
}

onBeforeUnmount(() => cancel?.());
</script>

<template>
  <section class="panel flex flex-col gap-3 p-4" aria-label="Story brief">
    <div class="flex flex-wrap items-center gap-2">
      <h2 class="label mb-0 mr-auto">Story brief</h2>
      <template v-if="versions.length > 1 && !streaming">
        <button class="btn btn-ghost btn-sm w-7 px-0" :disabled="viewing <= 0" aria-label="Earlier version" @click="viewing--">
          <Icon name="chevron-left" :size="14" />
        </button>
        <span class="text-xs tabular-nums text-ink-faint" role="status">Version {{ viewing + 1 }} of {{ versions.length }}</span>
        <button
          class="btn btn-ghost btn-sm w-7 px-0"
          :disabled="viewing >= versions.length - 1"
          aria-label="Later version"
          @click="viewing++"
        >
          <Icon name="chevron-right" :size="14" />
        </button>
      </template>
    </div>

    <template v-if="!versions.length && !streaming">
      <p class="text-sm text-ink-dim">
        The whole story, settled before it's outlined: the model drafts it from your premise and interview answers, then you rework it
        together. Building the {{ book.kind?.hasActs ? 'outline' : 'spreads' }} then tells exactly this story.
      </p>
      <button class="btn btn-primary btn-sm self-start" :disabled="!canDraft" @click="send('Draft the story.')">
        <Icon name="spark" :size="14" /> Draft the story
      </button>
      <p v-if="!canDraft" class="text-xs text-ink-faint">Give the book a premise or answer an interview question first.</p>
    </template>

    <template v-else>
      <template v-if="editing !== null">
        <textarea
          ref="editor"
          v-model="editing"
          class="field min-h-[50vh] font-serif text-base leading-relaxed"
          aria-label="Edit the brief"
          @keydown.ctrl.enter.prevent="saveEdit"
          @keydown.meta.enter.prevent="saveEdit"
          @keydown.esc.prevent="editing = null"
        />
        <div class="flex flex-wrap items-center gap-2">
          <button class="btn btn-primary btn-sm" :disabled="!editing.trim()" @click="saveEdit">Save as a new version</button>
          <button class="btn btn-ghost btn-sm" @click="editing = null">Cancel</button>
          <span class="text-xs text-ink-faint">Keep the headings (Logline:, Premise:…) at the start of their lines. Ctrl+Enter saves.</span>
        </div>
      </template>
      <template v-else>
        <div
          v-if="book.briefBehind && viewing === book.briefAt && !streaming"
          class="flex flex-wrap items-center gap-3 rounded-r border border-active-line bg-wash p-3 text-sm"
          role="status"
        >
          <span class="flex-1">
            You've answered {{ book.briefBehind }} interview question{{ book.briefBehind === 1 ? '' : 's' }} since this version, and the
            brief doesn't reflect {{ book.briefBehind === 1 ? 'it' : 'them' }} yet.
          </span>
          <button class="btn btn-primary btn-sm" @click="foldIn">
            <Icon name="spark" :size="14" /> Fold {{ book.briefBehind === 1 ? 'it' : 'them' }} in
          </button>
        </div>
        <article class="flex flex-col gap-1" aria-label="The brief" :aria-busy="streaming">
          <section
            v-for="p in parts.sections"
            :key="`${viewing}-${p.heading}`"
            class="brief-part group/part"
            :class="{ changed: changed.has(p.heading) }"
            :aria-label="p.heading"
          >
            <header class="flex items-center gap-2">
              <h3 class="text-2xs font-semibold uppercase tracking-wider text-ink-faint">{{ p.heading }}</h3>
              <span v-if="changed.has(p.heading)" class="text-2xs text-gold">Changed</span>
              <span class="flex-1" />
              <template v-if="!streaming && editingPart?.heading !== p.heading && viewing === book.briefAt">
                <button
                  class="text-2xs text-ink-faint opacity-0 transition-opacity hover:text-gold focus:opacity-100 group-hover/part:opacity-100"
                  :aria-label="`Ask for a change to ${p.heading}`"
                  @click="rework(p.heading)"
                >
                  Rework
                </button>
                <button
                  class="text-2xs text-ink-faint opacity-0 transition-opacity hover:text-gold focus:opacity-100 group-hover/part:opacity-100"
                  :aria-label="`Edit ${p.heading}`"
                  @click="editingPart = { heading: p.heading, text: p.body }"
                >
                  Edit
                </button>
              </template>
            </header>
            <div v-if="editingPart?.heading === p.heading" class="mt-1 flex flex-col gap-2">
              <textarea
                v-model="editingPart.text"
                class="field field-grow font-serif text-base leading-relaxed"
                :aria-label="`${p.heading}, by hand`"
                @keydown.ctrl.enter.prevent="savePart"
                @keydown.meta.enter.prevent="savePart"
                @keydown.esc.prevent="editingPart = null"
              />
              <div class="flex gap-2">
                <button class="btn btn-primary btn-sm" @click="savePart">Save as a new version</button>
                <button class="btn btn-ghost btn-sm" @click="editingPart = null">Cancel</button>
              </div>
            </div>
            <p v-else-if="p.body" class="mt-0.5 whitespace-pre-wrap font-serif text-base leading-relaxed">
              <DiffView v-if="showChanges && changed.has(p.heading)" :before="partBefore(p.heading)" :after="p.body" />
              <template v-else>{{ p.body }}</template>
            </p>
            <p v-else class="mt-0.5 text-sm italic text-ink-faint">
              <span v-if="streaming" class="spin size-3 border-[1.5px] align-middle text-gold" />
              <template v-else>Not settled yet.</template>
            </p>
          </section>
          <!-- Text that isn't in any part: a reply the model didn't shape as a brief. -->
          <p
            v-if="!streaming && shown && parts.sections.every((p) => !p.body)"
            class="whitespace-pre-wrap rounded-r bg-panel-2 p-3 font-serif text-base leading-relaxed"
          >
            {{ shown }}
          </p>
        </article>
        <div v-if="parts.question && !streaming" class="flex items-start gap-2 rounded-r border border-line-soft bg-panel-2 p-3 text-sm">
          <Icon name="chat" :size="14" class="mt-0.5 shrink-0 text-gold" />
          <p class="flex-1"><span class="text-ink-dim">The model asks:</span> {{ parts.question }}</p>
          <button class="btn btn-ghost btn-sm" @click="answer">Answer</button>
        </div>
      </template>

      <div v-if="!streaming && editing === null" class="flex flex-wrap items-center gap-2">
        <button class="btn btn-sm" title="Change the brief yourself; it becomes a new version" @click="edit">
          <Icon name="write" :size="14" /> Edit
        </button>
        <button v-if="before" class="btn btn-ghost btn-sm" :aria-pressed="showChanges" @click="showChanges = !showChanges">
          {{ showChanges ? 'Hide the changes' : 'What changed' }}
        </button>
        <button v-if="viewing !== book.briefAt" class="btn btn-sm" @click="book.chooseBrief(viewing)">Use this version</button>
        <span v-else-if="versions.length > 1" class="text-xs text-ink-faint">The version the build uses.</span>
        <button
          v-if="premise && premise !== book.book?.meta.premise?.trim()"
          class="btn btn-ghost btn-sm"
          title="Replace the book's premise with this brief's"
          @click="book.useBriefPremise()"
        >
          Use its premise for the book
        </button>
        <span class="flex-1" />
        <button class="btn btn-ghost btn-sm" @click="startOver">Start over</button>
      </div>

      <ul v-if="asked.length" class="flex flex-col gap-1 text-xs text-ink-faint" aria-label="What you asked for">
        <li v-for="(a, i) in asked" :key="i" class="truncate" :title="a">Version {{ i + 2 }}: {{ a }}</li>
      </ul>

      <textarea
        v-if="editing === null"
        ref="box"
        v-model="input"
        rows="2"
        class="field field-grow text-sm"
        placeholder="What should change? “Make the ending cost her more.” “Tighten the premise.” (Enter sends)"
        aria-label="What should change"
        @keydown="onKey"
      />
      <div v-if="editing === null" class="flex gap-2">
        <button v-if="streaming" class="btn btn-ghost btn-sm" @click="cancel?.()">Stop</button>
        <button v-else class="btn btn-sm" :disabled="!input.trim()" @click="send(input)">Send</button>
      </div>
    </template>
  </section>
</template>

<style scoped>
.brief-part {
  padding: 0.6rem 0.75rem;
  border-left: 2px solid transparent;
  border-radius: 0 6px 6px 0;
}
/* A part the latest version changed: marked, and lit up as it arrives. */
.brief-part.changed {
  border-left-color: var(--gold);
  animation: arrived 2.4s ease-out;
}
@keyframes arrived {
  from {
    background: color-mix(in srgb, var(--gold) 16%, transparent);
  }
  to {
    background: transparent;
  }
}
@media (prefers-reduced-motion: reduce) {
  .brief-part.changed {
    animation: none;
  }
}
</style>
