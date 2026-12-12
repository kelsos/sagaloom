import { describe, expect, it } from 'vitest';
import { formatMargin } from '../components/pages/controls';
import { contrastRatio, READABLE } from './colour';

describe('contrastRatio', () => {
  it('runs from 1 for one colour to 21 for black on white', () => {
    expect(contrastRatio('#777777', '#777')).toBeCloseTo(1);
    expect(contrastRatio('#000', '#ffffff')).toBeCloseTo(21);
    expect(contrastRatio('#ffffff', '#000')).toBeCloseTo(21);
  });

  it('passes the default ink on its paper and fails a pale one', () => {
    expect(contrastRatio('#f6f0e3', '#29241d')).toBeGreaterThan(READABLE);
    expect(contrastRatio('#f6f0e3', '#c8bfae')).toBeLessThan(READABLE);
  });
});

describe('formatMargin', () => {
  it('reads inches or whole millimetres', () => {
    expect(formatMargin(0.75, 'in')).toBe('0.75 in');
    expect(formatMargin(0.75, 'mm')).toBe('19 mm');
  });
});
