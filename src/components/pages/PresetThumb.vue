<script setup lang="ts">
// A page set in a design, small: the trim's shape, the paper and ink, the
// chapter heading and the first lines in the design's own type. Drawn in
// HTML rather than as a picture, so it uses the very fonts the pages will.
import { computed } from 'vue';
import { chapterNumber } from '../../lib/pages';
import type { Design } from '../../lib/types';

const props = defineProps<{ design: Design; width?: number }>();

const d = computed(() => props.design);
const w = computed(() => props.width ?? 120);
/** Paper pixels per inch at this size. */
const scale = computed(() => w.value / d.value.trim.w);
const h = computed(() => d.value.trim.h * scale.value);
const inch = (n: number) => `${(n * scale.value).toFixed(1)}px`;
/** The design's point size, shrunk with the page. */
const pt = (n: number) => `${((n / 72) * scale.value).toFixed(2)}px`;

const textH = computed(() => d.value.trim.h - d.value.margins.top - d.value.margins.bottom);
const number = computed(() => chapterNumber(d.value, 0));
const ornament = computed(() => (['classic', 'ornament'].includes(d.value.opener.style) ? d.value.opener.ornament : ''));
const first = computed(() => d.value.type.firstLine);

const TEXT =
  'The snow came in the night, and by morning the lane had gone quiet under it. She lit the stove, set the kettle on, and sat down at last to the letter she had put off all winter. ' +
  'Outside, the hens complained; inside, the clock kept its own slow counsel. ' +
  'It would be a long letter, she decided, and an honest one.';
</script>

<template>
  <div
    class="thumb"
    :style="{
      width: `${w}px`,
      height: `${h}px`,
      padding: `${inch(d.margins.top)} ${inch(d.margins.outer)} ${inch(d.margins.bottom)} ${inch(d.margins.inner)}`,
      background: d.paper.tint,
      color: d.paper.ink,
      fontFamily: d.type.stack,
      fontSize: pt(d.type.size),
      lineHeight: d.type.leading,
      '--accent': d.paper.accent,
    }"
    aria-hidden="true"
  >
    <div
      class="opening"
      :class="d.opener.style"
      :style="{ paddingTop: inch(d.opener.drop * textH * 0.6), textAlign: d.opener.align === 'left' ? 'left' : 'center' }"
    >
      <div v-if="number" class="number">{{ number }}</div>
      <div v-if="d.opener.style === 'rule'" class="rule" :class="{ left: d.opener.align === 'left' }" />
      <div class="title">Winter Letters</div>
      <div v-if="ornament" class="ornament">{{ ornament }}</div>
    </div>
    <p
      :class="[first, { justify: d.type.align === 'justify' }]"
      :style="{ '--cap': `${((d.type.dropcapLines - 1) * d.type.leading * 1.43 + 1).toFixed(2)}em` }"
    >
      {{ TEXT }}
    </p>
  </div>
</template>

<style scoped>
.thumb {
  overflow: hidden;
  border-radius: 2px;
  box-shadow:
    0 1px 2px rgb(0 0 0 / 0.25),
    0 4px 12px rgb(0 0 0 / 0.25);
}
.opening {
  margin-bottom: 1.2em;
}
.number {
  font-size: 0.75em;
  letter-spacing: 0.18em;
  text-transform: uppercase;
  color: var(--accent);
}
.title {
  margin-top: 0.3em;
  font-size: 1.55em;
  line-height: 1.15;
}
.modern .title {
  font-size: 1.9em;
  font-weight: 600;
}
.plain .title {
  font-size: 1.2em;
}
.ornament {
  margin-top: 0.35em;
  color: var(--accent);
}
.rule {
  width: 2.5em;
  margin: 0.45em auto;
  border-top: 1px solid var(--accent);
}
.rule.left {
  margin-left: 0;
}
p {
  margin: 0;
  hyphens: auto;
}
p.justify {
  text-align: justify;
}
p.dropcap::first-letter {
  float: left;
  margin: 0.04em 0.08em 0 0;
  font-size: var(--cap);
  line-height: 0.8;
  color: var(--accent);
}
p.raised::first-letter {
  font-size: 2.2em;
  line-height: 1;
  color: var(--accent);
}
p.smallcaps::first-line {
  font-variant-caps: all-small-caps;
  letter-spacing: 0.06em;
}
</style>
