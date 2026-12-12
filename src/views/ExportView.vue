<script setup lang="ts">
// Export: pick a format, see its first pages as they'll come out, check
// what's worth a look first, and download. Earlier exports are listed with
// how much the book has grown since.
import { computed, nextTick, ref, watch } from 'vue';
import { useRouter } from 'vue-router';
import FolderPreview from '../components/export/FolderPreview.vue';
import ManuscriptPreview from '../components/export/ManuscriptPreview.vue';
import Icon from '../components/Icon.vue';
import PagePager from '../components/pages/PagePager.vue';
import PageStage from '../components/pages/PageStage.vue';
import RadioCards from '../components/RadioCards.vue';
import SpinnerButton from '../components/SpinnerButton.vue';
import { useAutosave } from '../composables/useAutosave';
import { useDesignFont } from '../composables/useDesignFont';
import { exportsOf, useExport } from '../composables/useExport';
import { api } from '../lib/api';
import { flowHtml } from '../lib/pages';
import { preflight, type Check, type ExportFormat } from '../lib/preflight';
import { nf } from '../lib/text';
import { useApp } from '../stores/app';
import { useBook } from '../stores/book';

const app = useApp();
const book = useBook();
const router = useRouter();
const exportBook = useExport();
const busy = ref(false);

const FORMATS: { id: ExportFormat; label: string; hint: string; button: string; caption: string }[] = [
  {
    id: 'epub',
    label: 'EPUB for e-readers',
    hint: 'Uploads straight to Kindle Direct Publishing.',
    button: 'Download .epub',
    caption: 'Set in your page design. E-readers reflow the text to their screen, so lines and pages will differ.',
  },
  {
    id: 'docx',
    label: 'Manuscript (.docx)',
    hint: 'Standard manuscript format, for agents and editors.',
    button: 'Download .docx',
    caption: 'Times New Roman 12, double spaced, one-inch margins, a running header, each chapter on a new page.',
  },
  {
    id: 'zip',
    label: 'Book folder (.zip)',
    hint: 'Everything, to carry on on another computer.',
    button: 'Download .zip',
    caption: 'The whole book as it is now, written or not, with its bible, interview and design.',
  },
];
const format = ref<ExportFormat>('epub');
const chosen = computed(() => FORMATS.find((f) => f.id === format.value)!);

// ---------- the title page ----------
const meta = computed(() => book.book!.meta);
const title = ref(meta.value.title);
const author = ref(meta.value.author ?? '');
watch(meta, (m) => {
  title.value = m.title;
  author.value = m.author ?? '';
});
const save = useAutosave(
  async (p: { title?: string; author?: string }) => {
    await book.patchMeta(p);
    if (p.title !== undefined) await app.loadBooks();
  },
  700,
  app.fail,
);
const fields = ref<HTMLElement>();

// ---------- what goes in ----------
const written = computed(() => book.writtenChapters);
const words = computed(() => written.value.reduce((n, c) => n + book.wordsOf(c), 0));
const size = computed(() =>
  format.value === 'zip'
    ? `${book.chapters.length} ${book.unit(book.chapters.length === 1 ? 'chapter' : 'chapters')}, ${nf(words.value)} words`
    : `${written.value.length} ${book.unit(written.value.length === 1 ? 'chapter' : 'chapters')}, ${nf(words.value)} words`,
);

const checks = computed(() =>
  preflight(
    {
      title: title.value,
      author: author.value,
      wordTarget: meta.value.wordTarget ?? 0,
      unit: [book.unit('chapter'), book.unit('chapters')],
      chapters: book.chapters.map((c) => ({
        id: c.id,
        title: c.title,
        words: book.wordsOf(c),
        notes: c.marginNotes?.length ?? 0,
        drifted: book.planDrifted(c),
      })),
    },
    format.value,
  ),
);
const stopped = computed(() => checks.value.some((c) => c.level === 'stop'));
const ICON = { stop: 'warning', look: 'info', ok: 'check' } as const;
const TONE = { stop: 'text-bad', look: 'text-amber', ok: 'text-green' } as const;

function fix(c: Check) {
  const f = c.fix!;
  if (f.view === 'here') {
    const input = fields.value?.querySelector<HTMLInputElement>(c.id === 'title' ? '[data-field=title]' : '[data-field=author]');
    input?.focus();
    return;
  }
  if (f.tab) app.writingTab = f.tab;
  const params = { id: book.id, ...(f.chapter ? { chapter: f.chapter } : {}) };
  void router.push({ name: f.view, params });
}

const download = () => {
  busy.value = true;
  void exportBook(book.id, format.value, {
    words: words.value,
    chapters: format.value === 'zip' ? book.chapters.length : written.value.length,
  }).finally(() => (busy.value = false));
};

// ---------- earlier exports ----------
const history = computed(() => exportsOf(book.id));
const LABEL: Record<ExportFormat, string> = { epub: 'EPUB', docx: 'Manuscript', zip: 'Book folder' };
function when(iso: string) {
  const d = new Date(iso);
  const days = Math.floor((Date.now() - d.getTime()) / 86_400_000);
  const time = d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  if (days < 1 && d.getDate() === new Date().getDate()) return `today, ${time}`;
  if (days < 2) return `yesterday, ${time}`;
  return d.toLocaleDateString();
}
/** How the book has changed since the latest export in this format. */
const since = computed(() => {
  const last = history.value.find((e) => e.format === format.value);
  if (!last) return '';
  const d = words.value - last.words;
  return d === 0
    ? 'No new words since the last one.'
    : `${d > 0 ? '+' : '−'}${nf(Math.abs(d))} words since the last one, ${when(last.at)}.`;
});

// ---------- the EPUB preview: the page design, as Pages sets it ----------
const page = ref(0);
const pages = ref(1);
const design = computed(() => book.book!.design);
const assetUrl = (assetId: string) => api.assetUrl(book.id, assetId);
// A design set in an uploaded font shows in it here too.
useDesignFont(() => design.value.type.fontId, assetUrl);
const markup = computed(() =>
  flowHtml(written.value, book.chapters, {
    design: design.value,
    placements: book.book!.art.placements,
    assets: book.book!.assets,
    assetUrl,
    picture: meta.value.kind === 'picture',
  }),
);
const step = (dir: 1 | -1) => (page.value = Math.min(Math.max(0, page.value + dir), pages.value - 1));
watch(format, () => void nextTick(() => (page.value = 0)));
</script>

<template>
  <div class="mx-auto grid h-full min-h-0 max-w-7xl gap-6 p-5 lg:grid-cols-[24rem_minmax(0,1fr)] lg:p-8">
    <div class="flex min-w-0 flex-col gap-5 lg:overflow-y-auto lg:pr-1">
      <div>
        <h1 class="h-ui text-2xl">Export</h1>
        <p class="mt-1 text-sm text-ink-dim">Pick a format, check the preview, and download.</p>
      </div>

      <RadioCards v-model="format" :options="FORMATS" label="Format" columns="grid-cols-1" />

      <section ref="fields" class="flex flex-col gap-3" aria-label="Title page">
        <h2 class="label mb-0">Title page</h2>
        <label>
          <span class="text-xs text-ink-dim">Title</span>
          <input v-model="title" data-field="title" class="field" placeholder="Untitled" @input="save.schedule({ title: title.trim() })" />
        </label>
        <label>
          <span class="text-xs text-ink-dim">Author</span>
          <input
            v-model="author"
            data-field="author"
            class="field"
            placeholder="Your name, as it should appear"
            @input="save.schedule({ author: author.trim() })"
          />
        </label>
      </section>

      <div class="flex flex-col gap-1.5">
        <SpinnerButton variant="primary" class="self-start" :busy="busy" :disabled="stopped" @click="download">
          <Icon name="download" :size="16" /> {{ chosen.button }}
        </SpinnerButton>
        <p class="text-xs text-ink-faint" role="status">
          {{ stopped ? 'Nothing to export yet.' : size }}<template v-if="since && !stopped"> · {{ since }}</template>
        </p>
      </div>

      <section aria-label="Worth a look first">
        <h2 class="label">Worth a look first</h2>
        <ul class="flex flex-col gap-2">
          <li v-for="c in checks" :key="c.id" class="flex items-start gap-2 text-sm" :data-level="c.level">
            <Icon :name="ICON[c.level]" :size="15" class="mt-0.5 shrink-0" :class="TONE[c.level]" />
            <span class="flex-1 leading-snug" :class="c.level === 'ok' ? 'text-ink-dim' : ''">{{ c.text }}</span>
            <button v-if="c.fix" class="shrink-0 text-xs text-gold hover:underline" @click="fix(c)">{{ c.fix.label }}</button>
          </li>
        </ul>
      </section>

      <section v-if="history.length" aria-label="Earlier exports">
        <h2 class="label">Earlier exports</h2>
        <ul class="flex flex-col gap-1 text-xs">
          <li v-for="(e, i) in history" :key="i" class="flex items-baseline gap-2">
            <span class="w-20 shrink-0 font-medium text-ink">{{ LABEL[e.format] }}</span>
            <span class="flex-1 text-ink-dim">{{ when(e.at) }}</span>
            <span class="tabular-nums text-ink-faint">{{ nf(e.words) }} words</span>
          </li>
        </ul>
        <p class="mt-1.5 text-2xs text-ink-faint">Kept on this computer.</p>
      </section>
    </div>

    <!-- One size for every format, so switching formats moves nothing. -->
    <section
      class="panel grid h-[min(46rem,calc(100vh-7rem))] min-h-[28rem] max-sm:h-[36rem] max-sm:min-h-0 min-w-0 grid-rows-[auto_minmax(0,1fr)_auto] overflow-hidden"
      aria-label="Preview"
    >
      <header class="border-b border-line-soft px-4 py-2.5">
        <h2 class="text-sm font-medium">Preview · {{ chosen.label }}</h2>
        <!-- Two lines for every caption, so the preview below starts at the same place. -->
        <p class="line-clamp-2 min-h-[2lh] text-xs text-ink-faint">{{ chosen.caption }}</p>
      </header>
      <div class="min-h-0 min-w-0 bg-panel-2" :class="format === 'epub' ? '' : 'p-6'">
        <PageStage
          v-if="format === 'epub'"
          v-model:page="page"
          :design="design"
          :markup="markup"
          :chapters="book.chapters"
          :meta="{ title: title, author: author }"
          :spread="false"
          zoom="fit"
          :placements="book.book!.art.placements"
          :asset-url="assetUrl"
          @measured="pages = $event.pages"
          @step="step"
        />
        <ManuscriptPreview
          v-else-if="format === 'docx'"
          :title="title"
          :author="author"
          :words="words"
          :unit="book.unit('Chapter')"
          :first="written[0] ? { title: written[0].title, content: written[0].content } : null"
        />
        <FolderPreview v-else />
      </div>
      <!-- The same height under every format. -->
      <div class="h-12 overflow-hidden">
        <PagePager v-if="format === 'epub'" v-model="page" :pages="pages" :spread="false" :marks="[]" @step="step" />
        <p v-else class="flex h-full items-center border-t border-line-soft px-4 text-xs text-ink-faint">
          {{ format === 'docx' ? 'The title page and the first page.' : 'The files inside the zip.' }}
        </p>
      </div>
    </section>
  </div>
</template>
