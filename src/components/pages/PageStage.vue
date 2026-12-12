<script setup lang="ts">
// The pages on screen. The flow holds the whole text in columns one page
// wide (see src/lib/pages.ts); sheets are drawn behind the pages in view and
// the flow slides under them. After every layout change the flow is measured
// for how many pages it made and where each chapter starts.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { applyArtShapes } from '../../composables/useArtShapes';
import {
  furniture,
  geometry,
  isRecto,
  leftMargin,
  pageAt,
  paperData,
  paperVars,
  spreadWidth,
  visiblePages,
  type Mark,
} from '../../lib/pages';
import type { Chapter, Design, Placement } from '../../lib/types';
import { useBook } from '../../stores/book';
import '../../styles/pages.css';

export type Zoom = 'fit' | 'width' | number;

const props = defineProps<{
  design: Design;
  markup: string;
  chapters: Chapter[];
  meta: { title: string; author?: string };
  spread: boolean;
  zoom: Zoom;
  placements: Placement[];
  assetUrl: (assetId: string) => string;
}>();
const page = defineModel<number>('page', { required: true });
const emit = defineEmits<{ measured: [{ pages: number; marks: Mark[] }]; step: [dir: 1 | -1] }>();

const stage = ref<HTMLElement>();
const flow = ref<HTMLElement>();
const pages = ref(1);
const marks = ref<Mark[]>([]);

const geo = computed(() => geometry(props.design));
const vars = computed(() => paperVars(props.design, geo.value));
const book = useBook();
const data = computed(() => paperData(props.design));
const spreadW = computed(() => spreadWidth(geo.value, props.spread));

// The room the paper has, clamped to the viewport: the stage's own content
// must not feed back into the size the page is fitted to.
const space = ref({ w: 800, h: 600 });
const fitAll = computed(() => Math.min(space.value.w / spreadW.value, space.value.h / geo.value.pageH));
const scale = computed(() => (props.zoom === 'fit' ? fitAll.value : props.zoom === 'width' ? space.value.w / spreadW.value : props.zoom));

const shown = computed(() => visiblePages(page.value, props.spread));
const first = computed(() => shown.value.find((p) => p !== null) ?? 0);
// The first spread is a blank page on the left and page 1 on the right.
const origin = computed(() => (shown.value[0] === null ? spreadW.value - geo.value.pageW : 0) + leftMargin(geo.value, first.value));
// Zoomed past the width, the first spread would open on its blank left half:
// scroll to page 1 instead.
watch([scale, () => shown.value[0] === null], ([, blankFirst]) => {
  if (!blankFirst) return;
  void nextTick(() => {
    const el = stage.value;
    if (el && el.scrollWidth > el.clientWidth) el.scrollLeft = el.scrollWidth - el.clientWidth;
  });
});
const sheets = computed(() =>
  shown.value.map((i) =>
    i === null
      ? { key: 'blank', blank: true, left: 0, recto: false, head: null, folio: null }
      : {
          key: String(i),
          blank: false,
          left: origin.value + (i - first.value) * geo.value.step - leftMargin(geo.value, i),
          recto: isRecto(i),
          ...furniture(i, props.design, props.meta, marks.value),
        },
  ),
);
const flowX = computed(() => origin.value - first.value * geo.value.step);

function measure() {
  const f = flow.value;
  if (!f) return;
  const base = f.getBoundingClientRect().left;
  const col = (el: Element) => pageAt(el.getBoundingClientRect().left, base, scale.value, geo.value);
  const end = f.querySelector('.pg-end');
  pages.value = end ? Math.max(1, col(end) + 1) : 1;
  const titles = new Map(props.chapters.map((c) => [c.id, c.title]));
  marks.value = [...f.querySelectorAll<HTMLElement>('.pg-opening')].map((el) => ({
    chapterId: el.dataset.ch ?? '',
    title: titles.get(el.dataset.ch ?? '') ?? '',
    page: col(el),
  }));
  if (page.value > pages.value - 1) page.value = pages.value - 1;
  emit('measured', { pages: pages.value, marks: marks.value });
}

// Measure after the browser lays out the text. Pictures with traced shapes
// arrive once their images decode and reflow the text, so measure again then.
let frame = 0;
function relayout() {
  cancelAnimationFrame(frame);
  void nextTick(() => {
    frame = requestAnimationFrame(async () => {
      measure();
      if (flow.value && (await applyArtShapes(flow.value, props.placements, props.assetUrl))) measure();
    });
  });
}
watch([() => props.markup, vars, data, () => props.spread], relayout, { immediate: true });

let observer: ResizeObserver | undefined;
const onLoad = () => relayout();
onMounted(() => {
  observer = new ResizeObserver(() => {
    const el = stage.value!;
    const vw = document.documentElement.clientWidth;
    const vh = document.documentElement.clientHeight;
    space.value = { w: Math.max(120, Math.min(el.clientWidth, vw) - 32), h: Math.max(120, Math.min(el.clientHeight, vh) - 32) };
  });
  observer.observe(stage.value!);
  // Pictures and web fonts arriving change the layout.
  flow.value?.addEventListener('load', onLoad, true);
  void document.fonts?.ready.then(onLoad);
  document.fonts?.addEventListener?.('loadingdone', onLoad);
});
onBeforeUnmount(() => {
  observer?.disconnect();
  cancelAnimationFrame(frame);
  document.fonts?.removeEventListener?.('loadingdone', onLoad);
});

// A quick, mostly sideways flick turns the page; a slow drag or a scroll
// doesn't.
let swipe: { x: number; y: number; at: number } | null = null;
function touchStart(e: TouchEvent) {
  const p = e.touches.length === 1 ? e.touches[0] : undefined;
  swipe = p ? { x: p.clientX, y: p.clientY, at: performance.now() } : null;
}
function touchEnd(e: TouchEvent) {
  const from = swipe;
  swipe = null;
  const p = e.changedTouches[0];
  if (!from || !p) return;
  const across = p.clientX - from.x;
  const down = p.clientY - from.y;
  const flick = performance.now() - from.at < 600 && Math.abs(across) > 40 && Math.abs(across) > 1.5 * Math.abs(down);
  if (flick) emit('step', across < 0 ? 1 : -1);
}
</script>

<template>
  <div
    ref="stage"
    class="grid min-h-0 min-w-0 overflow-auto bg-bg p-4 [place-items:safe_center] max-md:p-2"
    :class="scale > fitAll ? '[align-items:safe_start]' : ''"
    @touchstart.passive="touchStart"
    @touchend.passive="touchEnd"
  >
    <div
      class="pg-paper"
      v-bind="{ ...data, ...book.langAttrs }"
      :style="{ ...vars, width: `${Math.ceil(spreadW * scale)}px`, height: `${Math.ceil(geo.pageH * scale)}px` }"
      data-testid="paper"
    >
      <div class="pg-scaled" :style="{ width: `${spreadW}px`, height: `${geo.pageH}px`, transform: `scale(${scale})` }">
        <div
          v-for="s in sheets"
          :key="s.key"
          class="pg-sheet"
          :class="[s.blank ? 'blank' : s.recto ? 'recto' : 'verso']"
          :style="{ left: `${s.left}px` }"
        >
          <div v-if="s.head" class="pg-head">{{ s.head }}</div>
          <div v-if="s.folio" class="pg-folio" :class="design.furniture.folio">{{ s.folio }}</div>
        </div>
        <!-- eslint-disable-next-line vue/no-v-html -- built and escaped by lib/pages.ts -->
        <div ref="flow" class="pg-flow" :style="{ transform: `translateX(${flowX}px)` }" v-html="markup" />
      </div>
    </div>
  </div>
</template>
