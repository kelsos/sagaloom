<script setup lang="ts">
import { computed, onBeforeUnmount, reactive, ref, watch } from 'vue';
import { couldNot } from '../../lib/errors';
import type { ReplacePreview } from '../../lib/api';
import { useBook } from '../../stores/book';
import CheckField from '../CheckField.vue';
import Modal from '../Modal.vue';

// Find and replace across every chapter's prose, previewed as you type:
// each chapter with matches and a few passages, and which chapters to
// change. Undoable from the toast, or the outline's history.
const emit = defineEmits<{ close: []; open: [chapterId: string] }>();
const book = useBook();
const opts = reactive({ find: '', with: '', matchCase: false, wholeWords: true });
const preview = ref<ReplacePreview | null>(null);
const skipped = ref(new Set<string>());
const busy = ref(false);
const error = ref('');

// Looked up a moment after typing stops; an answer to older text is dropped.
let timer: ReturnType<typeof setTimeout> | undefined;
let asked = 0;
watch(
  opts,
  () => {
    clearTimeout(timer);
    timer = setTimeout(look, 250);
  },
  { deep: true },
);
onBeforeUnmount(() => clearTimeout(timer));

async function look() {
  error.value = '';
  const mine = ++asked;
  if (!opts.find) return void (preview.value = null);
  try {
    const r = await book.replaceText({ ...opts }, false);
    if (mine === asked) preview.value = r;
  } catch (e) {
    if (mine === asked) error.value = couldNot('search the book', e, 'Check what you’re looking for, then try again.');
  }
}

const chosen = computed(() => (preview.value?.chapters ?? []).filter((c) => !skipped.value.has(c.id)));
const count = computed(() => chosen.value.reduce((n, c) => n + c.count, 0));

function toggle(id: string, on: boolean) {
  const next = new Set(skipped.value);
  if (on) next.delete(id);
  else next.add(id);
  skipped.value = next;
}

/** A sample with the matches marked, as text parts. */
function parts(sample: string): { text: string; hit: boolean }[] {
  const flags = opts.matchCase ? 'g' : 'gi';
  const escaped = opts.find.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const out: { text: string; hit: boolean }[] = [];
  let last = 0;
  for (const m of sample.matchAll(new RegExp(escaped, flags))) {
    if (m.index > last) out.push({ text: sample.slice(last, m.index), hit: false });
    out.push({ text: m[0], hit: true });
    last = m.index + m[0].length;
  }
  if (last < sample.length) out.push({ text: sample.slice(last), hit: false });
  return out;
}

async function apply() {
  busy.value = true;
  try {
    await book.replaceText(
      opts,
      true,
      chosen.value.map((c) => c.id),
    );
    emit('close');
  } catch (e) {
    error.value = couldNot('replace the text', e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <Modal title="Find and replace" wide @close="emit('close')">
    <div class="flex flex-col gap-3">
      <div class="grid gap-3 sm:grid-cols-2">
        <label>
          <span class="mb-1 block text-xs text-ink-dim">Find</span>
          <input v-model="opts.find" class="field" autofocus aria-label="Find" />
        </label>
        <label>
          <span class="mb-1 block text-xs text-ink-dim">Replace with</span>
          <input v-model="opts.with" class="field" aria-label="Replace with" />
        </label>
      </div>
      <div class="flex flex-wrap gap-4">
        <CheckField v-model="opts.matchCase" label="Match case" />
        <CheckField v-model="opts.wholeWords" label="Whole words" />
      </div>
      <p v-if="!opts.matchCase" class="text-2xs text-ink-faint">
        A replacement follows the case of what it replaces: “The door” becomes “The gate”.
      </p>
      <p v-if="error" class="text-sm text-bad">{{ error }}</p>
      <template v-if="preview && opts.find">
        <p class="text-sm text-ink-dim">
          {{
            preview.total
              ? `${preview.total} ${preview.total === 1 ? 'match' : 'matches'} in ${preview.chapters.length} ${book.units(preview.chapters.length)}.`
              : 'No matches.'
          }}
        </p>
        <ul class="flex flex-col gap-2" aria-label="Matches">
          <li v-for="c in preview.chapters" :key="c.id" class="rounded-r border border-line-soft bg-panel-2 p-3">
            <div class="flex items-center gap-2">
              <CheckField
                :model-value="!skipped.has(c.id)"
                :label="`${c.title || 'Untitled'} (${c.count})`"
                @update:model-value="(on: boolean) => toggle(c.id, on)"
              />
              <button class="btn btn-ghost btn-sm ml-auto" @click="(emit('open', c.id), emit('close'))">Open</button>
            </div>
            <p v-for="(sample, i) in c.samples" :key="i" class="mt-1 font-serif text-sm text-ink-dim">
              <template v-for="(p, j) in parts(sample)" :key="j"
                ><mark v-if="p.hit" class="rounded-sm bg-wash px-0.5 text-gold">{{ p.text }}</mark
                ><template v-else>{{ p.text }}</template></template
              >
            </p>
          </li>
        </ul>
      </template>
    </div>
    <template #footer>
      <button class="btn" @click="emit('close')">Cancel</button>
      <button class="btn btn-primary" :disabled="!count || busy" @click="apply">
        <span v-if="busy" class="spin" /> Replace {{ count || '' }} {{ count === 1 ? 'match' : 'matches' }}
      </button>
    </template>
  </Modal>
</template>
