import { computed, ref } from 'vue';
import { remember, top, type Phrases } from '../lib/phrases';
import { readStored, writeStored } from './useStoredRef';

// One store per kind of phrase, shared by every component using it, kept in
// this browser (a convenience: losing it loses nothing of the book).
const stores = new Map<string, ReturnType<typeof ref<Phrases>>>();

function load(key: string): Phrases {
  try {
    return JSON.parse(readStored(key) ?? '{}') as Phrases;
  } catch {
    return {};
  }
}

/** Phrases typed under `key` ("directions", "notes"), and the ones to offer. */
export function useSavedPhrases(key: string, count = 6) {
  const storageKey = `sagaloom.phrases.${key}`;
  let store = stores.get(key);
  if (!store) {
    store = ref<Phrases>(load(storageKey));
    stores.set(key, store);
  }
  const s = store;
  const save = (next: Phrases) => {
    s.value = next;
    writeStored(storageKey, JSON.stringify(next));
  };
  return {
    offered: computed(() => top(s.value ?? {}, count)),
    add: (texts: string[]) => save(remember(s.value ?? {}, texts)),
    forget: (text: string) => {
      const next = { ...s.value };
      delete next[text];
      save(next);
    },
  };
}
