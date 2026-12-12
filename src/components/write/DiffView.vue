<script setup lang="ts">
import { computed } from 'vue';
import { wordDiff } from '../../lib/diff';

const props = defineProps<{ before: string; after: string }>();
const diff = computed(() => wordDiff(props.before, props.after));
</script>

<template>
  <div class="diff whitespace-pre-wrap">
    <template v-if="diff.mode === 'inline'">
      <template v-for="(s, i) in diff.segs" :key="i">
        <ins v-if="s.type === 'ins' && s.text.trim()">{{ s.text }}</ins>
        <del v-else-if="s.type === 'del' && s.text.trim()">{{ s.text }}</del>
        <template v-else>{{ s.text }}</template>
      </template>
    </template>
    <template v-else>
      <div class="mb-3"><span class="label">Before</span><del>{{ before.trim() }}</del></div>
      <div><span class="label">After</span><ins>{{ after.trim() }}</ins></div>
    </template>
  </div>
</template>
