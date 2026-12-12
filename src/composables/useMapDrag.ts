import { ref } from 'vue';
import type { Chapter } from '../lib/types';

/**
 * Drag chapter cards with a mouse, finger or stylus. A press without
 * movement counts as a click.
 */
export function useMapDrag(onMoved: (ch: Chapter) => void, onClick: (ch: Chapter) => void) {
  const dragging = ref<string | null>(null);
  let d: { ch: Chapter; id: number; sx: number; sy: number; ox: number; oy: number; moved: boolean } | null = null;

  /** Start a drag; `at` is where the card is drawn (it may have no stored position). */
  function down(e: PointerEvent, ch: Chapter, at: { x: number; y: number }) {
    if (e.button !== 0) return;
    d = { ch, id: e.pointerId, sx: e.clientX, sy: e.clientY, ox: at.x, oy: at.y, moved: false };
    dragging.value = ch.id;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    e.preventDefault();
  }

  function move(e: PointerEvent) {
    if (!d || e.pointerId !== d.id) return;
    const dx = e.clientX - d.sx;
    const dy = e.clientY - d.sy;
    if (Math.abs(dx) > 4 || Math.abs(dy) > 4) d.moved = true;
    d.ch.x = Math.max(0, d.ox + dx);
    d.ch.y = Math.max(0, d.oy + dy);
  }

  function up(e: PointerEvent) {
    if (!d || e.pointerId !== d.id) return;
    const { ch, moved } = d;
    d = null;
    dragging.value = null;
    if (moved) onMoved(ch);
    else onClick(ch);
  }

  function cancel() {
    d = null;
    dragging.value = null;
  }

  return { dragging, down, move, up, cancel };
}
