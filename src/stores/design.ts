// The open book's page design: the catalog of choices, changing a setting,
// presets, uploaded fonts, and the model's suggestion with a way back. The
// design itself lives in the book store, which saves it with the book.

import { defineStore } from 'pinia';
import { computed, ref, toRaw, watch } from 'vue';
import { api } from '../lib/api';
import { firstFamily, installed } from '../lib/bookFonts';
import type { Design, DesignCatalog } from '../lib/types';
import { useApp } from './app';
import { useBook } from './book';

export const useDesign = defineStore('design', () => {
  const app = useApp();
  const book = useBook();

  const catalog = ref<DesignCatalog | null>(null);
  async function loadCatalog() {
    if (catalog.value) return;
    try {
      catalog.value = await api.designCatalog();
    } catch (e) {
      app.fail(e);
    }
  }

  const design = computed(() => book.book!.design);
  const preset = (id: string) => catalog.value?.presets.find((p) => p.id === id) ?? null;
  /** The preset in use, or the one a custom design started from. */
  const origin = computed(() => preset(design.value.preset === 'custom' ? design.value.basedOn : design.value.preset));

  /** Faces neither shipped with the app nor installed here: they'd show in a fallback. */
  const missingFonts = computed(() => {
    const out = new Set<string>();
    for (const f of catalog.value?.fonts ?? []) if (!f.bundled && !installed(firstFamily(f.stack))) out.add(f.id);
    return out;
  });

  /**
   * Change one setting by its path ("type.size"). A typeface or trim brings
   * what goes with it. Any change makes the design custom, remembering the
   * preset it came from.
   */
  function change(path: string, value: unknown) {
    const d = design.value;
    const keys = path.split('.');
    const last = keys.pop()!;
    const group = keys.reduce<Record<string, unknown>>((o, k) => (o[k] ??= {}) as Record<string, unknown>, d as never);
    group[last] = value;
    if (path === 'type.fontId') {
      const font = catalog.value?.fonts.find((f) => f.id === value);
      d.type.stack = font ? font.stack : `'up-${String(value).slice(7)}',Georgia,serif`;
    }
    if (path === 'trim.id') {
      const t = catalog.value?.trims.find((x) => x.id === value);
      if (t) d.trim = { id: t.id, w: t.w, h: t.h };
    }
    if (d.preset !== 'custom') d.basedOn = d.preset;
    d.preset = 'custom';
    book.setDesign(d);
  }

  async function applyPreset(id: string) {
    suggestion.value = null;
    book.setDesign(await api.designPreset(id));
  }

  /** Add a font file to the book and set the type in it. */
  async function uploadFont() {
    const item = await api.uploadAsset(book.id, 'font', ['woff2', 'woff', 'ttf', 'otf']);
    if (!item) return;
    book.book!.assets.push(item);
    change('type.fontId', `upload:${item.id}`);
    app.toast('Font added and applied.', 'ok');
  }

  /** The model's last design, until it's kept or undone: why it chose it, and what it replaced. */
  const suggestion = ref<{ rationale: string; before: Design } | null>(null);

  async function suggest(brief: string) {
    const before = structuredClone(toRaw(design.value));
    const rationale = await book.suggestDesign(brief);
    if (rationale !== undefined) suggestion.value = { rationale: rationale ?? '', before };
  }
  const keepSuggestion = () => (suggestion.value = null);
  // What came before belongs to the book it was made in.
  watch(() => book.id, keepSuggestion);
  function undoSuggestion() {
    if (!suggestion.value) return;
    book.setDesign(suggestion.value.before);
    suggestion.value = null;
    app.toast('Back to your design.', 'ok');
  }

  return {
    catalog,
    loadCatalog,
    design,
    origin,
    missingFonts,
    change,
    applyPreset,
    uploadFont,
    suggestion,
    suggest,
    keepSuggestion,
    undoSuggestion,
  };
});
