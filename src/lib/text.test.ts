import { describe, expect, it } from 'vitest';
import { diffSegments, wordDiff } from './diff';
import { continuationClean, spliceClean, stripLeadingEcho, stripTrailingEcho } from './splice';
import { appendLine, cleanTitle, endsWhole, firstParagraph, tokensAsWords, tokensShort, wc, wholeSentences, wordCounter } from './text';
import { lineSplitter } from './transport';

describe('text helpers', () => {
  it('shortens token counts', () => {
    expect([840, 6000, 6149, 32768, 131072].map(tokensShort)).toEqual(['840', '6.0k', '6.1k', '32k', '131k']);
    expect([8000, 32768].map(tokensAsWords)).toEqual(['6.0k', '24k']);
  });

  it('counts words', () => {
    expect(wc('')).toBe(0);
    expect(wc('  one two\nthree ')).toBe(3);
    expect(wc('a\u00a0b\t\tc')).toBe(3);
  });

  it('cleans numbered titles', () => {
    expect(cleanTitle('3. Little Women')).toBe('Little Women');
    expect(cleanTitle('Chapter 12: Ash')).toBe('Ash');
    expect(cleanTitle('Chapter IV – The Laurence Boy')).toBe('The Laurence Boy');
    expect(cleanTitle('1984')).toBe('1984');
    expect(cleanTitle('I: A Memoir')).toBe('I: A Memoir');
    expect(cleanTitle('')).toBe('Untitled');
  });

  it('strips echoed words at the seam', () => {
    expect(stripLeadingEcho('the door closed slowly', 'She watched the door')).toBe('closed slowly');
    expect(stripLeadingEcho('“The door,” she said.', 'She watched “the door”')).toBe('she said.');
    expect(stripLeadingEcho('door', 'the door')).toBe('door');
    // A continuation that writes out the last sentence, or the whole last paragraph, again.
    const opening = 'The bottle came in on the morning tide, green glass furred with weed. Jo knelt in the wet sand.';
    expect(continuationClean('Jo knelt in the wet sand, her boots sinking. The cork was old.', opening)).toBe('The cork was old.');
    expect(continuationClean('Jo knelt in the wet sand, her boots sinking', opening)).toBe('Jo knelt in the wet sand, her boots sinking');
    expect(continuationClean(`${opening} The cork was old.`, opening)).toBe('The cork was old.');
    expect(continuationClean(`${opening}\n\nThe cork was old.`, opening)).toBe('The cork was old.');
    expect(continuationClean('Sand, wet and cold, clung to her knees.', opening)).toBe('Sand, wet and cold, clung to her knees.');
    // A copy that slips on a word is still a copy.
    const greek = 'Το μπουκάλι ήρθε με την πρωινή παλίρροια, πράσινο γυαλί γεμάτο φύκια. Η Τζο γονάτισε στην υγρή άμμο.';
    expect(
      continuationClean(
        `Το μπουκάλι ήρχε με την πρωινή παλίρροια, πράσινο γυαλί γεμάτο φύκια. Η Τζο γονάτισε στην υγρή άμμο. Ο φελλός ήταν παλιός.`,
        greek,
      ),
    ).toBe('Ο φελλός ήταν παλιός.');
    // One word is no copy.
    expect(continuationClean('sand dried on her palms.', opening)).toBe('sand dried on her palms.');
    expect(stripTrailingEcho('Jo sat down. Meg came in with the tea tray', ' Meg came in with the tea tray and set it down.')).toBe(
      'Jo sat down.',
    );
    expect(stripTrailingEcho('Jo sat down. Meg came in', ' Meg came in.')).toBe('Jo sat down. Meg came in');
    expect(spliceClean('she ran and the', 'Then', 'into the night')).toBe('she ran');
    expect(spliceClean('She ran out.', 'Then', ', laughing, into the night')).toBe('She ran out');
    // Paragraphs copied from around the passage go; the revision stays.
    const before = 'Laurie came at noon.\n\nJo laughed at him. Then she showed him the letters.\n\n';
    expect(
      spliceClean('He pored over the last one.\n\nJo laughed at him. Then she showed him the letters.', before, ' It was signed.'),
    ).toBe('He pored over the last one.');
    expect(spliceClean('Laurie came at noon.\n\nJo laughed at him.', before, '')).toBe('');
    expect(firstParagraph('\n\nShe laughed.\n\nThe revised passage reads smoothly.')).toBe('She laughed.');
  });

  it('cuts a sentence the model left unfinished', () => {
    expect(endsWhole('“Go,” she said.')).toBe(true);
    expect(endsWhole('She said, “Go.”')).toBe(true);
    expect(endsWhole('They would fight, just as')).toBe(false);
    const whole = 'The tide turned before dawn, and the boats came in heavy with ice. Nobody spoke on the quay.';
    expect(wholeSentences(`${whole} They would fight this together, just as`)).toBe(whole);
    expect(wholeSentences('She ran. “Wait!” he called, but')).toBe('She ran. “Wait!”');
    expect(wholeSentences('Done here.')).toBe('Done here.');
    // Not when that would throw away most of it.
    expect(wholeSentences('Yes. And then the long road north, past the mill and the river and the')).toBe(
      'Yes. And then the long road north, past the mill and the river and the',
    );
  });

  it('diffs words', () => {
    const segs = diffSegments('the cold door', 'the warm door');
    expect(segs.filter((s) => s.type === 'del').map((s) => s.text.trim())).toEqual(['cold']);
    expect(wordDiff('a b c d', 'w x y z').mode).toBe('blocks');
    expect(wordDiff('Jo sat by the fire and read.', 'Jo sat by the fire and wrote.').mode).toBe('inline');
  });

  it('diffs to the original text, both ways', () => {
    const cases = [
      ['', 'all new words'],
      ['all old words', ''],
      ['a b c a b b a', 'c b a b a c'],
      ['Meg laughed. Jo did not.', 'Jo laughed, and Meg did not, at first.'],
    ];
    // And a few hundred small random ones, from a fixed seed.
    let seed = 7;
    const rand = (n: number) => (seed = (seed * 48271) % 2147483647) % n;
    const text = () => Array.from({ length: rand(9) }, () => 'abcd'[rand(4)]).join(rand(3) ? ' ' : '  ');
    for (let i = 0; i < 300; i++) cases.push([text(), text()]);
    for (const [a, b] of cases) {
      const segs = diffSegments(a!, b!);
      expect(
        segs
          .filter((s) => s.type !== 'ins')
          .map((s) => s.text)
          .join(''),
      ).toBe(a);
      expect(
        segs
          .filter((s) => s.type !== 'del')
          .map((s) => s.text)
          .join(''),
      ).toBe(b);
    }
    // A full rewrite of a long chapter gives up on marks rather than memory.
    const old = Array.from({ length: 3000 }, (_, i) => `old${i}`).join(' ');
    const fresh = Array.from({ length: 3000 }, (_, i) => `new${i}`).join(' ');
    expect(diffSegments(old, fresh).map((s) => s.type)).toEqual(['del', 'ins']);
    expect(wordDiff(old, fresh).mode).toBe('blocks');
  });

  it('keeps unchanged ends out of the diff', () => {
    const segs = diffSegments('one two three four five', 'one two THREE four five');
    expect(segs.map((s) => [s.type, s.text])).toEqual([
      ['same', 'one two '],
      ['del', 'three'],
      ['ins', 'THREE'],
      ['same', ' four five'],
    ]);
  });

  it('recounts only changed text', () => {
    const count = wordCounter();
    const text = 'a b c';
    expect(count('x', text)).toBe(3);
    expect(count('x', text)).toBe(3);
    expect(count('x', 'a b')).toBe(2);
  });

  it('appends chip lines', () => {
    expect(appendLine('', 'Tighten')).toBe('Tighten');
    expect(appendLine('Cut it  \n', 'Tighten')).toBe('Cut it\nTighten');
  });

  it('splits NDJSON across chunk boundaries', () => {
    const lines: string[] = [];
    const s = lineSplitter((l) => lines.push(l));
    s.push('{"a":1}\n{"b"');
    s.push(':2}\n');
    s.end();
    expect(lines).toEqual(['{"a":1}', '{"b":2}']);
  });
});
