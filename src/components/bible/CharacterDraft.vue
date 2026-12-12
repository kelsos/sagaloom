<script setup lang="ts">
import { computed, ref } from 'vue';
import type { BibleEntry, Relationship } from '../../lib/types';
import Icon from '../Icon.vue';

// A character read from a chat's latest draft, every field editable before
// it goes in the bible: a new entry, or over the one the chat reworks.
const props = defineProps<{
  entry: BibleEntry;
  about?: string;
  /** The character as the bible has them now, when the chat reworks one. */
  current?: BibleEntry;
  /** A place keeps a name and a description (its kind, senses, details and people folded in). */
  kind?: 'character' | 'location';
}>();
const emit = defineEmits<{ add: [entry: BibleEntry]; back: [] }>();

const e = ref({
  // Reworking someone keeps their name: renaming is Rename everywhere's job.
  name: props.current?.name ?? props.entry.name ?? '',
  role: props.entry.role ?? '',
  description: props.entry.description ?? '',
  look: props.entry.look ?? '',
  voice: props.entry.voice ?? '',
  lines: (props.entry.lines ?? []).join('\n'),
  arc: props.entry.arc ?? '',
  relationships: (props.entry.relationships ?? []).map((r) => ({ ...r })) as Relationship[],
});

function add() {
  const v = e.value;
  if (props.kind === 'location') return emit('add', { name: v.name.trim(), description: v.description.trim() });
  emit('add', {
    name: v.name.trim(),
    role: v.role.trim(),
    description: v.description.trim(),
    look: v.look.trim(),
    voice: v.voice.trim(),
    lines: v.lines
      .split('\n')
      .map((l) => l.trim())
      .filter(Boolean),
    arc: v.arc.trim(),
    relationships: v.relationships.filter((r) => r.with.trim() && r.is.trim()),
  });
}

/** What updating would do to a field: "new" where it was empty, "changed" where it differs. */
function mark(key: (typeof FIELDS)[number]['key']) {
  const c = props.current;
  if (!c) return '';
  const was = key === 'lines' ? (c.lines ?? []).join('\n') : String(c[key] ?? '');
  const now = e.value[key].trim();
  if (!now || now === was.trim()) return '';
  return was.trim() ? 'changed' : 'new';
}

const FIELDS = [
  { key: 'role', label: 'Role', rows: 1 },
  { key: 'description', label: 'Description', rows: 4 },
  { key: 'look', label: 'Look', rows: 2 },
  { key: 'voice', label: 'Voice', rows: 2 },
  { key: 'lines', label: 'Lines they’d say, one per line', rows: 3 },
  { key: 'arc', label: 'Arc', rows: 2 },
] as const;
/** The fields this kind keeps: a place has only its description. */
const shown = computed(() => (props.kind === 'location' ? [{ key: 'description', label: 'Description', rows: 8 } as const] : FIELDS));
</script>

<template>
  <form class="flex flex-col gap-2 rounded-r border border-active-line bg-card p-3" aria-label="Character draft" @submit.prevent="add">
    <h3 class="label mb-0">{{ about ? `Changes to ${about}` : kind === 'location' ? 'A new place' : 'A new character' }}</h3>
    <label class="flex flex-col gap-1 text-xs text-ink-dim">
      Name
      <input v-model="e.name" class="field text-sm" required aria-label="Name" :readonly="!!current" />
    </label>
    <label v-for="f in shown" :key="f.key" class="flex flex-col gap-1 text-xs text-ink-dim">
      <span> {{ f.label }} <span v-if="mark(f.key)" class="ml-1 text-2xs uppercase tracking-wide text-teal">{{ mark(f.key) }}</span> </span>
      <textarea v-model="e[f.key]" :rows="f.rows" class="field field-grow text-sm" :aria-label="f.label" />
    </label>
    <div v-if="kind !== 'location'" class="flex flex-col gap-1 text-xs text-ink-dim">
      Relationships
      <div v-for="(r, i) in e.relationships" :key="i" class="flex items-center gap-1.5">
        <input v-model="r.with" class="field field-sm w-32 shrink-0" aria-label="Related to" />
        <input v-model="r.is" class="field field-sm min-w-0 flex-1" aria-label="What they are to each other" />
        <button type="button" class="btn btn-ghost btn-sm w-7 px-0" aria-label="Remove relationship" @click="e.relationships.splice(i, 1)">
          <Icon name="close" :size="12" />
        </button>
      </div>
      <button type="button" class="btn btn-ghost btn-sm self-start" @click="e.relationships.push({ with: '', is: '' })">
        <Icon name="plus" :size="12" /> Relationship
      </button>
    </div>
    <p v-if="current" class="text-2xs text-ink-faint">
      <template v-if="kind === 'location'">Updating replaces {{ about }}'s description with this one.</template>
      <template v-else>
        Fields left empty keep what {{ about }} has now. Relationships and lines are added to theirs, one with the same person replaced.
      </template>
    </p>
    <div class="mt-1 flex flex-wrap gap-2">
      <button type="submit" class="btn btn-primary btn-sm" :disabled="!e.name.trim()">
        {{ about ? `Update ${about}` : 'Add to the bible' }}
      </button>
      <button type="button" class="btn btn-ghost btn-sm" @click="emit('back')">Back to the chat</button>
    </div>
  </form>
</template>
