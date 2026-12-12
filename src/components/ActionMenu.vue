<script setup lang="ts">
// A button that opens a short list of actions: the menu button pattern.
// The arrows move through the items, Enter or a click runs one, Escape or
// a click elsewhere closes it, and focus goes back to the button. The list
// opens in the top layer, so a scrolling panel can't clip it.
import { nextTick, onBeforeUnmount, ref, useId } from 'vue';
import Icon, { type IconName } from './Icon.vue';

export interface MenuAction {
  label: string;
  icon?: IconName;
  disabled?: boolean;
  /** Shown beside the label while the action runs. */
  busy?: boolean;
  /** Destructive: drawn in the warning colour. */
  danger?: boolean;
  run: () => void;
}

defineOptions({ inheritAttrs: false });
const props = defineProps<{ label: string; icon?: IconName; actions: MenuAction[] }>();

const id = useId();
const trigger = ref<HTMLButtonElement>();
const list = ref<HTMLElement>();
const open = ref(false);
const place = ref<Record<string, string>>({});

function items() {
  return [...(list.value?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]:not(:disabled)') ?? [])];
}

async function show(at: 'first' | 'last' = 'first') {
  const r = trigger.value?.getBoundingClientRect();
  if (!r) return;
  const right = window.innerWidth - r.right;
  place.value = { top: `${r.bottom + 4}px`, right: `${Math.max(8, right)}px` };
  open.value = true;
  await nextTick();
  list.value?.showPopover?.();
  const all = items();
  (at === 'first' ? all[0] : all.at(-1))?.focus();
  document.addEventListener('pointerdown', outside, true);
}

function hide(refocus = true) {
  list.value?.hidePopover?.();
  open.value = false;
  document.removeEventListener('pointerdown', outside, true);
  if (refocus) trigger.value?.focus();
}

function outside(e: PointerEvent) {
  const t = e.target as Node;
  if (!list.value?.contains(t) && !trigger.value?.contains(t)) hide(false);
}

function run(a: MenuAction) {
  hide();
  a.run();
}

function onTriggerKey(e: KeyboardEvent) {
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    e.preventDefault();
    void show(e.key === 'ArrowDown' ? 'first' : 'last');
  }
}

function onListKey(e: KeyboardEvent) {
  const all = items();
  const at = all.indexOf(document.activeElement as HTMLButtonElement);
  const go = (i: number) => all[(i + all.length) % all.length]?.focus();
  if (e.key === 'ArrowDown') go(at + 1);
  else if (e.key === 'ArrowUp') go(at - 1);
  else if (e.key === 'Home') go(0);
  else if (e.key === 'End') go(all.length - 1);
  else if (e.key === 'Escape') {
    // The menu's Escape, not the dialog's it may sit in.
    e.stopPropagation();
    hide();
  } else if (e.key === 'Tab') hide(false);
  else return;
  e.preventDefault();
}

onBeforeUnmount(() => document.removeEventListener('pointerdown', outside, true));
</script>

<template>
  <button
    ref="trigger"
    type="button"
    class="btn btn-ghost btn-sm"
    v-bind="$attrs"
    aria-haspopup="menu"
    :aria-expanded="open"
    :aria-controls="`${id}-menu`"
    @click="open ? hide() : show()"
    @keydown="onTriggerKey"
  >
    <Icon v-if="props.icon" :name="props.icon" :size="14" /> {{ props.label }}
  </button>
  <div
    v-if="open"
    :id="`${id}-menu`"
    ref="list"
    popover="manual"
    role="menu"
    :aria-label="props.label"
    class="menu-list"
    :style="place"
    @keydown="onListKey"
  >
    <button
      v-for="a in props.actions"
      :key="a.label"
      type="button"
      role="menuitem"
      tabindex="-1"
      class="menu-item"
      :class="a.danger && 'text-bad'"
      :disabled="a.disabled"
      @click="run(a)"
    >
      <span v-if="a.busy" class="spin" />
      <Icon v-else-if="a.icon" :name="a.icon" :size="14" class="text-ink-faint" />
      <span v-else class="w-3.5" />
      {{ a.label }}
    </button>
  </div>
</template>

<style scoped>
.menu-list {
  position: fixed;
  inset: auto;
  margin: 0;
  min-width: 12rem;
  padding: 0.25rem;
  border: 1px solid var(--color-line);
  border-radius: var(--radius-r, 0.5rem);
  background: var(--color-panel);
  color: var(--color-ink);
  box-shadow: 0 12px 32px rgb(0 0 0 / 0.35);
}
.menu-item {
  display: flex;
  width: 100%;
  align-items: center;
  gap: 0.6rem;
  border-radius: 0.375rem;
  padding: 0.45rem 0.65rem;
  text-align: left;
  font-size: 0.8125rem;
}
.menu-item:hover:not(:disabled),
.menu-item:focus-visible {
  background: var(--color-wash);
  outline: none;
}
.menu-item:disabled {
  opacity: 0.45;
}
</style>
