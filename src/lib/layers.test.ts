import { describe, expect, it } from 'vitest';
import { joinLayers } from './layers';

describe('layers', () => {
  it('only the topmost is on top, and leaving hands it down', () => {
    const history = joinLayers();
    const confirm = joinLayers();
    expect([history.isTop(), confirm.isTop()]).toEqual([false, true]);
    confirm.leave();
    expect(history.isTop()).toBe(true);
    history.leave();
    history.leave();
    expect(history.isTop()).toBe(false);
  });
});
