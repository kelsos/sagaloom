<script setup lang="ts">
// Three ways to write the selected passage, side by side with it, to pick
// one or let them all go.
defineProps<{ original: string; versions: string[] }>();
const emit = defineEmits<{ use: [text: string]; close: [] }>();
</script>

<template>
  <section class="rounded-r border border-active-line bg-panel-2 p-3" aria-label="Three versions">
    <div class="flex items-center gap-2">
      <h3 class="label mb-0 mr-auto">Three versions</h3>
      <button class="btn btn-ghost btn-sm" @click="emit('close')">Let them go</button>
    </div>
    <p class="mt-1 font-serif text-xs italic text-ink-faint">Now: “{{ original }}”</p>
    <ol class="mt-2 flex flex-col gap-2">
      <li v-for="(v, i) in versions" :key="i" class="rounded-lg border border-line-soft p-2">
        <p class="font-serif text-sm leading-relaxed">{{ v }}</p>
        <button class="btn btn-sm mt-1.5" @click="emit('use', v)">Use this</button>
      </li>
    </ol>
  </section>
</template>
