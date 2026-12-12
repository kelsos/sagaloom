import { ref } from 'vue';

export type SaveStatus = '' | 'saving…' | 'saved' | 'save failed';

/**
 * Debounced saving with an honest status: "saved" only once the save
 * actually succeeded. Saves run one at a time and in order, so a slow save
 * (or one waiting on the author to settle a conflict) can't be overtaken by
 * a later one.
 */
export function useAutosave<T>(save: (value: T) => Promise<unknown>, ms = 800, onError?: (e: unknown) => void) {
  const status = ref<SaveStatus>('');
  let timer: ReturnType<typeof setTimeout> | undefined;
  let pending: { value: T } | null = null;
  /** Saves taken from `pending` and not finished yet. */
  let queued = 0;
  let queue: Promise<void> = Promise.resolve();

  async function run(value: T) {
    status.value = 'saving…';
    try {
      await save(value);
      status.value = pending || queued > 1 ? 'saving…' : 'saved';
    } catch (e) {
      status.value = 'save failed';
      onError?.(e);
    } finally {
      queued--;
    }
  }

  /** Save what's pending now; settles once it (and any save before it) is done. */
  function flush() {
    clearTimeout(timer);
    const job = pending;
    pending = null;
    if (job) {
      queued++;
      queue = queue.then(() => run(job.value));
    }
    return queue;
  }

  function schedule(value: T) {
    pending = { value };
    status.value = 'saving…';
    clearTimeout(timer);
    timer = setTimeout(() => void flush(), ms);
  }

  /** Drop a scheduled save; one already under way still finishes. */
  function cancel() {
    clearTimeout(timer);
    pending = null;
    if (!queued) status.value = 'saved';
  }

  /** Whether there are edits not yet saved, or a save under way. */
  const busy = () => !!pending || queued > 0;

  return { status, schedule, flush, cancel, busy };
}
