<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref } from 'vue';
import { api } from '../../lib/api';
import { couldNot } from '../../lib/errors';
import type { BibleEntry, CharacterChat } from '../../lib/types';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import Icon from '../Icon.vue';
import SpinnerButton from '../SpinnerButton.vue';
import CharacterDraft from './CharacterDraft.vue';

// Create a character by talking it through: describe them roughly, the
// model drafts them whole (fitting the book and its cast), ask for changes
// until they're right, then read the latest draft into bible fields to
// edit and add. Chats are kept with the book until the character is added
// or the chat let go. The drafting model is the character model in
// Settings; reading the draft into fields is the helper's job.
const app = useApp();
const book = useBook();

const chat = ref<CharacterChat | null>(null);
const input = ref('');
const streaming = ref(false);
const reading = ref(false);
const entry = ref<BibleEntry | null>(null);
const box = ref<HTMLTextAreaElement>();
const log = ref<HTMLElement>();
let cancel: (() => void) | null = null;

/** The character a chat reworks, as the bible has them now. */
const current = computed(() =>
  chat.value?.about
    ? (chat.value.kind === 'location' ? book.book?.bible.locations : book.book?.bible.characters)?.find(
        (c) => c.name.trim().toLowerCase() === chat.value!.about!.trim().toLowerCase(),
      )
    : undefined,
);

/** The latest draft: the model's last reply. */
const draft = computed(() => chat.value?.messages.findLast((m) => m.role === 'assistant' && m.content.trim())?.content ?? '');

/** What a chat is called in the list: who it reworks, the draft's name, or how it began. */
function title(c: CharacterChat) {
  if (c.about) return `Reworking ${c.about}`;
  const last = c.messages.findLast((m) => m.role === 'assistant')?.content ?? '';
  const name = last.match(/^Name:\s*(.+)$/m)?.[1]?.trim();
  if (name) return name;
  const first = c.messages[0]?.content ?? 'A new character';
  return first.length > 60 ? `${first.slice(0, 57)}…` : first;
}

/** Open a chat: a new character or place, or `about` one in the bible; `ask` is sent straight away. */
function start(about?: string, ask?: string, kind: 'character' | 'location' = 'character') {
  open(book.newCharacterChat(about, kind));
  if (ask) {
    input.value = ask;
    void send();
  }
}
function open(c: CharacterChat) {
  chat.value = c;
  entry.value = null;
  void nextTick(() => {
    box.value?.focus();
    scrollDown();
  });
}
function close() {
  stop();
  if (chat.value && !chat.value.messages.length) book.dropCharacterChat(chat.value.id);
  chat.value = null;
  entry.value = null;
}
defineExpose({ start });

function scrollDown() {
  const el = log.value;
  if (el) el.scrollTop = el.scrollHeight;
}

async function send() {
  const c = chat.value;
  const text = input.value.trim();
  if (!c || !text || streaming.value) return;
  c.messages.push({ role: 'user', content: text });
  input.value = '';
  c.messages.push({ role: 'assistant', content: '' });
  const reply = c.messages.at(-1)!;
  streaming.value = true;
  const s = api.characterChat(
    book.id,
    { model: app.characterModel, kind: c.kind, about: c.about, messages: c.messages.slice(0, -1) },
    (t) => {
      reply.content += t;
      void nextTick(scrollDown);
    },
  );
  cancel = s.cancel;
  try {
    await s.done;
  } catch (e) {
    app.toast(couldNot('get an answer', e), 'err');
  } finally {
    cancel = null;
    streaming.value = false;
    reply.content = reply.content.trim();
    // A reply that never came leaves the question to send again.
    if (!reply.content) {
      c.messages.pop();
      input.value = c.messages.pop()?.content ?? '';
    }
    c.updated = new Date().toISOString();
    void book.saveCharacterChats();
  }
}

function stop() {
  cancel?.();
}

/** Enter sends; Shift+Enter starts a new line. */
function onKey(e: KeyboardEvent) {
  if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
    e.preventDefault();
    void send();
  }
}

async function readDraft() {
  if (!draft.value) return;
  reading.value = true;
  try {
    // The last few drafts: a reply that gives only its changes is read over the one before.
    const drafts = chat.value!.messages.filter((m) => m.role === 'assistant' && m.content.trim()).map((m) => m.content);
    entry.value = (await api.characterFields(book.id, { model: app.helper, kind: chat.value!.kind, drafts })).entry;
  } catch (e) {
    app.fail(e);
  } finally {
    reading.value = false;
  }
}

function add(e: BibleEntry) {
  const c = chat.value!;
  if (!book.putCharacter(e, c.about, c.kind)) return app.toast(`“${e.name}” is already in the bible. Give it another name.`, 'err');
  app.toast(c.about ? `Updated ${c.about}.` : `Added ${e.name} to the bible.`, 'ok');
  book.dropCharacterChat(c.id);
  chat.value = null;
  entry.value = null;
}

onBeforeUnmount(stop);
</script>

<template>
  <section class="panel flex flex-col gap-3 p-4" aria-label="Character chat">
    <div class="flex flex-wrap items-center gap-2">
      <h2 class="label mb-0 mr-auto">Characters and places in a chat</h2>
      <button v-if="chat" class="btn btn-ghost btn-sm" @click="close">Close the chat</button>
      <template v-else>
        <button class="btn btn-sm" @click="start()"><Icon name="chat" :size="14" /> New character</button>
        <button class="btn btn-sm" @click="start(undefined, undefined, 'location')"><Icon name="chat" :size="14" /> New place</button>
      </template>
    </div>

    <template v-if="!chat">
      <p class="text-xs text-ink-faint">
        Describe someone roughly and the model drafts them whole, to fit this book and its cast. Ask for changes until they're right, then
        add them to the bible. Drafting with {{ app.characterModel || 'the writing model' }}; set a character model in Settings.
      </p>
      <ul v-if="book.characterChats.length" class="flex flex-col gap-1" aria-label="Chats in progress">
        <li
          v-for="c in book.characterChats"
          :key="c.id"
          class="flex items-center gap-2 rounded-r border border-line-soft bg-panel-2 px-2.5 py-1.5"
        >
          <span class="min-w-0 flex-1 truncate text-sm">{{ title(c) }}</span>
          <button class="btn btn-sm" :aria-label="`Open ${title(c)}`" @click="open(c)">Open</button>
          <button class="btn btn-ghost btn-sm w-7 px-0" :aria-label="`Let go of ${title(c)}`" @click="book.dropCharacterChat(c.id)">
            <Icon name="trash" :size="14" />
          </button>
        </li>
      </ul>
    </template>

    <template v-else>
      <CharacterDraft
        v-if="entry"
        :entry="entry"
        :about="chat.about"
        :current="current"
        :kind="chat.kind"
        @add="add"
        @back="entry = null"
      />
      <template v-else>
        <div ref="log" class="flex max-h-[60vh] flex-col gap-2 overflow-y-auto" aria-label="The conversation" aria-live="polite">
          <p v-if="!chat.messages.length" class="text-sm text-ink-faint">
            <template v-if="chat.about">What should change about {{ chat.about }}? The chat starts from the entry as it is.</template>
            <template v-else-if="chat.kind === 'location'">
              What sort of place? A few words is enough: “the chapel the flood took, still under the bay; you can hear its bell at low
              tide.”
            </template>
            <template v-else>
              Who are they? A few words is enough: “Aunt March's companion, mid-thirties, sharp, owes the family a favour, secretly helps
              Jo.”
            </template>
          </p>
          <div
            v-for="(m, i) in chat.messages"
            :key="i"
            class="max-w-[92%] whitespace-pre-wrap rounded-r px-3 py-2"
            :class="
              m.role === 'user'
                ? 'self-end bg-wash text-sm'
                : 'self-start border border-line-soft bg-panel-2 font-serif text-base leading-relaxed'
            "
            :aria-label="m.role === 'user' ? 'You' : 'Draft'"
          >
            {{ m.content
            }}<span v-if="streaming && i === chat.messages.length - 1" class="spin ml-1 size-3 border-[1.5px] align-middle text-gold" />
          </div>
        </div>
        <textarea
          ref="box"
          v-model="input"
          rows="2"
          class="field field-grow text-sm"
          :placeholder="chat.messages.length ? 'What should change? (Enter sends)' : 'Describe them roughly (Enter sends)'"
          aria-label="Your message"
          @keydown="onKey"
        />
        <div class="flex flex-wrap items-center gap-2">
          <button v-if="streaming" class="btn btn-ghost btn-sm" @click="stop">Stop</button>
          <button v-else class="btn btn-sm" :disabled="!input.trim()" @click="send">Send</button>
          <SpinnerButton
            v-if="draft && !streaming"
            size="sm"
            variant="primary"
            :busy="reading"
            busy-label="Reading the draft…"
            @click="readDraft"
          >
            {{ chat.about ? `Use this for ${chat.about}` : 'Make it a bible entry' }}
          </SpinnerButton>
        </div>
      </template>
    </template>
  </section>
</template>
