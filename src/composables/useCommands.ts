import { onBeforeUnmount, onMounted, reactive } from 'vue';

/** Something the command palette can do. */
export interface Command {
  id: string;
  label: string;
  /** What kind of thing it is, shown beside it: "Go to", "Chapter", "Action". */
  group: string;
  /** A keyboard shortcut that does the same, to show. */
  keys?: string;
  run: () => unknown;
}

// Commands that views offer while they're open, by the view offering them.
const offered = reactive(new Map<symbol, () => Command[]>());

/** Offer commands from a component while it's mounted. `list` is read when the palette opens. */
export function useCommands(list: () => Command[]) {
  const key = Symbol('commands');
  onMounted(() => offered.set(key, list));
  onBeforeUnmount(() => offered.delete(key));
}

/** Every command views are offering now. */
export function offeredCommands(): Command[] {
  return [...offered.values()].flatMap((f) => f());
}

const fold = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/**
 * Commands matching what's typed: every word somewhere in the label or
 * group, labels that start with the query first.
 */
export function matchCommands(commands: Command[], query: string): Command[] {
  const q = fold(query.trim());
  if (!q) return commands;
  const words = q.split(/\s+/);
  return commands
    .filter((c) => {
      const hay = fold(`${c.label} ${c.group}`);
      return words.every((w) => hay.includes(w));
    })
    .toSorted((a, b) => Number(!fold(a.label).startsWith(q)) - Number(!fold(b.label).startsWith(q)));
}
