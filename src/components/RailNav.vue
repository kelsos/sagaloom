<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useRoute } from 'vue-router';
import { bookRoute, writeRoute } from '../router';
import { useApp } from '../stores/app';
import { useBook } from '../stores/book';
import Icon, { type IconName } from './Icon.vue';

const route = useRoute();
const book = useBook();
const app = useApp();

/** `more`: on a phone, behind the More button, so the bar holds five at most. */
type Item = { name: string; label: string; icon: IconName; to: string; more?: boolean };

/** Home, then the book's pages in the order a book is made: plan it, write it, finish it. */
const groups = computed((): Item[][] => {
  const id = book.id;
  const home: Item = { name: 'home', label: 'Library', icon: 'home', to: '/', more: !!book.id };
  if (!id) return [[home]];
  return [
    [home],
    [
      { name: 'outline', label: book.kind?.structureNav ?? 'Outline', icon: 'outline', to: bookRoute(id) },
      { name: 'bible', label: 'Bible', icon: 'bible', to: bookRoute(id, 'bible') },
      { name: 'notes', label: 'Notes', icon: 'notes', to: bookRoute(id, 'notes'), more: true },
    ],
    [
      { name: 'write', label: 'Write', icon: 'write', to: writeRoute(id, book.chapterId) },
      { name: 'read', label: 'Read', icon: 'book', to: bookRoute(id, 'read') },
    ],
    [
      { name: 'pages', label: 'Pages', icon: 'pages', to: bookRoute(id, 'pages'), more: true },
      { name: 'export', label: 'Export', icon: 'export', to: bookRoute(id, 'export'), more: true },
    ],
  ];
});

/** A column of tiles on wide screens; on a phone, cells that share the bar's width. */
const item =
  'relative flex flex-col items-center gap-1 text-2xs transition-colors hover:text-rail-ink md:w-[58px] md:rounded-r md:py-2 max-md:h-full max-md:min-w-0 max-md:flex-1 max-md:justify-center';
/** Wide: a tinted tile with an edge. A phone draws its own bar on top (see `.here`). */
const on = 'text-rail-ink md:bg-rail-active md:shadow-[inset_2px_0_0_var(--gold)]';
/** One colour class per state: with both on, the stylesheet's order would pick, not the template. */
const idle = 'text-rail-ink-dim';

const all = computed(() => groups.value.flat());
const hidden = computed(() => all.value.filter((i) => i.more));
/** On a phone the More button stands for whichever hidden page is open. */
const inMore = computed(() => hidden.value.some((i) => i.name === route.name));
const moreOpen = ref(false);
watch(
  () => route.fullPath,
  () => (moreOpen.value = false),
);
function settings() {
  moreOpen.value = false;
  app.settingsOpen = true;
}
</script>

<template>
  <nav
    class="relative flex items-center gap-1 border-line-soft bg-rail md:flex-col md:border-r md:py-3.5 max-md:order-last max-md:box-content max-md:h-16 max-md:gap-0 max-md:border-t max-md:px-1 max-md:pb-[env(safe-area-inset-bottom)]"
    aria-label="Main"
    @keydown.esc="moreOpen = false"
  >
    <div class="mb-4 text-gold max-md:hidden" title="Sagaloom"><Icon name="logo" :size="28" /></div>
    <template v-for="(g, n) in groups" :key="n">
      <span v-if="n" class="h-px w-8 bg-line-soft md:my-1.5 max-md:hidden" aria-hidden="true" />
      <RouterLink
        v-for="i in g"
        :key="i.name"
        :to="i.to"
        :class="[item, route.name === i.name ? ['here', on] : idle, i.more && 'max-md:hidden']"
        :aria-current="route.name === i.name ? 'page' : undefined"
      >
        <Icon :name="i.icon" :size="20" :weight="route.name === i.name ? 'duotone' : 'regular'" />
        <span>{{ i.label }}</span>
      </RouterLink>
    </template>
    <div class="flex-1 max-md:hidden" />
    <!-- In a book, a phone keeps Settings with the other pages behind More. -->
    <button :class="[item, idle, book.id && 'max-md:hidden']" :disabled="!app.settings" @click="settings">
      <Icon name="settings" :size="20" />
      <span>Settings</span>
    </button>
    <template v-if="hidden.length">
      <button
        :class="[item, inMore ? ['here', 'text-rail-ink'] : moreOpen ? 'text-rail-ink' : idle, 'md:hidden']"
        aria-haspopup="menu"
        :aria-expanded="moreOpen"
        @click="moreOpen = !moreOpen"
      >
        <Icon name="more" :size="20" :weight="inMore ? 'duotone' : 'regular'" />
        <span>More</span>
      </button>
      <div v-if="moreOpen" class="fixed inset-0 z-40 md:hidden" aria-hidden="true" @click="moreOpen = false" />
      <div
        v-if="moreOpen"
        class="panel absolute right-2 bottom-[calc(100%+0.5rem)] z-50 grid w-56 gap-0.5 p-1.5 shadow-2xl md:hidden"
        role="menu"
        aria-label="More pages"
      >
        <RouterLink
          v-for="i in hidden"
          :key="i.name"
          :to="i.to"
          role="menuitem"
          class="flex items-center gap-3 rounded-md px-3 py-2.5 text-sm"
          :class="
            route.name === i.name ? 'bg-active text-ink shadow-[inset_2px_0_0_var(--gold)]' : 'text-ink-dim hover:bg-active hover:text-ink'
          "
          :aria-current="route.name === i.name ? 'page' : undefined"
        >
          <Icon :name="i.icon" :size="18" :weight="route.name === i.name ? 'duotone' : 'regular'" /> {{ i.label }}
        </RouterLink>
        <span class="mx-2 my-1 h-px bg-line-soft" aria-hidden="true" />
        <button
          role="menuitem"
          class="flex items-center gap-3 rounded-md px-3 py-2.5 text-left text-sm text-ink-dim hover:bg-active hover:text-ink"
          :disabled="!app.settings"
          @click="settings"
        >
          <Icon name="settings" :size="18" /> Settings
        </button>
      </div>
    </template>
  </nav>
</template>

<style scoped>
/* On a phone the open page gets a short accent bar along the top of its cell. */
@media (max-width: 767px) {
  .here::before {
    content: '';
    position: absolute;
    top: 0;
    left: 50%;
    width: 1.75rem;
    height: 3px;
    border-radius: 0 0 3px 3px;
    background: var(--gold);
    transform: translateX(-50%);
  }
}
</style>
