<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { BibleProposal } from '../../lib/api';
import { nameKey } from '../../lib/text';
import type { BibleEntry } from '../../lib/types';
import { useBook } from '../../stores/book';
import Dropdown from '../Dropdown.vue';

// One proposed change to the bible: an event for the timeline, or facts for
// an entry, each with where it came from and its own checkbox. Accepting
// emits the proposal with only the facts kept.
const props = defineProps<{ proposal: BibleProposal }>();
const emit = defineEmits<{ take: [p: BibleProposal]; skip: [] }>();

// What's ticked: each fact, relationship and line, and the voice.
const keep = ref<boolean[]>([]);
const keepRel = ref<boolean[]>([]);
const keepLines = ref<boolean[]>([]);
const keepVoice = ref(true);
// The entry's own fields the infobox fills: role, look, each alias.
const keepRole = ref(true);
const keepLook = ref(true);
const keepAliases = ref<boolean[]>([]);
/** For each fact, whether it changes things from this chapter on. */
const changing = ref<boolean[]>([]);
watch(
  () => props.proposal,
  (p) => {
    const all = <T>(xs: T[] | undefined) => (xs ?? []).map(() => true);
    const entry = p.kind !== 'event' && p.kind !== 'thread' ? p : null;
    keep.value = entry ? all(entry.facts) : [];
    changing.value = entry ? entry.facts.map((f) => !!f.change) : [];
    keepRel.value = entry ? all(entry.relationships) : [];
    keepLines.value = entry ? all(entry.lines) : [];
    keepVoice.value = true;
    keepRole.value = true;
    keepLook.value = true;
    keepAliases.value = entry ? all(entry.aliases) : [];
  },
  { immediate: true },
);
const entry = computed(() => (props.proposal.kind !== 'event' && props.proposal.kind !== 'thread' ? props.proposal : null));
const ticked = computed(() => {
  const e = entry.value;
  const one = (has: unknown, kept: boolean) => (e && has && kept ? 1 : 0);
  return (
    [...keep.value, ...keepRel.value, ...keepLines.value, ...keepAliases.value].filter(Boolean).length +
    one(e?.voice, keepVoice.value) +
    one(e?.role, keepRole.value) +
    one(e?.look, keepLook.value)
  );
});

const book = useBook();

// A new entry can go to one the bible already has under another name
// ("Arator" for the wiki's "Arator Windrunner"). The server's guess, if it
// has one, is chosen to start with. '' is a new entry.
const LIST = { character: 'characters', location: 'locations', lore: 'lore' } as const;
const target = ref('');
const others = computed(() => {
  const e = entry.value;
  if (!e || e.existing) return [];
  const list = (book.book?.bible[LIST[e.kind]] ?? []) as (BibleEntry | string)[];
  return list.flatMap((x) => (typeof x === 'object' && x.name.trim() ? [x] : []));
});
const into = computed(() => others.value.find((x) => x.name === target.value));
watch(
  () => props.proposal,
  (p) => {
    const likely = p.kind !== 'event' && p.kind !== 'thread' ? (p.likely ?? '') : '';
    target.value = others.value.some((x) => x.name === likely) ? likely : '';
  },
  { immediate: true },
);
// An entry with a voice keeps it unless the author ticks the page's.
watch(into, (x) => (keepVoice.value = !x?.voice?.trim()), { immediate: true });

const ROLE_TEXT = { setup: 'sets it up', advance: 'moves it on', payoff: 'pays it off' } as const;
const KIND = { character: 'Character', location: 'Location', lore: 'Lore', event: 'Event' } as const;
const title = computed(() => {
  const p = props.proposal;
  if (p.kind === 'thread') return `Thread: ${p.name}`;
  return p.kind === 'event'
    ? `${KIND.event}${p.when ? `: ${p.when}` : ''}`
    : `${KIND[p.kind]} ${p.existing ? 'updated' : 'new'}: ${p.name}`;
});
const empty = computed(() => props.proposal.kind !== 'event' && props.proposal.kind !== 'thread' && !ticked.value);

/** "Add 2 facts", "Add Hummel", "Add to the timeline". */
const label = computed(() => {
  const p = props.proposal;
  if (p.kind === 'event') return 'Add to the timeline';
  if (p.kind === 'thread') return 'Mark it';
  if (into.value) return `Add to ${into.value.name}`;
  if (!p.existing) return `Add ${p.name}`;
  const n = ticked.value;
  const onlyFacts = n === keep.value.filter(Boolean).length;
  return onlyFacts ? (n === 1 ? 'Add 1 fact' : `Add ${n} facts`) : `Add ${n}`;
});

/** Accept with what's ticked (used by "Accept all" too). */
function take() {
  const p = props.proposal;
  if (p.kind === 'event' || p.kind === 'thread') return emit('take', p);
  const aliases = p.aliases?.filter((_, i) => keepAliases.value[i]) ?? [];
  // Added to an entry of another name: that entry, and the page's name
  // becomes one of its aliases.
  const to = into.value;
  if (to && nameKey(to.name) !== nameKey(p.name)) aliases.push(p.name);
  emit('take', {
    ...p,
    ...(to ? { existing: true, name: to.name } : {}),
    facts: p.facts.map((f, i) => ({ ...f, change: changing.value[i] })).filter((_, i) => keep.value[i]),
    relationships: p.relationships?.filter((_, i) => keepRel.value[i]),
    lines: p.lines?.filter((_, i) => keepLines.value[i]),
    voice: keepVoice.value ? p.voice : '',
    aliases,
    look: keepLook.value ? p.look : '',
    role: keepRole.value ? p.role : '',
  });
}

defineExpose({ take });

/** Where a link points, without the scheme: "harrypotter.fandom.com/wiki/Severus_Snape". */
const short = (url: string) => decodeURI(url.replace(/^https?:\/\//, ''));
</script>

<template>
  <li class="rounded-r border border-line-soft bg-panel-2 p-3" :aria-label="title">
    <h3 class="text-xs font-semibold text-ink-dim">{{ title }}</h3>
    <p v-if="proposal.kind === 'event'" class="mt-1 text-sm">{{ proposal.what }}</p>
    <template v-else-if="proposal.kind === 'thread'">
      <p class="mt-1 text-sm">
        This {{ book.unit('chapter') }} {{ ROLE_TEXT[proposal.role]
        }}<template v-if="proposal.was">; the board says it {{ ROLE_TEXT[proposal.was] }}</template>.
      </p>
      <span class="mt-1 block border-l-2 border-line pl-2 font-serif text-xs italic text-ink-faint">{{ proposal.source }}</span>
    </template>
    <template v-else>
      <p v-if="proposal.existing && proposal.before" class="mt-1 line-clamp-2 text-xs text-ink-faint" :title="proposal.before">
        Now: {{ proposal.before }}
      </p>
      <p v-if="proposal.divergence" class="mt-1 text-xs text-amber">
        Unlike canon in your story: {{ proposal.divergence }} Untick what your story changes.
      </p>
      <ul class="mt-2 flex flex-col gap-1.5">
        <li v-for="(f, n) in proposal.facts" :key="n">
          <label class="flex items-start gap-2 text-sm leading-snug">
            <input v-model="keep[n]" type="checkbox" class="mt-1 shrink-0" />
            <span :class="keep[n] ? '' : 'text-ink-faint line-through'">
              {{ f.fact }}
              <span class="mt-1 block border-l-2 border-line pl-2 font-serif text-xs italic text-ink-faint">{{ f.source }}</span>
            </span>
          </label>
          <label v-if="proposal.existing && proposal.chapter && keep[n]" class="mt-1 ml-6 flex items-center gap-1.5 text-xs text-ink-dim">
            <input v-model="changing[n]" type="checkbox" :aria-label="`Happens in this chapter: ${f.fact}`" />
            Happens in this chapter: true from here on, not before
          </label>
        </li>
      </ul>
      <template v-if="proposal.role || proposal.look || proposal.aliases?.length">
        <h4 class="label mt-3">About them</h4>
        <ul class="flex flex-col gap-1.5">
          <li v-if="proposal.role">
            <label class="flex items-start gap-2 text-sm leading-snug">
              <input v-model="keepRole" type="checkbox" class="mt-1 shrink-0" />
              <span :class="keepRole ? '' : 'text-ink-faint line-through'"
                ><span class="text-ink-dim">Role:</span> {{ proposal.role }}</span
              >
            </label>
          </li>
          <li v-if="proposal.look">
            <label class="flex items-start gap-2 text-sm leading-snug">
              <input v-model="keepLook" type="checkbox" class="mt-1 shrink-0" />
              <span :class="keepLook ? '' : 'text-ink-faint line-through'"
                ><span class="text-ink-dim">Look:</span> {{ proposal.look }}</span
              >
            </label>
          </li>
          <li v-for="(a, n) in proposal.aliases" :key="a">
            <label class="flex items-start gap-2 text-sm leading-snug">
              <input v-model="keepAliases[n]" type="checkbox" class="mt-1 shrink-0" />
              <span :class="keepAliases[n] ? '' : 'text-ink-faint line-through'"
                ><span class="text-ink-dim">Also called:</span> {{ a }}</span
              >
            </label>
          </li>
        </ul>
        <p class="mt-1 text-2xs text-ink-faint">From the infobox.</p>
      </template>
      <template v-if="proposal.relationships?.length">
        <h4 class="label mt-3">Relationships</h4>
        <ul class="flex flex-col gap-1.5">
          <li v-for="(r, n) in proposal.relationships" :key="r.with">
            <label class="flex items-start gap-2 text-sm leading-snug">
              <input v-model="keepRel[n]" type="checkbox" class="mt-1 shrink-0" />
              <span :class="keepRel[n] ? '' : 'text-ink-faint line-through'">
                {{ r.with }}: {{ r.is }}
                <span class="mt-1 block border-l-2 border-line pl-2 font-serif text-xs italic text-ink-faint">{{ r.source }}</span>
              </span>
            </label>
          </li>
        </ul>
      </template>
      <template v-if="proposal.voice || proposal.lines?.length">
        <h4 class="label mt-3">Voice</h4>
        <label v-if="proposal.voice" class="flex items-start gap-2 text-sm leading-snug">
          <input v-model="keepVoice" type="checkbox" class="mt-1 shrink-0" />
          <span :class="keepVoice ? '' : 'text-ink-faint line-through'">{{ proposal.voice }}</span>
        </label>
        <ul class="mt-1 flex flex-col gap-1">
          <li v-for="(l, n) in proposal.lines" :key="l">
            <label class="flex items-start gap-2 font-serif text-sm italic leading-snug">
              <input v-model="keepLines[n]" type="checkbox" class="mt-1 shrink-0" />
              <span :class="keepLines[n] ? '' : 'text-ink-faint line-through'">“{{ l }}”</span>
            </label>
          </li>
        </ul>
      </template>
      <p v-if="proposal.link" class="mt-2 text-2xs text-ink-faint">
        From
        <a :href="proposal.link" target="_blank" rel="noopener" class="underline hover:text-ink">{{ short(proposal.link) }}</a>
        (CC BY-SA). The link is kept with the entry.
      </p>
    </template>
    <div class="mt-2 flex flex-wrap gap-2">
      <Dropdown
        v-if="entry && others.length"
        v-model="target"
        :options="[{ value: '', label: `As a new ${entry.kind}` }, ...others.map((x) => ({ value: x.name, label: `To ${x.name}` }))]"
        size="sm"
        class="w-auto max-w-56 text-xs"
        aria-label="Add as"
      />
      <button class="btn btn-primary btn-sm" :disabled="empty" @click="take">{{ label }}</button>
      <button class="btn btn-ghost btn-sm" @click="emit('skip')">Skip</button>
    </div>
  </li>
</template>
