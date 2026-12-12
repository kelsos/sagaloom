<script setup lang="ts">
import { computed, defineAsyncComponent, onMounted, ref, watch } from 'vue';
import { useRoute } from 'vue-router';
import InterviewPanel from './components/InterviewPanel.vue';
import RailNav from './components/RailNav.vue';
import Sidebar from './components/Sidebar.vue';
import Toasts from './components/Toasts.vue';
import TopBar from './components/TopBar.vue';
import { errorText } from './lib/errors';
import { isTauri, leavingPage } from './lib/transport';
import { useApp } from './stores/app';
import { useBook } from './stores/book';

// Dialogs aren't on screen when the app opens, so their code loads apart
// from it, and is fetched once the app is idle, before anyone opens one.
const dialogs = {
  settings: () => import('./components/SettingsModal.vue'),
  details: () => import('./components/BookDetailsModal.vue'),
  conflict: () => import('./components/ConflictModal.vue'),
  check: () => import('./components/outline/BookCheck.vue'),
  confirm: () => import('./components/ConfirmModal.vue'),
  palette: () => import('./components/CommandPalette.vue'),
};
const SettingsModal = defineAsyncComponent(dialogs.settings);
const BookDetailsModal = defineAsyncComponent(dialogs.details);
const ConflictModal = defineAsyncComponent(dialogs.conflict);
const BookCheck = defineAsyncComponent(dialogs.check);
const ConfirmModal = defineAsyncComponent(dialogs.confirm);
const CommandPalette = defineAsyncComponent(dialogs.palette);

const app = useApp();
const book = useBook();
const route = useRoute();
const palette = ref(false);
/** Every view scrolls in the same element: a new view starts at its top, not where the last one was left. */
const main = ref<HTMLElement>();
watch(
  () => route.name,
  () => main.value?.scrollTo({ top: 0 }),
);
const showContext = computed(() => !!book.book && route.name === 'outline');
// A hidden panel still opens as a drawer on a narrow screen.
const sidebar = computed(() => !!book.book && (app.sidebarShown === '1' || app.drawer === 'sidebar'));
const context = computed(() => showContext.value && (app.contextShown === '1' || app.drawer === 'context'));

const columns = computed(() => {
  const side = !!book.book && app.sidebarShown === '1';
  const ctx = showContext.value && app.contextShown === '1';
  if (side && ctx) return 'lg:grid-cols-[272px_minmax(0,1fr)] xl:grid-cols-[272px_minmax(0,1fr)_340px]';
  if (side) return 'lg:grid-cols-[272px_minmax(0,1fr)]';
  if (ctx) return 'xl:grid-cols-[minmax(0,1fr)_340px]';
  return 'grid-cols-1';
});

onMounted(() => {
  const idle = window.requestIdleCallback ?? ((run: () => void) => setTimeout(run, 1500));
  idle(() => Object.values(dialogs).forEach((load) => void load()));
  // Ctrl+K (⌘K on a Mac) anywhere opens the command palette.
  window.addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      palette.value = !palette.value;
    }
  });
  window.addEventListener('unhandledrejection', (e) => {
    console.error('Unhandled:', e.reason);
    app.toast(errorText(e.reason), 'err');
  });
  // Unsaved edits go out before the window closes, kept alive past it. One
  // too big for that asks the browser to hold the page a moment.
  window.addEventListener('pagehide', () => {
    leavingPage(true);
    void book.flushSaves();
  });
  window.addEventListener('pageshow', () => leavingPage(false));
  if (!isTauri) {
    window.addEventListener('beforeunload', (e) => {
      if (!book.unsaved()) return;
      e.preventDefault();
      void book.flushSaves();
    });
  }
  // Coming back to the window: pick up what changed in another tab or on
  // another device meanwhile.
  const sync = () =>
    document.visibilityState === 'visible' && void book.sync().catch((e) => console.warn('Could not refresh the book:', e));
  window.addEventListener('focus', sync);
  document.addEventListener('visibilitychange', sync);
});
</script>

<template>
  <div
    class="grid h-full"
    :class="app.focus ? 'grid-cols-1' : 'grid-cols-[76px_minmax(0,1fr)] max-md:grid-cols-1 max-md:grid-rows-[minmax(0,1fr)_auto]'"
  >
    <RailNav v-if="!app.focus" />
    <div class="grid min-h-0 min-w-0" :class="app.focus ? 'grid-rows-1' : 'grid-rows-[58px_minmax(0,1fr)]'">
      <TopBar v-if="!app.focus" />
      <div class="relative grid min-h-0 min-w-0" :class="app.focus ? 'grid-cols-1' : columns">
        <Sidebar
          v-if="sidebar && !app.focus"
          class="max-lg:absolute max-lg:inset-y-0 max-lg:left-0 max-lg:z-30 max-lg:w-[min(300px,86vw)] max-lg:shadow-2xl"
          :class="app.drawer === 'sidebar' ? '' : 'max-lg:hidden'"
        />
        <!-- While another book loads, the one on screen fades and a bar runs. -->
        <main ref="main" class="relative min-h-0 min-w-0 overflow-auto" :aria-busy="!!book.opening">
          <div v-if="book.opening" class="loading-bar sticky top-0 z-30 h-0.5" role="progressbar" aria-label="Opening the book" />
          <div class="h-full transition-opacity" :class="book.opening ? 'pointer-events-none opacity-40' : ''"><RouterView /></div>
        </main>
        <InterviewPanel
          v-if="context"
          class="max-xl:absolute max-xl:inset-y-0 max-xl:right-0 max-xl:z-30 max-xl:w-[min(360px,92vw)] max-xl:shadow-2xl"
          :class="app.drawer === 'context' ? '' : 'max-xl:hidden'"
        />
        <div v-if="app.drawer" class="absolute inset-0 z-20 bg-black/40 xl:hidden" @click="app.drawer = ''" />
      </div>
    </div>
    <SettingsModal v-if="app.settingsOpen && app.settings" :settings="app.settings" @close="app.settingsOpen = false" />
    <BookDetailsModal v-if="app.detailsOpen && book.book" @close="app.detailsOpen = false" />
    <ConflictModal v-if="book.conflict" :conflict="book.conflict" />
    <BookCheck v-if="book.sweepShown && book.book" />
    <ConfirmModal v-if="app.confirming" :ask="app.confirming" />
    <CommandPalette v-if="palette" @close="palette = false" />
    <Toasts />
  </div>
</template>
