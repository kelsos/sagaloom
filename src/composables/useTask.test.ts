import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useApp } from '../stores/app';
import { useTask } from './useTask';

describe('useTask', () => {
  beforeEach(() => setActivePinia(createPinia()));

  it('tracks running state and label', async () => {
    const t = useTask();
    let seen: [boolean, string] = [false, ''];
    const result = await t.run(async (setLabel) => {
      setLabel('Step two');
      seen = [t.running.value, t.label.value];
      return 42;
    }, 'Step one');
    expect(seen).toEqual([true, 'Step two']);
    expect(result).toBe(42);
    expect(t.running.value).toBe(false);
    expect(t.label.value).toBe('');
  });

  it('routes errors to the handler, or to a toast', async () => {
    const onError = vi.fn();
    await useTask(onError).run(() => Promise.reject(new Error('nope')));
    expect(onError).toHaveBeenCalledWith(expect.objectContaining({ message: 'nope' }));

    const app = useApp();
    await useTask().run(() => Promise.reject(new Error('boom')));
    expect(app.toasts.at(-1)).toMatchObject({ text: 'boom', kind: 'err' });
  });

  it('ignores a second run while one is in flight', async () => {
    const t = useTask();
    let release!: () => void;
    const first = t.run(() => new Promise<void>((r) => (release = r)));
    expect(await t.run(async () => 'second')).toBeUndefined();
    release();
    await first;
  });
});
