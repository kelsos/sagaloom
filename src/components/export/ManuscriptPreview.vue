<script setup lang="ts">
// The manuscript's first pages as the .docx sets them (see docx.rs): a
// title page with the name and length up top and the title halfway down,
// then the first chapter a third of the way down a new page, double spaced,
// under a running header. Drawn at the page's proportions, so it scales.
import { computed } from 'vue';

const props = defineProps<{
  title: string;
  author: string;
  words: number;
  unit: string;
  first: { title: string; content: string } | null;
}>();

/** "about 82,000 words": to the nearest thousand, or hundred under ten thousand. */
const length = computed(() => {
  const step = props.words >= 10_000 ? 1000 : 100;
  const n = Math.max(step, Math.round(props.words / step) * step);
  return `about ${n.toLocaleString('en')} words`;
});
const surname = computed(() => props.author.trim().split(/\s+/).at(-1) ?? '');
const header = computed(() => [surname.value, props.title.trim().toUpperCase() || 'UNTITLED'].filter(Boolean).join(' / '));
const heading = computed(() => {
  const t = props.first?.title.trim() ?? '';
  return !t || t.toLowerCase().startsWith('untitled') ? `${props.unit} 1` : t;
});
/** Paragraphs as the manuscript has them: marks dropped, a scene break as "#". */
const paras = computed(() =>
  (props.first?.content ?? '')
    .split(/\n\s*\n|\n/)
    .map((p) => p.trim())
    .filter(Boolean)
    .slice(0, 12)
    .map((p) => (/^(\*\s*){3,}$|^#+$|^-{3,}$/.test(p) ? '#' : p.replace(/[*_]/g, ''))),
);
</script>

<template>
  <div class="grid h-full grid-cols-2 items-center gap-6" aria-label="Manuscript preview">
    <div class="ms-page" aria-label="Title page">
      <div class="ms-inner">
        <div class="flex justify-between">
          <span :class="author.trim() ? '' : 'ms-missing'">{{ author.trim() || 'Your name' }}</span>
          <span>{{ length }}</span>
        </div>
        <p class="ms-title" :class="title.trim() ? '' : 'ms-missing'">{{ title.trim() || 'Untitled' }}</p>
        <p v-if="author.trim()" class="text-center">by {{ author.trim() }}</p>
      </div>
    </div>
    <div class="ms-page" aria-label="First page">
      <p class="ms-header">{{ header }} / 2</p>
      <div class="ms-inner">
        <template v-if="first">
          <p class="ms-heading">{{ heading }}</p>
          <p v-for="(p, i) in paras" :key="i" :class="p === '#' ? 'text-center' : 'ms-para'">{{ p }}</p>
        </template>
        <p v-else class="ms-missing pt-[30%] text-center">Nothing written yet.</p>
      </div>
    </div>
  </div>
</template>

<style scoped>
/* US Letter, 8.5 × 11 in. Sizes are in container widths: 1in is 100/8.5 cqw. */
.ms-page {
  container-type: inline-size;
  position: relative;
  aspect-ratio: 8.5 / 11;
  max-height: 100%;
  overflow: hidden;
  background: #fdfcf9;
  color: #1a1a1a;
  border-radius: 2px;
  box-shadow: 0 12px 28px -12px rgb(0 0 0 / 0.55);
  font-family: 'Times New Roman', Times, serif;
}
.ms-inner {
  position: absolute;
  inset: 11.76cqw;
  /* 12 pt on an 8.5 in page */
  font-size: 1.96cqw;
  line-height: 1.15;
}
.ms-header {
  position: absolute;
  top: 5.88cqw;
  right: 11.76cqw;
  font-size: 1.96cqw;
}
.ms-title {
  margin-top: 45%;
  text-align: center;
  font-size: 2.35cqw;
}
.ms-heading {
  margin: 33% 0 4cqw;
  text-align: center;
}
.ms-para {
  text-indent: 5.88cqw;
}
.ms-inner p:not(.ms-title, .ms-heading) {
  line-height: 2;
}
.ms-missing {
  color: #a33;
  font-style: italic;
}
</style>
