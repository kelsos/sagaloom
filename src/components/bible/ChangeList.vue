<script setup lang="ts">
import { ref } from 'vue';
import { entryKey, focusLast } from '../../lib/bible';
import type { Change } from '../../lib/types';
import { useBook } from '../../stores/book';
import Icon from '../Icon.vue';
import Dropdown from '../Dropdown.vue';

// What becomes true for an entry partway through the story, and holds from
// that chapter on: she loses the pen, the bridge falls. A chapter is written
// and checked against the changes up to it, never later ones.
defineProps<{ of: string }>();
const emit = defineEmits<{ touch: [] }>();
const list = defineModel<Change[]>({ required: true });
const book = useBook();
const root = ref<HTMLElement>();

function add() {
  list.value.push({ chapter: book.chapterId ?? book.chapters[0]?.id ?? '', fact: '' });
  emit('touch');
  void focusLast(root.value, 'textarea');
}
function remove(c: Change) {
  list.value.splice(list.value.indexOf(c), 1);
  emit('touch');
}
</script>

<template>
  <div ref="root" class="flex flex-col gap-1.5">
    <div class="flex items-center justify-between">
      <span class="label mb-0">Changes over the story</span>
      <button class="btn btn-ghost btn-sm px-1.5" :aria-label="`Add a change for ${of || 'this entry'}`" @click="add">
        <Icon name="plus" :size="14" />
      </button>
    </div>
    <div v-for="c in list" :key="entryKey(c)" class="flex items-start gap-2">
      <Dropdown
        v-model="c.chapter"
        :options="[
          ...(book.chapter(c.chapter) ? [] : [{ value: c.chapter, label: `A deleted ${book.unit('chapter')}`, disabled: true }]),
          ...book.chapters.map((ch) => ({ value: ch.id, label: `From ${ch.title || 'Untitled'}` })),
        ]"
        class="w-36 shrink-0 text-sm"
        aria-label="From chapter"
        @change="emit('touch')"
      />
      <textarea
        v-model="c.fact"
        rows="1"
        class="field field-grow min-w-0 flex-1 py-1 text-sm"
        placeholder="What is true from then on: “has lost the pen”"
        aria-label="Change"
        @input="emit('touch')"
      />
      <button class="btn btn-ghost btn-sm shrink-0 px-1.5 hover:text-bad" aria-label="Remove change" @click="remove(c)">
        <Icon name="close" :size="14" />
      </button>
    </div>
  </div>
</template>
