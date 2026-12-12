<script setup lang="ts">
import { computed, reactive, ref } from 'vue';
import { entryKey, focusLast, matches, renameInRelationships, splitList } from '../../lib/bible';
import type { BibleEntry } from '../../lib/types';
import { useBook } from '../../stores/book';
import Icon from '../Icon.vue';
import EntryTidy from './EntryTidy.vue';
import { writeRoute } from '../../router';
import RenameDialog from './RenameDialog.vue';
import ChangeList from './ChangeList.vue';
import RelationshipList from './RelationshipList.vue';
import Dropdown from '../Dropdown.vue';
import { plannedEntrance } from '../../lib/cast';

// Characters, locations or lore, edited in place. Cards fold down to their
// name and first line; a search narrows them. Characters get a role and an
// arc; in picture books also the fixed "look" every illustration uses.
const props = defineProps<{
  label: string;
  kind: 'character' | 'location' | 'lore';
  withLook?: boolean;
  query?: string;
  /** Fan fiction: each entry can say how it differs from canon. */
  fanfic?: boolean;
}>();
const emit = defineEmits<{
  touch: [];
  /** Rework a character in a chat, or (`flesh`) have it flesh them out first. */ chat: [name: string, flesh?: boolean];
}>();
const entries = defineModel<BibleEntry[]>({ required: true });

const book = useBook();
const open = reactive(new Set<number>());
const LISTS = { character: 'characters', location: 'locations', lore: 'lore' } as const;
const list = computed(() => LISTS[props.kind]);
const mentions = (e: BibleEntry) => book.mentionsOf(list.value, e.name);
/** "In 4 chapters · first in Playing Pilgrims", or nothing for an entry with no name yet. */
function appears(e: BibleEntry) {
  if (!e.name.trim() || !book.writtenChapters.length) return '';
  const m = mentions(e);
  if (!m.length) return 'Not in the text yet';
  const unit = book.units(m.length);
  return `In ${m.length} ${unit} · first in ${m[0]!.title || 'Untitled'}`;
}

/** The name being renamed everywhere, while its dialog is open. */
const everywhere = ref('');
const root = ref<HTMLElement>();
const shown = computed(() => entries.value.filter((e) => matches(e, props.query ?? '')));
const character = computed(() => props.kind === 'character');
const allOpen = computed(() => shown.value.length > 0 && shown.value.every((e) => open.has(entryKey(e))));

function toggle(e: BibleEntry) {
  const k = entryKey(e);
  if (!open.delete(k)) open.add(k);
}
function toggleAll() {
  const close = allOpen.value;
  for (const e of shown.value) {
    if (close) open.delete(entryKey(e));
    else open.add(entryKey(e));
  }
}
function add() {
  const e: BibleEntry = character.value ? { name: '', description: '', relationships: [] } : { name: '', description: '' };
  entries.value.push(e);
  open.add(entryKey(e));
  emit('touch');
  void focusLast(root.value, 'input[aria-label="Name"]');
}
function remove(e: BibleEntry) {
  entries.value.splice(entries.value.indexOf(e), 1);
  emit('touch');
}
// Renaming a character carries their relationships with them.
let renaming = '';
const startRename = (e: BibleEntry) => (renaming = e.name);
function renamed(e: BibleEntry) {
  if (character.value) renameInRelationships(entries.value, renaming, e.name);
  renaming = e.name;
  emit('touch');
}
/**
 * Where a character first comes into the story. Writing leaves them out of
 * the chapters before, unless a scene names them. As planned: the first
 * chapter whose plan names them.
 */
function entranceOptions(e: BibleEntry) {
  const at = plannedEntrance(e, book.chapters);
  const planned = at >= 0 ? `As planned: ${book.chapters[at]!.title || 'Untitled'}` : 'As planned: not named in the outline yet';
  return [{ value: '', label: planned }, ...book.chapters.map((c) => ({ value: c.id, label: c.title || 'Untitled' }))];
}
function setEntrance(e: BibleEntry, id: string) {
  if (id) e.enters = id;
  else delete e.enters;
  emit('touch');
}

const othersOf = (e: BibleEntry) => entries.value.filter((o) => o !== e && o.name.trim()).map((o) => o.name);

function pin(e: BibleEntry) {
  if (e.always) delete e.always;
  else e.always = true;
  emit('touch');
}

function setLines(e: BibleEntry, text: string) {
  e.lines = text
    .split('\n')
    .map((l) => l.trim())
    .filter(Boolean);
  emit('touch');
}

function setAliases(e: BibleEntry, text: string) {
  e.aliases = splitList(text);
  emit('touch');
}

const placeholder = computed(() => ({ character: 'Name', location: 'Name', lore: 'A rule or fact of the world' })[props.kind]);
const describe = computed(
  () =>
    ({
      character: 'Who they are, what they want, what they hide',
      location: 'What it is like to be there',
      lore: 'How it works, and what it costs',
    })[props.kind],
);
</script>

<template>
  <section ref="root" class="flex flex-col gap-2">
    <div class="flex items-center gap-2">
      <h2 class="label mb-0 mr-auto">{{ label }} <span v-if="entries.length" class="font-normal">{{ entries.length }}</span></h2>
      <button v-if="shown.length > 1" class="btn btn-ghost btn-sm" @click="toggleAll">{{ allOpen ? 'Collapse all' : 'Expand all' }}</button>
      <button class="btn btn-sm" @click="add"><Icon name="plus" :size="14" /> Add</button>
    </div>
    <div v-for="e in shown" :key="entryKey(e)" class="panel flex flex-col gap-2 p-3" :aria-label="e.name || 'New entry'" role="group">
      <div class="flex items-center gap-2">
        <button
          class="btn btn-ghost btn-sm shrink-0 px-1"
          :aria-expanded="open.has(entryKey(e))"
          :aria-label="`${open.has(entryKey(e)) ? 'Collapse' : 'Expand'} ${e.name || 'entry'}`"
          @click="toggle(e)"
        >
          <Icon :name="open.has(entryKey(e)) ? 'chevron-down' : 'chevron-right'" :size="16" />
        </button>
        <input
          v-model="e.name"
          class="field field-quiet min-w-0 flex-1 py-1.5 font-medium"
          :placeholder="placeholder"
          aria-label="Name"
          @focus="startRename(e)"
          @input="emit('touch')"
          @change="renamed(e)"
        />
        <input
          v-if="character"
          v-model="e.role"
          class="field field-quiet w-28 shrink-0 py-1.5 text-sm text-ink-dim"
          placeholder="Role"
          aria-label="Role"
          @input="emit('touch')"
        />
        <button
          v-if="kind !== 'lore'"
          class="btn btn-ghost btn-sm shrink-0 px-1.5"
          :class="e.always ? 'text-gold hover:text-gold' : 'opacity-60 hover:opacity-100'"
          :aria-pressed="!!e.always"
          :aria-label="`Always send ${e.name || 'entry'}`"
          :title="e.always ? 'Sent with every request' : 'Sent when a scene names them. Pin to always send.'"
          @click="pin(e)"
        >
          <Icon name="pin" :size="15" />
        </button>
        <button class="btn btn-ghost btn-sm shrink-0 px-1.5 hover:text-bad" :aria-label="`Remove ${e.name || 'entry'}`" @click="remove(e)">
          <Icon name="close" :size="16" />
        </button>
      </div>
      <template v-if="open.has(entryKey(e))">
        <input
          v-if="kind !== 'lore'"
          :value="(e.aliases ?? []).join(', ')"
          class="field py-1.5 text-sm"
          placeholder="Also called: nicknames, titles (comma separated)"
          aria-label="Also called"
          @change="setAliases(e, ($event.target as HTMLInputElement).value)"
        />
        <textarea
          v-model="e.description"
          rows="3"
          class="field field-grow py-1.5 text-sm"
          :placeholder="describe"
          aria-label="Description"
          @input="emit('touch')"
        />
        <p v-if="mentions(e).length" class="text-2xs text-ink-faint" aria-label="Appears in">
          Appears in
          <template v-for="(m, n) in mentions(e)" :key="m.id"
            ><template v-if="n">, </template
            ><RouterLink :to="writeRoute(book.id, m.id)" class="underline hover:text-ink">{{ m.title || 'Untitled' }}</RouterLink> ({{
              m.count
            }})</template
          >
        </p>
        <p v-else-if="appears(e)" class="text-2xs text-ink-faint">{{ appears(e) }}</p>
        <div v-if="character && book.chapters.length" class="flex flex-wrap items-center gap-2 text-xs text-ink-dim">
          <span>First appears in</span>
          <Dropdown
            :model-value="book.chapters.some((c) => c.id === e.enters) ? e.enters! : ''"
            :options="entranceOptions(e)"
            size="sm"
            class="w-72 max-w-full"
            :aria-label="`Where ${e.name || 'this character'} first appears`"
            @change="setEntrance(e, $event ?? '')"
          />
        </div>
        <EntryTidy :entry="e" :kind="kind" @touch="emit('touch')" />
        <div class="flex flex-wrap gap-2">
          <button v-if="e.name.trim()" class="btn btn-ghost btn-sm" @click="everywhere = e.name">Rename everywhere…</button>
          <template v-if="kind !== 'lore' && e.name.trim()">
            <button
              class="btn btn-ghost btn-sm"
              title="Fill in what the entry leaves empty, from the chapters it appears in"
              @click="emit('chat', e.name, true)"
            >
              <Icon name="spark" :size="14" /> Flesh out
            </button>
            <button class="btn btn-ghost btn-sm" @click="emit('chat', e.name)"><Icon name="chat" :size="14" /> Rework in a chat</button>
          </template>
        </div>
        <ChangeList v-model="e.changes!" :of="e.name" @touch="emit('touch')" />
        <textarea
          v-if="character"
          v-model="e.arc"
          rows="2"
          class="field field-grow py-1.5 text-sm"
          placeholder="Character arc"
          aria-label="Arc"
          @input="emit('touch')"
        />
        <textarea
          v-if="character && withLook"
          v-model="e.look"
          rows="2"
          class="field field-grow py-1.5 text-sm"
          placeholder="What an illustrator needs every time: age or species, build, hair, a coat or toy they keep"
          aria-label="Look"
          @input="emit('touch')"
        />
        <template v-if="character">
          <textarea
            v-model="e.voice"
            rows="1"
            class="field field-grow py-1.5 text-sm"
            placeholder="How they speak: short and dry, never asks a question, calls everyone “love”"
            aria-label="Voice"
            @input="emit('touch')"
          />
          <textarea
            :value="(e.lines ?? []).join('\n')"
            rows="2"
            class="field field-grow py-1.5 text-sm"
            placeholder="A few lines they'd say, one per line"
            aria-label="Lines they'd say"
            @change="setLines(e, ($event.target as HTMLTextAreaElement).value)"
          />
        </template>
        <textarea
          v-if="fanfic"
          v-model="e.divergence"
          rows="1"
          class="field field-grow py-1.5 text-sm"
          placeholder="Different from canon? Say what is true here: “alive, teaches Defence”"
          aria-label="Unlike canon"
          @input="emit('touch')"
        />
        <p v-if="e.sources?.length" class="text-2xs text-ink-faint">
          From
          <template v-for="(url, n) in e.sources" :key="url"
            ><template v-if="n">, </template
            ><a :href="url" target="_blank" rel="noopener" class="underline hover:text-ink">{{
              decodeURI(url.replace(/^https?:\/\//, ''))
            }}</a></template
          >
          (CC BY-SA)
        </p>
        <RelationshipList v-if="character" v-model="e.relationships!" :of="e.name" :others="othersOf(e)" @touch="emit('touch')" />
      </template>
      <button
        v-else-if="e.description || e.aliases?.length"
        class="-mt-1 line-clamp-3 pl-8 text-left text-xs leading-relaxed text-ink-faint hover:text-ink-dim"
        tabindex="-1"
        @click="toggle(e)"
      >
        <span v-if="e.aliases?.length" class="italic">also {{ e.aliases.join(', ') }}<template v-if="e.description">. </template></span>
        {{ e.description }}
      </button>
      <p v-if="!open.has(entryKey(e)) && appears(e)" class="-mt-1 pl-8 text-2xs text-ink-faint">{{ appears(e) }}</p>
    </div>
    <RenameDialog v-if="everywhere" :name="everywhere" @close="everywhere = ''" />
    <p v-if="!entries.length" class="text-sm text-ink-faint">None yet.</p>
    <p v-else-if="!shown.length" class="text-sm text-ink-faint">No matches.</p>
  </section>
</template>
