<script setup lang="ts">
import { computed, ref } from 'vue';
import { layout, relationGraph } from '../../lib/relations';
import type { BibleEntry } from '../../lib/types';

// Who is tied to whom, drawn from the characters' relationships. Choosing
// a name brings out its ties and lists them; a dashed name is someone a
// relationship mentions who isn't in the cast yet.
const props = defineProps<{ characters: BibleEntry[] }>();
const SIZE = 480;
const graph = computed(() => relationGraph(props.characters));
const at = computed(() => layout(graph.value.nodes, graph.value.edges, SIZE));
const chosen = ref('');

const touches = (e: { a: string; b: string }) => !chosen.value || e.a === chosen.value || e.b === chosen.value;
const ties = computed(() => graph.value.edges.filter((e) => chosen.value && touches(e)).flatMap((e) => e.labels));
/** The short label on a line: what the first side calls it. */
const short = (labels: string[]) => labels[0]?.split(': ').slice(1).join(': ') ?? '';
const pick = (name: string) => (chosen.value = chosen.value === name ? '' : name);
</script>

<template>
  <section v-if="graph.edges.length" class="panel flex flex-col gap-2 p-4" aria-label="Relationships">
    <h2 class="label mb-0">Relationships</h2>
    <svg
      :viewBox="`0 0 ${SIZE} ${SIZE}`"
      class="mx-auto w-full max-w-lg"
      role="img"
      :aria-label="`How ${graph.nodes.length} characters are tied to each other`"
    >
      <g v-for="e in graph.edges" :key="e.a + e.b" :class="touches(e) ? 'text-gold' : 'text-line'">
        <line
          :x1="at.get(e.a)!.x"
          :y1="at.get(e.a)!.y"
          :x2="at.get(e.b)!.x"
          :y2="at.get(e.b)!.y"
          stroke="currentColor"
          stroke-width="1.5"
        />
        <text
          v-if="short(e.labels) && touches(e)"
          :x="(at.get(e.a)!.x + at.get(e.b)!.x) / 2"
          :y="(at.get(e.a)!.y + at.get(e.b)!.y) / 2 - 4"
          text-anchor="middle"
          class="fill-ink-dim text-[11px]"
          paint-order="stroke"
          stroke="var(--panel)"
          stroke-width="4"
        >
          {{ short(e.labels) }}
        </text>
      </g>
      <g
        v-for="n in graph.nodes"
        :key="n.name"
        class="cursor-pointer"
        role="button"
        tabindex="0"
        :aria-label="n.name"
        :aria-pressed="chosen === n.name"
        @click="pick(n.name)"
        @keydown.enter.prevent="pick(n.name)"
        @keydown.space.prevent="pick(n.name)"
      >
        <circle
          :cx="at.get(n.name)!.x"
          :cy="at.get(n.name)!.y"
          :r="n.lead ? 9 : 7"
          :class="
            chosen === n.name || n.lead ? 'fill-gold stroke-gold' : n.known ? 'fill-panel-2 stroke-ink-dim' : 'fill-panel stroke-ink-faint'
          "
          stroke-width="1.5"
          :stroke-dasharray="n.known ? undefined : '3 2'"
        />
        <text
          :x="at.get(n.name)!.x"
          :y="at.get(n.name)!.y + (n.lead ? 24 : 21)"
          text-anchor="middle"
          class="text-[12px]"
          :class="n.known ? 'fill-ink' : 'fill-ink-faint'"
          paint-order="stroke"
          stroke="var(--panel)"
          stroke-width="4"
        >
          {{ n.name }}
        </text>
      </g>
    </svg>
    <ul v-if="ties.length" class="flex flex-col gap-0.5 text-sm" :aria-label="`${chosen}'s ties`">
      <li v-for="t in ties" :key="t">{{ t }}</li>
    </ul>
    <p v-else class="text-xs text-ink-faint">Choose a name to see their ties. A dashed name isn't in the cast yet.</p>
  </section>
</template>
