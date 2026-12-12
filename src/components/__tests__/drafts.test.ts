// Pages that edit store data, mounted against a real store.
import { flushPromises, mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import BibleView from '../../views/BibleView.vue';
import SettingsModal from '../SettingsModal.vue';
import { useApp } from '../../stores/app';
import { useBook } from '../../stores/book';
import { api } from '../../lib/api';

vi.mock('../../lib/api', async (orig) => ({
  ...(await orig<typeof import('../../lib/api')>()),
  api: {
    patchBible: vi.fn(async (_id: string, b: unknown) => ({ body: b, version: 'b2' })),
    cloudServices: vi.fn().mockResolvedValue({ services: [] }),
  },
}));

describe('draft pages', () => {
  beforeEach(() => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const app = useApp();
    app.catalog = {
      kinds: [{ id: 'novel', unit: 'chapter', units: 'chapters' } as never],
      ages: [],
      areas: { novel: [], picture: [], genres: [], older: [] },
      actColors: [],
      languages: [],
    };
    app.settings = {
      defaultModel: '',
      helperModel: '',
      characterModel: '',
      generation: { temperature: 0.8, top_p: 0.9, repeat_penalty: 1.1, num_ctx: 32768, num_predict: 700, tuned: true },
      context: { proseWords: 2000, includeBible: true, focusBible: true, includeSummary: true, autoSummary: true, autoContinuity: true },
      appearance: { theme: 'frappe' },
      editor: { fontSize: 18, lineHeight: 1.78, measure: 72, spellcheck: true, slantDialogue: false, tintDialogue: false },
      voice: { voiceURI: '', rate: 1, lang: 'en-US', speakQuestions: false, fixNames: true },
      image: { enabled: false, backend: 'bundled', baseUrl: '', model: '', size: 'square', steps: 0, negative: '', workflow: '' },
      cloud: { enabled: false, service: 'openai', baseUrl: '', apiKey: '' },
      connection: { ollamaHost: '' },
      backup: { folder: '', keep: 7, everyHours: 24 },
      goals: { dailyWords: 0 },
    };
    useBook().book = {
      meta: { id: 'b', kind: 'novel' },
      bible: { characters: [{ name: 'Jo' }], locations: [], themes: ['truth'], styleGuide: '', tone: '', runningSummary: 'Before.' },
      plan: { messages: [], suggested: null },
      outline: { acts: [], chapters: [] },
      versions: { bible: 'b1' },
    } as never;
  });

  it('the bible saves only the fields edited, so a fold underneath survives', async () => {
    vi.useFakeTimers();
    const w = mount(BibleView);
    await w
      .findAll('[role="tab"]')
      .find((t) => t.text() === 'Style')!
      .trigger('click');
    await w.find('input[placeholder^="Wry"]').setValue('cold');
    useBook().book!.bible.runningSummary = 'After.';
    await w
      .findAll('[role="tab"]')
      .find((t) => t.text() === 'Story so far')!
      .trigger('click');
    expect((w.find('textarea[aria-label="Story so far"]').element as HTMLTextAreaElement).value).toBe('After.');

    await vi.advanceTimersByTimeAsync(800);
    vi.useRealTimers();
    await flushPromises();
    expect(api.patchBible).toHaveBeenCalledWith('b', { tone: 'cold' }, 'b1');
    expect(w.text()).toContain('saved');
  });

  it('settings edit a copy until saved', async () => {
    const app = useApp();
    const w = mount(SettingsModal, { props: { settings: app.settings! }, global: { stubs: { teleport: true } } });
    await w.findAll('[role=radio]')[0]!.trigger('click');
    expect(app.settings!.appearance.theme).toBe('frappe');
    expect(document.documentElement.dataset.theme).toBe('latte');
  });
});
