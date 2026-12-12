import { describe, expect, it } from 'vitest';
import { dialogue, dialogueParts } from './dialogue';

const spoken = (text: string) => dialogue(text).map((s) => text.slice(s.start, s.end));

describe('dialogue', () => {
  it('finds curly and straight double quotes', () => {
    expect(spoken('“Go,” she said. "Now."')).toEqual(['“Go,”', '"Now."']);
  });

  it('keeps apostrophes inside single quotes', () => {
    expect(spoken('He said ‘don’t go’ twice. It’s late.')).toEqual(['‘don’t go’']);
  });

  it('leaves a quote still being typed alone', () => {
    expect(spoken('“Wait, she said.\nThe rain went on.')).toEqual([]);
    expect(spoken('“Wait')).toEqual([]);
  });

  it('carries speech over paragraphs that reopen the quote', () => {
    const text = '“First part.\n“Second part.”';
    expect(spoken(text)).toEqual(['“First part.', '“Second part.”']);
  });

  it('never runs across a line break', () => {
    expect(spoken('"One\nTwo"')).toEqual([]);
  });
});

describe('dialogueParts', () => {
  it('cuts the text around the speech and keeps a last empty line', () => {
    const text = 'A “b” c\n';
    expect(dialogueParts(text, dialogue(text))).toEqual([{ text: 'A ' }, { text: '“b”', said: true }, { text: ' c\n​' }]);
  });
});
