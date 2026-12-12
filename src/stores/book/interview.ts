// The interview, the story brief and the character chats: everything kept
// in plan.json, and the model turns that add to it.

import { computed } from 'vue';
import type { Task } from '../../composables/useTask';
import { api, type Versioned } from '../../lib/api';
import { briefSections, type BriefHeading } from '../../lib/brief';
import { areasFor, settledAreas } from '../../lib/interview';
import { nameKey } from '../../lib/text';
import type { BibleEntry, Book, CharacterChat, Plan } from '../../lib/types';
import type { Core } from './core';

/** What the brief's chat records for an edit the author made by hand. */
export const EDITED_BY_HAND = 'I edited the brief by hand. This is it now.';

export function useInterview(
  { book, app, ai, touchBible, chapters }: Core,
  interview: Task,
  versioned: <T>(b: Book, key: string, label: string, mine: unknown, send: (base?: string) => Promise<Versioned<T>>) => Promise<unknown>,
  patchMeta: (p: Partial<Book['meta']>) => Promise<void>,
) {
  // ---------- interview ----------
  const plan = computed<Plan>(() => book.value?.plan ?? { messages: [], suggested: null });
  const pending = computed(() => plan.value.messages.at(-1)?.role === 'assistant');
  const answeredCount = computed(
    () => plan.value.messages.filter((m, i, all) => m.role === 'assistant' && all[i + 1]?.role === 'user').length,
  );
  /** What this book's plan needs from the interview: its kind's areas, and its genre's. */
  const areas = computed(() => areasFor(app.catalog.areas, book.value?.meta.kind ?? 'novel', book.value?.meta.genre ?? ''));
  /** Areas the author has said something usable about. */
  const settled = computed(() => settledAreas(app.catalog.areas, areas.value, plan.value.messages, interview.running.value));

  const savePlan = () => {
    const b = book.value!;
    return versioned(b, 'plan', 'The interview', null, (base) => api.savePlan(b.meta.id, b.plan, base));
  };

  // ---------- the story brief ----------
  /** Each version of the brief, oldest first: the model's replies. */
  const briefVersions = computed(() =>
    (plan.value.brief?.messages ?? []).filter((m) => m.role === 'assistant' && m.content.trim()).map((m) => m.content.trim()),
  );
  /** Which version is settled on: the chosen one, else the latest. -1 with none. */
  const briefAt = computed(() => {
    const n = briefVersions.value.length;
    const c = plan.value.brief?.chosen;
    return c !== undefined && c >= 0 && c < n ? c : n - 1;
  });
  /**
   * Interview answers given since the settled version was written, which it
   * doesn't reflect yet. 0 for a version from before versions noted it.
   */
  const briefBehind = computed(() => {
    const v = (plan.value.brief?.messages ?? []).filter((m) => m.role === 'assistant' && m.content.trim())[briefAt.value];
    return v?.answers === undefined ? 0 : Math.max(0, answeredCount.value - v.answers);
  });
  /** The brief the build will use, or '' if there's none. */
  const briefText = computed(() => briefVersions.value[briefAt.value] ?? '');
  /** The brief changed since the outline was built from it. */
  const briefMoved = computed(() => !!briefText.value && chapters.value.length > 0 && plan.value.brief?.built !== briefText.value);

  /** The brief's conversation, started if need be. */
  function briefChat() {
    const b = book.value!;
    b.plan.brief ??= { messages: [] };
    return b.plan.brief;
  }
  const saveBrief = () => savePlan().catch(app.fail);
  function chooseBrief(version: number) {
    briefChat().chosen = version;
    void saveBrief();
  }
  function clearBrief() {
    delete book.value!.plan.brief;
    void saveBrief();
  }
  /** The author's own edit of the brief: a new version, as if the model had replied with it, so the chat goes on from there. */
  function editBrief(text: string) {
    const said = text.trim();
    if (!said || said === briefText.value) return;
    const b = briefChat();
    b.messages.push({ role: 'user', content: EDITED_BY_HAND }, { role: 'assistant', content: said, answers: answeredCount.value });
    delete b.chosen;
    void saveBrief();
  }

  /** One section of the brief, by its heading ("Premise"). */
  function briefSection(heading: BriefHeading, text = briefText.value) {
    return briefSections(text).sections.find((x) => x.heading === heading)?.body ?? '';
  }

  /** Make the brief's premise the book's premise. */
  async function useBriefPremise() {
    const premise = briefSection('Premise');
    if (!premise) return;
    await patchMeta({ premise });
    app.toast('The brief’s premise is now the book’s.', 'ok');
  }

  // ---------- character chats ----------
  /** Characters being drafted in a chat, newest first. */
  const characterChats = computed(() => plan.value.characterChats ?? []);

  /** Start a chat: a new character or place, or `about` one in the bible to rework. */
  function newCharacterChat(about?: string, of: 'character' | 'location' = 'character'): CharacterChat {
    const b = book.value!;
    const chat: CharacterChat = {
      id: `cc-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 5)}`,
      kind: of,
      ...(about ? { about } : {}),
      messages: [],
      updated: new Date().toISOString(),
    };
    b.plan.characterChats = [chat, ...(b.plan.characterChats ?? [])];
    return b.plan.characterChats[0]!;
  }

  /** Keep the chats as they are now. */
  const saveCharacterChats = () => savePlan().catch(app.fail);

  function dropCharacterChat(chatId: string) {
    const b = book.value!;
    b.plan.characterChats = (b.plan.characterChats ?? []).filter((c) => c.id !== chatId);
    void saveCharacterChats();
  }

  /**
   * Put a drafted character or place in the bible: a new entry, or the
   * fields given over the one it reworks, where relationships and lines are
   * added to theirs (one with the same person replaced). False if the name
   * belongs to someone else.
   */
  function putCharacter(entry: BibleEntry, about?: string, of: 'character' | 'location' = 'character'): boolean {
    const list = of === 'location' ? book.value!.bible.locations : book.value!.bible.characters;
    const target = list.find((c) => nameKey(c.name) === nameKey(about ?? entry.name));
    const clash = list.find((c) => nameKey(c.name) === nameKey(entry.name));
    if (clash && clash !== target) return false;
    if (target) {
      const { lines = [], ...rest } = entry;
      // Never a relationship with themself.
      const relationships = (entry.relationships ?? []).filter((r) => nameKey(r.with) !== nameKey(target.name));
      // Their name stays: renaming is done everywhere at once, not here.
      for (const [k, v] of Object.entries(rest)) if (k !== 'name' && typeof v === 'string' && v.trim()) target[k] = v;
      const others = (target.relationships ?? []).filter((r) => !relationships.some((n) => nameKey(n.with) === nameKey(r.with)));
      if (relationships.length) target.relationships = [...others, ...relationships];
      const had = target.lines ?? [];
      if (lines.length) target.lines = [...had, ...lines.filter((l) => !had.includes(l))];
    } else list.push(entry);
    touchBible(of === 'location' ? 'locations' : 'characters');
    return true;
  }

  async function askNext() {
    const b = book.value;
    if (!b) return;
    await ai(
      interview,
      async () => {
        const turn = await api.nextQuestion(b.meta.id, app.model);
        if (book.value !== b) return;
        // The notes belong to the answer just given, if it's still the last word.
        const last = b.plan.messages.at(-1);
        if (last?.role === 'user') last.noted = turn.noted;
        b.plan.suggested = { question: turn.question, probing: turn.probing, options: turn.options, readBack: turn.readBack };
        await savePlan();
      },
      'Thinking…',
    );
  }

  async function askThis() {
    const s = plan.value.suggested;
    if (!s?.question || !book.value) return;
    book.value.plan.messages.push({
      role: 'assistant',
      content: s.question,
      probing: s.probing,
      ...(s.options?.length ? { options: s.options } : {}),
      ...(s.readBack ? { readBack: s.readBack } : {}),
    });
    book.value.plan.suggested = null;
    await savePlan();
  }

  async function sendAnswer(text: string) {
    const v = text.trim();
    if (!v || !book.value) return false;
    book.value.plan.messages.push({ role: 'user', content: v });
    try {
      await savePlan();
    } catch (e) {
      book.value.plan.messages.pop();
      app.fail(e);
      return false;
    }
    void askNext();
    return true;
  }

  return {
    plan,
    pending,
    answeredCount,
    areas,
    settled,
    savePlan,
    briefVersions,
    briefBehind,
    briefAt,
    briefText,
    briefMoved,
    briefChat,
    saveBrief,
    chooseBrief,
    clearBrief,
    editBrief,
    briefSection,
    useBriefPremise,
    characterChats,
    newCharacterChat,
    saveCharacterChats,
    dropCharacterChat,
    putCharacter,
    askNext,
    askThis,
    sendAnswer,
  };
}
