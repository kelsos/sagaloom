<script setup lang="ts">
// A chapter's status at a glance (see lib/status.ts).
import { computed } from 'vue';
import { statusInfo, type Status } from '../lib/status';

const props = defineProps<{ status: Status }>();
const info = computed(() => statusInfo(props.status));
</script>

<template>
  <span class="inline-block size-1.5 shrink-0 rounded-full" :class="info.dot" :title="info.label" />
</template>
