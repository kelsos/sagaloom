// What "Revise" starts the notes with, for each kind of suggestion: the
// suggestion turned into an instruction the author can send as it is or
// edit first. And, for marks on a word or two, the sentence to revise.

import type { ContinuityIssue, CritiqueNote, VoiceSlip } from './api';
import type { ProseMark } from './prose';

export const fromReader = (n: CritiqueNote) => `A first reader said: ${n.note.trim()}\nRevise so that no longer holds.`;

export const fromIssue = (i: ContinuityIssue) =>
  [`This contradicts the story: ${i.problem.trim()}`, i.fact.trim() && `The bible says: ${i.fact.trim()}`, 'Revise so it keeps to that.']
    .filter(Boolean)
    .join('\n');

/** `voice` is how the speaker talks, from the bible, if it says. */
export const fromVoice = (v: VoiceSlip, voice: string) =>
  [
    voice.trim() && `${v.speaker} talks like this: ${voice.trim()}`,
    `This line doesn't sound like ${v.speaker}: ${v.why.trim()}`,
    `Rewrite it in ${v.speaker}'s voice, saying the same thing.`,
  ]
    .filter(Boolean)
    .join('\n');

/** A mark on a passage (a run of dialogue, a repeated sentence) rather than a word or two. */
const onPassage = (m: ProseMark) => m.kind === 'speaker' || m.kind === 'repeat';

/**
 * What a mark's Revise rewrites: the passage it marks, or for a word or two
 * the sentence around them. Not the words alone: a small model can't splice
 * a fragment into the middle of a sentence, and copies the text around it.
 */
export const markRange = (text: string, m: ProseMark): [number, number] =>
  onPassage(m) ? [m.start, m.end] : sentenceAround(text, m.start, m.end);

/** A prose mark as an instruction; `words` are the words it marks. */
export function fromMark(m: ProseMark, words: string) {
  const note = markNote(m, words);
  return onPassage(m) ? note : `${note}\nChange only that; keep the rest of the sentence as it is.`;
}

function markNote(m: ProseMark, words: string) {
  switch (m.kind) {
    case 'echo':
      return `“${words}” is used again close by. Use another word or phrase with the same meaning.`;
    case 'filter':
      return `Cut the filter words (“${words}”): let what is seen, heard or felt simply happen.`;
    case 'adverb':
      return `Replace “${words}” with a stronger verb or one exact word.`;
    case 'pet':
      return `“${words}” is a phrase I use too often. Say the same thing another way.`;
    case 'speaker':
      return "It isn't clear who is speaking here. Add a tag or an action so the reader can tell, keeping the lines.";
    case 'repeat':
      return `This sentence repeats one elsewhere (${m.note.replace(/\.$/, '')}). Vary it or cut it.`;
    default:
      // A name slip.
      return `“${words}” should be ${m.fix}.`;
  }
}

/**
 * The sentence around a mark of a word or two, so a revision has something
 * to work with: back to the end of the sentence before, on to the end of
 * this one (its closing quote too), and never across a line break.
 */
export function sentenceAround(text: string, start: number, end: number): [number, number] {
  let a = start;
  while (a > 0 && !/[.!?…\n]/.test(text[a - 1]!)) a--;
  while (a < start && /\s/.test(text[a]!)) a++;
  let b = end;
  while (b < text.length && !/[.!?…\n]/.test(text[b]!)) b++;
  while (b < text.length && /[.!?…]/.test(text[b]!)) b++;
  while (b < text.length && /["”’)]/.test(text[b]!)) b++;
  return [a, Math.max(b, end)];
}
