<script setup lang="ts">
import { slantSafe } from '../lib/upright';
import { computed, ref, toRaw, watch } from 'vue';
import { useTask } from '../composables/useTask';
import { nf } from '../lib/text';
import type { Settings } from '../lib/types';
import { modelHint, useApp } from '../stores/app';
import CheckField from './CheckField.vue';
import StoragePlaces from './settings/StoragePlaces.vue';
import { isTauri } from '../lib/transport';
import Icon, { type IconName } from './Icon.vue';
import Modal from './Modal.vue';
import ModelSelect from './ModelSelect.vue';
import BackupSettings from './settings/BackupSettings.vue';
import CloudSettings from './settings/CloudSettings.vue';
import ModelReports from './settings/ModelReports.vue';
import ModelInstall from './settings/ModelInstall.vue';
import ConnectionSettings from './settings/ConnectionSettings.vue';
import SliderField from './SliderField.vue';
import SpinnerButton from './SpinnerButton.vue';
import ThemePicker from './ThemePicker.vue';

const props = defineProps<{ settings: Settings }>();
const emit = defineEmits<{ close: [] }>();
const app = useApp();
// Clone the raw object: structuredClone can't copy Vue's reactive proxies.
const draft = ref(structuredClone(toRaw(props.settings)));
const defaultHint = computed(() => modelHint(app.models.find((m) => m.name === draft.value.defaultModel)));
const saving = useTask();
/** The family settings the writing model uses, when tuning is on and its family is known. */
const tuning = computed(() => app.models.find((m) => m.name === app.model)?.tuning ?? null);

type Group = 'generation' | 'context' | 'editor';
type Slider = { field: string; label: string; min: number; max: number; step: number; format: (v: number) => string; hint?: string };
const fixed = (n: number) => (v: number) => v.toFixed(n);
/** Tokens as a writer counts them: about three words to four tokens. */
const asWords = (tokens: number) => `about ${nf(Math.round((tokens * 0.75) / 50) * 50)} words`;
const SLIDERS: Record<Group, Slider[]> = {
  generation: [
    {
      field: 'temperature',
      label: 'Boldness',
      min: 0,
      max: 1.5,
      step: 0.05,
      format: fixed(2),
      hint: 'Higher takes more chances with words; lower keeps to the expected. (Temperature.)',
    },
    {
      field: 'top_p',
      label: 'Word choice range',
      min: 0.1,
      max: 1,
      step: 0.05,
      format: fixed(2),
      hint: 'Lower keeps to likely words; higher lets rarer ones in. (Top-p.)',
    },
    {
      field: 'repeat_penalty',
      label: 'Avoid repeating words',
      min: 1,
      max: 1.5,
      step: 0.01,
      format: fixed(2),
      hint: 'Higher steers away from words just used. Too high and prose turns odd. (Repeat penalty.)',
    },
    { field: 'num_ctx', label: 'How much the model can read at once', min: 4096, max: 131072, step: 4096, format: asWords },
    { field: 'num_predict', label: 'Longest reply', min: 100, max: 2000, step: 50, format: asWords },
  ],
  context: [
    {
      field: 'proseWords',
      label: 'Most of the chapter to send',
      min: 200,
      max: 8000,
      step: 100,
      format: nf,
      hint: 'The words before the cursor, as many as the model has room for, up to this. Lower is faster on a slow computer.',
    },
  ],
  editor: [
    { field: 'fontSize', label: 'Editor font size', min: 14, max: 26, step: 1, format: (v) => `${v}px` },
    { field: 'lineHeight', label: 'Line height', min: 1.3, max: 2.2, step: 0.02, format: fixed(2) },
    { field: 'measure', label: 'Line width', min: 50, max: 110, step: 2, format: (v) => `${v}ch` },
  ],
};
const group = (g: Group) => draft.value[g] as unknown as Record<string, number>;

// Live preview of theme and editor type; Cancel restores the saved settings.
watch(draft, (d) => app.applySettings(d), { deep: true });

function cancel() {
  app.applySettings();
  emit('close');
}

const save = () =>
  saving.run(async () => {
    await app.saveSettings(draft.value);
    app.toast('Settings saved.', 'ok');
    emit('close');
  });

// The settings come in groups, one shown at a time, chosen from a list of
// tabs beside them (above them on a narrow screen). Every group stays
// mounted, so a change in one is kept while another is open.
type Tab = 'appearance' | 'writing' | 'models' | 'connection' | 'data';
const TABS: { id: Tab; label: string; icon: IconName; blurb: string }[] = [
  { id: 'appearance', label: 'Appearance', icon: 'design', blurb: 'How Sagaloom and your pages look.' },
  { id: 'writing', label: 'Models and writing', icon: 'write', blurb: 'Which models write, read and check, and what they are told.' },
  { id: 'models', label: 'Install and test models', icon: 'models', blurb: 'Get models through Ollama and see what each is good for.' },
  { id: 'connection', label: 'Connection and cloud', icon: 'cloud', blurb: 'Where Sagaloom finds its models.' },
  { id: 'data', label: 'Data and backups', icon: 'archive', blurb: 'Copies of your books, and where they live.' },
];
const tab = ref<Tab>('appearance');
const tabEls = ref<HTMLElement[]>([]);
const body = ref<HTMLElement>();

function show(id: Tab, focus = false) {
  tab.value = id;
  body.value?.scrollTo({ top: 0 });
  const el = tabEls.value[TABS.findIndex((t) => t.id === id)];
  // On a narrow screen the tabs scroll sideways: keep the chosen one in sight.
  el?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  if (focus) el?.focus();
}

/** Arrow keys move along the tabs, Home and End to either end. */
function onTabKey(e: KeyboardEvent) {
  const i = TABS.findIndex((t) => t.id === tab.value);
  const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
  const to = step ? (i + step + TABS.length) % TABS.length : e.key === 'Home' ? 0 : e.key === 'End' ? TABS.length - 1 : -1;
  if (to < 0) return;
  e.preventDefault();
  show(TABS[to]!.id, true);
}

async function reset() {
  if (!(await app.confirm({ title: 'Reset every setting?', message: "Your books aren't touched.", action: 'Reset settings' }))) return;
  void saving.run(async () => {
    await app.resetSettings();
    draft.value = structuredClone(toRaw(app.settings!));
    app.toast('Every setting is back to how it started.', 'ok');
  });
}
</script>

<template>
  <Modal title="Settings" wide fixed @close="cancel">
    <div class="flex h-full flex-col gap-4 md:flex-row md:gap-7">
      <nav class="shrink-0 md:w-48">
        <div
          role="tablist"
          aria-label="Settings groups"
          class="flex gap-1 overflow-x-auto pb-1 md:flex-col md:overflow-visible md:pb-0"
          @keydown="onTabKey"
        >
          <button
            v-for="t in TABS"
            :id="`settings-tab-${t.id}`"
            :key="t.id"
            ref="tabEls"
            type="button"
            role="tab"
            :aria-selected="tab === t.id"
            :aria-controls="`settings-panel-${t.id}`"
            :tabindex="tab === t.id ? 0 : -1"
            class="flex shrink-0 items-center gap-2 rounded-lg px-3 py-2 text-left text-sm whitespace-nowrap transition-colors md:whitespace-normal"
            :class="
              tab === t.id
                ? 'bg-active font-medium text-ink shadow-[inset_0_-2px_0_var(--gold)] md:shadow-[inset_2px_0_0_var(--gold)]'
                : 'text-ink-dim hover:bg-wash hover:text-ink'
            "
            @click="show(t.id)"
          >
            <Icon :name="t.icon" :size="16" :weight="tab === t.id ? 'duotone' : 'regular'" class="shrink-0" />
            {{ t.label }}
          </button>
        </div>
      </nav>

      <!-- Only the group scrolls; the tabs and the dialog stay put. -->
      <div ref="body" class="-mr-3 min-h-0 min-w-0 flex-1 overflow-y-auto pr-3">
        <div
          v-for="t in TABS"
          v-show="tab === t.id"
          :id="`settings-panel-${t.id}`"
          :key="t.id"
          role="tabpanel"
          :aria-labelledby="`settings-tab-${t.id}`"
        >
          <header class="mb-5 border-b border-line pb-3">
            <h3 class="h-ui text-md text-ink">{{ t.label }}</h3>
            <p class="mt-0.5 text-xs text-ink-faint">{{ t.blurb }}</p>
          </header>

          <!-- Each part of a group under its own heading, a rule between them. -->
          <div class="flex flex-col gap-6 *:not-first:border-t *:not-first:border-line-soft *:not-first:pt-6">
            <template v-if="t.id === 'appearance'">
              <section class="flex flex-col gap-2" aria-labelledby="settings-theme">
                <h4 id="settings-theme" class="h-sub">Theme</h4>
                <ThemePicker v-model="draft.appearance.theme" />
              </section>
              <section class="flex flex-col gap-3" aria-labelledby="settings-editor">
                <h4 id="settings-editor" class="h-sub">Editor</h4>
                <SliderField v-for="s in SLIDERS.editor" :key="s.field" v-model="group('editor')[s.field]!" v-bind="s" />
                <CheckField v-model="draft.editor.spellcheck" label="Spellcheck" />
                <CheckField v-model="draft.editor.slantDialogue" label="Slant dialogue" />
                <p v-if="draft.editor.slantDialogue && !slantSafe" class="-mt-1 pl-6 text-xs text-amber">
                  This system changes the letters' widths when it leans them, which would pull the cursor off the words, so dialogue stays
                  upright here.
                </p>
                <CheckField v-model="draft.editor.tintDialogue" label="Tint dialogue" />
              </section>
              <section class="flex flex-col gap-3" aria-labelledby="settings-goal">
                <h4 id="settings-goal" class="h-sub">Goal</h4>
                <SliderField
                  v-model="draft.goals.dailyWords"
                  label="Daily word goal"
                  :min="0"
                  :max="5000"
                  :step="100"
                  :format="(v) => (v ? `${nf(v)} words` : 'none')"
                />
              </section>
            </template>

            <template v-else-if="t.id === 'writing'">
              <section class="flex flex-col gap-3" aria-labelledby="settings-models">
                <h4 id="settings-models" class="h-sub">Models</h4>
                <label>
                  <span class="mb-1 block text-xs text-ink-dim">Default model</span>
                  <ModelSelect v-model="draft.defaultModel" allow-blank="(last used)" />
                </label>
                <p v-if="defaultHint" class="-mt-1 text-xs text-ink-faint">{{ defaultHint }}</p>
                <label>
                  <span class="mb-1 block text-xs text-ink-dim">Helper model</span>
                  <ModelSelect v-model="draft.helperModel" allow-blank="(the writing model)" />
                </label>
                <p class="-mt-1 text-xs text-ink-faint">
                  Reads and checks: bible updates, continuity, wiki imports, plot threads and the story so far. A small, quick model does
                  these well, leaving the writing model loaded for prose.
                </p>
                <label>
                  <span class="mb-1 block text-xs text-ink-dim">Character model</span>
                  <ModelSelect v-model="draft.characterModel!" allow-blank="(the writing model)" />
                </label>
                <p class="-mt-1 text-xs text-ink-faint">
                  Drafts characters in the bible's character chat. A character generator model does this well.
                </p>
                <CheckField v-model="draft.generation.tuned" label="Write with each model's own settings, where they're known" />
                <details v-if="draft.generation.tuned && tuning" class="text-xs text-ink-faint">
                  <summary class="cursor-pointer">
                    {{ app.model }} writes with the settings {{ tuning.family }}'s makers recommend. The first three sliders under More
                    model settings are for other models.
                  </summary>
                  <p class="mt-1">
                    Temperature {{ tuning.temperature }}, top-p {{ tuning.top_p }}, top-k {{ tuning.top_k
                    }}{{ tuning.min_p ? `, min-p ${tuning.min_p}` : ''
                    }}{{ tuning.presence_penalty ? `, presence penalty ${tuning.presence_penalty}` : '' }}.
                  </p>
                </details>
              </section>

              <section class="flex flex-col gap-3" aria-labelledby="settings-told">
                <h4 id="settings-told" class="h-sub">What goes into a prompt</h4>
                <SliderField v-for="s in SLIDERS.context" :key="s.field" v-model="group('context')[s.field]!" v-bind="s" />
                <CheckField v-model="draft.context.includeBible" label="Include the story bible" />
                <CheckField
                  v-if="draft.context.includeBible"
                  v-model="draft.context.focusBible"
                  class="pl-5"
                  label="Only the characters and places the scene names (and any you pin)"
                />
                <CheckField v-model="draft.context.includeSummary" label="Include the story so far" />
                <CheckField v-model="draft.context.autoSummary" label="Keep the story so far up to date as you write" />
                <CheckField v-model="draft.context.autoContinuity" label="Check continuity when you leave a chapter" />
              </section>

              <!-- Rarely changed: folded away, and quieter than the rest. -->
              <section aria-label="More model settings">
                <details class="group rounded-r border border-line-soft">
                  <summary
                    class="flex cursor-pointer list-none items-center gap-2 rounded-r px-3 py-2.5 text-sm text-ink-dim hover:text-ink [&::-webkit-details-marker]:hidden"
                  >
                    <Icon name="chevron-right" :size="14" class="shrink-0 transition-transform group-open:rotate-90" />
                    <span class="flex-1">More model settings</span>
                    <span class="text-2xs text-ink-faint">Boldness, word choice, reading and reply length</span>
                  </summary>
                  <div class="flex flex-col gap-3 border-t border-line-soft px-3 pt-3 pb-3.5">
                    <SliderField v-for="s in SLIDERS.generation" :key="s.field" v-model="group('generation')[s.field]!" v-bind="s" />
                    <p class="text-xs text-ink-faint">
                      Sagaloom sends each request only what it needs, up to this limit and the model's own. Higher uses more of your
                      computer's memory.
                    </p>
                  </div>
                </details>
              </section>
            </template>

            <template v-else-if="t.id === 'models'">
              <ModelInstall v-model:writing="draft.defaultModel" v-model:helper="draft.helperModel" />
              <ModelReports />
            </template>

            <template v-else-if="t.id === 'connection'">
              <ConnectionSettings v-model="draft.connection.ollamaHost" />
              <CloudSettings v-model="draft.cloud" />
            </template>

            <template v-else>
              <BackupSettings v-model="draft.backup" :save="() => app.saveSettings(draft)" />
              <StoragePlaces v-if="isTauri" />
            </template>
          </div>
        </div>
      </div>
    </div>
    <template #footer>
      <span v-if="app.info" class="mr-auto text-2xs text-ink-faint">
        Sagaloom {{ app.info.version }} · {{ app.info.mode }} · book format v{{ app.info.formatVersion }}
      </span>
      <button class="btn btn-ghost" @click="reset">Reset</button>
      <button class="btn" @click="cancel">Cancel</button>
      <SpinnerButton variant="primary" :busy="saving.running.value" @click="save">Save</SpinnerButton>
    </template>
  </Modal>
</template>
