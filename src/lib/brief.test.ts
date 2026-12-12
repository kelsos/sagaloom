import { describe, expect, it } from 'vitest';
import { briefSections, changedSections, withSection } from './brief';

const BRIEF = [
  'Logline: A keeper reads letters from a drowned town.',
  'Premise: Jo keeps the last light.',
  'The story: Jo finds the first bottle.',
  '',
  'In the end she reads them aloud.',
  'Main characters:',
  'Jo March: wants the light kept',
  'Central conflict: Jo against the club.',
  'Ending: The light stays lit.',
  'Themes and tone: Grief and duty.',
  '',
  'Should Beth know about the letters?',
].join('\n');

describe('briefSections', () => {
  it('reads every section, keeps the story’s paragraphs, and sets the question apart', () => {
    const { sections, question } = briefSections(BRIEF);
    expect(sections.map((s) => s.heading)).toEqual([
      'Logline',
      'Premise',
      'The story',
      'Main characters',
      'Central conflict',
      'Ending',
      'Themes and tone',
    ]);
    expect(sections[2]!.body).toBe('Jo finds the first bottle.\n\nIn the end she reads them aloud.');
    expect(sections[3]!.body).toBe('Jo March: wants the light kept');
    expect(sections[6]!.body).toBe('Grief and duty.');
    expect(question).toBe('Should Beth know about the letters?');
  });

  it('leaves a section the brief doesn’t settle empty', () => {
    const { sections, question } = briefSections('Logline: Only this.');
    expect(sections.filter((s) => s.body).map((s) => s.heading)).toEqual(['Logline']);
    expect(question).toBe('');
  });
});

describe('changedSections', () => {
  it('names only the sections whose words changed', () => {
    const darker = BRIEF.replace('The light stays lit.', 'The light goes dark.');
    expect([...changedSections(BRIEF, darker)]).toEqual(['Ending']);
    expect(changedSections('', darker).size).toBe(0);
  });
});

describe('withSection', () => {
  it('replaces one section and keeps the rest and the question', () => {
    const out = withSection(BRIEF, 'Ending', 'It goes dark.');
    expect(briefSections(out).sections[5]!.body).toBe('It goes dark.');
    expect(briefSections(out).sections[2]!.body).toBe(briefSections(BRIEF).sections[2]!.body);
    expect(briefSections(out).question).toBe('Should Beth know about the letters?');
  });
});
