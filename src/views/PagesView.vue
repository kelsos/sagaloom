<script setup lang="ts">
// The book as printed pages, and the designer that sets them (design.json).
// There is no panel for placing art yet, but art already placed in a book
// is laid out on the pages.
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import Icon from '../components/Icon.vue';
import DesignPanel from '../components/pages/DesignPanel.vue';
import PagePager from '../components/pages/PagePager.vue';
import PageStage, { type Zoom } from '../components/pages/PageStage.vue';
import SegButtons from '../components/SegButtons.vue';
import { useDesignFont } from '../composables/useDesignFont';
import { api } from '../lib/api';
import { flowHtml, paperData, paperVars, geometry, printPageCss, type Mark } from '../lib/pages';
import { useBook } from '../stores/book';
import { useDesign } from '../stores/design';

const book = useBook();

const designer = useDesign();
onMounted(() => void designer.loadCatalog());

const scope = ref<'chapter' | 'book'>('chapter');
const zoom = ref<Zoom>('fit');
// One page at a time on a phone, with the panel shut; a full spread on anything wider.
const spread = ref(window.matchMedia('(min-width: 900px)').matches);
const panel = ref(window.matchMedia('(min-width: 1100px)').matches);
const page = ref(0);
const pages = ref(1);
const marks = ref<Mark[]>([]);

const b = computed(() => book.book!);
const design = computed(() => b.value.design);
const assetUrl = (assetId: string) => api.assetUrl(b.value.meta.id, assetId);
const current = computed(() => book.chapter(book.chapterId) ?? book.chapters[0] ?? null);
const shown = computed(() => (scope.value === 'book' ? book.chapters : current.value ? [current.value] : []));
const markup = computed(() =>
  flowHtml(shown.value, book.chapters, {
    design: design.value,
    placements: b.value.art.placements,
    assets: b.value.assets,
    assetUrl,
    picture: b.value.meta.kind === 'picture',
  }),
);
watch([scope, () => book.chapterId], () => (page.value = 0));

function measured(m: { pages: number; marks: Mark[] }) {
  pages.value = m.pages;
  marks.value = m.marks;
}
const go = (n: number) => (page.value = Math.min(Math.max(0, n), pages.value - 1));
const step = (dir: 1 | -1) => go(page.value + (spread.value && page.value > 0 ? 2 : 1) * dir);

useDesignFont(() => design.value.type.fontId, assetUrl);

function onKey(e: KeyboardEvent) {
  if ((e.target as HTMLElement).matches('input, textarea, select') || book.conflict) return;
  const keys: Record<string, () => void> = {
    ArrowRight: () => step(1),
    PageDown: () => step(1),
    ArrowLeft: () => step(-1),
    PageUp: () => step(-1),
    Home: () => go(0),
    End: () => go(pages.value - 1),
  };
  if (keys[e.key]) {
    e.preventDefault();
    keys[e.key]!();
  }
}
onMounted(() => window.addEventListener('keydown', onKey));
onBeforeUnmount(() => window.removeEventListener('keydown', onKey));

// To print, the pages become plain blocks that @page breaks at the trim
// size: a printer can't follow CSS columns from one sheet to the next.
const printing = ref(false);
const printVars = computed(() => paperVars(design.value, geometry(design.value)));
function print() {
  const style = document.getElementById('pg-print-page') ?? Object.assign(document.createElement('style'), { id: 'pg-print-page' });
  style.textContent = printPageCss(design.value);
  document.head.appendChild(style);
  printing.value = true;
  document.body.classList.add('printing');
  const done = () => {
    document.body.classList.remove('printing');
    printing.value = false;
    window.removeEventListener('afterprint', done);
  };
  window.addEventListener('afterprint', done);
  setTimeout(() => window.print(), 60);
}

const zooms = [
  ['fit', 'Fit'],
  ['width', 'Width'],
  [1, '100%'],
  [1.6, '160%'],
] as const;
const scopes = [
  ['chapter', `This ${book.unit('chapter')}`],
  ['book', 'Whole book'],
] as const;
</script>

<template>
  <div class="grid h-full min-h-0 min-w-0" :class="panel ? 'lg:grid-cols-[minmax(0,1fr)_340px]' : 'grid-cols-1'">
    <div class="grid min-h-0 min-w-0 grid-rows-[auto_minmax(0,1fr)_auto]">
      <div class="flex flex-wrap items-center gap-2 border-b border-line-soft bg-panel px-4 py-2.5 max-md:px-2.5">
        <SegButtons v-model="scope" :options="scopes" label="Show" />
        <SegButtons v-model="zoom" :options="zooms" label="Zoom" />
        <button
          type="button"
          class="rounded-md border px-2.5 py-1 text-xs"
          :class="spread ? 'chosen' : 'border-line text-ink-dim hover:text-ink'"
          :aria-pressed="spread"
          title="Two pages side by side"
          @click="spread = !spread"
        >
          Spread
        </button>
        <div class="flex-1" />
        <button type="button" class="btn btn-ghost btn-sm" title="Print or make a PDF" @click="print">
          <Icon name="print" :size="14" /> Print / PDF
        </button>
        <button type="button" class="btn btn-sm" :class="['btn-ghost', panel && 'chosen']" :aria-pressed="panel" @click="panel = !panel">
          <Icon name="design" :size="14" /> Design
        </button>
      </div>
      <PageStage
        v-model:page="page"
        :design="design"
        :markup="markup"
        :chapters="book.chapters"
        :meta="b.meta"
        :spread="spread"
        :zoom="zoom"
        :placements="b.art.placements"
        :asset-url="assetUrl"
        @measured="measured"
        @step="step"
      />
      <PagePager v-model="page" :pages="pages" :spread="spread" :marks="scope === 'book' ? marks : []" @step="step" />
    </div>

    <aside
      v-if="panel"
      class="flex min-h-0 flex-col border-l border-line-soft bg-panel max-lg:fixed max-lg:inset-x-0 max-lg:top-[32%] max-lg:bottom-0 max-lg:z-40 max-lg:rounded-t-2xl max-lg:border-t max-lg:border-l-0 max-lg:shadow-2xl"
      aria-label="Design"
    >
      <header class="flex items-center justify-between border-b border-line-soft px-4 py-2.5">
        <h2 class="h-ui text-base">Design</h2>
        <button class="btn btn-ghost btn-sm" aria-label="Close the designer" @click="panel = false"><Icon name="close" /></button>
      </header>
      <DesignPanel v-if="designer.catalog" />
    </aside>

    <Teleport to="body">
      <!-- eslint-disable-next-line vue/no-v-html -- built and escaped by lib/pages.ts -->
      <div v-if="printing" class="pg-print" v-bind="{ ...paperData(design), ...book.langAttrs }" :style="printVars" v-html="markup" />
    </Teleport>
  </div>
</template>
