<script setup lang="ts">
import Icon from '../components/Icon.vue';
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import ActionMenu, { type MenuAction } from '../components/ActionMenu.vue';
import AiPanel from '../components/write/AiPanel.vue';
import ChapterPlan from '../components/write/ChapterPlan.vue';
import ActPicker from '../components/outline/ActPicker.vue';
import StatusPicker from '../components/outline/StatusPicker.vue';
import ChapterFrame from '../components/outline/ChapterFrame.vue';
import WordProgress from '../components/outline/WordProgress.vue';
import NotesComposer from '../components/write/NotesComposer.vue';
import FindBar from '../components/write/FindBar.vue';
import DraftsModal from '../components/write/DraftsModal.vue';
import EntryCard from '../components/write/EntryCard.vue';
import InlineSuggestion from '../components/write/InlineSuggestion.vue';
import SelectionMenu from '../components/write/SelectionMenu.vue';
import WritingStatus from '../components/write/WritingStatus.vue';
import { useAiWriter } from '../composables/useAiWriter';
import { useTracked, type Tracked } from '../composables/useTracked';
import { useCommands } from '../composables/useCommands';
import { useSavedPhrases } from '../composables/useSavedPhrases';
import { lines } from '../lib/phrases';
import { useEditorSelection } from '../composables/useEditorSelection';
import { issueAt, markParts, mentionRanges, quoteAt, type MarkKind } from '../lib/bible';
import { dialogue, dialogueParts } from '../lib/dialogue';
import { slantSafe } from '../lib/upright';
import {
  PROSE_KINDS,
  ordinaryWords,
  petPhrases,
  proseMarks,
  sentenceIndex,
  type PetPhrase,
  type ProseKind,
  type ProseMark,
} from '../lib/prose';
import { useProseMarks } from '../composables/useProseMarks';
import { caretAt, caretTop } from '../lib/caret';
import { editInPlace } from '../lib/edit';
import type { WriteAction } from '../lib/types';
import { writeRoute } from '../router';
import { useApp } from '../stores/app';
import { useBook } from '../stores/book';

const app = useApp();
const book = useBook();
const route = useRoute();
const router = useRouter();
const editor = ref<HTMLTextAreaElement>();
const instruction = ref('');
const aiOpen = ref(false);
const drafts = ref(false);
// The rarer things to do with a chapter, in one menu beside its status.
const chapterActions = computed((): MenuAction[] => {
  const c = ch.value;
  if (!c) return [];
  return [
    { label: 'Drafts', icon: 'history', run: () => (drafts.value = true) },
    { label: 'Split at cursor', icon: 'split', run: () => void split(c.id) },
    {
      label: 'Merge with next',
      icon: 'merge',
      disabled: book.chapters.at(-1)?.id === c.id,
      run: () => void book.mergeNext(c.id).catch(app.fail),
    },
    { label: `Delete ${book.unit('chapter')}`, icon: 'trash', danger: true, run: () => void remove(c.id) },
  ];
});

// The router guarantees the route names a real chapter (when there is one).
const ch = computed(() => book.chapter(route.params.chapter as string));
const selection = useEditorSelection(editor);

// The text cut for the mirror behind the textarea: the last continuity
// check's issues marked, and the names the bible knows (for their cards).
const mirror = ref<HTMLDivElement>();
const known = computed(() => {
  const b = book.book?.bible;
  if (!b) return [];
  return [
    ...b.characters.map((entry) => ({ entry, kind: 'character' })),
    ...b.locations.map((entry) => ({ entry, kind: 'place' })),
    ...(b.lore ?? []).flatMap((entry) => (typeof entry === 'object' && entry.name?.trim() ? [{ entry, kind: 'lore' }] : [])),
  ];
});
const mentions = computed(() => (ch.value ? mentionRanges(ch.value.content, known.value) : []));

// Prose to look at again. What needs the whole book (pet phrases, words it
// uses in lower case, sentences in other chapters) is counted once typing
// pauses, from a copy taken then.
const { shown: proseShown } = useProseMarks();
const bookText = ref<{ id: string; title: string; text: string }[]>([]);
let petTimer: ReturnType<typeof setTimeout> | undefined;
watch(
  () => book.chapters.map((c) => ({ id: c.id, title: c.title, text: c.content })),
  (texts) => {
    clearTimeout(petTimer);
    petTimer = setTimeout(() => (bookText.value = texts), bookText.value.length ? 1500 : 0);
  },
  { immediate: true },
);
const phrases = computed<PetPhrase[]>(() => petPhrases(bookText.value.map((c) => c.text)));
const ordinary = computed(() => ordinaryWords(bookText.value.map((c) => c.text)));
const otherSentences = computed(() => sentenceIndex(bookText.value.filter((c) => c.id !== ch.value?.id)));
/** Names the bible knows, word by word: repeating a name isn't an echo. */
const nameWords = computed(
  () => new Set(known.value.flatMap((k) => k.entry.name.toLowerCase().split(/[\s-]+/)).filter((w) => w.length > 1)),
);
const prose = computed(() =>
  ch.value
    ? proseMarks(ch.value.content, {
        skip: nameWords.value,
        phrases: phrases.value,
        names: known.value.map((k) => k.entry.name),
        ordinary: ordinary.value,
        others: otherSentences.value,
      })
    : null,
);
/** Name slips in this chapter, by the slip and the name it's close to. */
const slips = computed(() => {
  const out = new Map<string, { from: string; to: string; count: number }>();
  for (const m of (prose.value?.name ?? []) as ProseMark[]) {
    const from = ch.value!.content.slice(m.start, m.end);
    const e = out.get(from) ?? { from, to: m.fix!, count: 0 };
    e.count++;
    out.set(from, e);
  }
  return [...out.values()];
});
/** The marks turned on, in the text's order, for the panel's list (name slips have their own). */
const shownMarks = computed(() =>
  [...proseShown.value]
    .filter((k) => k !== 'name')
    .flatMap((k) => prose.value?.[k] ?? [])
    .toSorted((a, b) => a.start - b.start),
);
const proseCounts = computed(
  () => Object.fromEntries(PROSE_KINDS.map(({ kind }) => [kind, prose.value?.[kind].length ?? 0])) as Record<ProseKind, number>,
);

// Find in the chapter: where it opened from, and what it has found.
const finding = ref<{ from: number; initial: string } | null>(null);
const found = ref<{ matches: [number, number][]; current: number }>({ matches: [], current: -1 });
const findBar = ref<InstanceType<typeof FindBar>>();

/** Open find, on the selection if it's a few words on one line. */
function openFind() {
  if (finding.value) return findBar.value?.focus();
  const r = editor.value ? selection.read() : { start: 0, text: '' };
  finding.value = { from: r.start, initial: r.text.length < 80 && !r.text.includes('\n') ? r.text : '' };
}

function closeFind(at?: [number, number]) {
  finding.value = null;
  found.value = { matches: [], current: -1 };
  if (at) selection.select(...at);
  else editor.value?.focus();
}

/** Replace from the find bar, as typing would. */
function replaceFound(start: number, end: number, text: string) {
  const c = ch.value!;
  if (!edit(start, end, text)) c.content = c.content.slice(0, start) + text + c.content.slice(end);
  book.saveChapter(c);
  if (end - start < c.content.length) markChange([start, start + text.length]);
}

const marks = computed(() => {
  const c = ch.value;
  if (!c) return [];
  const highlights: { start: number; end: number; mark: MarkKind; tip?: string }[] = [
    ...(book.continuityOf(c)?.issues ?? []).map((i) => ({ at: issueAt(c.content, i), mark: 'issue' as const, tip: undefined })),
    ...(c.marginNotes ?? []).map((n) => ({ at: quoteAt(c.content, n), mark: 'note' as const, tip: undefined })),
    ...(book.voicesOf(c)?.slips ?? []).map((v) => ({ at: quoteAt(c.content, v), mark: 'voice' as const, tip: `${v.speaker}: ${v.why}` })),
  ].flatMap(({ at, mark, tip }) => (at ? [{ start: at[0], end: at[1], mark, tip }] : []));
  for (const kind of proseShown.value) highlights.push(...(prose.value?.[kind] ?? []).map((m) => ({ ...m, mark: m.kind, tip: m.note })));
  const target = ai.suggestion.value?.where;
  if (target?.chapterId === c.id && target.end > target.start) highlights.push({ start: target.start, end: target.end, mark: 'target' });
  if (fresh.value && lastHere.value) highlights.push({ start: lastHere.value.start, end: lastHere.value.end, mark: 'recent' });
  if (finding.value)
    found.value.matches.forEach(([start, end], i) => highlights.push({ start, end, mark: i === found.value.current ? 'found' : 'find' }));
  if (!highlights.length && !mentions.value.length) return [];
  return markParts(c.content, highlights, mentions.value);
});

// Dialogue slanted or tinted: the words drawn from a copy under the
// textarea (above the marks), the textarea's own letters transparent.
const slant = computed(() => (app.settings?.editor.slantDialogue ?? false) && slantSafe.value);
const tint = computed(() => app.settings?.editor.tintDialogue ?? false);
const textLayer = ref<HTMLDivElement>();
const said = computed(() => (ch.value && (slant.value || tint.value) ? dialogueParts(ch.value.content, dialogue(ch.value.content)) : []));
const markClass = (m: MarkKind) =>
  m === 'find' || m === 'found'
    ? `find-mark ${m}-mark`
    : m === 'target' || m === 'recent'
      ? `${m}-mark`
      : m === 'issue' || m === 'note' || m === 'voice'
        ? `${m}-mark`
        : `prose-mark ${m}-mark`;

// A name's card shows after the pointer rests on it a moment, and stays
// while the pointer is on the card.
const card = ref<{ at: number; x: number; y: number } | null>(null);
/** A note being written on the selected passage. */
const noteDraft = ref<{ start: number; end: number; text: string } | null>(null);
function startNote() {
  const r = selection.read();
  if (!r.text.trim()) return;
  aiOpen.value = true;
  noteDraft.value = r;
}
let pending: ReturnType<typeof setTimeout> | undefined;
let onCard = false;
/** What a prose or voice mark under the pointer is about. */
const tip = ref<{ text: string; x: number; y: number } | null>(null);
function hover(e: MouseEvent) {
  const under = document.elementsFromPoint(e.clientX, e.clientY);
  const tipped = under.find((n) => n instanceof HTMLElement && n.dataset.tip) as HTMLElement | undefined;
  if (tipped) {
    const r = tipped.getBoundingClientRect();
    tip.value = { text: tipped.dataset.tip!, x: r.left, y: r.bottom };
  } else tip.value = null;
  const el = under.find((n) => n instanceof HTMLElement && n.dataset.mention);
  const at = el instanceof HTMLElement ? Number(el.dataset.mention) : -1;
  if (card.value && card.value.at === at) return;
  clearTimeout(pending);
  if (at < 0) {
    pending = setTimeout(() => !onCard && (card.value = null), 250);
    return;
  }
  const r = (el as HTMLElement).getBoundingClientRect();
  pending = setTimeout(() => (card.value = { at, x: r.left, y: r.top }), 350);
}
function unhover() {
  tip.value = null;
  clearTimeout(pending);
  pending = setTimeout(() => !onCard && (card.value = null), 250);
}
/** Clicking or typing in the text puts the card away. */
function dropCard() {
  tip.value = null;
  clearTimeout(pending);
  onCard = false;
  card.value = null;
}
const enterCard = () => (onCard = true);
function leaveCard() {
  onCard = false;
  unhover();
}
const shown = computed(() => (card.value ? mentions.value[card.value.at] : undefined));

/** A short selection that isn't a name the bible knows yet: offered as a new entry. */
const newName = computed(() => {
  const t = selection.text.value.trim().replace(/\s+/g, ' ');
  if (!t || t.length > 40 || selection.words.value > 2 || /[.!?;:"“”]/.test(t)) return '';
  return known.value.some((k) => k.entry.name.trim().toLowerCase() === t.toLowerCase()) ? '' : t;
});
function addToBible(kind: 'characters' | 'locations') {
  // Read first: once it's in the bible, it isn't a new name any more.
  const name = newName.value;
  const b = book.book!.bible;
  b[kind] = [...b[kind], { name, description: '' }];
  book.touchBible(kind);
  app.toast(`Added “${name}” to the bible.`, 'ok', {
    label: 'Open',
    run: () => void router.push({ name: 'bible', params: { id: book.id }, query: { q: name } }),
  });
}

/** Where the textarea scrolls inside itself (no field-sizing), the marks follow. */
function syncMirror() {
  const top = editor.value?.scrollTop ?? 0;
  if (mirror.value) mirror.value.scrollTop = top;
  if (textLayer.value) textLayer.value.scrollTop = top;
}
/** Change the open chapter as typing would, so Ctrl+Z can undo it. */
const edit = (start: number, end: number, text: string) => editInPlace(editor.value, start, end, text);
const ai = useAiWriter(() => ch.value, edit);

// The last change the app made (an accepted suggestion, a version, a
// replace): marked for a few seconds, and kept so it can be found again.
const changes = useTracked(() => ch.value);
const lastChange = ref<Tracked | null>(null);
const fresh = ref(false);
let freshTimer: ReturnType<typeof setTimeout> | undefined;
/** Mark a change just made, for a few seconds. */
function flash() {
  fresh.value = true;
  clearTimeout(freshTimer);
  freshTimer = setTimeout(() => (fresh.value = false), 6000);
}
function markChange([start, end]: [number, number]) {
  if (!ch.value) return;
  changes.untrack(lastChange.value);
  lastChange.value = changes.track(ch.value, start, end);
  flash();
}
/** The last change in this chapter, if there is one. */
const lastHere = computed(() => (lastChange.value?.chapterId === ch.value?.id ? lastChange.value : null));
function goToLastChange() {
  const c = lastHere.value;
  if (!c) return;
  selection.select(c.start, c.end);
  flash();
}
/** Select a kept suggestion's text, if it's still in the chapter as it went in. */
function findKept(text: string) {
  const at = ch.value?.content.indexOf(text.trim()) ?? -1;
  if (at < 0) return app.toast('That text has changed since it went in.', 'err');
  selection.select(at, at + text.trim().length);
}
async function acceptSuggestion() {
  const at = await ai.accept();
  if (at) markChange(at);
}
/** Below this width the panel is a bottom sheet, over the lower half of the page. */
const sheet = () => !window.matchMedia('(min-width: 1280px)').matches;
/** Bring the passage a suggestion is for into view, out from under the sheet. */
async function locateSuggestion() {
  const w = ai.suggestion.value?.where;
  if (!w || w.chapterId !== ch.value?.id) return;
  if (sheet()) aiOpen.value = false;
  selection.reveal(w.start);
  await nextTick();
  // The page grows to make room under the buttons a frame later (the
  // suggestion measures itself as it's drawn): scroll once it has.
  await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  // Its keep/let go buttons too, which follow the text.
  // Centred, clear of a phone's bottom bar.
  document.querySelector('[data-testid="suggestion"] [role="toolbar"]')?.scrollIntoView({ block: 'center' });
}
/** Whether the suggestion's buttons are out of sight or in the bottom fifth of the screen. */
function lowOnScreen() {
  const bar = document.querySelector('[data-testid="suggestion"] [role="toolbar"]');
  if (!bar) return false;
  const r = bar.getBoundingClientRect();
  return r.top < 0 || r.bottom > window.innerHeight * 0.8;
}
/** The notes dialog: on a new selection, "again" on the last revision, or to fix the suggestion. */
const composer = ref<{
  excerpt: string;
  again: boolean;
  fix?: boolean;
  range?: ReturnType<typeof selection.read>;
  initial?: string;
} | null>(null);

const directions = useSavedPhrases('directions');
const notesUsed = useSavedPhrases('notes');

// ---------- in the page: the selection's menu, and the suggestion ----------
/** Where the selection menu sits, over the line the selection starts on. */
const menuAt = ref<{ top: number; left: number; below: boolean } | null>(null);
let pointerX: number | null = null;
/** A selection made by the keyboard (or a script) places the menu by the text, not the pointer. */
function onSelect() {
  pointerX = null;
  placeMenu();
}
function placeMenu() {
  const el = editor.value;
  if (!el || el.selectionStart === el.selectionEnd || !el.value.slice(el.selectionStart, el.selectionEnd).trim()) {
    menuAt.value = null;
    return;
  }
  const start = caretAt(el, el.selectionStart);
  // Over where the pointer let go, or where the selection starts; kept inside the column.
  const x = pointerX === null ? start.left : pointerX - el.getBoundingClientRect().left;
  const left = Math.max(0, Math.min(x - 150, el.clientWidth - 400));
  const top = start.top;
  // Over the first line, it would cover the heading: under the last one instead.
  const below = top < 48;
  const lineHeight = parseFloat(getComputedStyle(el).lineHeight) || 30;
  menuAt.value = below ? { top: caretTop(el, el.selectionEnd) + lineHeight + 4, left, below } : { top: top - 6, left, below };
}
function onPointerUp(e: MouseEvent) {
  pointerX = e.clientX;
  placeMenu();
}
function onKeySelect() {
  pointerX = null;
  placeMenu();
}
/** Leaving the text puts the menu away, unless it's the menu being used. */
function onEditorBlur(e: FocusEvent) {
  if (!(e.relatedTarget instanceof HTMLElement && e.relatedTarget.closest('.selection-menu'))) menuAt.value = null;
}
const menuShown = computed(() => !!menuAt.value && selection.words.value > 0 && !ai.suggestion.value && !composer.value && !app.focus);
/** Run something from the menu, and put the menu away. */
function fromMenu(act: () => void) {
  menuAt.value = null;
  act();
}
/** How tall the page must be for the suggestion's buttons to scroll up to the middle of the screen. */
const suggestionReach = ref(0);

function run(action: WriteAction) {
  if (instruction.value.trim()) directions.add([instruction.value]);
  void ai.run(action, selection.read(), instruction.value.trim()).then(() => {
    // On a phone the sheet would cover what's just been written. On a wide
    // screen it's brought up only when its buttons ended low or out of sight.
    if (ai.suggestion.value && (sheet() || lowOnScreen())) void locateSuggestion();
  });
  if (sheet()) aiOpen.value = false;
}

function revise() {
  const range = selection.read();
  if (!range.text.trim()) return app.toast('Select a passage to revise.', 'err');
  composer.value = { excerpt: range.text, again: false, range };
}

/** Revise a passage a note points at, the note as where the notes start. */
function reviseFrom(start: number, end: number, notes: string) {
  selection.select(start, end);
  const range = selection.read();
  composer.value = { excerpt: range.text, again: false, range, initial: notes };
}

// A Revise asked for elsewhere (the whole-book check) waits for its chapter
// to be open here, then starts as if from this panel.
watch(
  () => [book.pendingRevise, ch.value?.id] as const,
  async ([want]) => {
    const c = ch.value;
    if (!want || !c || want.chapterId !== c.id) return;
    book.pendingRevise = null;
    await nextTick();
    const at = quoteAt(c.content, want);
    if (!at) return app.toast('That passage has changed since. Find it in the text to revise it.', 'err');
    aiOpen.value = true;
    reviseFrom(at[0], at[1], want.notes);
  },
  { immediate: true, flush: 'post' },
);

function onNotes(notes: string) {
  notesUsed.add(lines(notes));
  const c = composer.value!;
  composer.value = null;
  aiOpen.value = true;
  if (c.fix) void ai.fix(notes);
  else if (c.again) ai.reviseAgain(notes);
  else ai.revise(c.range!, notes);
}

// ---------- three versions ----------
const versions = ref<{ start: number; end: number; original: string; list: string[] } | null>(null);

async function threeVersions() {
  const c = ch.value!;
  const r = selection.read();
  if (!r.text.trim()) return app.toast('Select a passage to get three versions of.', 'err');
  aiOpen.value = true;
  const list = await book.versionsOf(c, { start: r.start, end: r.end }, instruction.value.trim());
  if (list && ch.value === c) versions.value = { start: r.start, end: r.end, original: r.text, list };
}

/** Put a version in place of the passage (where it is now), keeping a draft first. */
async function useVersion(text: string) {
  const v = versions.value!;
  const c = ch.value!;
  const at = c.content.slice(v.start, v.end) === v.original ? v.start : c.content.indexOf(v.original);
  if (at < 0) return app.toast('That passage has changed since. Select it again.', 'err');
  await book.keepDraft(c, 'Before choosing a version').catch(() => null);
  if (!edit(at, at + v.original.length, text)) c.content = c.content.slice(0, at) + text + c.content.slice(at + v.original.length);
  book.saveChapter(c);
  versions.value = null;
  selection.select(at, at + text.length);
  markChange([at, at + text.length]);
  app.toast('Put in. Ctrl+Z takes it back, and the passage before it is kept in Drafts.', 'ok');
}

// Opening a chapter gets the writing model ready for it.
watch(
  () => [ch.value?.id, app.model] as const,
  () => {
    versions.value = null;
    if (ch.value) book.warm(ch.value);
  },
  { immediate: true },
);

/** Split at the cursor; the first half stays open. */
async function split(id: string) {
  await book.splitChapter(id, selection.read().start).catch(app.fail);
}

/** Delete the chapter, then open the one that took its place (or the one before). */
async function remove(id: string) {
  const at = book.chapters.findIndex((c) => c.id === id);
  if (!(await book.deleteChapter(id))) return;
  const next = book.chapters[at] ?? book.chapters[at - 1];
  await router.push(writeRoute(book.id, next?.id));
}

/** The chapter `by` away from this one, if there is one. */
function step(by: -1 | 1) {
  const at = book.chapters.findIndex((c) => c.id === ch.value?.id);
  const next = book.chapters[at + by];
  if (next) void router.push(writeRoute(book.id, next.id));
}

/**
 * Ctrl+Enter continues, or puts in a finished suggestion; Escape lets it go;
 * Alt+Page Up / Page Down move between chapters. Not while a dialog is open.
 */
function keys(e: KeyboardEvent) {
  if (composer.value || drafts.value || document.querySelector('[role="dialog"]')) return;
  const mod = e.ctrlKey || e.metaKey;
  // A suggestion for another chapter waits there, out of reach of these keys.
  const s = ai.suggestion.value?.where.chapterId === ch.value?.id ? ai.suggestion.value : null;
  if (mod && e.key === 'Enter') {
    e.preventDefault();
    if (s && !s.streaming && s.text) void acceptSuggestion();
    else if (!ai.suggestion.value) run('continue');
  } else if (mod && e.shiftKey && e.key.toLowerCase() === 'f') {
    e.preventDefault();
    app.focus = !app.focus;
  } else if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'f') {
    e.preventDefault();
    openFind();
  } else if (e.key === 'Escape' && s) {
    e.preventDefault();
    ai.discard();
  } else if (e.key === 'Escape' && app.focus) {
    e.preventDefault();
    app.focus = false;
  } else if (e.altKey && (e.key === 'PageDown' || e.key === 'PageUp')) {
    e.preventDefault();
    step(e.key === 'PageDown' ? 1 : -1);
  }
}
onMounted(() => window.addEventListener('keydown', keys));
onBeforeUnmount(() => {
  window.removeEventListener('keydown', keys);
  for (const t of [petTimer, pending, freshTimer]) clearTimeout(t);
  app.focus = false;
});

/** In focus mode the line being written stays a little above the middle of the screen. */
function typewriter() {
  const el = editor.value;
  const scroller = el?.closest('.overflow-auto');
  if (!app.focus || !el || !scroller) return;
  const y = el.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop + caretTop(el);
  scroller.scrollTo({ top: Math.max(0, y - scroller.clientHeight * 0.45) });
}

useCommands(() => {
  const c = ch.value;
  if (!c) return [];
  return [
    { id: 'w:continue', label: 'Continue writing', group: 'Action', keys: 'Ctrl+Enter', run: () => run('continue') },
    ...(lastHere.value ? [{ id: 'w:last', label: 'Go to the last change', group: 'Action', run: goToLastChange }] : []),
    { id: 'w:find', label: `Find in this ${book.unit('chapter')}`, group: 'Action', keys: 'Ctrl+F', run: openFind },
    { id: 'w:next', label: `Next ${book.unit('chapter')}`, group: 'Action', keys: 'Alt+PgDn', run: () => step(1) },
    { id: 'w:prev', label: `Previous ${book.unit('chapter')}`, group: 'Action', keys: 'Alt+PgUp', run: () => step(-1) },
    { id: 'w:reader', label: 'Read this chapter as a first reader', group: 'Action', run: () => ((aiOpen.value = true), book.critique(c)) },
    { id: 'w:continuity', label: 'Check continuity', group: 'Action', run: () => ((aiOpen.value = true), book.checkContinuity(c)) },
    { id: 'w:drafts', label: 'Drafts of this chapter', group: 'Action', run: () => (drafts.value = true) },
    { id: 'w:voices', label: 'Listen to the dialogue', group: 'Action', run: () => ((aiOpen.value = true), book.checkVoices(c)) },
    { id: 'w:check', label: 'Check the whole book', group: 'Action', run: () => (book.sweepShown = true) },
    {
      id: 'w:focus',
      label: app.focus ? 'Leave focus mode' : 'Focus mode',
      group: 'Action',
      keys: 'Ctrl+Shift+F',
      run: () => (app.focus = !app.focus),
    },
    { id: 'w:split', label: 'Split at the cursor', group: 'Action', run: () => split(c.id) },
    { id: 'w:versions', label: 'Three versions of the selection', group: 'Action', run: threeVersions },
  ];
});

async function addFirst() {
  const id = await book.addChapter();
  if (id) await router.push(writeRoute(book.id, id));
}
</script>

<template>
  <div v-if="!ch" class="flex h-full flex-col items-center justify-center gap-3 p-10 text-center text-ink-dim">
    <p>No {{ book.unit('chapters') }} yet.</p>
    <button class="btn btn-primary" @click="addFirst">Add a {{ book.unit('chapter') }}</button>
  </div>
  <div v-else class="grid h-full min-h-0" :class="app.focus ? '' : 'xl:grid-cols-[minmax(0,1fr)_340px]'">
    <div class="flex min-h-0 flex-col overflow-auto px-5 py-6 lg:px-10">
      <!-- One column for heading and prose, measured in the manuscript's own
           type so its line length is what the settings say. -->
      <div class="mx-auto flex w-full max-w-[var(--ed-measure,72ch)] flex-1 flex-col text-[length:var(--ed-size,18px)]">
        <div class="font-sans">
          <input
            v-model="ch.title"
            class="h-serif w-full bg-transparent text-3xl outline-none placeholder:text-ink-faint"
            :placeholder="`${book.unit('Chapter')} title`"
            :aria-label="`${book.unit('Chapter')} title`"
            @input="book.saveOutline()"
          />
          <ChapterPlan v-if="!app.focus" :chapter="ch" />
          <p v-if="app.focus" class="mt-2 text-xs text-ink-faint"><WritingStatus :chapter="ch" /></p>
          <p v-if="ch.art" class="mt-2 text-xs text-teal">Picture: {{ ch.art }}</p>
          <div v-if="!app.focus" class="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1.5 text-xs text-ink-faint">
            <ActPicker v-if="book.kind?.hasActs" :chapter="ch" />
            <StatusPicker :chapter="ch" />
            <ChapterFrame :chapter="ch" />
            <WordProgress :chapter="ch" editable />
            <WritingStatus :chapter="ch" />
            <span>{{ book.saveState }}</span>
            <span class="ml-auto flex items-center gap-3">
              <button
                class="inline-flex items-center gap-1 hover:text-ink"
                title="Only the text on screen (Ctrl+Shift+F)"
                @click="app.focus = true"
              >
                Focus
              </button>
              <button
                v-if="lastHere"
                class="inline-flex items-center gap-1 hover:text-ink"
                title="Select what was last put in (an accepted suggestion, a version, a replace)"
                @click="goToLastChange"
              >
                <Icon name="back" :size="14" /> Last change
              </button>
              <ActionMenu :label="book.unit('Chapter')" icon="more" class="!h-auto !px-0 !text-xs" :actions="chapterActions" />
            </span>
          </div>
        </div>
        <!-- Continuity issues are marked on a copy of the text behind the
             textarea (which can't style its own words): same type, same
             wrapping, the words transparent and only the marks showing. -->
        <FindBar
          v-if="finding"
          ref="findBar"
          :key="ch.id"
          class="sticky top-2 z-20 mt-3"
          :text="ch.content"
          :from="finding.from"
          :initial="finding.initial"
          @found="(matches, current) => (found = { matches, current })"
          @show="(start) => selection.reveal(start)"
          @close="closeFind"
          @replace="replaceFound"
        />
        <div class="relative mt-4 flex flex-1 flex-col">
          <div
            v-if="marks.length"
            ref="mirror"
            aria-hidden="true"
            v-bind="book.langAttrs"
            class="manuscript-mirror pointer-events-none absolute inset-0 overflow-hidden font-serif text-[length:var(--ed-size,18px)] leading-[var(--ed-lh,1.78)] text-transparent"
          >
            <template v-for="(part, n) in marks" :key="n"
              ><mark v-if="part.mark" :class="markClass(part.mark)" :data-tip="part.tip">{{ part.text }}</mark
              ><span v-else-if="part.mention !== undefined" class="name-mark" :data-mention="part.mention">{{ part.text }}</span
              ><template v-else>{{ part.text }}</template></template
            >
          </div>
          <div
            v-if="said.length"
            ref="textLayer"
            aria-hidden="true"
            v-bind="book.langAttrs"
            class="manuscript-text pointer-events-none absolute inset-0 overflow-hidden font-serif text-[length:var(--ed-size,18px)] leading-[var(--ed-lh,1.78)] text-ink"
            :class="{ 'slant-said': slant, 'tint-said': tint }"
          >
            <template v-for="(part, n) in said" :key="n"
              ><span v-if="part.said" class="said">{{ part.text }}</span><template v-else>{{ part.text }}</template></template
            >
          </div>
          <textarea
            ref="editor"
            v-model="ch.content"
            :class="{ under: said.length }"
            :style="suggestionReach ? { minHeight: `max(60vh, ${suggestionReach}px)` } : undefined"
            v-bind="book.langAttrs"
            class="manuscript relative min-h-[60vh] w-full resize-none bg-transparent font-serif text-[length:var(--ed-size,18px)] leading-[var(--ed-lh,1.78)] text-ink outline-none placeholder:text-ink-faint"
            :spellcheck="app.settings?.editor.spellcheck ?? true"
            :placeholder="ai.suggestion.value?.where.chapterId === ch.id ? '' : book.kind?.editorPlaceholder"
            aria-label="Manuscript"
            v-on="selection.listeners"
            @input="book.saveChapter(ch)"
            @scroll="syncMirror"
            @mousemove="hover"
            @mouseleave="unhover"
            @keyup="typewriter"
            @click="typewriter"
            @mousedown="dropCard"
            @keydown="dropCard"
            @mouseup="onPointerUp"
            @select="onSelect"
            @keyup.shift="onKeySelect"
            @blur="onEditorBlur"
          />
          <InlineSuggestion
            v-if="ai.suggestion.value && ai.suggestion.value.where.chapterId === ch.id"
            :suggestion="ai.suggestion.value"
            :content="ch.content"
            @accept="acceptSuggestion()"
            @locate="locateSuggestion"
            @retry="ai.retry()"
            @more="composer = { excerpt: ai.suggestion.value?.text ?? '', again: true }"
            @fix="composer = { excerpt: ai.suggestion.value?.text ?? '', again: false, fix: true }"
            @discard="ai.discard()"
            @reach="(px) => (suggestionReach = px)"
          />
          <SelectionMenu
            v-if="menuShown"
            :top="menuAt!.top"
            :left="menuAt!.left"
            :below="menuAt!.below"
            :words="selection.words.value"
            :new-name="newName"
            :busy-versions="book.versioning.running"
            @rewrite="fromMenu(() => run('rewrite'))"
            @expand="fromMenu(() => run('expand'))"
            @versions="fromMenu(threeVersions)"
            @revise="fromMenu(revise)"
            @note="fromMenu(startNote)"
            @add-name="(k) => fromMenu(() => addToBible(k))"
          />
          <div
            v-if="tip && !shown"
            role="tooltip"
            class="panel pointer-events-none fixed z-30 max-w-xs px-2.5 py-1.5 font-sans text-xs text-ink-dim shadow-xl"
            :style="{ left: `${tip.x}px`, top: `${tip.y + 6}px` }"
          >
            {{ tip.text }}
          </div>
          <EntryCard v-if="shown" :entry="shown.entry" :kind="shown.kind" :x="card!.x" :y="card!.y" @enter="enterCard" @leave="leaveCard" />
        </div>
      </div>
    </div>

    <!-- A column on wide screens, a bottom sheet on narrow ones. -->
    <AiPanel
      v-if="!app.focus"
      v-model:instruction="instruction"
      class="xl:border-l max-xl:fixed max-xl:inset-x-0 max-xl:bottom-0 max-xl:z-30 max-xl:max-h-[75vh] max-xl:rounded-t-2xl max-xl:border-t max-xl:shadow-2xl max-md:bottom-[64px]"
      :class="aiOpen ? '' : 'max-xl:hidden'"
      :selected-words="selection.words.value"
      :note-draft="noteDraft"
      :prose="{ counts: proseCounts, phrases, slips, marks: shownMarks }"
      @note="startNote"
      @note-done="noteDraft = null"
      :versions="versions && { original: versions.original, list: versions.list }"
      @versions="threeVersions"
      @use-version="useVersion"
      @drop-versions="versions = null"
      @revise-from="reviseFrom"
      :suggestion="ai.suggestion.value"
      :history="ai.history.value.filter((h) => h.chapterId === ch!.id)"
      :chapter="ch"
      @run="run"
      @locate="locateSuggestion"
      @find="findKept"
      @close="aiOpen = false"
      @show="selection.select"
    />
    <button
      v-if="app.focus"
      class="btn btn-ghost btn-sm fixed right-4 top-3 z-20 opacity-40 hover:opacity-100 focus:opacity-100"
      @click="app.focus = false"
    >
      Leave focus (Esc)
    </button>
    <button
      v-else-if="!aiOpen"
      class="btn btn-primary fixed bottom-5 right-5 z-20 rounded-full shadow-xl xl:hidden max-md:bottom-[80px]"
      @click="aiOpen = true"
    >
      <Icon name="spark" /> Write with AI
    </button>

    <DraftsModal v-if="drafts" :chapter="ch" @close="drafts = false" />
    <NotesComposer
      v-if="composer"
      :excerpt="composer.excerpt"
      :again="composer.again"
      :fix="composer.fix"
      :initial="composer.initial"
      @run="onNotes"
      @close="composer = null"
    />
  </div>
</template>
