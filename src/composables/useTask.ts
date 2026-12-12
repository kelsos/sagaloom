import { ref } from 'vue';
import { useApp } from '../stores/app';

/**
 * An async action with its own running state and progress label. Errors go
 * to `onError`, or to a toast. Each action owns one, so several can show
 * progress at once.
 */
export function useTask(onError?: (e: unknown) => void) {
  const app = useApp();
  const running = ref(false);
  const label = ref('');

  async function run<T>(fn: (setLabel: (l: string) => void) => Promise<T>, initialLabel = ''): Promise<T | undefined> {
    if (running.value) return undefined;
    running.value = true;
    label.value = initialLabel;
    try {
      return await fn((l) => (label.value = l));
    } catch (e) {
      (onError ?? app.fail)(e);
      return undefined;
    } finally {
      running.value = false;
      label.value = '';
    }
  }

  return { running, label, run };
}

export type Task = ReturnType<typeof useTask>;
