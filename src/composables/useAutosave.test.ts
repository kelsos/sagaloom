import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useAutosave } from './useAutosave';

describe('useAutosave', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('saves the latest value once, after the delay', async () => {
    const save = vi.fn().mockResolvedValue(undefined);
    const a = useAutosave(save, 500);
    a.schedule('a');
    a.schedule('ab');
    expect(a.status.value).toBe('saving…');
    await vi.advanceTimersByTimeAsync(500);
    expect(save).toHaveBeenCalledTimes(1);
    expect(save).toHaveBeenCalledWith('ab');
    expect(a.status.value).toBe('saved');
  });

  it('runs saves one at a time, in order, and can drop a scheduled one', async () => {
    let release!: () => void;
    const calls: string[] = [];
    const save = vi.fn((v: string) => {
      calls.push(`start ${v}`);
      return new Promise<void>((r) => (release = () => (calls.push(`end ${v}`), r())));
    });
    const a = useAutosave(save, 100);
    a.schedule('one');
    const first = a.flush();
    a.schedule('two');
    await vi.advanceTimersByTimeAsync(100);
    // "two" waits for "one" instead of racing it.
    expect(calls).toEqual(['start one']);
    expect(a.busy()).toBe(true);
    release();
    await first;
    await vi.advanceTimersByTimeAsync(0);
    expect(calls).toEqual(['start one', 'end one', 'start two']);
    release();
    await vi.advanceTimersByTimeAsync(0);
    a.schedule('three');
    a.cancel();
    await vi.advanceTimersByTimeAsync(100);
    expect(save).toHaveBeenCalledTimes(2);
    expect(a.busy()).toBe(false);
  });

  it('only says saved when the save succeeded', async () => {
    const onError = vi.fn();
    const a = useAutosave(() => Promise.reject(new Error('offline')), 100, onError);
    a.schedule('x');
    await vi.advanceTimersByTimeAsync(100);
    expect(a.status.value).toBe('save failed');
    expect(onError).toHaveBeenCalled();
  });

  it('flush saves immediately and does nothing when idle', async () => {
    const save = vi.fn().mockResolvedValue(undefined);
    const a = useAutosave(save, 10_000);
    await a.flush();
    expect(save).not.toHaveBeenCalled();
    a.schedule('now');
    await a.flush();
    expect(save).toHaveBeenCalledWith('now');
  });
});
