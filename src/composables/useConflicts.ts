import { computed, ref } from 'vue';
import type { Versioned } from '../lib/api';
import { ApiError } from '../lib/transport';
import type { Versions } from '../lib/types';

export type Choice = 'mine' | 'theirs';

/** A save the server refused because the file changed elsewhere. */
export interface Conflict {
  /** What changed, for the author: "“The Storm”", "The story bible". */
  label: string;
  /** Prose (a chapter, the notes) can be compared word by word. */
  prose: { mine: string; theirs: string } | null;
  resolve: (choice: Choice) => void;
}

/**
 * Saves that don't overwrite edits made in another tab, window or device.
 * Each save is based on the version last seen; when the server reports a
 * conflict the author is asked which to keep, one conflict at a time.
 */
export function useConflicts() {
  const queue = ref<Conflict[]>([]);
  const current = computed(() => queue.value[0] ?? null);

  function ask(label: string, prose: Conflict['prose']) {
    return new Promise<Choice>((resolve) =>
      queue.value.push({
        label,
        prose,
        resolve: (choice) => {
          queue.value.shift();
          resolve(choice);
        },
      }),
    );
  }

  /**
   * Save `key` with `send`, keeping `versions` current. Returns the response
   * body, or null if the author chose the other version (which the caller
   * then loads). Choosing to keep theirs re-sends on the new version.
   */
  async function save<T>(
    versions: Versions,
    key: string,
    label: string,
    mine: unknown,
    send: (base?: string) => Promise<Versioned<T>>,
  ): Promise<T | null> {
    let base = versions[key];
    for (;;) {
      try {
        const r = await send(base);
        if (r.version) versions[key] = r.version;
        return r.body;
      } catch (e) {
        if (!(e instanceof ApiError) || e.code !== 'conflict') throw e;
        const { version, current: theirs } = e.detail as { version: string; current: unknown };
        const prose = typeof mine === 'string' && typeof theirs === 'string' ? { mine, theirs } : null;
        if ((await ask(label, prose)) === 'theirs') return null;
        base = version;
      }
    }
  }

  return { current, save };
}
