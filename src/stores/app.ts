import { defineStore } from 'pinia';
import { computed, ref } from 'vue';
import { readStored, useStoredRef, writeStored } from '../composables/useStoredRef';
import { api, type WritingLog } from '../lib/api';
import { errorText } from '../lib/errors';
import type { BookSummary, Catalog, Health, Info, KindInfo, ModelInfo, Settings } from '../lib/types';

const isCloud = (m: ModelInfo) => m.where === 'cloud';
/** Cloud model ids carry a routing prefix; show the bare name. */
/** "hermes3:8b · 8.0B" for a local model, the bare model name for a cloud one. */
export const modelLabel = (m: ModelInfo) =>
  isCloud(m) ? m.name.slice(m.name.indexOf(':') + 1) : m.parameterSize ? `${m.name} · ${m.parameterSize}` : m.name;

/** Billions of parameters, from Ollama's "4.3B" or "567M". */
export function parameterCount(m: ModelInfo) {
  const match = /^([\d.]+)\s*([BM])$/i.exec(m.parameterSize?.trim() ?? '');
  if (!match) return null;
  return Number(match[1]) / (match[2]!.toUpperCase() === 'M' ? 1000 : 1);
}

// Below this, local models plan unreliably: in testing a 4B model spilled JSON
// into titles and collapsed outlines, where 7B and 8B models didn't.
const SMALL_MODEL = 6;

/** A local model small enough that planning with it is unreliable. */
export function isSmallModel(m: ModelInfo | undefined) {
  const n = m && !isCloud(m) ? parameterCount(m) : null;
  return n !== null && n < SMALL_MODEL;
}

/** What to know about a model before planning with it. */
export function modelHint(m: ModelInfo | undefined) {
  if (!m) return '';
  if (isCloud(m)) return 'A cloud model: you pay for the text it reads and writes.';
  if (isSmallModel(m))
    return `${m.parameterSize} parameters: quick, but its outlines and interview questions can come back broken. A 7B or larger model plans more reliably.`;
  return m.parameterSize ? `${m.parameterSize} parameters.` : '';
}

const MODEL_KEY = 'sagaloom.model';

export interface Confirmation {
  title: string;
  message: string;
  /** The button that goes ahead, e.g. "Delete chapter". */
  action: string;
  /** Goes ahead with something that can't be undone. */
  danger?: boolean;
  answer: (yes: boolean) => void;
}

export interface ToastAction {
  label: string;
  run: () => unknown;
}

interface Toast {
  id: number;
  text: string;
  kind: '' | 'ok' | 'err';
  action?: ToastAction;
}

const THEME_IDS = ['latte', 'frappe', 'macchiato', 'mocha'];
/** The theme to show for a stored setting: Frappé when none, or an unknown one, is set. */
export const themeOf = (id?: string) => (id && THEME_IDS.includes(id) ? id : 'frappe');

export const useApp = defineStore('app', () => {
  const info = ref<Info | null>(null);
  const catalog = ref<Catalog>({
    kinds: [],
    ages: [],
    areas: { novel: [], picture: [], genres: [], older: [] },
    actColors: [],
    languages: [],
  });
  const settings = ref<Settings | null>(null);
  const models = ref<ModelInfo[]>([]);
  const health = ref<Health | null>(null);
  const model = ref(readStored(MODEL_KEY) ?? '');
  const books = ref<BookSummary[]>([]);
  const toasts = ref<Toast[]>([]);
  const settingsOpen = ref(false);
  /** The open book's details dialog. */
  const detailsOpen = ref(false);
  /** Which side panel is open as a drawer on narrow screens. */
  const drawer = ref<'' | 'sidebar' | 'context'>('');
  /** Whether the chapter list and the planning panel show on a wide screen,
   * where they sit beside the page instead of over it. */
  const sidebarShown = useStoredRef<'1' | '0'>('sagaloom.sidebar', '1');
  const contextShown = useStoredRef<'1' | '0'>('sagaloom.context', '1');
  /** The writing panel's open tab, kept across reloads and set by links to a check. */
  const writingTab = useStoredRef<'write' | 'notes' | 'check'>('sagaloom.writingTab', 'write');
  /** Show or hide a side panel: in place where the screen is wide enough
   * for it to sit beside the page (the chapter list from 1024px, the
   * planning panel from 1280px), else as a drawer over it. */
  function togglePanel(which: 'sidebar' | 'context') {
    const wide = window.matchMedia(which === 'sidebar' ? '(min-width: 1024px)' : '(min-width: 1280px)').matches;
    const shown = which === 'sidebar' ? sidebarShown : contextShown;
    if (wide) shown.value = shown.value === '1' ? '0' : '1';
    else drawer.value = drawer.value === which ? '' : which;
  }

  let toastId = 0;
  /**
   * A passing message. With an action (Undo) it stays long enough to use it,
   * and replaces an older one: only the latest change can be undone there.
   */
  function toast(text: string, kind: Toast['kind'] = '', action?: ToastAction) {
    const id = ++toastId;
    if (action) toasts.value = toasts.value.filter((t) => !t.action);
    toasts.value.push({ id, text, kind, action });
    setTimeout(() => dismiss(id), action ? 10000 : kind === 'err' ? 6000 : 2600);
  }

  function dismiss(id: number) {
    toasts.value = toasts.value.filter((t) => t.id !== id);
  }
  const fail = (e: unknown) => toast(errorText(e), 'err');

  // ---------- confirmation ----------
  // Asked in the app (not window.confirm), so it looks the same everywhere.
  const confirming = ref<Confirmation | null>(null);

  /** Ask the author to confirm something; resolves to their answer. */
  function confirm(ask: Omit<Confirmation, 'answer'>) {
    return new Promise<boolean>((resolve) => {
      confirming.value = {
        ...ask,
        answer: (yes) => {
          confirming.value = null;
          resolve(yes);
        },
      };
    });
  }

  function setModel(name: string) {
    model.value = name;
    writeStored(MODEL_KEY, name);
  }

  const modelInstalled = (name: string) => models.value.some((m) => m.name === name);
  /** The model for reading and checking: the helper model when one is set and installed, else the writing model. */
  const helper = computed(() => {
    const h = settings.value?.helperModel ?? '';
    return h && modelInstalled(h) ? h : model.value;
  });
  /** The model a character chat drafts with: the character model when one is set and installed, else the writing model. */
  const characterModel = computed(() => {
    const c = settings.value?.characterModel ?? '';
    return c && modelInstalled(c) ? c : model.value;
  });
  const localModels = computed(() => models.value.filter((m) => !isCloud(m)));
  const cloudModels = computed(() => models.value.filter(isCloud));

  const kindInfo = (id: string): KindInfo | undefined => catalog.value.kinds.find((k) => k.id === id) ?? catalog.value.kinds[0];
  /** The unit word for `n` of a kind: "1 chapter", "14 spreads". */
  const unitsOf = (kind: string, n: number) => {
    const k = kindInfo(kind);
    return (n === 1 ? k?.unit : k?.units) ?? 'chapters';
  };

  /** Editor preferences and theme are CSS custom properties. */
  function applySettings(s: Settings | null = settings.value) {
    if (!s) return;
    const root = document.documentElement;
    root.dataset.theme = themeOf(s.appearance?.theme);
    root.style.setProperty('--ed-size', `${s.editor.fontSize}px`);
    root.style.setProperty('--ed-lh', String(s.editor.lineHeight));
    root.style.setProperty('--ed-measure', `${s.editor.measure}ch`);
  }

  async function saveSettings(next: Settings) {
    settings.value = await api.saveSettings(next);
    if (settings.value.defaultModel) setModel(settings.value.defaultModel);
    applySettings();
    await refreshProvider();
  }

  async function resetSettings() {
    settings.value = await api.resetSettings();
    applySettings();
  }

  async function refreshProvider() {
    try {
      const s = await api.status();
      health.value = s.health;
      models.value = s.models;
      const anyCloud = s.health.cloud.enabled && s.health.cloud.ok;
      const toSettings = { label: 'Settings', run: () => (settingsOpen.value = true) };
      if (!s.health.ollama && !anyCloud)
        toast(s.health.reason || "Can't reach Ollama. Start it, then choose Refresh models in Settings.", 'err', toSettings);
      if (s.health.cloud.reason)
        toast(`Your cloud model isn't working: ${s.health.cloud.reason} Check the key in Settings.`, 'err', toSettings);
      // The saved default wins, then this device's last choice; a cloud
      // model is picked only when no local one exists. With no models
      // at all (Ollama down), keep the remembered choice for next time.
      if (!models.value.length) return;
      const preferred = settings.value?.defaultModel || model.value;
      setModel(modelInstalled(preferred) ? preferred : (localModels.value[0] ?? models.value[0])!.name);
    } catch (e) {
      fail(e);
    }
  }

  /** Refresh the model list on request, and say so. */
  async function refreshModels() {
    await refreshProvider();
    toast('Models updated.');
  }

  async function loadBooks() {
    books.value = (await api.books()).books;
  }

  // ---------- writing goals ----------
  // Words added each day (from the server's log), and this session's share:
  // today's count when the app opened, kept per day.
  const writing = ref<WritingLog | null>(null);
  const sessionStart = ref<{ date: string; words: number } | null>(null);
  let lastWritingLoad = 0;
  let trailing: ReturnType<typeof setTimeout> | undefined;
  /** At most every few seconds; a call inside the wait runs once at its end. */
  async function refreshWriting(force = false) {
    const wait = 5000 - (Date.now() - lastWritingLoad);
    if (!force && wait > 0) {
      clearTimeout(trailing);
      trailing = setTimeout(() => void refreshWriting(true), wait);
      return;
    }
    clearTimeout(trailing);
    lastWritingLoad = Date.now();
    try {
      writing.value = await api.writingLog();
      const today = writing.value.days.at(-1)!.date;
      if (sessionStart.value?.date !== today) sessionStart.value = { date: today, words: writing.value.today };
    } catch {
      /* an older server without a log */
    }
  }
  const sessionWords = computed(() => (writing.value && sessionStart.value ? writing.value.today - sessionStart.value.words : 0));
  /** Focus mode: only the manuscript on screen. */
  const focus = ref(false);

  async function boot() {
    const [i, c, s] = await Promise.all([
      api.info().catch(() => null),
      api.catalog().catch(() => catalog.value),
      api.settings().catch((e) => {
        fail(e);
        return null;
      }),
    ]);
    info.value = i;
    catalog.value = c;
    settings.value = s;
    applySettings();
    await Promise.all([refreshProvider(), loadBooks().catch(fail), refreshWriting(true)]);
  }

  return {
    info,
    catalog,
    settings,
    models,
    health,
    model,
    helper,
    characterModel,
    books,
    toasts,
    settingsOpen,
    detailsOpen,
    drawer,
    sidebarShown,
    contextShown,
    writingTab,
    togglePanel,
    localModels,
    cloudModels,
    kindInfo,
    unitsOf,
    toast,
    dismiss,
    fail,
    confirming,
    confirm,
    setModel,
    modelInstalled,
    applySettings,
    saveSettings,
    resetSettings,
    refreshProvider,
    refreshModels,
    loadBooks,
    writing,
    refreshWriting,
    sessionWords,
    focus,
    boot,
  };
});
