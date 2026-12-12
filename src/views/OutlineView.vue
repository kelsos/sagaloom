<script setup lang="ts">
import Icon from '../components/Icon.vue';
import { computed, nextTick, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import ActionMenu, { type MenuAction } from '../components/ActionMenu.vue';
import ActBar from '../components/outline/ActBar.vue';
import ArcBoard from '../components/outline/ArcBoard.vue';
import IndexCards from '../components/outline/IndexCards.vue';
import OutlineList from '../components/outline/OutlineList.vue';
import OutlineBoard from '../components/outline/OutlineBoard.vue';
import OutlineMap from '../components/outline/OutlineMap.vue';
import type { Proposal } from '../lib/api';
import HistoryModal from '../components/outline/HistoryModal.vue';
import FindReplace from '../components/outline/FindReplace.vue';
import RefineModal from '../components/outline/RefineModal.vue';
import ThreadBoard from '../components/outline/ThreadBoard.vue';
import TimelineView from '../components/outline/TimelineView.vue';
import PacingView from '../components/outline/PacingView.vue';
import KitModal from '../components/outline/KitModal.vue';
import MilestonesModal from '../components/outline/MilestonesModal.vue';
import DeadlineCard from '../components/outline/DeadlineCard.vue';
import PlanError from '../components/PlanError.vue';
import ReadPlans from '../components/outline/ReadPlans.vue';
import SpinnerButton from '../components/SpinnerButton.vue';
import StatGrid from '../components/StatGrid.vue';
import { useBookStats } from '../composables/useBookStats';
import { useStoredRef } from '../composables/useStoredRef';
import { useCommands } from '../composables/useCommands';
import { nf } from '../lib/text';
import { writeRoute } from '../router';
import StoryBrief from '../components/outline/StoryBrief.vue';
import { isSmallModel, useApp } from '../stores/app';
import { useBook } from '../stores/book';

const app = useApp();
const book = useBook();
const route = useRoute();
const router = useRouter();
const refining = ref(false);
const showHistory = ref(false);
const finding = ref(false);
const kitOpen = ref(false);
const milestonesOpen = ref(false);
const { total, average, pacing, stat } = useBookStats();

// "Open the brief" from beside the interview (?brief): open it, bring it
// into view, and drop the query so a reload doesn't do it again.
const briefOpen = ref(false);
const briefAnchor = ref<HTMLElement>();
watch(
  () => route.query.brief,
  async (want) => {
    if (want === undefined) return;
    briefOpen.value = true;
    await nextTick();
    briefAnchor.value?.scrollIntoView({ block: 'start', behavior: 'smooth' });
    void router.replace({ query: {} });
  },
  { immediate: true },
);

// A book with acts opens on the board, one column per act; one without
// (spreads, stories) on the map, where cards sit wherever they're put. On a
// phone the stacked list reads better.
type Mode = 'board' | 'map' | 'list' | 'cards' | 'time' | 'pace';
const stored = useStoredRef<Mode>('sagaloom.outlineMode', window.matchMedia('(max-width: 860px)').matches ? 'list' : 'board');
const mode = computed<Mode>({
  get: () => {
    const m = stored.value;
    if (m === 'board' || m === 'map') return book.kind?.hasActs ? 'board' : 'map';
    return modes.value.includes(m) ? m : 'list';
  },
  set: (m) => (stored.value = m),
});

const modes = computed((): Mode[] => (book.kind?.hasActs ? ['board', 'list', 'cards', 'time', 'pace'] : ['map', 'list', 'cards']));
const modeLabel: Record<Mode, string> = { board: 'Board', map: 'Map', list: 'List', cards: 'Cards', time: 'Time', pace: 'Pacing' };

// A refine proposal, shown on the board until it's applied or let go; the
// notes it came from, to change them.
const proposal = ref<{ proposal: Proposal; notes: string; target: string } | null>(null);
const applying = ref(false);
function proposed(p: Proposal, notes: string, target: string) {
  refining.value = false;
  proposal.value = { proposal: p, notes, target };
  mode.value = 'board';
}
async function applyProposal() {
  applying.value = true;
  try {
    await book.acceptRefine(proposal.value!.proposal);
    proposal.value = null;
  } catch (e) {
    app.fail(e);
  } finally {
    applying.value = false;
  }
}
function renote() {
  refining.value = true;
}
// The everyday views stay on the bar; the rest wait in one menu.
const tools = computed((): MenuAction[] => [
  { label: 'Find and replace', icon: 'search', run: () => (finding.value = true) },
  { label: 'History', icon: 'history', run: () => (showHistory.value = true) },
  {
    label: 'Check the book',
    busy: !!book.sweep?.running,
    disabled: !book.writtenChapters.length,
    run: () => (book.sweepShown = true),
  },
  ...(book.kind?.hasActs ? [{ label: 'Submission kit', run: () => (kitOpen.value = true) }] : []),
  { label: 'Milestones', run: () => (milestonesOpen.value = true) },
  ...(book.kind?.hasActs ? [{ label: 'Rework the outline…', run: () => (refining.value = true) }] : []),
]);

const building = computed(() => book.building.running);
const smallModel = computed(() => isSmallModel(app.models.find((m) => m.name === app.model)));
/** Interview answers given since the outline was last built. */
const behind = computed(() => book.answeredCount - (book.book?.meta.outlineBuiltAnswers ?? 0));
const summary = computed(() => {
  const n = book.chapters.length;
  if (!n) return `No ${book.unit('chapters')} yet`;
  const detail = book.kind?.hasActs ? `${book.acts.length} acts` : `about ${book.band?.words} words each`;
  return `${n} ${book.units(n)} · ${detail}`;
});
const stats = computed(() => [
  stat(nf(total.value), 'Total words'),
  stat(book.chapters.length, book.unit('Chapters')),
  ...(book.kind?.hasActs ? [stat(book.acts.length, 'Acts')] : []),
  stat(average.value ? `~${nf(average.value)}` : '—', `Words per ${book.unit('chapter')}`),
  stat(pacing.value, 'Pacing'),
  stat(`${book.chapters.filter((c) => book.statusOf(c) === 'done').length} / ${book.chapters.length}`, 'Done'),
]);

const open = (id: string) => router.push(writeRoute(book.id, id));

useCommands(() => [
  { id: 'o:replace', label: 'Find and replace', group: 'Action', run: () => (finding.value = true) },
  { id: 'o:history', label: 'History of changes', group: 'Action', run: () => (showHistory.value = true) },
  { id: 'o:map', label: 'Show the map', group: 'Action', run: () => (mode.value = 'map') },
  { id: 'o:list', label: 'Show the list', group: 'Action', run: () => (mode.value = 'list') },
  ...(book.kind?.hasActs
    ? [
        { id: 'o:time', label: 'Show the timeline', group: 'Action', run: () => (mode.value = 'time') },
        { id: 'o:pace', label: 'Show the pacing', group: 'Action', run: () => (mode.value = 'pace') },
        { id: 'o:kit', label: 'Submission kit: synopsis, blurb, query', group: 'Action', run: () => (kitOpen.value = true) },
      ]
    : []),
  { id: 'o:check', label: 'Check the whole book', group: 'Action', run: () => (book.sweepShown = true) },
  { id: 'o:milestones', label: 'Milestones', group: 'Action', run: () => (milestonesOpen.value = true) },
]);

async function addByHand() {
  const id = await book.addChapter();
  if (id) await open(id);
}

// A new book with a premise lands here asking for its first question.
onMounted(() => {
  if (route.query.interview) {
    void router.replace({ query: {} });
    void book.askNext();
  }
});
</script>

<template>
  <div class="mx-auto flex max-w-6xl flex-col gap-5 p-5 lg:p-8">
    <div>
      <h1 class="h-ui text-2xl">{{ book.kind?.structureTitle }}</h1>
      <p class="mt-1 text-sm text-ink-dim">{{ summary }}</p>
    </div>
    <ReadPlans />
    <div v-if="book.chapters.length" class="flex flex-wrap items-center gap-2">
      <div class="flex overflow-hidden rounded-lg border border-line" role="group" aria-label="View">
        <button
          v-for="m in modes"
          :key="m"
          class="px-3 py-1 text-xs"
          :class="mode === m ? 'chosen' : 'text-ink-dim hover:text-ink'"
          :aria-pressed="mode === m"
          @click="mode = m"
        >
          {{ modeLabel[m] }}
        </button>
      </div>
      <button
        v-if="mode === 'map' && !book.kind?.hasActs"
        class="btn btn-ghost btn-sm"
        @click="(book.autoLayout(), app.toast('Arranged.'))"
      >
        Auto-arrange
      </button>
      <div class="flex-1" />
      <ActionMenu label="Tools" icon="more" :actions="tools" />
      <SpinnerButton size="sm" :busy="building" @click="book.buildStructure(true)"
        ><Icon name="refresh" :size="14" /> {{ book.kind?.rebuildLabel }}</SpinnerButton
      >
    </div>

    <div v-if="building && book.building.label" class="flex items-center gap-3 text-sm text-gold">
      <span><span class="spin" /> {{ book.building.label }}</span>
      <button class="btn btn-ghost btn-sm" @click="book.stopBuild()"><Icon name="stop" :size="12" /> Stop</button>
    </div>
    <PlanError scope="outline" />
    <p v-if="smallModel" class="text-xs text-ink-faint">
      {{ app.model }} is a small model. If an outline comes back with odd titles or too few {{ book.unit('chapters') }}, a 7B or larger
      model plans more reliably.
    </p>

    <div
      v-if="book.chapters.length && behind > 0"
      class="flex flex-wrap items-center gap-3 rounded-r border border-active-line bg-wash p-3 text-sm"
    >
      <span class="flex-1">
        <b>{{ behind }} new answer{{ behind === 1 ? '' : 's' }}</b> in the interview since the outline was made. Rebuild to bring
        {{ behind === 1 ? 'it' : 'them' }} into the structure and the bible.
      </span>
      <SpinnerButton variant="primary" size="sm" :busy="building" @click="book.buildStructure(true)"
        ><Icon name="refresh" :size="14" /> Rebuild now</SpinnerButton
      >
    </div>

    <div
      v-if="book.briefMoved"
      class="flex flex-wrap items-center gap-3 rounded-r border border-active-line bg-wash p-3 text-sm"
      role="status"
    >
      <span class="flex-1">The story brief has changed since this {{ book.kind?.hasActs ? 'outline' : 'plan' }} was built.</span>
      <SpinnerButton variant="primary" size="sm" :busy="building" @click="book.buildStructure(true)"
        ><Icon name="refresh" :size="14" /> Rebuild from the brief</SpinnerButton
      >
    </div>

    <div ref="briefAnchor">
      <StoryBrief v-if="!book.chapters.length" />
      <details
        v-else-if="book.briefVersions.length"
        class="group"
        :open="briefOpen"
        @toggle="briefOpen = ($event.target as HTMLDetailsElement).open"
      >
        <summary class="cursor-pointer text-sm text-ink-dim hover:text-ink">Story brief</summary>
        <StoryBrief class="mt-2" />
      </details>
    </div>

    <div v-if="!book.chapters.length" class="panel flex flex-col items-center gap-3 p-10 text-center">
      <h2 class="h-ui text-xl">{{ book.kind?.emptyTitle }}</h2>
      <p class="max-w-md text-ink-dim">{{ book.kind?.emptyHint }}</p>
      <div class="flex flex-wrap justify-center gap-2">
        <SpinnerButton variant="primary" :busy="building" :busy-label="book.building.label" @click="book.buildStructure()">
          {{ book.kind?.buildLabel }} <Icon name="next" :size="16" />
        </SpinnerButton>
        <button class="btn xl:hidden" @click="app.drawer = 'context'">Open the interview</button>
        <button class="btn" @click="addByHand">Or add a {{ book.unit('chapter') }} by hand</button>
      </div>
    </div>

    <template v-else>
      <!-- On the board, the columns are the acts. -->
      <ActBar v-if="book.kind?.hasActs && mode !== 'board' && !proposal" />
      <OutlineBoard
        v-if="mode === 'board' || proposal"
        :proposal="proposal?.proposal"
        :busy="applying"
        @open="open"
        @apply="applyProposal"
        @discard="proposal = null"
        @renote="renote"
      />
      <OutlineMap v-else-if="mode === 'map'" @open="open" />
      <IndexCards v-else-if="mode === 'cards'" />
      <TimelineView v-else-if="mode === 'time' && book.kind?.hasActs" @open="open" />
      <PacingView v-else-if="mode === 'pace' && book.kind?.hasActs" @open="open" />
      <OutlineList v-else @open="open" />
      <ThreadBoard v-if="book.kind?.hasActs" />
      <ArcBoard v-if="book.kind?.hasActs" />
      <StatGrid :stats="stats" />
      <DeadlineCard />
    </template>

    <RefineModal
      v-if="refining"
      :initial-notes="proposal?.notes"
      :initial-target="proposal?.target"
      @close="refining = false"
      @proposed="proposed"
    />
    <HistoryModal v-if="showHistory" @close="showHistory = false" />
    <FindReplace v-if="finding" @close="finding = false" @open="open" />
    <KitModal v-if="kitOpen" @close="kitOpen = false" />
    <MilestonesModal v-if="milestonesOpen" @close="milestonesOpen = false" />
  </div>
</template>
