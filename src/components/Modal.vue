<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue';
import Icon from './Icon.vue';
import { joinLayers } from '../lib/layers';

/**
 * `persistent`: no close button, Escape or backdrop click; the footer's buttons decide.
 * `fixed`: one height whatever the content, so switching what it shows doesn't move it.
 * `top`: held near the top rather than centred, so content that grows or shrinks doesn't move its top edge.
 */
const props = defineProps<{ title: string; wide?: boolean; persistent?: boolean; fixed?: boolean; top?: boolean }>();
const emit = defineEmits<{ close: [] }>();
const close = () => !props.persistent && emit('close');
const layer = joinLayers();
const onKey = (e: KeyboardEvent) => {
  if (e.key !== 'Escape' || !layer.isTop()) return;
  e.stopPropagation();
  close();
};
onMounted(() => window.addEventListener('keydown', onKey));
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey);
  layer.leave();
});
</script>

<template>
  <div
    class="dialog-backdrop fixed inset-0 z-40 flex justify-center bg-black/55 p-4"
    :class="top ? 'items-start pt-[8vh]' : 'items-center'"
    @click.self="close"
  >
    <div
      role="dialog"
      aria-modal="true"
      :aria-label="title"
      class="dialog-panel panel flex max-h-[92vh] w-full flex-col shadow-2xl"
      :class="[wide ? 'max-w-4xl' : 'max-w-xl', fixed && 'h-[min(48rem,92vh)]']"
    >
      <header class="flex items-center justify-between border-b border-line-soft px-5 py-3.5">
        <h2 class="h-ui text-base">{{ title }}</h2>
        <button v-if="!persistent" class="btn btn-ghost btn-sm" aria-label="Close" @click="emit('close')"><Icon name="close" /></button>
      </header>
      <div class="min-h-0 flex-1 px-5 py-4" :class="fixed ? 'overflow-hidden' : 'overflow-auto'"><slot /></div>
      <footer v-if="$slots.footer" class="flex flex-wrap items-center justify-end gap-2 border-t border-line-soft px-5 py-3">
        <slot name="footer" />
      </footer>
    </div>
  </div>
</template>
