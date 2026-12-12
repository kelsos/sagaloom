<script setup lang="ts">
import { reactive, ref } from 'vue';
import { entryKey, focusLast } from '../../lib/bible';
import type { Relationship } from '../../lib/types';
import Icon from '../Icon.vue';
import Dropdown from '../Dropdown.vue';

// Who else matters to a character, and how. Pick another character, or
// "Someone else" to type a name not (yet) in the bible. A plain select,
// since <datalist> pop-ups are unreliable in embedded webviews.
const props = defineProps<{ of: string; others: string[] }>();
const emit = defineEmits<{ touch: [] }>();
const list = defineModel<Relationship[]>({ required: true });
const root = ref<HTMLElement>();
const OTHER = '\u0000other';

/** Rows the author is typing a name into. */
const typing = reactive(new Set<number>());
const typed = (r: Relationship) => typing.has(entryKey(r)) || (!!r.with && !props.others.includes(r.with));

function add() {
  list.value.push({ with: '', is: '' });
  emit('touch');
  void focusLast(root.value, 'select, input');
}
function pick(r: Relationship, value: string) {
  if (value === OTHER) {
    typing.add(entryKey(r));
    r.with = '';
    void focusLast(root.value, 'input[aria-label="Related to"]');
  } else r.with = value;
  emit('touch');
}
function remove(r: Relationship) {
  list.value.splice(list.value.indexOf(r), 1);
  emit('touch');
}
</script>

<template>
  <div ref="root" class="flex flex-col gap-1.5">
    <div class="flex items-center justify-between">
      <span class="label mb-0">Relationships</span>
      <button class="btn btn-ghost btn-sm px-1.5" :aria-label="`Add a relationship for ${of || 'this character'}`" @click="add">
        <Icon name="plus" :size="14" />
      </button>
    </div>
    <div v-for="r in list" :key="entryKey(r)" class="flex items-start gap-2">
      <input
        v-if="typed(r)"
        v-model="r.with"
        class="field w-32 shrink-0 py-1 text-sm"
        placeholder="Their name"
        aria-label="Related to"
        @input="emit('touch')"
      />
      <Dropdown
        v-else
        :model-value="r.with"
        :options="[...others.map((n) => ({ value: n, label: n })), { value: OTHER, label: 'Someone else…' }]"
        placeholder="Who"
        class="w-32 shrink-0 text-sm"
        aria-label="Related to"
        @change="pick(r, $event)"
      />
      <textarea
        v-model="r.is"
        rows="1"
        class="field field-grow min-w-0 flex-1 py-1 text-sm"
        placeholder="What they are to each other"
        aria-label="Relationship"
        @input="emit('touch')"
      />
      <button
        class="btn btn-ghost btn-sm shrink-0 px-1.5 hover:text-bad"
        :aria-label="`Remove relationship with ${r.with || 'someone'}`"
        @click="remove(r)"
      >
        <Icon name="close" :size="14" />
      </button>
    </div>
  </div>
</template>
