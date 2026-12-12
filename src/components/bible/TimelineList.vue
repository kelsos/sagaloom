<script setup lang="ts">
import { computed, ref } from 'vue';
import { entryKey, focusLast, matches } from '../../lib/bible';
import type { Chapter, TimelineEvent } from '../../lib/types';
import Icon from '../Icon.vue';
import Dropdown from '../Dropdown.vue';

// What happened, in story order. An event tied to a chapter is only shown
// to the model when it writes that chapter or a later one.
const props = defineProps<{ chapters: Chapter[]; unit: string; query?: string }>();
const emit = defineEmits<{ touch: [] }>();
const events = defineModel<TimelineEvent[]>({ required: true });

const root = ref<HTMLElement>();
const shown = computed(() => events.value.filter((e) => matches(e, props.query ?? '')));

function add() {
  events.value.push({ when: '', what: '' });
  emit('touch');
  void focusLast(root.value, 'input[aria-label="When"]');
}
function remove(e: TimelineEvent) {
  events.value.splice(events.value.indexOf(e), 1);
  emit('touch');
}
function move(e: TimelineEvent, by: -1 | 1) {
  const i = events.value.indexOf(e);
  const j = i + by;
  if (j < 0 || j >= events.value.length) return;
  events.value.splice(i, 1);
  events.value.splice(j, 0, e);
  emit('touch');
}
</script>

<template>
  <section ref="root" class="flex flex-col gap-2">
    <div class="flex items-center gap-2">
      <h2 class="label mb-0 mr-auto">Timeline <span v-if="events.length" class="font-normal">{{ events.length }}</span></h2>
      <button class="btn btn-sm" @click="add"><Icon name="plus" :size="14" /> Add event</button>
    </div>
    <ol v-if="shown.length" class="flex flex-col gap-2">
      <li v-for="e in shown" :key="entryKey(e)" class="panel flex flex-wrap items-start gap-2 p-3 sm:flex-nowrap">
        <input v-model="e.when" class="field w-32 shrink-0 py-1.5 text-sm" placeholder="When" aria-label="When" @input="emit('touch')" />
        <textarea
          v-model="e.what"
          rows="1"
          class="field field-grow min-w-0 flex-1 basis-60 py-1.5 text-sm"
          placeholder="What happened"
          aria-label="What happened"
          @input="emit('touch')"
        />
        <Dropdown
          v-model="e.chapter"
          :options="[{ value: undefined, label: `Any ${unit}` }, ...chapters.map((c) => ({ value: c.id, label: c.title || 'Untitled' }))]"
          class="w-40 shrink-0 text-sm"
          :aria-label="`Tied to a ${unit}`"
          @change="emit('touch')"
        />
        <div class="flex shrink-0 items-center">
          <button class="btn btn-ghost btn-sm px-1" :aria-label="`Move ${e.what || 'event'} earlier`" @click="move(e, -1)">
            <Icon name="chevron-up" :size="16" />
          </button>
          <button class="btn btn-ghost btn-sm px-1" :aria-label="`Move ${e.what || 'event'} later`" @click="move(e, 1)">
            <Icon name="chevron-down" :size="16" />
          </button>
          <button class="btn btn-ghost btn-sm px-1.5 hover:text-bad" :aria-label="`Remove ${e.what || 'event'}`" @click="remove(e)">
            <Icon name="close" :size="16" />
          </button>
        </div>
      </li>
    </ol>
    <p v-if="!events.length" class="text-sm text-ink-faint">
      Nothing yet. Events you add here stay in order, and the model always sees them.
    </p>
    <p v-else-if="!shown.length" class="text-sm text-ink-faint">No matches.</p>
  </section>
</template>
