import { computed } from 'vue';
import type { ProseKind } from '../lib/prose';
import { useStoredRef } from './useStoredRef';

// Which prose checks are marked in the text, on this device. None at first:
// marks are something to turn on when revising, not while drafting.
let stored: ReturnType<typeof useStoredRef<string>> | undefined;

export function useProseMarks() {
  stored ??= useStoredRef('sagaloom.proseMarks', '');
  const shown = computed(() => new Set(stored!.value.split(',').filter(Boolean) as ProseKind[]));
  function toggle(kind: ProseKind) {
    const next = new Set(shown.value);
    if (next.has(kind)) next.delete(kind);
    else next.add(kind);
    stored!.value = [...next].join(',');
  }
  return { shown, toggle };
}
