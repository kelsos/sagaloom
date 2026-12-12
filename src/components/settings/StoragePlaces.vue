<script setup lang="ts">
// Desktop only: where the books and settings live, and moving the books
// (or pointing at books already somewhere else). Switching restarts the app.
import { onMounted, ref } from 'vue';
import { desktop } from '../../lib/transport';
import { useApp } from '../../stores/app';

interface Places {
  books: string;
  settings: string;
  defaultBooks: string;
  fromEnv: boolean;
}
const app = useApp();
const places = ref<Places | null>(null);

onMounted(async () => {
  try {
    places.value = await desktop<Places>('storage_places');
  } catch (e) {
    app.fail(e);
  }
});

async function choose(carry: boolean) {
  try {
    // On a choice the app restarts in the new folder; false means cancelled.
    await desktop<boolean>('choose_books_folder', { carry });
  } catch (e) {
    app.fail(e);
  }
}
</script>

<template>
  <section v-if="places" class="flex flex-col gap-2" aria-label="Where your books are">
    <h4 class="h-sub">Where your books are</h4>
    <p class="text-sm"><span class="text-ink-faint">Books:</span> <code class="break-all text-xs">{{ places.books }}</code></p>
    <p class="text-sm"><span class="text-ink-faint">Settings:</span> <code class="break-all text-xs">{{ places.settings }}</code></p>
    <p v-if="places.fromEnv" class="text-xs text-ink-faint">Set by SAGALOOM_DATA or SAGALOOM_BOOKS, so it can't be changed here.</p>
    <div v-else class="flex flex-wrap gap-2">
      <button class="btn btn-sm" @click="choose(true)">Move my books to another folder…</button>
      <button class="btn btn-sm" @click="choose(false)">Use books in another folder…</button>
    </div>
    <p v-if="!places.fromEnv" class="text-xs text-ink-faint">Sagaloom restarts to switch.</p>
  </section>
</template>
