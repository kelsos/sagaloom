<script setup lang="ts">
// What to do with the selected passage, just above it in the page: the
// model's ways of changing it, then the author's own notes on it, and a
// footer with the count and, for a short name, adding it to the bible. The
// buttons don't take focus on a click, so the selection stays as it was.
import Icon from '../Icon.vue';

const props = defineProps<{
  words: number;
  top: number;
  left: number;
  /** Under the selection rather than over it, when there's no room above. */
  below: boolean;
  newName: string;
  busyVersions: boolean;
}>();
defineEmits<{
  rewrite: [];
  expand: [];
  versions: [];
  revise: [];
  note: [];
  addName: [kind: 'characters' | 'locations'];
}>();
</script>

<template>
  <div
    class="selection-menu panel absolute z-20 w-max max-w-full overflow-hidden font-sans text-xs shadow-xl"
    :class="!props.below && '-translate-y-full'"
    :style="{ top: `${props.top}px`, left: `${props.left}px` }"
    role="toolbar"
    aria-label="Selection"
    @mousedown.prevent
  >
    <!-- On a phone the actions take two lines rather than run off the edge. -->
    <div class="flex flex-wrap items-stretch gap-0.5 p-1">
      <button class="item" title="Say it again, another way" @click="$emit('rewrite')"><Icon name="spark" :size="14" /> Rewrite</button>
      <button class="item" title="Say more: the moment drawn out" @click="$emit('expand')"><Icon name="plus" :size="14" /> Expand</button>
      <button
        class="item"
        aria-label="Three versions"
        title="Three rewrites, to pick from"
        :disabled="busyVersions"
        @click="$emit('versions')"
      >
        <Icon name="cards" :size="14" /> Versions
      </button>
      <span class="mx-1 my-1 w-px bg-line-soft max-sm:hidden" aria-hidden="true" />
      <button class="item" aria-label="Revise with notes…" title="Say what to change, and the model changes it" @click="$emit('revise')">
        <Icon name="chat" :size="14" /> Revise…
      </button>
      <button class="item" aria-label="Add a note" title="A comment on this passage, kept with the chapter" @click="$emit('note')">
        <Icon name="pin" :size="14" /> Note
      </button>
    </div>
    <div class="flex flex-wrap items-center gap-x-2 gap-y-1 border-t border-line-soft bg-panel-2 px-2.5 py-1 text-2xs text-ink-faint">
      <span>{{ words }} word{{ words === 1 ? '' : 's' }} selected</span>
      <span v-if="newName" class="ml-auto flex items-center gap-1.5">
        <Icon name="bible" :size="12" /> Add to the bible:
        <button class="link" aria-label="as a character" @click="$emit('addName', 'characters')">character</button>
        <span aria-hidden="true">·</span>
        <button class="link" aria-label="as a place" @click="$emit('addName', 'locations')">place</button>
      </span>
    </div>
  </div>
</template>

<style scoped>
.item {
  display: inline-flex;
  align-items: center;
  gap: 0.35rem;
  padding: 0.3rem 0.55rem;
  border-radius: 6px;
  color: var(--ink-dim);
  white-space: nowrap;
}
.item:hover:not(:disabled),
.item:focus-visible {
  color: var(--ink);
  background: var(--active);
}
.item:disabled {
  opacity: 0.5;
}
.link {
  color: var(--gold);
}
.link:hover {
  text-decoration: underline;
}
</style>
