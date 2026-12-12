<script setup lang="ts">
// The outline as a board: one column per act, a card per chapter. A card
// says how the chapter stands at a glance: whose eyes, which threads it
// sets up, moves or pays off, its words against the target, and whether
// the text has outgrown its summary. Drag a card to move it, or use
// Alt+arrows on a focused one.
//
// Given a refine proposal, the board shows that instead: the new chapters,
// the ones moved, those kept because they're written, and what would go.
//
// The columns are the acts themselves: name one in its header, pick its
// colour from the dot, remove it, or add one with the button above.
import { computed, nextTick, ref } from 'vue';
import type { Proposal } from '../../lib/api';
import { arrivals } from '../../lib/cast';
import { nameKey, nf } from '../../lib/text';
import type { Chapter, ThreadRole } from '../../lib/types';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import ChapterStatusDot from '../ChapterStatusDot.vue';
import Icon from '../Icon.vue';

const props = defineProps<{ proposal?: Proposal | null; busy?: boolean }>();
const emit = defineEmits<{ open: [id: string]; apply: []; discard: []; renote: [] }>();
const app = useApp();
const book = useBook();
const ROMAN = ['I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX', 'X'];
const MAX_ACTS = 8;
const roman = (i: number) => ROMAN[i] ?? String(i + 1);
/** The act whose colours are showing. */
const picking = ref<string | null>(null);

const ROLE: Record<ThreadRole, { mark: string; label: string }> = {
  setup: { mark: '○', label: 'sets up' },
  advance: { mark: '◐', label: 'moves on' },
  payoff: { mark: '●', label: 'pays off' },
};

// ---------- the book as it is ----------
const number = computed(() => new Map(book.chapters.map((c, i) => [c.id, i + 1])));
/** Who first comes into the story in each chapter. Writing keeps them out of the chapters before. */
const arriving = computed(() => arrivals(book.book?.bible.characters ?? [], book.chapters));
const columns = computed(() =>
  book.acts.map((act) => {
    const list = book.chapters.filter((c) => c.actId === act.id);
    const words = list.reduce((n, c) => n + book.wordsOf(c), 0);
    const target = list.reduce((n, c) => n + (c.wordTarget ?? 0), 0);
    return { act, list, words, target };
  }),
);

function health(c: Chapter) {
  const words = book.wordsOf(c);
  const target = c.wordTarget ?? 0;
  return {
    words,
    target,
    filled: target ? Math.min(1, words / target) : 0,
    over: target > 0 && words > target * 1.25,
    threads: book.threads.flatMap((t) => (t.chapters[c.id] ? [{ name: t.name, role: t.chapters[c.id]! }] : [])),
    drifted: book.planDrifted(c),
    notes: c.marginNotes?.length ?? 0,
    cast: book
      .castOf(c.id)
      .slice(0, 3)
      .map((x) => x.name.split(' ')[0])
      .join(', '),
  };
}

// ---------- moving cards ----------
const dragging = ref<string | null>(null);
/** Where a drop would land: an act, and a place among its chapters. */
const over = ref<{ actId: string; slot: number } | null>(null);

function dragStart(e: DragEvent, id: string) {
  dragging.value = id;
  e.dataTransfer?.setData('text/plain', id);
  if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move';
}
function dragOver(e: DragEvent, actId: string) {
  if (!dragging.value) return;
  e.preventDefault();
  const cards = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('[data-card]')].filter(
    (el) => el.dataset.card !== dragging.value,
  );
  const slot = cards.findIndex((el) => e.clientY < el.getBoundingClientRect().top + el.offsetHeight / 2);
  over.value = { actId, slot: slot < 0 ? cards.length : slot };
}
function drop() {
  const id = dragging.value;
  const at = over.value;
  dragging.value = over.value = null;
  if (id && at) book.placeInAct(id, at.actId, at.slot);
}
const dragEnd = () => (dragging.value = over.value = null);
/** The gap a drop would open, before the card at `slot` (or at the end). */
const gapAt = (actId: string, slot: number) => !!over.value && over.value.actId === actId && over.value.slot === slot;

/** Alt+↑/↓ within the act, Alt+←/→ to the act beside it; focus follows the card. */
async function moveByKey(e: KeyboardEvent, c: Chapter) {
  if (!e.altKey) return;
  const col = columns.value.findIndex((k) => k.act.id === c.actId);
  const at = columns.value[col]!.list.indexOf(c);
  let to: { actId: string; slot: number } | null = null;
  if (e.key === 'ArrowUp' && at > 0) to = { actId: c.actId, slot: at - 1 };
  if (e.key === 'ArrowDown' && at < columns.value[col]!.list.length - 1) to = { actId: c.actId, slot: at + 1 };
  const beside = columns.value[col + (e.key === 'ArrowLeft' ? -1 : e.key === 'ArrowRight' ? 1 : 0)];
  if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && beside && beside !== columns.value[col]) to = { actId: beside.act.id, slot: at };
  if (!to) return;
  e.preventDefault();
  book.placeInAct(c.id, to.actId, to.slot);
  await nextTick();
  document.querySelector<HTMLElement>(`[data-card="${c.id}"] .card-title`)?.focus();
}

// ---------- a proposal ----------
const KIND_LABEL = { new: 'New', moved: 'Moved', written: 'Written, kept', same: '' } as const;
const proposed = computed(() => {
  const p = props.proposal;
  if (!p) return null;
  const was = book.chapters.map((c) => nameKey(c.title));
  const written = new Set(book.writtenChapters.map((c) => nameKey(c.title)));
  const staying = new Set(p.chapters.map((c) => nameKey(c.title)));
  const cards = p.chapters.map((c, i) => {
    const key = nameKey(c.title);
    const before = was.indexOf(key);
    const kind: keyof typeof KIND_LABEL = before < 0 ? 'new' : written.has(key) ? 'written' : before !== i ? 'moved' : 'same';
    return { ...c, n: i + 1, act: Math.min(Math.max(c.act ?? 1, 1), p.acts.length), kind, from: before + 1 };
  });
  const leaving = book.chapters.filter((c) => !staying.has(nameKey(c.title)) && !written.has(nameKey(c.title)));
  const kept = book.writtenChapters.filter((c) => !staying.has(nameKey(c.title)));
  const count = p.chapters.length + kept.length;
  return {
    count,
    change: count - book.chapters.length,
    // Losing two or more, and at least a third of the outline: likely the model ran it together.
    alarming: leaving.length >= 2 && leaving.length * 3 >= book.chapters.length,
    columns: p.acts.map((a, i) => ({
      id: a.id || String(i),
      name: a.subtitle || `Act ${i + 1}`,
      list: cards.filter((c) => c.act === i + 1),
    })),
    leaving,
    kept,
    counts: {
      new: cards.filter((c) => c.kind === 'new').length,
      moved: cards.filter((c) => c.kind === 'moved').length,
    },
  };
});
</script>

<template>
  <!-- A proposal, laid out where it would go. -->
  <section v-if="proposed" aria-label="Proposed outline" class="flex flex-col gap-3">
    <div class="sticky top-0 z-10 flex flex-wrap items-center gap-3 rounded-r border border-active-line bg-wash p-3 text-sm" role="status">
      <span class="flex-1">
        <b>Proposed outline:</b>
        {{ proposed.count }} {{ book.units(proposed.count) }} · {{ proposal!.acts.length }} acts ({{
          proposed.change > 0 ? `+${proposed.change}` : proposed.change || 'same count'
        }}): {{ proposed.counts.new }} new, {{ proposed.counts.moved }} moved<template v-if="proposed.leaving.length"
          >, {{ proposed.leaving.length }} leaving</template
        >.
      </span>
      <button class="btn btn-primary btn-sm" :disabled="busy" @click="emit('apply')">Apply</button>
      <button class="btn btn-sm" @click="emit('renote')">Change the notes</button>
      <button class="btn btn-ghost btn-sm" @click="emit('discard')">Discard</button>
    </div>
    <div v-if="proposed.alarming" role="alert" class="rounded-r border border-amber/50 bg-wash p-3 text-sm">
      <b class="text-amber">This drops {{ proposed.leaving.length }} of your {{ book.chapters.length }} {{ book.unit('chapters') }}</b>:
      {{ proposed.leaving.map((c) => c.title).join(', ') }}. If that isn't what you asked for, the model may have run the outline together.
      Change the notes to set how many {{ book.unit('chapters') }} to aim for, or try a larger model.
    </div>
    <div class="board">
      <section v-for="col in proposed.columns" :key="col.id" class="column" :aria-label="col.name">
        <header class="column-head flex items-center gap-2">
          <span class="truncate">{{ col.name }}</span>
          <span class="text-ink-faint">{{ col.list.length }}</span>
        </header>
        <article v-for="c in col.list" :key="c.n" class="card" :class="`is-${c.kind}`">
          <div class="flex items-baseline gap-2">
            <span class="text-2xs text-ink-faint">{{ c.n }}</span>
            <span class="min-w-0 flex-1 truncate text-sm font-medium">{{ c.title }}</span>
            <span v-if="c.kind !== 'same'" class="tag" :class="`tag-${c.kind}`">
              {{ KIND_LABEL[c.kind] }}<template v-if="c.kind === 'moved'"> from {{ c.from }}</template>
            </span>
          </div>
          <p v-if="c.summary" class="mt-1 line-clamp-3 text-xs leading-relaxed text-ink-dim">{{ c.summary }}</p>
        </article>
      </section>
      <section v-if="proposed.kept.length || proposed.leaving.length" class="column leaving" aria-label="Not in the proposal">
        <header class="column-head"><span>Not in the proposal</span></header>
        <article v-for="c in proposed.kept" :key="c.id" class="card is-written">
          <span class="text-sm">{{ c.title }}</span>
          <span class="tag tag-written">Written, kept at the end</span>
        </article>
        <article v-for="c in proposed.leaving" :key="c.id" class="card is-leaving">
          <span class="text-sm line-through">{{ c.title }}</span>
          <span class="tag tag-leaving">Leaving</span>
        </article>
      </section>
    </div>
  </section>

  <!-- The book as it is. -->
  <div v-else class="flex flex-col gap-2">
    <!-- Above the columns, not after them, so it's in view however far they scroll. -->
    <div class="flex items-center justify-between">
      <h2 class="label mb-0">Acts</h2>
      <button v-if="book.acts.length < MAX_ACTS" class="btn btn-ghost btn-sm" title="A new act at the end" @click="book.addAct()">
        <Icon name="plus" :size="14" /> Add act
      </button>
    </div>
    <div class="board" role="list" aria-label="Acts">
      <section
        v-for="(col, a) in columns"
        :key="col.act.id"
        role="listitem"
        class="column group/col"
        :class="{ 'drop-here': over?.actId === col.act.id }"
        :style="{ '--act': `var(--${col.act.color || 'violet'})` }"
        :aria-label="col.act.subtitle || `Act ${roman(a)}`"
        @dragover="dragOver($event, col.act.id)"
        @drop.prevent="drop"
      >
        <header class="column-head">
          <div class="flex items-center gap-2 text-2xs font-normal uppercase tracking-wider text-ink-faint">
            <button
              class="size-2.5 shrink-0 rounded-full bg-[var(--act)] ring-offset-2 ring-offset-panel hover:ring-1 hover:ring-ink-dim"
              :aria-label="`Change the colour of act ${roman(a)}`"
              title="Change colour"
              @click="picking = picking === col.act.id ? null : col.act.id"
            />
            <span>Act {{ roman(a) }}</span>
            <span
              class="ml-auto normal-case tracking-normal"
              :title="col.target ? `${nf(col.words)} of ${nf(col.target)} words` : `${nf(col.words)} words`"
            >
              {{ nf(col.words) }}<template v-if="col.target"> / {{ nf(col.target) }}</template> words
            </span>
            <button
              v-if="book.acts.length > 1"
              class="opacity-0 transition-opacity hover:text-bad focus:opacity-100 group-hover/col:opacity-100"
              :aria-label="`Remove act ${roman(a)}`"
              @click="book.removeAct(col.act.id)"
            >
              <Icon name="close" :size="12" />
            </button>
          </div>
          <div
            v-if="picking === col.act.id"
            class="mt-1.5 flex flex-wrap gap-1.5"
            role="radiogroup"
            :aria-label="`Colour of act ${roman(a)}`"
          >
            <button
              v-for="c in app.catalog.actColors"
              :key="c"
              role="radio"
              :aria-checked="col.act.color === c"
              :aria-label="c"
              class="size-3.5 rounded-full ring-offset-2 ring-offset-panel"
              :class="col.act.color === c ? 'ring-2 ring-ink-dim' : ''"
              :style="{ background: `var(--${c})` }"
              @click="(book.updateAct(col.act.id, { color: c }), (picking = null))"
            />
          </div>
          <input
            :value="col.act.subtitle"
            class="mt-1 w-full rounded bg-transparent text-sm font-semibold text-ink outline-none placeholder:font-normal placeholder:text-ink-faint focus:bg-panel-2"
            placeholder="Name this act"
            :aria-label="`Name of act ${roman(a)}`"
            @change="book.updateAct(col.act.id, { subtitle: ($event.target as HTMLInputElement).value.trim() })"
            @keydown.enter="($event.target as HTMLInputElement).blur()"
          />
        </header>
        <template v-for="(c, i) in col.list" :key="c.id">
          <div v-if="gapAt(col.act.id, i)" class="gap" />
          <article
            :data-card="c.id"
            class="card"
            :class="{ lifted: dragging === c.id }"
            draggable="true"
            @dragstart="dragStart($event, c.id)"
            @dragend="dragEnd"
          >
            <div class="flex items-baseline gap-2">
              <span class="text-2xs text-ink-faint">{{ number.get(c.id) }}</span>
              <button
                class="card-title min-w-0 flex-1 truncate text-left text-sm font-medium hover:text-gold"
                :aria-label="`${number.get(c.id)}. ${c.title}`"
                title="Open to write · Alt+arrows to move"
                @click="emit('open', c.id)"
                @keydown="moveByKey($event, c)"
              >
                {{ c.title || 'Untitled' }}
              </button>
              <ChapterStatusDot v-if="book.statusOf(c) !== 'planned'" :status="book.statusOf(c)" class="size-2" />
            </div>
            <p class="mt-1 line-clamp-3 text-xs leading-relaxed" :class="c.summary ? 'text-ink-dim' : 'italic text-ink-faint'">
              {{ c.summary || 'No summary yet.' }}
            </p>
            <div class="mt-2 flex flex-wrap items-center gap-1.5 text-2xs">
              <span v-if="c.pov" class="tag" title="Point of view"><Icon name="chat" :size="10" /> {{ c.pov }}</span>
              <span v-else-if="health(c).cast" class="tag" title="Who's in it">{{ health(c).cast }}</span>
              <span
                v-if="arriving.get(c.id)?.length"
                class="tag"
                title="First appearance in the story. Writing keeps them out of the chapters before."
                :aria-label="`Entrances in ${c.title || 'Untitled'}`"
                >Enters: {{ arriving.get(c.id)!.join(', ') }}</span
              >
              <span
                v-for="t in health(c).threads"
                :key="t.name"
                class="tag"
                :title="`${t.name}: this ${book.unit('chapter')} ${ROLE[t.role].label}`"
                >{{ ROLE[t.role].mark }} {{ t.name }}</span
              >
              <span v-if="health(c).drifted" class="tag tag-warn" title="The text has moved on since the summary">Summary behind</span>
              <span v-if="health(c).notes" class="tag" :title="`${health(c).notes} margin notes`"
                ><Icon name="pin" :size="10" /> {{ health(c).notes }}</span
              >
            </div>
            <div v-if="health(c).target || health(c).words" class="mt-2 flex items-center gap-2 text-2xs text-ink-faint">
              <span v-if="health(c).target" class="h-1 flex-1 overflow-hidden rounded-full bg-line-soft">
                <span
                  class="block h-full rounded-full"
                  :class="health(c).over ? 'bg-amber' : 'bg-teal'"
                  :style="{ width: `${health(c).filled * 100}%` }"
                />
              </span>
              <span>{{ nf(health(c).words) }}<template v-if="health(c).target"> / {{ nf(health(c).target) }}</template> words</span>
            </div>
          </article>
        </template>
        <div v-if="gapAt(col.act.id, col.list.length)" class="gap" />
        <p v-if="!col.list.length && !over" class="px-1 py-6 text-center text-xs text-ink-faint">Drag a {{ book.unit('chapter') }} here.</p>
      </section>
    </div>
  </div>
</template>

<style scoped>
.board {
  display: flex;
  align-items: flex-start;
  gap: 0.75rem;
  overflow-x: auto;
  padding-bottom: 0.25rem;
}
.column {
  flex: 1 0 15rem;
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  min-height: 8rem;
  padding: 0.6rem;
  border: 1px solid var(--line-soft);
  border-radius: var(--radius, 10px);
  background: var(--panel);
  transition: border-color 0.15s;
}
.column.drop-here {
  border-color: var(--gold);
}
.column.leaving {
  border-style: dashed;
}
.column-head {
  border-top: 3px solid var(--act, transparent);
  margin: -0.6rem -0.6rem 0;
  padding: 0.5rem 0.75rem 0.4rem;
  border-radius: var(--radius, 10px) var(--radius, 10px) 0 0;
  font-size: 0.75rem;
  font-weight: 600;
  color: var(--ink-dim);
}
.card {
  padding: 0.6rem 0.7rem;
  border: 1px solid var(--line-soft);
  border-radius: 8px;
  background: var(--card);
  cursor: grab;
}
.card:hover {
  border-color: var(--active-line);
}
.card.lifted {
  opacity: 0.4;
}
.card.is-new {
  border-color: color-mix(in srgb, var(--green) 55%, transparent);
}
.card.is-moved {
  border-color: color-mix(in srgb, var(--amber) 55%, transparent);
}
.card.is-written {
  border-color: color-mix(in srgb, var(--violet) 55%, transparent);
}
.card.is-leaving {
  opacity: 0.6;
}
.gap {
  height: 2.5rem;
  border: 1px dashed var(--gold);
  border-radius: 8px;
  background: var(--active);
}
.tag {
  display: inline-flex;
  align-items: center;
  gap: 0.25rem;
  padding: 0.05rem 0.4rem;
  border-radius: 999px;
  background: var(--panel-2);
  color: var(--ink-dim);
  white-space: nowrap;
}
.tag-warn {
  color: var(--amber);
}
.tag-new {
  color: var(--green);
}
.tag-moved {
  color: var(--amber);
}
.tag-written {
  color: var(--violet);
}
.tag-leaving {
  color: var(--red, var(--amber));
}
</style>
