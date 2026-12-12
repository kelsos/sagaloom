<script setup lang="ts">
import type { Kind } from '../../lib/types';
import { useApp } from '../../stores/app';
import RadioCards from '../RadioCards.vue';

// The kind of book decides how it's structured, what the interview asks and how its pages look.
const app = useApp();
const model = defineModel<Kind>({ required: true });
</script>

<template>
  <RadioCards v-model="model" :options="app.catalog.kinds" label="Kind of book" />
</template>
