<script setup lang="ts">
// What a chapter does with a thread, drawn: a ring where it's set up, half
// filled where it moves on, full where it pays off.
import type { ThreadRole } from '../../lib/types';

defineProps<{ role: ThreadRole }>();
</script>

<template>
  <svg viewBox="0 0 12 12" class="inline-block size-3 align-[-1px]" aria-hidden="true">
    <circle cx="6" cy="6" r="4.6" fill="none" stroke="currentColor" stroke-width="1.4" />
    <path v-if="role === 'advance'" d="M6 1.4a4.6 4.6 0 0 1 0 9.2z" fill="currentColor" />
    <circle v-if="role === 'payoff'" cx="6" cy="6" r="4.6" fill="currentColor" />
  </svg>
</template>
