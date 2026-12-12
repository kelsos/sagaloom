<script setup lang="ts">
defineProps<{ label: string }>();
const model = defineModel<boolean>({ required: true });
</script>

<template>
  <label class="flex items-center gap-2 text-sm"><input v-model="model" type="checkbox" /> {{ label }}</label>
</template>
