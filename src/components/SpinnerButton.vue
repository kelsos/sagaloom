<script setup lang="ts">
// A button that shows a spinner (and optionally different text) while busy.
defineProps<{ busy?: boolean; busyLabel?: string; variant?: 'primary' | 'ghost'; size?: 'sm' }>();
</script>

<template>
  <!-- A long busy label ends in "…" rather than pushing past its panel. -->
  <button class="btn max-w-full" :class="[variant && `btn-${variant}`, size && `btn-${size}`]" :disabled="busy">
    <span v-if="busy" class="spin shrink-0" />
    <span v-if="busy && busyLabel" class="truncate" :title="busyLabel">{{ busyLabel }}</span>
    <slot v-else />
  </button>
</template>
