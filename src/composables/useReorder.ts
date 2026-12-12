import { nextTick, ref } from 'vue';

/**
 * Reordering a list by dragging an item, or with Alt+↑/↓ on a focused one.
 * `bind(id)` goes on each item (which needs `data-reorder="<id>"` so focus
 * can follow it); `marker(id)` says where a drop would land.
 */
export function useReorder(ids: () => string[], move: (id: string, to: number) => void) {
  const dragging = ref<string | null>(null);
  const over = ref<{ id: string; after: boolean } | null>(null);

  function reset() {
    dragging.value = null;
    over.value = null;
  }

  function drop() {
    const id = dragging.value;
    const at = over.value;
    reset();
    if (!id || !at || at.id === id) return;
    const list = ids();
    let to = list.indexOf(at.id) + (at.after ? 1 : 0);
    if (list.indexOf(id) < to) to--;
    move(id, to);
  }

  function bind(id: string) {
    return {
      draggable: 'true' as const,
      onDragstart: (e: DragEvent) => {
        dragging.value = id;
        e.dataTransfer?.setData('text/plain', id);
        if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move';
      },
      onDragover: (e: DragEvent) => {
        if (!dragging.value) return;
        e.preventDefault();
        const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
        over.value = { id, after: e.clientY > box.top + box.height / 2 };
      },
      onDrop: (e: DragEvent) => {
        e.preventDefault();
        drop();
      },
      onDragend: reset,
      onKeydown: (e: KeyboardEvent) => {
        if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return;
        e.preventDefault();
        move(id, ids().indexOf(id) + (e.key === 'ArrowUp' ? -1 : 1));
        void nextTick(() => document.querySelector<HTMLElement>(`[data-reorder="${CSS.escape(id)}"]`)?.focus());
      },
    };
  }

  /** A gold line where the dragged item would land. */
  function marker(id: string) {
    if (!over.value || over.value.id !== id || dragging.value === id) return '';
    return over.value.after ? 'shadow-[inset_0_-2px_0_var(--gold)]' : 'shadow-[inset_0_2px_0_var(--gold)]';
  }

  return { bind, marker, dragging };
}
