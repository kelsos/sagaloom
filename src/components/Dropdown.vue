<script setup lang="ts" generic="T extends string | undefined">
import { computed, nextTick, onBeforeUnmount, ref, useId, watch } from 'vue';
import Icon from './Icon.vue';

// A dropdown drawn the same in every engine (a native select is a GTK combo
// box in WebKitGTK, whatever the CSS says). It follows the select-only
// combobox pattern: focus stays on the button, the arrows move through the
// list, Enter or a click chooses, Escape closes, typing jumps to a match.
// The list opens in the top layer, above modals and clipping panels. Its
// clicks stop here: a dropdown on a card isn't a click on the card.

export interface DropdownOption<V extends string | undefined = string | undefined> {
  value: V;
  label: string;
  disabled?: boolean;
  /** A heading the option sits under; consecutive options share one. */
  group?: string;
  /** Inline CSS for the option's label, such as a typeface to show it in. */
  style?: string;
  /** A short, faint aside after the label. */
  note?: string;
}

defineOptions({ inheritAttrs: false });
const props = defineProps<{
  modelValue: T;
  options: DropdownOption<T>[];
  /** `sm`: the compact height buttons with `btn-sm` have. */
  size?: 'sm';
  /** Shown, faint, when the value matches no option. */
  placeholder?: string;
}>();
const emit = defineEmits<{ 'update:modelValue': [value: T]; change: [value: T] }>();

const id = useId();
const trigger = ref<HTMLButtonElement>();
const list = ref<HTMLUListElement>();
const open = ref(false);
const active = ref(-1);
const place = ref<Record<string, string>>({});

const selected = computed(() => props.options.findIndex((o) => o.value === props.modelValue));
const shown = computed(() => props.options[selected.value]?.label ?? props.placeholder ?? '');
const enabled = (i: number) => !!props.options[i] && !props.options[i]!.disabled;
/** Where each group's heading goes: before the first option of a run. */
const heading = (i: number) => {
  const g = props.options[i]!.group;
  return g && props.options[i - 1]?.group !== g ? g : '';
};

function position() {
  const r = trigger.value?.getBoundingClientRect();
  if (!r) return;
  const below = window.innerHeight - r.bottom;
  const up = below < 220 && r.top > below;
  const room = Math.max(120, (up ? r.top : below) - 12);
  const left = Math.min(r.left, window.innerWidth - 16 - Math.max(r.width, 160));
  place.value = {
    left: `${left}px`,
    minWidth: `${r.width}px`,
    maxWidth: `${window.innerWidth - 8 - left}px`,
    maxHeight: `${Math.min(320, room)}px`,
    ...(up ? { bottom: `${window.innerHeight - r.top + 4}px` } : { top: `${r.bottom + 4}px` }),
  };
}

function step(from: number, by: 1 | -1) {
  for (let i = from + by; i >= 0 && i < props.options.length; i += by) if (enabled(i)) return i;
  return from;
}

async function show() {
  if (open.value) return;
  position();
  open.value = true;
  active.value = enabled(selected.value) ? selected.value : step(-1, 1);
  await nextTick();
  try {
    list.value?.showPopover?.();
  } catch {
    // Without the top layer it still shows, fixed above the page.
  }
  reveal();
}

function hide() {
  open.value = false;
}

function choose(i: number) {
  if (!enabled(i)) return;
  const v = props.options[i]!.value;
  hide();
  trigger.value?.focus();
  if (v === props.modelValue) return;
  emit('update:modelValue', v);
  emit('change', v);
}

function reveal() {
  void nextTick(() => list.value?.querySelector(`[data-index="${active.value}"]`)?.scrollIntoView({ block: 'nearest' }));
}

let typed = '';
let typedAt = 0;
/** Jump to the next option starting with what was typed in the last half second. */
function typeahead(key: string) {
  const now = Date.now();
  typed = now - typedAt > 500 ? key : typed + key;
  typedAt = now;
  const n = props.options.length;
  const from = typed.length > 1 ? active.value : active.value + 1;
  for (let k = 0; k < n; k++) {
    const i = (Math.max(0, from) + k) % n;
    if (enabled(i) && props.options[i]!.label.toLowerCase().startsWith(typed.toLowerCase())) {
      active.value = i;
      reveal();
      return;
    }
  }
}

function onKey(e: KeyboardEvent) {
  if (!open.value) {
    if (['ArrowDown', 'ArrowUp', 'Enter', ' '].includes(e.key)) {
      e.preventDefault();
      void show();
    } else if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
      void show().then(() => typeahead(e.key));
    }
    return;
  }
  const last = props.options.length;
  const moves: Record<string, () => number> = {
    ArrowDown: () => step(active.value, 1),
    ArrowUp: () => step(active.value, -1),
    Home: () => step(-1, 1),
    End: () => step(last, -1),
    PageDown: () => Array.from({ length: 8 }).reduce<number>((i) => step(i, 1), active.value),
    PageUp: () => Array.from({ length: 8 }).reduce<number>((i) => step(i, -1), active.value),
  };
  if (moves[e.key]) {
    e.preventDefault();
    active.value = moves[e.key]!();
    reveal();
  } else if (e.key === 'Enter' || e.key === ' ') {
    e.preventDefault();
    choose(active.value);
  } else if (e.key === 'Escape') {
    e.preventDefault();
    e.stopPropagation();
    hide();
  } else if (e.key === 'Tab') {
    hide();
  } else if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
    typeahead(e.key);
  }
}

// Close on a press anywhere else; follow the button when the page scrolls.
const outside = (e: PointerEvent) => {
  const t = e.target as Node;
  if (!trigger.value?.contains(t) && !list.value?.contains(t)) hide();
};
function listen(on: boolean) {
  const doc = on ? document.addEventListener.bind(document) : document.removeEventListener.bind(document);
  const win = on ? window.addEventListener.bind(window) : window.removeEventListener.bind(window);
  doc('pointerdown', outside as EventListener, true);
  win('scroll', position, true);
  win('resize', position);
}
watch(open, listen);
// Directly: the watcher above is stopped before it could see the menu close.
onBeforeUnmount(() => listen(false));
</script>

<template>
  <button
    ref="trigger"
    type="button"
    role="combobox"
    class="dropdown"
    :class="[size === 'sm' && 'dropdown-sm', $attrs.class]"
    :style="$attrs.style as string"
    :title="($attrs.title as string) ?? shown"
    :aria-label="$attrs['aria-label'] as string"
    :aria-expanded="open"
    aria-haspopup="listbox"
    :aria-controls="`${id}-list`"
    :aria-activedescendant="open && active >= 0 ? `${id}-${active}` : undefined"
    :disabled="$attrs.disabled as boolean"
    :data-value="modelValue ?? ''"
    @click.stop="open ? hide() : show()"
    @keydown="onKey"
  >
    <span class="min-w-0 flex-1 truncate text-left" :class="selected < 0 && 'text-ink-faint'" :style="options[selected]?.style">{{
      shown
    }}</span>
    <Icon name="chevron-down" :size="size === 'sm' ? 12 : 14" class="shrink-0 text-ink-faint" />
  </button>
  <!-- In <body>: inside a <label>, a click on an option would also click the button. -->
  <Teleport to="body">
    <ul
      v-if="open"
      :id="`${id}-list`"
      ref="list"
      popover="manual"
      role="listbox"
      class="dropdown-list"
      :class="size === 'sm' && 'text-xs'"
      :style="place"
      @click.stop
    >
      <template v-for="(o, i) in options" :key="`${i}:${o.value}`">
        <li v-if="heading(i)" role="presentation" class="px-2.5 pb-1 pt-2 text-2xs uppercase tracking-wide text-ink-faint">
          {{ heading(i) }}
        </li>
        <li
          :id="`${id}-${i}`"
          role="option"
          :data-index="i"
          :data-value="o.value ?? ''"
          :aria-selected="i === selected"
          :aria-disabled="o.disabled || undefined"
          class="dropdown-option"
          :class="{ active: i === active, chosen: i === selected, 'opacity-50': o.disabled }"
          @pointermove="enabled(i) && (active = i)"
          @click="choose(i)"
        >
          <span class="min-w-0 flex-1 truncate" :style="o.style">{{ o.label }}</span>
          <span v-if="o.note" class="shrink-0 text-2xs text-ink-faint">{{ o.note }}</span>
        </li>
      </template>
    </ul>
  </Teleport>
</template>
