import { ref, watch, type Ref } from 'vue';

// Per-device preferences in localStorage. Every access is guarded: storage
// can be missing or throw (private mode, blocked site data).
export function readStored(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

export function writeStored(key: string, value: string | null) {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    /* not persisted, which is fine for a preference */
  }
}

/** A string ref mirrored to localStorage. */
export function useStoredRef<T extends string>(key: string, fallback: T): Ref<T> {
  const r = ref((readStored(key) as T | null) ?? fallback) as Ref<T>;
  watch(r, (v) => writeStored(key, v));
  return r;
}
