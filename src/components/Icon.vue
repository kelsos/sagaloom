<script setup lang="ts">
// Icons from Phosphor (MIT, https://phosphoricons.com): one family, bundled
// so the app works offline. icons.json maps each name to a Phosphor icon;
// the build reads just those, in the two weights used (regular, and duotone
// for the current place), from @phosphor-icons/core. See vite.config.ts.
import paths from 'virtual:icons';
import type names from './icons.json';

export type IconName = keyof typeof names | 'logo';

defineProps<{ name: IconName; size?: number; weight?: 'regular' | 'duotone' }>();

const markup = paths as Record<Exclude<IconName, 'logo'>, [regular: string, duotone: string]>;
</script>

<template>
  <!-- Sagaloom's mark: a plain weave. A thread passing under another is broken where they cross. -->
  <svg
    v-if="name === 'logo'"
    :width="size ?? 18"
    :height="size ?? 18"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    aria-hidden="true"
  >
    <path d="M8 4v6.1M8 13.9V20M16 4v6.1M16 13.9V20M12 4v2.1M12 9.9v4.2M12 17.9V20" />
    <path d="M4 8h2.1M9.9 8h4.2M17.9 8H20M4 16h2.1M9.9 16h4.2M17.9 16H20M4 12h6.1M13.9 12H20" />
  </svg>
  <!-- The right-hand panel's icon is the left one, mirrored. -->
  <!-- eslint-disable-next-line vue/no-v-html -- Phosphor's own SVG files, read at build time -->
  <svg
    v-else
    :width="size ?? 18"
    :height="size ?? 18"
    viewBox="0 0 256 256"
    fill="currentColor"
    :style="name === 'panel-right' ? { transform: 'scaleX(-1)' } : undefined"
    aria-hidden="true"
    v-html="markup[name][weight === 'duotone' ? 1 : 0]"
  />
</template>
