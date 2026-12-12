import { computed } from 'vue';
import { useBook } from '../stores/book';

export interface Stat {
  value: string;
  label: string;
}

/** Word totals and pacing for the open book, from the cached word counts. */
export function useBookStats() {
  const book = useBook();
  const counts = computed(() => book.writtenChapters.map(book.wordsOf));
  const total = computed(() => counts.value.reduce((a, b) => a + b, 0));
  const average = computed(() => (counts.value.length ? Math.round(total.value / counts.value.length) : 0));

  /** Whether the chapters written so far run to similar lengths. */
  const pacing = computed(() => {
    const w = counts.value;
    if (w.length < 2) return '—';
    const mean = total.value / w.length;
    const sd = Math.sqrt(w.reduce((s, x) => s + (x - mean) ** 2, 0) / w.length);
    return sd / mean < 0.35 ? 'Even' : sd / mean < 0.6 ? 'Mixed' : 'Lopsided';
  });

  const stat = (value: string | number, label: string): Stat => ({ value: String(value), label });

  return { total, average, pacing, stat };
}
