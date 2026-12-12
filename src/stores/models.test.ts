import { describe, expect, it } from 'vitest';
import type { ModelInfo } from '../lib/types';
import { isSmallModel, modelHint, modelLabel, parameterCount } from './app';

const local = (name: string, parameterSize?: string): ModelInfo => ({ name, where: 'local', parameterSize });

describe('model hints', () => {
  it('reads Ollama parameter sizes', () => {
    expect(parameterCount(local('a', '4.3B'))).toBe(4.3);
    expect(parameterCount(local('a', '567M'))).toBeCloseTo(0.567);
    expect(parameterCount(local('a'))).toBeNull();
  });

  it('labels local models with their size', () => {
    expect(modelLabel(local('hermes3:8b', '8.0B'))).toBe('hermes3:8b · 8.0B');
    expect(modelLabel(local('mystery'))).toBe('mystery');
    expect(modelLabel({ name: 'cloud:gpt-x', where: 'cloud' })).toBe('gpt-x');
  });

  it('warns about small models only', () => {
    expect(isSmallModel(local('gemma3:4b', '4.3B'))).toBe(true);
    expect(isSmallModel(local('hermes3:8b', '8.0B'))).toBe(false);
    expect(isSmallModel(local('mystery'))).toBe(false);
    expect(modelHint(local('gemma3:4b', '4.3B'))).toContain('A 7B or larger model plans more reliably');
    expect(modelHint(local('hermes3:8b', '8.0B'))).toBe('8.0B parameters.');
    expect(modelHint({ name: 'cloud:x', where: 'cloud' })).toBe('A cloud model: you pay for the text it reads and writes.');
  });
});
