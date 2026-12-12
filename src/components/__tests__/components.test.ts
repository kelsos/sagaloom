import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import ChipPicker from '../ChipPicker.vue';
import RadioCards from '../RadioCards.vue';
import InlineSuggestion from '../write/InlineSuggestion.vue';

describe('components', () => {
  it('ChipPicker appends the chip as a new line', async () => {
    const w = mount(ChipPicker, {
      props: { chips: ['Tighten', 'Darker'], modelValue: 'Cut it', 'onUpdate:modelValue': (v: string) => w.setProps({ modelValue: v }) },
    });
    await w.findAll('button')[1]!.trigger('click');
    expect(w.props('modelValue')).toBe('Cut it\nDarker');
  });

  it('RadioCards marks the selection and reports a change', async () => {
    const options = [
      { id: 'a', label: 'A', hint: 'first' },
      { id: 'b', label: 'B', hint: 'second' },
    ];
    const w = mount(RadioCards, { props: { options, label: 'Pick', modelValue: 'a' } });
    expect(w.findAll('[role=radio]').map((b) => b.attributes('aria-checked'))).toEqual(['true', 'false']);
    await w.findAll('[role=radio]')[1]!.trigger('click');
    expect(w.emitted('update:modelValue')).toEqual([['b']]);
  });

  it('an in-page rewrite diffs when finished and hides its actions while streaming', async () => {
    const suggestion = {
      action: 'rewrite' as const,
      text: 'the warm door',
      selection: 'the cold door',
      where: { chapterId: 'c', start: 0, end: 13, touched: false, base: 'the cold door' },
      streaming: true,
    };
    const w = mount(InlineSuggestion, { props: { suggestion, content: 'the cold door' } });
    expect(w.find('del').exists()).toBe(false);
    expect(w.text()).not.toContain('Accept');
    await w.setProps({ suggestion: { ...suggestion, streaming: false } });
    expect(w.find('del').text()).toBe('cold');
    expect(w.find('ins').text()).toBe('warm');
    await w
      .findAll('button')
      .find((b) => b.text() === 'Accept')!
      .trigger('click');
    expect(w.emitted('accept')).toHaveLength(1);
  });

  it('a continuation runs on from the last word, joined as it will be', () => {
    const suggestion = {
      action: 'continue' as const,
      text: 'and then the snow.',
      selection: '',
      where: { chapterId: 'c', start: 9, end: 9, touched: false, base: '' },
      streaming: false,
    };
    const w = mount(InlineSuggestion, { props: { suggestion, content: 'It rained\n' } });
    expect(w.find('[aria-hidden=true]').text()).toBe('It rained');
    expect(w.find('.ghost').text()).toBe('and then the snow.');
    expect(w.find('.suggestion-card').exists()).toBe(false);
  });
});
