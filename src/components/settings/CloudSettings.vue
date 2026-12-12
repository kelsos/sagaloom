<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { api } from '../../lib/api';
import type { CloudService, Settings } from '../../lib/types';
import { useApp } from '../../stores/app';
import CheckField from '../CheckField.vue';
import Dropdown from '../Dropdown.vue';

const app = useApp();
const cloud = defineModel<Settings['cloud']>({ required: true });
const services = ref<CloudService[]>([]);
const service = computed(() => services.value.find((x) => x.id === cloud.value.service));
// The saved key is tied to the provider and address it was entered for.
const saved = cloud.value.apiKey;
const target = `${cloud.value.service}|${cloud.value.baseUrl}`;
const needsKey = computed(() => !!saved && cloud.value.apiKey === saved && `${cloud.value.service}|${cloud.value.baseUrl}` !== target);

onMounted(async () => {
  services.value = (await api.cloudServices().catch(() => ({ services: [] }))).services;
});
</script>

<template>
  <section class="flex flex-col gap-3" aria-label="Cloud models">
    <h4 class="h-sub">Cloud models <span class="font-normal text-ink-faint">(optional)</span></h4>
    <p class="text-xs leading-relaxed text-ink-faint">
      When this computer is too small for a local model. You pay the provider for the text each request sends and gets back, and your
      manuscript leaves this machine. The key is stored on the
      {{ app.info?.mode === 'desktop' ? 'computer' : 'server' }} and never sent back to the browser.
    </p>
    <CheckField v-model="cloud.enabled" label="Use a cloud provider" />
    <template v-if="cloud.enabled">
      <Dropdown v-model="cloud.service" :options="services.map((s) => ({ value: s.id, label: s.label }))" aria-label="Provider" />
      <small class="text-2xs text-ink-faint">{{ service?.hint }}</small>
      <input v-model.trim="cloud.baseUrl" class="field" :placeholder="service?.defaultBaseUrl" aria-label="Base URL" />
      <input v-model="cloud.apiKey" class="field" type="password" placeholder="API key" autocomplete="off" aria-label="API key" />
      <small v-if="needsKey" class="text-amber">Re-enter the API key for the new provider or address.</small>
      <small v-else-if="app.health?.cloud.enabled" :class="app.health.cloud.ok ? 'text-green' : 'text-bad'">
        {{ app.health.cloud.ok ? '● the key works' : '● the provider turned the key down' }}
      </small>
    </template>
  </section>
</template>
