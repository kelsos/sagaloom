<script setup lang="ts">
// How much of the model's room continuing this chapter would take, before
// you ask: tokens against the model's limit, and anything that would be
// left out to fit. Asked again when the chapter, bible, model or settings
// change (once saved), never while typing.
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import { api, type WriteContext } from '../../lib/api';
import { tokensAsWords } from '../../lib/text';
import type { Chapter } from '../../lib/types';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';

const props = defineProps<{ chapter: Chapter }>();
const app = useApp();
const book = useBook();
const ctx = ref<WriteContext | null>(null);

const inputs = computed(() =>
  JSON.stringify([
    props.chapter.id,
    app.model,
    book.book?.versions[`chapters/${props.chapter.id}`],
    book.book?.versions.bible,
    book.book?.versions.outline,
    app.settings?.generation.num_ctx,
    app.settings?.context,
  ]),
);
let timer: ReturnType<typeof setTimeout> | undefined;
onBeforeUnmount(() => clearTimeout(timer));
let asked = 0;
watch(
  inputs,
  () => {
    clearTimeout(timer);
    timer = setTimeout(async () => {
      if (!app.model) return void (ctx.value = null);
      const n = ++asked;
      const r = await api.writePreview(book.id, { model: app.model, chapterId: props.chapter.id, action: 'continue' }).catch(() => null);
      // Only the latest answer counts.
      if (n === asked) ctx.value = r;
    }, 400);
  },
  { immediate: true },
);

const share = computed(() => (ctx.value?.tokens && ctx.value.limit ? Math.min(1, ctx.value.tokens / ctx.value.limit) : 0));
</script>

<template>
  <div v-if="ctx?.tokens" class="flex flex-col gap-1" aria-label="What gets sent">
    <div class="flex items-baseline justify-between text-2xs text-ink-faint">
      <span>What gets sent</span>
      <span> about {{ tokensAsWords(ctx.tokens) }}<template v-if="ctx.limit"> of {{ tokensAsWords(ctx.limit) }}</template> words </span>
    </div>
    <div v-if="ctx.limit" class="h-1 overflow-hidden rounded-full bg-line-soft" role="presentation">
      <div class="h-full rounded-full" :class="ctx.leftOut?.length ? 'bg-amber' : 'bg-gold'" :style="{ width: `${share * 100}%` }" />
    </div>
    <p v-if="ctx.leftOut?.length" class="text-2xs text-amber">To fit, continuing leaves out {{ ctx.leftOut.join(', ') }}.</p>
  </div>
</template>
